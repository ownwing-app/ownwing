// The `scanner` block (packages/contracts/ui/README.md § 4.13, revision 5): the back camera in a <video>, its frames
// read by the browser's BarcodeDetector or zxing-wasm (runtime/scan.ts), each code reported once while it stays in
// view: `bind` set, a screen reader told, `onScan` run with `event: {code, format}`. Where there is no camera, or the
// person refused it, the block's `fallback` (or a plate saying why). A lazy chunk: block.tsx loads it when drawn.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { str, truthy, type Block, type Json } from "@ownwing/sdk/ui";
import { cameraPermission, cameraPossible, claimCamera, detectorFor, formatsOf, onCameraFree, READS_PER_SECOND, releaseCamera, reportable, SeenCodes, type Detect } from "../runtime/scan.ts";
import { Frame, useRun } from "./frame.tsx";
import { Kids, type BlockProps } from "./block.tsx";
import { useEval, useScreen } from "./context.tsx";
import { Icon } from "./icons.tsx";
import { t } from "../i18n/index.ts";

/** idle: asking or about to; prompt: waiting for the person's tap; on: the camera runs; busy: another scanner holds it */
type Cam = "idle" | "prompt" | "on" | "busy" | "denied" | "none";

export default function ScannerBlock({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const { ctrl, active } = useScreen();
  const formats = useMemo(() => formatsOf(block.formats), [block.formats]);
  const formatsKey = formats.join(",");
  const paused = truthy(x.val(block.paused) as Json);
  const hint = block.hint === undefined ? t("ui.scanner.hint", "Point the camera at a barcode") : str(x.val(block.hint));
  const bind = typeof block.bind === "string" ? block.bind : undefined;
  const [cam, setCam] = useState<Cam>(() => (cameraPossible() ? "idle" : "none"));
  const [visible, setVisible] = useState(() => typeof document === "undefined" || document.visibilityState !== "hidden");
  const [torch, setTorch] = useState<{ can: boolean; on: boolean }>({ can: false, on: false });
  const [said, setSaid] = useState("");
  const video = useRef<HTMLVideoElement>(null);
  const track = useRef<MediaStreamTrack | null>(null);
  const me = useMemo(() => Symbol("scanner"), []);
  // what the read loop reads without restarting the camera
  const live = useRef({ paused, busy: false, bind, onScan: block.onScan as unknown, run, ctrl });
  live.current.paused = paused;
  live.current.bind = bind;
  live.current.onScan = block.onScan;
  live.current.run = run;
  live.current.ctrl = ctrl;

  useEffect(() => {
    const vis = () => setVisible(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", vis);
    return () => document.removeEventListener("visibilitychange", vis);
  }, []);

  // the permission: granted starts at once; asked for with a tap otherwise (a browser prompt should follow a choice)
  useEffect(() => {
    if (cam !== "idle") return;
    let gone = false;
    void cameraPermission().then((p) => {
      if (gone) return;
      if (p === "denied") setCam("denied");
      else if (p !== "granted") setCam("prompt");
      else setCam("on");
    });
    return () => {
      gone = true;
    };
  }, [cam]);

  const report = useCallback(async (code: string, format: string) => {
    const l = live.current;
    l.busy = true;
    try {
      if (l.bind) l.ctrl.setState(l.bind, code);
      setSaid(t("ui.scanner.scanned", "Scanned {code}", { code }));
      if (l.onScan !== undefined) await l.run(l.onScan, { event: { code, format } });
    } finally {
      l.busy = false;
    }
  }, []);

  // the camera runs while the block is drawn, its screen in front and the page visible
  const running = cam === "on" && active !== false && visible;
  useEffect(() => {
    if (!running) return;
    if (!claimCamera(me)) {
      setCam("busy");
      return onCameraFree(() => setCam("on"));
    }
    let stopped = false;
    let stream: MediaStream | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let shown: HTMLVideoElement | null = null;
    const seen = new SeenCodes();
    void (async () => {
      try {
        stream = await navigator.mediaDevices.getUserMedia({ audio: false, video: { facingMode: { ideal: "environment" }, width: { ideal: 1920 }, height: { ideal: 1080 } } });
      } catch (e) {
        if (stopped) return;
        releaseCamera(me);
        setCam((e as DOMException)?.name === "NotAllowedError" ? "denied" : "none");
        return;
      }
      if (stopped || !video.current) return stream.getTracks().forEach((tr) => tr.stop());
      const v = video.current;
      shown = v;
      v.srcObject = stream;
      const tr = stream.getVideoTracks()[0] ?? null;
      track.current = tr;
      const caps = (tr?.getCapabilities?.() ?? {}) as { torch?: boolean };
      setTorch({ can: !!caps.torch, on: false });
      try {
        await v.play();
      } catch {
        // autoplay of a muted, inline camera is allowed; a refusal leaves the frame black and the reads empty
      }
      let detect: Detect;
      try {
        detect = await detectorFor(formats);
      } catch {
        if (!stopped) setCam("none");
        return;
      }
      const tick = async () => {
        if (stopped) return;
        const started = performance.now();
        try {
          if (v.readyState >= 2) {
            const codes = reportable(await detect(v), formats);
            if (stopped) return;
            const l = live.current;
            const code = seen.frame(codes.map((c) => c.code), Date.now(), !l.paused && !l.busy);
            const hit = code === null ? undefined : codes.find((c) => c.code === code);
            if (hit) void report(hit.code, hit.format);
          }
        } catch {
          // a frame that fails to read is skipped
        }
        timer = setTimeout(() => void tick(), Math.max(0, 1000 / READS_PER_SECOND - (performance.now() - started)));
      };
      void tick();
    })();
    return () => {
      stopped = true;
      clearTimeout(timer);
      stream?.getTracks().forEach((tr) => tr.stop());
      track.current = null;
      if (shown) shown.srcObject = null;
      releaseCamera(me);
    };
    // the formats' identity is their key
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [running, formatsKey, me, report]);

  const toggleTorch = async () => {
    const tr = track.current;
    if (!tr) return;
    const on = !torch.on;
    try {
      await tr.applyConstraints({ advanced: [{ torch: on } as MediaTrackConstraintSet] });
      setTorch({ can: true, on });
    } catch {
      setTorch({ can: false, on: false });
    }
  };

  const fallback = block.fallback && typeof block.fallback === "object" ? (block.fallback as Block) : null;
  if ((cam === "none" || cam === "denied") && fallback) return <Kids list={[fallback]} />;

  const label = [t("ui.scanner.label", "Barcode scanner"), hint].filter(Boolean).join(", ");
  return (
    <Frame block={block} className="ow-scanner" style={{ height: block.height === undefined ? 280 : undefined }} role="group" attrs={{ "aria-label": label }}>
      {cam === "on" || cam === "idle" ? (
        <>
          <video ref={video} className="ow-scanner-video" muted playsInline autoPlay aria-hidden />
          <div className={paused ? "ow-scanner-frame is-paused" : "ow-scanner-frame"} aria-hidden />
          {hint ? <p className="ow-scanner-hint" aria-hidden>{hint}</p> : null}
          {torch.can && block.torch !== false ? (
            <button type="button" className={torch.on ? "ow-scanner-torch is-on" : "ow-scanner-torch"} aria-pressed={torch.on} aria-label={t("ui.scanner.torch", "Torch")} onClick={() => void toggleTorch()}>
              <Icon name="bolt" size={20} />
            </button>
          ) : null}
        </>
      ) : (
        <div className="ow-scanner-plate">
          <Icon name="barcode" size={36} />
          <p>
            {cam === "denied"
              ? t("ui.scanner.denied", "Allow the camera in your browser's site settings to scan")
              : cam === "none"
                ? t("ui.scanner.none", "The camera isn't available")
                : hint}
          </p>
          {cam === "prompt" ? (
            <button type="button" className="ow-btn is-primary" onClick={() => setCam("on")}>
              {t("ui.scanner.start", "Use the camera")}
            </button>
          ) : null}
        </div>
      )}
      <span className="ow-sr" role="status" aria-live="polite">{said}</span>
    </Frame>
  );
}

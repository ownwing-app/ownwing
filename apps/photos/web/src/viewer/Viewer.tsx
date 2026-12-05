// The viewer, in a darkroom. Signature move "the lift": the tile lifts off the page into place while
// its caption typesets in; swiping down lays it back into its exact slot. Swipe sideways to move
// through the story, pinch or double-tap to zoom (full resolution loads only when zoomed).
import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import gsap from "gsap";
import { ArrowLeft, CaretLeft, CaretRight, DotsThree, Heart, Info, Trash, Play, RotateLeft } from "../icons";
import { FLAG, api, canPlayHevc, fullUrl, isShare, keyHex, originalUrl, thumbUrl, videoUrl, type Asset, type Timeline } from "../api";
import { DownloadSimple } from "../icons";
import { clock, dateline } from "../format";
import { t, tr } from "../i18n";

/** +1 when the page reads left to right (the next photo is to the right), -1 in Arabic, Persian, Uyghur. */
const sgn = () => (tr().dir === "rtl" ? -1 : 1);
import { Caption } from "./Caption";
import { LiveText, selectedText, useTextLines, type TextLine } from "./LiveText";
import { toast } from "sonner";
const Editor = lazy(() => import("./Editor").then((m) => ({ default: m.Editor })));
import { Copy, Sliders, TextT } from "../icons";
import { useActions } from "../actions";

interface Props {
  timeline: Timeline;
  index: number;
  shareDownload?: boolean;
  rectOf(index: number): DOMRect | null;
  onIndex(index: number): void;
  onClose(): void;
}

const reduce = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

function fit(w: number, h: number, vw: number, vh: number) {
  const s = Math.min(vw / w, vh / h);
  const fw = w * s, fh = h * s;
  return { x: (vw - fw) / 2, y: (vh - fh) / 2, w: fw, h: fh };
}

export function Viewer({ timeline: tl, index, rectOf, onIndex, onClose, shareDownload }: Props) {
  const root = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const [loaded, setAsset] = useState<Asset | null>(null);
  const [info, setInfo] = useState(() => window.innerWidth >= 1100 && localStorage.getItem("photos-info") === "1");
  const [chrome, setChrome] = useState(true);
  const [editing, setEditing] = useState(false);
  const [zoomState, setZoomState] = useState({ i: index, z: false });
  const zoomed = zoomState.i === index && zoomState.z;
  // text mode: the text Photos read is highlighted on the photo and takes touches (selection, copy)
  const [textState, setTextState] = useState({ i: index, on: false });
  const textOn = textState.i === index && textState.on;
  const textRef = useRef(false);
  const [hasSel, setHasSel] = useState(false);
  const [vw, setVw] = useState(window.innerWidth);
  const [vh, setVh] = useState(window.innerHeight);
  const closing = useRef(false);
  const actions = useActions();
  const id = tl.ids[index];
  const asset = loaded && loaded.id === id ? loaded : null;
  const panelW = info && vw >= 900 ? 380 : 0;
  const lines = useTextLines(asset?.id ?? null, !!asset?.lines && asset.kind !== "video");
  const areaW = vw - panelW;

  useEffect(() => {
    const on = () => {
      setVw(window.innerWidth);
      setVh(window.innerHeight);
    };
    window.addEventListener("resize", on);
    return () => window.removeEventListener("resize", on);
  }, []);

  // details for the caption
  const load = useCallback(() => {
    let alive = true;
    if (isShare()) return () => {};
    api.get<Asset>(`/api/asset/${id}`).then((a) => alive && setAsset(a)).catch(() => {});
    return () => {
      alive = false;
    };
  }, [id]);
  useEffect(() => load(), [load]);
  useEffect(() => {
    const on = () => load();
    window.addEventListener("photos:changed", on);
    return () => window.removeEventListener("photos:changed", on);
  }, [load]);

  // --- text on the photo ---
  useEffect(() => {
    textRef.current = textOn;
  }, [textOn]);
  const setText = useCallback((on: boolean) => {
    if (!on) {
      const sel = window.getSelection();
      if (sel && stage.current && sel.anchorNode && stage.current.contains(sel.anchorNode)) sel.removeAllRanges();
    }
    setTextState({ i: index, on });
  }, [index]);
  useEffect(() => {
    const on = () => setHasSel(!!stage.current && !!selectedText(stage.current));
    document.addEventListener("selectionchange", on);
    return () => document.removeEventListener("selectionchange", on);
  }, []);
  const copyText = async () => {
    if (!lines) return;
    const sel = stage.current ? selectedText(stage.current) : null;
    try {
      await navigator.clipboard.writeText(sel ?? lines.map((l) => l.t).join("\n"));
      toast(sel ? t("photos.viewer.copied", "Copied") : t("photos.viewer.text_copied", "Text copied"));
    } catch {
      toast.error(t("photos.viewer.copy_needs_https", "Copying needs a secure page (https)"));
    }
  };

  // --- the lift (open) ---
  useLayoutEffect(() => {
    const el = root.current!;
    const from = rectOf(index);
    const img = track.current?.querySelector<HTMLElement>(".slide.current .media");
    gsap.set(el, { "--bg": 0 });
    if (!from || !img || reduce()) {
      gsap.to(el, { "--bg": 1, duration: 0.2 });
      return;
    }
    const r = img.getBoundingClientRect();
    const sx = from.width / r.width, sy = from.height / r.height;
    const s = Math.max(sx, sy);
    gsap.fromTo(img, { x: from.left + from.width / 2 - (r.left + r.width / 2), y: from.top + from.height / 2 - (r.top + r.height / 2), scale: s, clipPath: clipFor(r, from, s) },
      { x: 0, y: 0, scale: 1, clipPath: "inset(0px 0px 0px 0px)", duration: 0.42, ease: "expo.out", clearProps: "clipPath" });
    gsap.to(el, { "--bg": 1, duration: 0.3, ease: "power2.out" });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const close = useCallback(() => {
    if (closing.current) return;
    closing.current = true;
    const el = root.current!;
    const img = track.current?.querySelector<HTMLElement>(".slide.current .media");
    const to = rectOf(index);
    if (!img || !to || reduce() || zoomed) {
      gsap.to(el, { opacity: 0, duration: 0.18, onComplete: onClose });
      return;
    }
    const r = img.getBoundingClientRect();
    const cur = gsap.getProperty(img, "y") as number;
    const curX = gsap.getProperty(img, "x") as number;
    const curS = gsap.getProperty(img, "scale") as number;
    const base = { left: r.left - curX + (r.width / curS - r.width) / -2, top: r.top - cur, width: r.width / curS, height: r.height / curS };
    const s = Math.max(to.width / base.width, to.height / base.height);
    gsap.to(img, {
      x: to.left + to.width / 2 - (base.left + base.width / 2) + 0,
      y: to.top + to.height / 2 - (base.top + base.height / 2),
      scale: s,
      clipPath: clipFor(base, to, s),
      duration: 0.34,
      ease: "power3.inOut",
      onComplete: onClose,
    });
    gsap.to(el, { "--bg": 0, duration: 0.3, ease: "power2.in" });
  }, [index, onClose, rectOf, zoomed]);

  const go = useCallback((d: number) => {
    const ni = index + d;
    if (ni < 0 || ni >= tl.n) {
      gsap.fromTo(track.current, { x: -d * 40 * sgn() }, { x: 0, duration: 0.4, ease: "elastic.out(1, 0.6)" });
      return;
    }
    onIndex(ni);
  }, [index, onIndex, tl.n]);

  const toggleInfo = () => setInfo((v) => {
    localStorage.setItem("photos-info", v ? "0" : "1");
    return !v;
  });

  // keyboard
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (editing || (e.target as HTMLElement).closest("input,textarea,[contenteditable],[role=dialog] [role=dialog]")) return;
      // a sheet or menu open over the viewer owns the keys (Escape closes it, not the viewer)
      if (document.querySelector(".sheet, .menu-pop")) return;
      if (e.key === "Escape" && textOn) setText(false);
      else if (e.key === "Escape") close();
      else if (e.key === "ArrowRight") go(sgn());
      else if (e.key === "ArrowLeft") go(-sgn());
      else if (e.key === "i") toggleInfo();
      else if (e.key === "f" && asset) actions.favorite([asset.id], !asset.favorite);
      else if ((e.key === "Delete" || e.key === "Backspace") && asset) actions.trash([asset.id]);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  });

  // the ••• sheet on phones offers Edit
  useEffect(() => {
    const on = () => setEditing(true);
    window.addEventListener("photos:edit", on);
    return () => window.removeEventListener("photos:edit", on);
  }, []);

  // keep the page from scrolling behind the viewer
  useEffect(() => {
    document.documentElement.classList.add("viewer-open");
    return () => document.documentElement.classList.remove("viewer-open");
  }, []);

  // --- gestures: swipe, swipe-down to close, pinch and double-tap zoom, pan when zoomed ---
  useEffect(() => {
    const el = stage.current!;
    const pts = new Map<number, { x: number; y: number }>();
    let mode: "none" | "swipe" | "dismiss" | "pan" | "pinch" = "none";
    let sx = 0, sy = 0, t0 = 0;
    let zoom = 1, zx = 0, zy = 0; // current zoom transform of the media
    let pinch0 = 0, zoom0 = 1, mid0 = { x: 0, y: 0 }, z0 = { x: 0, y: 0 };
    let lastTap = 0;
    const media = () => track.current?.querySelector<HTMLElement>(".slide.current .media") ?? null;
    const apply = (anim = false) => {
      const m = media();
      if (!m) return;
      const v = { x: zx, y: zy, scale: zoom };
      if (anim) gsap.to(m, { ...v, duration: 0.3, ease: "power3.out" });
      else gsap.set(m, v);
      setZoomState({ i: index, z: zoom > 1.01 });
      if (zoom > 1.4) m.dispatchEvent(new CustomEvent("photos:need-full"));
    };
    const clampPan = () => {
      const m = media();
      if (!m) return;
      const w = m.offsetWidth * zoom, h = m.offsetHeight * zoom;
      const mx = Math.max(0, (w - el.clientWidth) / 2), my = Math.max(0, (h - el.clientHeight) / 2);
      zx = Math.min(mx, Math.max(-mx, zx));
      zy = Math.min(my, Math.max(-my, zy));
    };
    const reset = () => {
      zoom = 1;
      zx = 0;
      zy = 0;
    };
    const onDown = (e: PointerEvent) => {
      if ((e.target as HTMLElement).closest("button,video,a,input,.no-gesture")) return;
      el.setPointerCapture(e.pointerId);
      pts.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (pts.size === 2) {
        const [a, b] = [...pts.values()];
        pinch0 = Math.hypot(a.x - b.x, a.y - b.y);
        zoom0 = zoom;
        mid0 = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
        z0 = { x: zx, y: zy };
        mode = "pinch";
        return;
      }
      sx = e.clientX;
      sy = e.clientY;
      t0 = performance.now();
      mode = zoom > 1.01 ? "pan" : "none";
      z0 = { x: zx, y: zy };
    };
    const onMove = (e: PointerEvent) => {
      if (!pts.has(e.pointerId)) return;
      pts.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (mode === "pinch" && pts.size >= 2) {
        const [a, b] = [...pts.values()];
        const d = Math.hypot(a.x - b.x, a.y - b.y);
        const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
        const nz = Math.min(8, Math.max(1, zoom0 * (d / pinch0)));
        const r = el.getBoundingClientRect();
        const cx = mid0.x - r.left - r.width / 2, cy = mid0.y - r.top - r.height / 2;
        zx = cx - (cx - z0.x) * (nz / zoom0) + (mid.x - mid0.x);
        zy = cy - (cy - z0.y) * (nz / zoom0) + (mid.y - mid0.y);
        zoom = nz;
        apply();
        return;
      }
      const dx = e.clientX - sx, dy = e.clientY - sy;
      if (mode === "pan") {
        zx = z0.x + dx;
        zy = z0.y + dy;
        clampPan();
        apply();
        return;
      }
      if (mode === "none" && Math.hypot(dx, dy) > 8) mode = Math.abs(dx) > Math.abs(dy) ? "swipe" : dy > 0 ? "dismiss" : "none";
      if (mode === "swipe") {
        const fwd = -sgn() * dx; // towards the next photo, whichever way the page reads
        const atEdge = (fwd < 0 && index === 0) || (fwd > 0 && index === tl.n - 1);
        gsap.set(track.current, { x: atEdge ? dx * 0.3 : dx });
      } else if (mode === "dismiss") {
        const m = media();
        const p = Math.min(1, Math.max(0, dy / (el.clientHeight * 0.7)));
        if (m) gsap.set(m, { x: dx * 0.6, y: dy, scale: 1 - p * 0.35 });
        gsap.set(root.current, { "--bg": 1 - p });
        setChrome(false);
      }
    };
    const onUp = (e: PointerEvent) => {
      if (!pts.has(e.pointerId)) return;
      pts.delete(e.pointerId);
      const dx = e.clientX - sx, dy = e.clientY - sy;
      const dt = Math.max(1, performance.now() - t0);
      if (mode === "pinch") {
        if (pts.size < 1) {
          if (zoom < 1.05) reset();
          clampPan();
          apply(true);
          mode = "none";
        }
        return;
      }
      if (mode === "swipe") {
        const s = sgn(); // +1 left to right: next is to the left; -1 in right to left
        const f = -s * dx; // how far towards the next photo
        const v = f / dt;
        const w = el.clientWidth;
        if ((f > w * 0.18 || v > 0.45) && index < tl.n - 1) {
          gsap.to(track.current, { x: -s * w, duration: 0.24, ease: "power2.out", onComplete: () => { gsap.set(track.current, { x: 0 }); go(1); } });
        } else if ((f < -w * 0.18 || v < -0.45) && index > 0) {
          gsap.to(track.current, { x: s * w, duration: 0.24, ease: "power2.out", onComplete: () => { gsap.set(track.current, { x: 0 }); go(-1); } });
        } else gsap.to(track.current, { x: 0, duration: 0.35, ease: "power3.out" });
      } else if (mode === "dismiss") {
        if (dy > 110 || dy / dt > 0.55) close();
        else {
          const m = media();
          if (m) gsap.to(m, { x: 0, y: 0, scale: 1, duration: 0.35, ease: "power3.out" });
          gsap.to(root.current, { "--bg": 1, duration: 0.3 });
          setChrome(true);
        }
      } else if (mode === "none" && Math.hypot(dx, dy) < 8) {
        const now = performance.now();
        if (now - lastTap < 300) {
          // double tap: zoom to 2.5x at the point, or back to fit
          if (zoom > 1.01) reset();
          else {
            const r = el.getBoundingClientRect();
            zoom = 2.5;
            zx = -(e.clientX - r.left - r.width / 2) * 1.5;
            zy = -(e.clientY - r.top - r.height / 2) * 1.5;
            clampPan();
          }
          apply(true);
          lastTap = 0;
        } else {
          lastTap = now;
          window.setTimeout(() => {
            if (lastTap !== now) return;
            // a tap beside the text leaves text mode (the chrome stays as it is)
            if (textRef.current) setText(false);
            else setChrome((c) => !c);
          }, 310);
        }
      }
      mode = zoom > 1.01 ? "pan" : "none";
    };
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      const r = el.getBoundingClientRect();
      const nz = Math.min(8, Math.max(1, zoom * Math.exp(-e.deltaY * 0.01)));
      const cx = e.clientX - r.left - r.width / 2, cy = e.clientY - r.top - r.height / 2;
      zx = cx - (cx - zx) * (nz / zoom);
      zy = cy - (cy - zy) * (nz / zoom);
      zoom = nz;
      if (zoom < 1.02) reset();
      clampPan();
      apply();
    };
    el.addEventListener("pointerdown", onDown);
    el.addEventListener("pointermove", onMove);
    el.addEventListener("pointerup", onUp);
    el.addEventListener("pointercancel", onUp);
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => {
      el.removeEventListener("pointerdown", onDown);
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerup", onUp);
      el.removeEventListener("pointercancel", onUp);
      el.removeEventListener("wheel", onWheel);
    };
  }, [index, tl.n, go, close, setText]);

  const slides = [-1, 0, 1].map((d) => index + d).filter((i) => i >= 0 && i < tl.n);
  const isFav = asset ? asset.favorite : !!(tl.flags[index] & FLAG.favorite);

  return (
    <div className={`viewer${chrome ? "" : " no-chrome"}${info ? " with-info" : ""}${textOn ? " text-mode" : ""}`} ref={root} role="dialog" aria-modal="true" aria-label={t("photos.viewer.dialog", "Photo")}>
      <div className="v-bg" />
      <header className="v-top">
        <button className="v-btn" onClick={close} aria-label={t("photos.viewer.back_to_library", "Back to the library")}><ArrowLeft size={22} className="rtl-flip" /></button>
        <div className="v-title">
          <span>{dateline(tl.taken[index])}</span>
          {asset?.files[0] && <small dir="auto">{asset.files[0].path.split("/").pop()}</small>}
        </div>
        {isShare() ? (
          <div className="v-actions">
            {shareDownload && <a className="v-btn" href={originalUrl(id)} download aria-label={t("photos.common.download", "Download")}><DownloadSimple size={22} /></a>}
          </div>
        ) : (
        <div className="v-actions">
          <button className={`v-btn${isFav ? " on" : ""}`} onClick={() => asset && actions.favorite([asset.id], !asset.favorite)} aria-label={isFav ? t("photos.viewer.unfavorite", "Remove from favorites") : t("photos.viewer.favorite", "Add to favorites")} aria-pressed={isFav}>
            <Heart size={22} weight={isFav ? "fill" : "regular"} />
          </button>
          <button className="v-btn wide-only" onClick={() => asset && actions.rotate(asset.id)} aria-label={t("photos.viewer.rotate", "Rotate")}><RotateLeft size={22} /></button>
          {asset && asset.kind !== "video" && <button className="v-btn wide-only" onClick={() => setEditing(true)} aria-label={t("photos.viewer.edit", "Edit")}><Sliders size={22} /></button>}
          <button className={`v-btn${info ? " on" : ""}`} onClick={toggleInfo} aria-label={t("photos.viewer.details", "Details")} aria-pressed={info}><Info size={22} /></button>
          <button className="v-btn wide-only" onClick={() => asset && actions.trash([asset.id])} aria-label={t("photos.viewer.trash", "Move to trash")}><Trash size={22} /></button>
          {asset && <button className="v-btn" onClick={() => actions.more(asset)} aria-label={t("photos.common.more", "More")}><DotsThree size={24} weight="bold" /></button>}
        </div>
        )}
      </header>
      <div className="v-stage" ref={stage} style={{ width: areaW }}>
        <div className="v-track" ref={track}>
          {slides.map((i) => (
            <Slide key={tl.ids[i]} tl={tl} i={i} offset={i - index} current={i === index} vw={areaW} vh={vh} live={asset?.id === tl.ids[i] ? asset : null}
              lines={i === index ? lines : null} textOn={i === index && textOn} />
          ))}
        </div>
        {vw >= 900 && index > 0 && <button className="v-nav prev" onClick={() => go(-1)} aria-label={t("photos.common.previous", "Previous")}><CaretLeft size={26} className="rtl-flip" /></button>}
        {vw >= 900 && index < tl.n - 1 && <button className="v-nav next" onClick={() => go(1)} aria-label={t("photos.common.next", "Next")}><CaretRight size={26} className="rtl-flip" /></button>}
        {lines && lines.length > 0 && !editing && (
          <div className={`lt-tools${textOn ? " on" : ""}`}>
            {textOn && <button className="lt-copy" onClick={copyText}><Copy size={16} /> {hasSel ? t("photos.common.copy", "Copy") : t("photos.viewer.copy_all", "Copy all")}</button>}
            <button className={`v-btn lt-btn${textOn ? " on" : ""}`} onClick={() => setText(!textOn)} aria-pressed={textOn}
              aria-label={textOn ? t("photos.viewer.text_done_label", "Done with the text") : t("photos.viewer.text_select_label", "Select text in this photo")} title={textOn ? t("photos.common.done", "Done") : t("photos.viewer.text_select", "Select text")}>
              <TextT size={22} weight={textOn ? "fill" : "regular"} />
            </button>
          </div>
        )}
      </div>
      {!info && <VCaption asset={asset} taken={tl.taken[index]} width={areaW} withText={!!lines?.length} />}
      {info && <Caption asset={asset} onClose={toggleInfo} />}
      {editing && asset && <Suspense fallback={null}><Editor asset={asset} onClose={() => setEditing(false)} /></Suspense>}
    </div>
  );
}

function clipFor(r: { width: number; height: number }, to: { width: number; height: number }, s: number) {
  // crop the fitted image to the tile's aspect (tiles are object-fit: cover)
  const w = r.width * s, h = r.height * s;
  const cx = Math.max(0, (w - to.width) / 2 / s), cy = Math.max(0, (h - to.height) / 2 / s);
  return `inset(${cy}px ${cx}px ${cy}px ${cx}px)`;
}

function Slide({ tl, i, offset, current, vw, vh, live, lines, textOn }: {
  tl: Timeline; i: number; offset: number; current: boolean; vw: number; vh: number; live: Asset | null; lines: TextLine[] | null; textOn: boolean;
}) {
  const key = keyHex(tl, i);
  const isVideo = !!(tl.flags[i] & FLAG.video);
  const isLive = !!(tl.flags[i] & FLAG.live);
  const box = fit(tl.w[i] || 4, tl.h[i] || 3, vw, vh);
  const [full, setFull] = useState(false);
  const [src, setSrc] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);
  const [preparing, setPreparing] = useState(false);
  const mediaRef = useRef<HTMLDivElement>(null);
  const id = tl.ids[i];

  useEffect(() => {
    const m = mediaRef.current;
    if (!m) return;
    const on = () => setFull(true);
    m.addEventListener("photos:need-full", on);
    return () => m.removeEventListener("photos:need-full", on);
  }, []);

  // videos: direct when the browser can play them, else a proxy the server prepares on first view
  useEffect(() => {
    if (!isVideo || !current) return;
    let alive = true;
    let timer = 0;
    const url = videoUrl(id, canPlayHevc);
    const probe = () =>
      fetch(url, { headers: { Range: "bytes=0-1" } }).then((r) => {
        if (!alive) return;
        if (r.status === 202) {
          setPreparing(true);
          timer = window.setTimeout(probe, 2500);
        } else {
          setPreparing(false);
          setSrc(url);
        }
      });
    probe();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [isVideo, current, id]);

  return (
    <div className={`slide${current ? " current" : ""}`} style={{ transform: `translateX(${offset * 100 * sgn()}%)` }}>
      <div className={`media${textOn ? " lt-on" : ""}`} ref={mediaRef} style={{ left: box.x, top: box.y, width: box.w, height: box.h }}>
        <img className="lowres" src={thumbUrl(key, "l")} alt="" draggable={false} />
        {!isVideo && <img className="preview" src={thumbUrl(key, "p")} alt="" draggable={false} decoding="async" />}
        {!isVideo && full && <img className="full" src={fullUrl(id)} alt="" draggable={false} decoding="async" />}
        {!isVideo && lines && lines.length > 0 && <LiveText lines={lines} w={box.w} h={box.h} on={textOn} />}
        {isVideo && current && src && <video className="video" src={src} controls autoPlay playsInline />}
        {isVideo && preparing && <div className="v-preparing"><Play size={18} weight="fill" /> {t("photos.viewer.preparing_video", "Preparing this video for your browser…")}</div>}
        {isLive && current && live?.live_video_id && playing && (
          <video className="video live-motion" src={videoUrl(live.live_video_id, canPlayHevc)} autoPlay muted playsInline onEnded={() => setPlaying(false)} />
        )}
      </div>
      {isLive && current && (
        <button className="live-badge no-gesture" onPointerDown={() => setPlaying(true)} onPointerUp={() => setPlaying(false)} onPointerLeave={() => setPlaying(false)}
          onClick={(e) => e.preventDefault()} aria-label={t("photos.viewer.live_hold", "Hold to play the Live Photo")}>
          {t("photos.viewer.live_badge", "Live" /* the badge on a Live Photo */)}
        </button>
      )}
    </div>
  );
}

/** The agency caption under the photo: dateline with a tabular time stamp, place, what happens. */
function VCaption({ asset, taken, width, withText }: { asset: Asset | null; taken: number; width: number; withText: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!ref.current || reduce()) return;
    gsap.fromTo(ref.current.children, { y: 6, opacity: 0 }, { y: 0, opacity: 1, duration: 0.32, stagger: 0.04, ease: "power3.out", delay: 0.12 });
  }, [asset?.id]);
  const time = clock(taken);
  const place = asset?.place ? tr().list([asset.place.name, asset.place.country?.split(" / ")[0]].filter((x): x is string => !!x), { type: "unit", style: "short" }) : null;
  return (
    <div className={`v-caption${withText ? " with-lt" : ""}`} ref={ref} style={{ width }}>
      <span className="v-cap-date">{dateline(taken)} <span className="figures">{time}</span></span>
      {place && <span className="v-cap-place" dir="auto">{place}</span>}
      {asset?.description && <span className="v-cap-text" dir="auto">{asset.description}</span>}
    </div>
  );
}

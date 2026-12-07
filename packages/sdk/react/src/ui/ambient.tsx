// An ambient screen (packages/contracts/ui/README.md § 2.3, revision 4): full viewport with no chrome (no top bar, toolbar,
// search, accessory), on `canvas` (true black in the dark appearance), kept awake by the Screen Wake Lock, dimmed after
// `dim` seconds idle (the waking touch or key reaches no block), moved a few points each minute against burn-in. A
// touch or a mouse move shows Close (and the browser's full screen, only from that click) for 3 seconds; Escape closes.
// It is dark by default, in its own appearance; the sun or moon beside Close switches it (`Ambient`).
import { useEffect, useRef, useState, type ReactNode } from "react";
import { str, type ScreenDocument } from "@ownwing/sdk/ui";
import type { Host } from "../runtime/actions.ts";
import { CLOSE_SHOWN_MS, DIM_OPACITY, msToNextMinute, shiftAt, type AmbientSpec } from "../runtime/ambient.ts";
import { bodyNeedsScroll } from "../runtime/document.ts";
import { BlockView, ChildLayout } from "./block.tsx";
import { SchemeContext, useApp, useEval } from "./context.tsx";
import { Icon } from "./icons.tsx";
import { useBodySize } from "./screen.tsx";
import { t } from "../i18n/index.ts";

export interface AmbientProps {
  doc: ScreenDocument;
  spec: AmbientSpec;
  host: Host;
  /** the screen in front: it holds the wake lock, measures `env` and answers Escape */
  active: boolean;
  /** Close is shown only when there is something to go back to */
  canBack: boolean;
  /** in a full-screen presentation the dialog's own Escape closes it */
  inDialog: boolean;
  /** the document's `shortcuts`, drawn by the screen */
  shortcuts: ReactNode;
  rootRef: (el: HTMLElement | null) => void;
}

/** The ambient screens' own light or dark (README § 2.3): dark by default, whatever the app's or OwnWing's appearance;
 * the button beside Close switches them, remembered on this device per app, and changes nothing else. */
export function Ambient(p: AmbientProps) {
  const { env } = useApp();
  const key = `ownwing-ambient-scheme:${String((env.get().app as { id?: string } | undefined)?.id ?? "")}`;
  const [scheme, setScheme] = useState<"light" | "dark">(() => {
    try {
      return localStorage.getItem(key) === "light" ? "light" : "dark";
    } catch {
      return "dark";
    }
  });
  const flip = () => {
    const next = scheme === "dark" ? "light" : "dark";
    setScheme(next);
    try {
      localStorage.setItem(key, next);
    } catch {
      /* private mode: this visit only */
    }
  };
  return (
    <SchemeContext.Provider value={scheme}>
      <AmbientView {...p} scheme={scheme} onFlip={flip} />
    </SchemeContext.Provider>
  );
}

function AmbientView({ doc, spec, host, active, canBack, inDialog, shortcuts, rootRef, scheme, onFlip }: AmbientProps & { scheme: "light" | "dark"; onFlip: () => void }) {
  const x = useEval();
  const { reducedMotion } = useApp();
  const [body, setBody] = useState<HTMLElement | null>(null);
  useBodySize(body, active);
  const title = doc.title === undefined ? "" : str(x.val(doc.title));
  useWakeLock(spec.keepAwake && active);
  const offset = useShift(spec.shift);
  const [dimmed, setDimmed] = useState(false);
  const [chrome, setChrome] = useState(false);
  const dimmedRef = useRef(false);
  dimmedRef.current = dimmed;
  const idle = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const hide = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const swallowClick = useRef(false);
  const fs = useFullscreen();

  // the idle clock: a touch, click or key starts it again; when it runs out the body dims
  useEffect(() => {
    if (!active || !spec.dim) return;
    const restart = () => {
      clearTimeout(idle.current);
      idle.current = setTimeout(() => setDimmed(true), spec.dim * 1000);
    };
    restart();
    // capture: the waking input is swallowed before a block sees it
    const wake = (e: Event) => {
      const wasDim = dimmedRef.current;
      restart();
      if (!wasDim) return;
      setDimmed(false);
      e.preventDefault();
      e.stopPropagation();
      if (e.type === "pointerdown") swallowClick.current = true;
    };
    const click = (e: Event) => {
      if (!swallowClick.current) return;
      swallowClick.current = false;
      e.preventDefault();
      e.stopPropagation();
    };
    const opts = { capture: true };
    window.addEventListener("pointerdown", wake, opts);
    window.addEventListener("keydown", wake, opts);
    window.addEventListener("wheel", wake, opts);
    window.addEventListener("click", click, opts);
    return () => {
      clearTimeout(idle.current);
      window.removeEventListener("pointerdown", wake, opts);
      window.removeEventListener("keydown", wake, opts);
      window.removeEventListener("wheel", wake, opts);
      window.removeEventListener("click", click, opts);
    };
  }, [active, spec.dim]);

  // Close (and full screen) for 3 s after a touch or a mouse move
  useEffect(() => {
    if (!active) return;
    const show = () => {
      setChrome(true);
      clearTimeout(hide.current);
      hide.current = setTimeout(() => setChrome(false), CLOSE_SHOWN_MS);
    };
    // capture, so the touch that only wakes a dimmed body shows them too
    const opts = { capture: true };
    window.addEventListener("pointermove", show, opts);
    window.addEventListener("pointerdown", show, opts);
    return () => {
      clearTimeout(hide.current);
      window.removeEventListener("pointermove", show, opts);
      window.removeEventListener("pointerdown", show, opts);
    };
  }, [active]);

  // Escape closes (a full-screen presentation's dialog does it itself)
  useEffect(() => {
    if (!active || inDialog || !canBack) return;
    const k = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || document.querySelector("dialog[open]")) return;
      e.preventDefault();
      host.back();
    };
    document.addEventListener("keydown", k);
    return () => document.removeEventListener("keydown", k);
  }, [active, inDialog, canBack, host]);

  // leaving the screen leaves the browser's full screen it asked for
  const exitFs = fs.exit;
  useEffect(() => () => exitFs(), [exitFs]);

  const entries = x.expand([doc.body]);
  const wrapped = entries.length !== 1 || bodyNeedsScroll(entries[0]!.block);
  const move = reducedMotion ? undefined : "translate 1.2s ease-in-out";
  const fade = reducedMotion ? undefined : "opacity 1s ease-in-out";
  return (
    <div className="ow-ambient" ref={rootRef} data-scheme={scheme} data-dimmed={dimmed ? "" : undefined} data-chrome={chrome ? "" : undefined}>
      {shortcuts}
      {title ? <h1 className="ow-sr">{title}</h1> : null}
      <main
        className={`ow-ambient-body${wrapped ? " is-wrapped" : ""}`}
        ref={setBody}
        style={{ translate: `${offset[0]}px ${offset[1]}px`, opacity: dimmed ? DIM_OPACITY : 1, transition: [move, fade].filter(Boolean).join(", ") || undefined }}
      >
        <ChildLayout axis="col" scroll={wrapped ? "y" : undefined}>
          {entries.map((e) => (
            <BlockView key={e.key} entry={e} />
          ))}
        </ChildLayout>
      </main>
      <div className="ow-ambient-bar" aria-hidden={chrome ? undefined : true} inert={!chrome || undefined}>
        <button type="button" className="ow-ambient-btn" aria-label={scheme === "dark" ? t("ui.ambient.light", "Light") : t("ui.ambient.dark", "Dark")} title={scheme === "dark" ? t("ui.ambient.light", "Light") : t("ui.ambient.dark", "Dark")} onClick={onFlip}>
          <Icon name={scheme === "dark" ? "sun" : "moon"} size={20} />
        </button>
        {fs.supported ? (
          <button type="button" className="ow-ambient-btn" aria-label={fs.on ? t("ui.ambient.exit_full_screen", "Exit full screen") : t("ui.ambient.full_screen", "Full screen")} aria-pressed={fs.on} onClick={() => fs.toggle()}>
            <Icon name="fullscreen" size={20} />
          </button>
        ) : null}
        {canBack ? (
          <button type="button" className="ow-ambient-btn" aria-label={t("ui.close", "Close")} onClick={() => host.back()}>
            <Icon name="close" size={20} />
          </button>
        ) : null}
      </div>
    </div>
  );
}

/** The Screen Wake Lock while `on` and the page is visible; taken again when it becomes visible (the browser drops it when hidden). */
function useWakeLock(on: boolean) {
  useEffect(() => {
    const wl = (navigator as Navigator & { wakeLock?: { request(type: "screen"): Promise<{ release(): Promise<void>; released?: boolean }> } }).wakeLock;
    if (!on || !wl) return;
    let lock: { release(): Promise<void>; released?: boolean } | null = null;
    let live = true;
    const take = () => {
      if (document.visibilityState !== "visible" || (lock && !lock.released)) return;
      wl.request("screen").then(
        (l) => {
          if (live) lock = l;
          else void l.release().catch(() => {});
        },
        () => {}, // refused (battery saver, a policy): the screen just sleeps as usual
      );
    };
    take();
    document.addEventListener("visibilitychange", take);
    return () => {
      live = false;
      document.removeEventListener("visibilitychange", take);
      void lock?.release().catch(() => {});
    };
  }, [on]);
}

/** The burn-in offset, moved at each minute of the wall clock. */
function useShift(on: boolean): readonly [number, number] {
  const [offset, setOffset] = useState<readonly [number, number]>(() => (on ? shiftAt(Date.now()) : [0, 0]));
  useEffect(() => {
    if (!on) return void setOffset([0, 0]);
    let h: ReturnType<typeof setTimeout>;
    const step = () => {
      setOffset(shiftAt(Date.now()));
      h = setTimeout(step, msToNextMinute(Date.now()) + 5);
    };
    step();
    return () => clearTimeout(h);
  }, [on]);
  return offset;
}

/** The browser's full screen, entered only from a click (never automatically). */
function useFullscreen() {
  const supported = typeof document !== "undefined" && document.fullscreenEnabled === true;
  const [on, setOn] = useState(() => typeof document !== "undefined" && !!document.fullscreenElement);
  const mine = useRef(false);
  useEffect(() => {
    const f = () => setOn(!!document.fullscreenElement);
    document.addEventListener("fullscreenchange", f);
    return () => document.removeEventListener("fullscreenchange", f);
  }, []);
  const [api] = useState(() => ({
    toggle: () => {
      if (document.fullscreenElement) void document.exitFullscreen().catch(() => {});
      else {
        mine.current = true;
        void document.documentElement.requestFullscreen().catch(() => void (mine.current = false));
      }
    },
    exit: () => {
      if (mine.current && document.fullscreenElement) void document.exitFullscreen().catch(() => {});
      mine.current = false;
    },
  }));
  return { supported, on, toggle: api.toggle, exit: api.exit };
}

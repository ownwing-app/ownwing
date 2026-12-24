// The `timer` block (packages/contracts/ui/README.md § 4.7): a count up or a countdown that is recomputed from the
// device's clock at each whole second, never accumulated. One scheduler (runtime/ticker.ts) wakes every
// visible timer; a screen reader reads it on focus only. Revision 4: `size` (the digits in points, shrunk to fit the
// width, never below 30 %) and `ring` (an arc from 12 o'clock clockwise, in every reading direction).
import { useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { DURATION_FORMATS, nextChange, ringFraction, timerShownMillis, timerText, truthy, type Json, type TimerSpec } from "@ownwing/sdk/ui";
import { ticker } from "../runtime/ticker.ts";
import { ev, isMap, warn } from "../runtime/values.ts";
import { color } from "../runtime/style.ts";
import { fillSvg, readFill } from "../runtime/fill.ts";
import { Frame } from "./frame.tsx";
import { register, type BlockProps } from "./block.tsx";
import { LayoutContext, useApp, useEval } from "./context.tsx";
import { textStyle } from "./content.tsx";
import { t } from "../i18n/index.ts";

/** `since`/`until` as epoch milliseconds: a number, or an ISO instant in any form of § 8.4 (a local date-time is in the person's zone). */
export function instantMs(v: unknown, env: Parameters<typeof ev>[2]): number | null {
  if (typeof v === "number") return Number.isFinite(v) ? v : null;
  if (typeof v !== "string" || !v) return null;
  const iso = ev("=instant(v)", { v }, env, warn);
  const ms = typeof iso === "string" ? Date.parse(iso) : NaN;
  return Number.isFinite(ms) ? ms : null;
}

/** "1 hour, 5 minutes, 9 seconds" in the person's language, for the format's unit (no seconds for `hm`). */
export function spokenDuration(ms: number, format: string, locale: string): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const minutesOnly = format === "hm" || (format === "compact" && h >= 1);
  const parts: [number, string][] = [[h, "hour"], [m, "minute"]];
  if (!minutesOnly) parts.push([s, "second"]);
  let shown = parts.filter(([n]) => n > 0);
  if (!shown.length) shown = [parts[parts.length - 1]!];
  try {
    const items = shown.map(([n, unit]) => new Intl.NumberFormat(locale, { style: "unit", unit, unitDisplay: "long" }).format(n));
    return new Intl.ListFormat(locale, { type: "unit", style: "long" }).format(items);
  } catch {
    return shown.map(([n, u]) => `${n} ${u}${n === 1 ? "" : "s"}`).join(", ");
  }
}

export interface TimerRing {
  /** a full round in ms; null: the track alone */
  total: number | null;
  /** the stroke in points, 1–40 (default 8) */
  width: number;
  /** a colour or a fill (default `accent`) */
  color: Json;
  track: string;
  show: "remaining" | "elapsed";
}

/** The ring's properties (already evaluated) with their defaults; null when there is no ring. */
export function ringOf(v: Json | undefined): TimerRing | null {
  if (!isMap(v)) return null;
  const total = typeof v.total === "number" && Number.isFinite(v.total) && v.total > 0 ? v.total : null;
  const w = typeof v.width === "number" && Number.isFinite(v.width) ? Math.min(40, Math.max(1, v.width)) : 8;
  return { total, width: w, color: v.color ?? "accent", track: color(v.track ?? "surface3") ?? "var(--line)", show: v.show === "elapsed" ? "elapsed" : "remaining" };
}

/** The digits' scale so `natural` px fit in `available` px: at most 1, never below 30 % (README § 4.7, `size`). */
export function fitScale(natural: number, available: number): number {
  if (!(natural > 0) || !(available > 0)) return 1;
  return Math.min(1, Math.max(0.3, available / natural));
}

/** The arc of a ring of side `side` px with a `width` px stroke: its radius and `stroke-dasharray` for `fraction`. */
export function ringArc(side: number, width: number, fraction: number): { r: number; c: number; dash: string } {
  const r = Math.max(0, (side - width) / 2);
  const c = 2 * Math.PI * r;
  const f = Math.min(1, Math.max(0, fraction));
  return { r, c, dash: `${f * c} ${c}` };
}

/** The device's clock as the timers see it: refreshed when the scheduler wakes the timer, or on demand. */
function createClock() {
  let now = Date.now();
  const listeners = new Set<() => void>();
  return {
    get: () => now,
    refresh: () => {
      const n = Date.now();
      if (n === now) return;
      now = n;
      listeners.forEach((l) => l());
    },
    subscribe: (l: () => void) => {
      listeners.add(l);
      return () => void listeners.delete(l);
    },
  };
}

function Timer({ block }: BlockProps) {
  const x = useEval();
  const layout = useContext(LayoutContext);
  const [clock] = useState(createClock);
  const now = useSyncExternalStore(clock.subscribe, clock.get, clock.get);
  const el = useRef<HTMLElement | null>(null);
  const [visible, setVisible] = useState(true);
  const [spoken, setSpoken] = useState<string | null>(null);

  const countdown = block.until !== undefined;
  const env = x.env;
  const at = instantMs(x.val(countdown ? block.until : block.since), env);
  const running = block.running === undefined ? true : truthy(x.val(block.running));
  const baseV = x.val(block.base);
  const base = typeof baseV === "number" && Number.isFinite(baseV) ? Math.max(0, baseV) : 0;
  const fv = x.val(block.format);
  const format = typeof fv === "string" && DURATION_FORMATS.includes(fv) ? fv : "auto";
  const spec = useMemo<TimerSpec>(() => ({ countdown, at, running, base }), [countdown, at, running, base]);
  const locale = String(env.locale ?? "en-US");

  const sizeV = x.val(block.size);
  const size = typeof sizeV === "number" && Number.isFinite(sizeV) ? Math.min(400, Math.max(8, sizeV)) : null;
  const ring = block.ring === undefined ? null : ringOf(x.deep(block.ring));
  const fraction = ring ? ringFraction({ ...spec, total: ring.total, show: ring.show }, now) : 0;

  const text = timerText(spec, now, format, { locale }) ?? "";
  // a ring moves with the digits to the second, whatever the format shows
  const nextText = nextChange(spec, now, format);
  const nextRing = ring?.total ? nextChange(spec, now, "auto") : null;
  const next = nextText === null ? nextRing : nextRing === null ? nextText : Math.min(nextText, nextRing);

  // visible timers tick; a timer behind another screen, scrolled away or in a hidden tab sleeps
  useEffect(() => {
    const node = el.current;
    let inView = true;
    const apply = () => setVisible(inView && document.visibilityState !== "hidden");
    let io: IntersectionObserver | undefined;
    if (node && typeof IntersectionObserver !== "undefined") {
      io = new IntersectionObserver((es) => {
        inView = es.some((e) => e.isIntersecting);
        apply();
      });
      io.observe(node);
    }
    document.addEventListener("visibilitychange", apply);
    return () => {
      io?.disconnect();
      document.removeEventListener("visibilitychange", apply);
    };
  }, []);

  const sleeper = useRef<ReturnType<typeof ticker.add> | null>(null);
  useEffect(() => {
    const s = ticker.add(() => clock.refresh());
    sleeper.current = s;
    return () => s.remove();
  }, [clock]);
  // the inputs changed, or it came back into view: read the clock again at once
  useEffect(() => {
    if (visible) clock.refresh();
  }, [spec, format, visible, clock]);
  useEffect(() => {
    sleeper.current?.wakeAt(visible ? next : null);
  }, [next, visible]);

  const a11yLabel = block.a11y?.label === undefined ? "" : String(x.val(block.a11y.label) ?? "");
  const speak = () => {
    const shown = timerShownMillis(spec, Date.now(), format);
    const value = block.a11y?.value !== undefined ? String(x.val(block.a11y.value) ?? "") : spokenDuration(shown, format, locale);
    const paused = running && at !== null ? "" : `, ${t("ui.timer.paused", "paused")}`;
    setSpoken(`${a11yLabel ? `${a11yLabel}, ` : ""}${value}${block.a11y?.value !== undefined ? "" : paused}`);
  };

  // big digits are a title: the display face, unless a lighter weight is asked for
  const ts = textStyle(x, size !== null && size >= 24 && block.style === undefined ? { ...block, style: "title" } : block, "body");
  const aligned = (x.val(block.align) === "center" || x.val(block.align) === "end") && layout.axis === "col";
  const baseSize = size ?? (typeof ts.fontSize === "number" ? ts.fontSize : 17);
  const digits = useRef<HTMLSpanElement | null>(null);
  const [scale, setScale] = useState(1);
  const [side, setSide] = useState(0);
  const fits = size !== null || ring !== null;
  const hasRing = ring !== null;
  const ringWidth = ring?.width ?? 0;
  // shrink to fit: the block's width (its parent's, as a timer sizes to its digits), or inside the ring
  useLayoutEffect(() => {
    const node = el.current;
    const d = digits.current;
    if (!fits || !node || !d) return;
    const measure = () => {
      let available: number;
      if (hasRing) {
        const s = node.getBoundingClientRect().width;
        setSide((o) => (Math.abs(o - s) < 0.5 ? o : s));
        available = (s - 2 * ringWidth) * 0.84;
      } else {
        const parent = node.parentElement;
        const cs = parent ? getComputedStyle(parent) : null;
        available = parent && cs ? parent.clientWidth - parseFloat(cs.paddingInlineStart || "0") - parseFloat(cs.paddingInlineEnd || "0") : node.clientWidth;
      }
      setScale((cur) => {
        const natural = d.scrollWidth / cur;
        const next = fitScale(natural, available);
        return Math.abs(next - cur) < 0.005 ? cur : next;
      });
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(node);
    if (node.parentElement && !hasRing) ro.observe(node.parentElement);
    return () => ro.disconnect();
  }, [fits, hasRing, ringWidth, text.length, baseSize]);
  const fontSize = fits ? baseSize * scale : undefined;

  const ringW = block.width !== undefined || block.height !== undefined;
  const style = ring
    ? { display: "grid", margin: 0, ...ts, fontSize: fontSize ?? ts.fontSize, fontVariantNumeric: "tabular-nums" as const, ...(size !== null ? { lineHeight: 1 } : {}) }
    : { display: "block", margin: 0, ...(aligned ? { alignSelf: "stretch" as const } : {}), ...ts, ...(fontSize !== undefined ? { fontSize, lineHeight: 1.1 } : {}), fontVariantNumeric: "tabular-nums" as const };
  return (
    <Frame
      block={{ ...block, a11y: { ...block.a11y, label: undefined, value: undefined } }}
      as="span"
      role="timer"
      elRef={(n) => void (el.current = n)}
      className={`ow-timer${size !== null ? " has-size" : ""}${ring ? ` has-ring${ringW ? "" : " is-auto"}` : ""}`}
      style={style}
      attrs={{
        tabIndex: 0,
        "aria-live": "off",
        "aria-label": spoken ?? (a11yLabel || undefined),
        onFocus: speak,
        "data-running": running && at !== null ? "" : undefined,
      }}
    >
      {ring ? <Ring ring={ring} side={side} fraction={fraction} /> : null}
      <span aria-hidden="true" ref={digits} className={fits ? "ow-timer-digits" : undefined}>{text}</span>
    </Frame>
  );
}

/** The ring: the track, then the arc from 12 o'clock clockwise (never mirrored), round caps; a fill (gradient) paints it over the ring's box. */
function Ring({ ring, side, fraction }: { ring: TimerRing; side: number; fraction: number }) {
  const gid = `r${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const { rtl } = useApp();
  if (side <= 0) return null;
  const { r, dash } = ringArc(side, ring.width, fraction);
  const c = side / 2;
  const f = readFill(ring.color as Json, warn);
  const gradient = f?.kind === "gradient" ? fillSvg(f, rtl, { x: 0, y: 0, w: side, h: side }) : null;
  const stroke = gradient ? `url(#${gid})` : (f?.kind === "color" ? color(f.value as string) : undefined) ?? "var(--accent)";
  return (
    <svg className="ow-timer-ring" viewBox={`0 0 ${side} ${side}`} aria-hidden="true" data-fraction={fraction.toFixed(4)}>
      {gradient ? (
        <defs>
          {gradient.tag === "linearGradient" ? (
            <linearGradient id={gid} {...gradient.attrs}>{gradient.stops.map((st, i) => <stop key={i} offset={st.offset} style={{ stopColor: st.color }} />)}</linearGradient>
          ) : (
            <radialGradient id={gid} {...gradient.attrs}>{gradient.stops.map((st, i) => <stop key={i} offset={st.offset} style={{ stopColor: st.color }} />)}</radialGradient>
          )}
        </defs>
      ) : null}
      <circle cx={c} cy={c} r={r} fill="none" stroke={ring.track} strokeWidth={ring.width} />
      {ring.total && fraction > 0 ? (
        <circle className="ow-timer-arc" cx={c} cy={c} r={r} fill="none" stroke={stroke} strokeWidth={ring.width} strokeLinecap="round" strokeDasharray={dash} transform={`rotate(-90 ${c} ${c})`} />
      ) : null}
    </svg>
  );
}

register({ timer: Timer });

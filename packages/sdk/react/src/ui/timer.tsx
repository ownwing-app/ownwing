// The `timer` block (packages/contracts/ui/README.md § 4.7): a count up or a countdown that is recomputed from the
// device's clock at each whole second, never accumulated. One scheduler (runtime/ticker.ts) wakes every
// visible timer; a screen reader reads it on focus only.
import { useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { DURATION_FORMATS, nextChange, timerShownMillis, timerText, truthy, type TimerSpec } from "@ownwing/sdk/ui";
import { ticker } from "../runtime/ticker.ts";
import { ev, warn } from "../runtime/values.ts";
import { Frame } from "./frame.tsx";
import { register, type BlockProps } from "./block.tsx";
import { LayoutContext, useEval } from "./context.tsx";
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

  const text = timerText(spec, now, format, { locale }) ?? "";
  const next = nextChange(spec, now, format);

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

  const ts = textStyle(x, block, "body");
  const aligned = (x.val(block.align) === "center" || x.val(block.align) === "end") && layout.axis === "col";
  return (
    <Frame
      block={{ ...block, a11y: { ...block.a11y, label: undefined, value: undefined } }}
      as="span"
      role="timer"
      elRef={(n) => void (el.current = n)}
      className="ow-timer"
      style={{ display: "block", margin: 0, ...(aligned ? { alignSelf: "stretch" } : {}), ...ts, fontVariantNumeric: "tabular-nums" }}
      attrs={{
        tabIndex: 0,
        "aria-live": "off",
        "aria-label": spoken ?? (a11yLabel || undefined),
        onFocus: speak,
        "data-running": running && at !== null ? "" : undefined,
      }}
    >
      <span aria-hidden="true">{text}</span>
    </Frame>
  );
}

register({ timer: Timer });

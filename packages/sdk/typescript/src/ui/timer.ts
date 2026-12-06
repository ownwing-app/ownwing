// The `timer` block's arithmetic (packages/contracts/ui/README.md § 4.7): what a timer shows at an instant and when
// its text next changes. Pure and clock-free (the caller passes the device's clock in epoch milliseconds), so
// the renderers' ports are held to it by `timers` in packages/contracts/ui/vectors.json.
import { formatDurationMs, type DurationEnv } from "./format.js";

/** A timer's inputs after its expressions are evaluated. */
export interface TimerSpec {
  /** true: the block has `until` (a countdown); false: it has `since` */
  countdown: boolean;
  /** the value of `since` or `until`, in epoch ms; null when it gave nothing */
  at: number | null;
  running: boolean;
  /** count up: ms already counted; countdown: ms left while not running */
  base: number;
}

/** The unit the text changes in: a minute for `hm`, and for `compact` from an hour (it stops showing seconds); else a second. */
const unitOf = (format: string, v: number) => (format === "hm" || (format === "compact" && v >= 3600000) ? 60000 : 1000);
const finite = (n: number | null | undefined): n is number => typeof n === "number" && Number.isFinite(n);

/** The exact value in milliseconds (never negative), before it is rounded for display. */
export function timerMillis(t: TimerSpec, nowMs: number): number {
  const base = finite(t.base) ? Math.max(0, t.base) : 0;
  if (!t.running || !finite(t.at)) return base;
  return t.countdown ? Math.max(0, t.at - nowMs) : base + Math.max(0, nowMs - t.at);
}

/** The value as shown: a count up rounds down to the format's unit (what `formatDuration` does), a
 * countdown rounds up, so it reads 0 only once it has finished. */
export function timerShownMillis(t: TimerSpec, nowMs: number, format: string): number {
  const v = timerMillis(t, nowMs);
  const unit = unitOf(format, v);
  return t.countdown ? Math.ceil(v / unit) * unit : Math.floor(v / unit) * unit;
}

/** The text a timer draws at `nowMs`. */
export function timerText(t: TimerSpec, nowMs: number, format: string, env: DurationEnv): string | null {
  return formatDurationMs(timerShownMillis(t, nowMs, format), format, env);
}

/** The next wall-clock second boundary strictly after `nowMs`: when a timer may redraw. */
export function nextSecond(nowMs: number): number {
  return (Math.floor(nowMs / 1000) + 1) * 1000;
}

/** The first wall-clock second boundary after `nowMs` at which the timer's text differs from the text at
 * `nowMs`, or null when it never will (not running, a countdown at 0, nothing to count from). A renderer
 * sleeps until then instead of waking every second (a `hm` timer wakes at most once a minute). */
export function nextChange(t: TimerSpec, nowMs: number, format: string): number | null {
  if (!t.running || !finite(t.at)) return null;
  const v = timerMillis(t, nowMs);
  const unit = unitOf(format, v);
  let wait: number;
  if (t.countdown) {
    if (v <= 0) return null;
    wait = v - (Math.ceil(v / unit) * unit - unit);
  } else {
    // a count up that starts later shows its base until then
    const ahead = Math.max(0, t.at - nowMs);
    wait = ahead + unit - (v % unit);
  }
  return Math.max(nextSecond(nowMs), Math.ceil((nowMs + wait) / 1000) * 1000);
}

/** A timer ring's inputs (README § 4.7, revision 4): the timer's, the ring's `total` in ms and what the arc shows. */
export interface RingSpec extends TimerSpec {
  /** a full round, in ms; null or not positive: the track alone */
  total: number | null;
  /** `remaining` (default): the arc is what is left; `elapsed`: what has passed */
  show?: "remaining" | "elapsed";
}

/** The share of a timer's ring that is drawn at `nowMs`, 0 to 1 (`timers.ring` in vectors.json). The value is the one
 * the digits show (to the second, format `auto`) over `total`; a countdown's value is what is left, a count up's what
 * has passed, so the other reading is `1 -` it. */
export function ringFraction(t: RingSpec, nowMs: number): number {
  if (!finite(t.total) || t.total <= 0) return 0;
  const f = Math.min(1, Math.max(0, timerShownMillis(t, nowMs, "auto") / t.total));
  const remaining = (t.show ?? "remaining") === "remaining";
  return t.countdown === remaining ? f : 1 - f;
}

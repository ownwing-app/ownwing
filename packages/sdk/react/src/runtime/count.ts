// Counting numbers (README § 4.12.6): the maths of `text.count`. Pure: the clock comes in as `elapsed`.

export const DEFAULT_DURATION = 600;
export const MAX_DURATION = 2000;

/** The duration in ms: default 600, clamped to 0–2,000; anything that isn't a number is the default. */
export const countDuration = (d: unknown): number => (typeof d === "number" && Number.isFinite(d) ? Math.max(0, Math.min(MAX_DURATION, d)) : DEFAULT_DURATION);

/** Ease-out (cubic): fast at first, settling on 1. */
export const easeOut = (t: number): number => 1 - Math.pow(1 - Math.max(0, Math.min(1, t)), 3);

/** The number shown `elapsed` ms into a count from `from` to `to` over `duration` ms; `to` once the time is up. */
export function countAt(from: number, to: number, elapsed: number, duration: number): number {
  if (duration <= 0 || elapsed >= duration) return to;
  return from + (to - from) * easeOut(elapsed / duration);
}

// The timers' scheduler: it sleeps to the earliest wake, never accumulates ticks, and wakes nothing that sleeps.
import { describe, expect, it } from "vitest";
import { Ticker, type Clock } from "../src/runtime/ticker.ts";

function fakeClock(start: number) {
  let now = start;
  const timers = new Map<number, { at: number; f: () => void }>();
  let id = 0;
  const clock: Clock = {
    now: () => now,
    setTimeout: (f, ms) => (timers.set(++id, { at: now + ms, f }), id),
    clearTimeout: (h) => void timers.delete(h as number),
  };
  /** the clock moves to `t` (the timeout fires then, maybe late) */
  const advance = (t: number) => {
    for (;;) {
      const next = [...timers.entries()].filter(([, x]) => x.at <= t).sort((a, b) => a[1].at - b[1].at)[0];
      if (!next) break;
      timers.delete(next[0]);
      now = Math.max(now, next[1].at);
      next[1].f();
    }
    now = t;
  };
  return { clock, advance, pending: () => timers.size, now: () => now };
}

describe("Ticker", () => {
  it("sleeps until the earliest wake and wakes only the timers that are due", () => {
    const c = fakeClock(1_000_000);
    const tk = new Ticker(c.clock);
    const log: string[] = [];
    const a = tk.add(() => log.push(`a@${c.now()}`));
    const b = tk.add(() => log.push(`b@${c.now()}`));
    a.wakeAt(1_001_000);
    b.wakeAt(1_060_000);
    expect(c.pending()).toBe(1); // one scheduler for the whole screen
    c.advance(1_001_000);
    expect(log).toEqual(["a@1001000"]);
    c.advance(1_060_000);
    expect(log).toEqual(["a@1001000", "b@1060000"]);
    expect(c.pending()).toBe(0); // nobody asked again: it sleeps
  });
  it("a timeout that comes late wakes the timer once, not once per missed second", () => {
    const c = fakeClock(0);
    const tk = new Ticker(c.clock);
    let wakes = 0;
    const s = tk.add(() => wakes++);
    s.wakeAt(1000);
    c.advance(60_000); // the tab was frozen for a minute
    expect(wakes).toBe(1);
  });
  it("a timeout that comes a hair early goes back to sleep for the rest", () => {
    const c = fakeClock(0);
    let wakes = 0;
    let early = true;
    const tk = new Ticker({ ...c.clock, setTimeout: (f, ms) => c.clock.setTimeout(f, early ? ((early = false), ms - 1) : ms) });
    tk.add(() => wakes++).wakeAt(1000);
    c.advance(999);
    expect(wakes).toBe(0);
    c.advance(1000);
    expect(wakes).toBe(1);
  });
  it("a timer that isn't visible (wake null) or was removed is never woken", () => {
    const c = fakeClock(0);
    const tk = new Ticker(c.clock);
    let wakes = 0;
    const s = tk.add(() => wakes++);
    s.wakeAt(1000);
    s.wakeAt(null);
    expect(c.pending()).toBe(0);
    s.wakeAt(2000);
    s.remove();
    c.advance(5000);
    expect(wakes).toBe(0);
    expect(tk.waiting).toBe(0);
  });
  it("moving a wake earlier re-arms the timeout", () => {
    const c = fakeClock(0);
    const tk = new Ticker(c.clock);
    const log: number[] = [];
    const s = tk.add(() => log.push(c.now()));
    s.wakeAt(60_000);
    s.wakeAt(3000);
    c.advance(3000);
    expect(log).toEqual([3000]);
  });
});

import { describe, expect, it } from "vitest";
import { GestureEngine, LONG_PRESS_MS, type GestureConfig, type Out, type Timers } from "../src/runtime/gestures.ts";

function rig(cfg: Partial<GestureConfig>) {
  const out: Out[] = [];
  let t = 0;
  const timers: { at: number; f: () => void; id: number }[] = [];
  let next = 1;
  const clock: Timers = { set: (f, ms) => (timers.push({ at: t + ms, f, id: next }), next++), clear: (h) => void timers.splice(0, timers.length, ...timers.filter((x) => x.id !== h)) };
  const full: GestureConfig = { tap: false, longPress: false, menu: false, pinch: false, scrolls: { x: false, y: false }, ...cfg };
  const g = new GestureEngine(() => full, (o) => out.push(o), clock);
  const advance = (ms: number) => {
    t += ms;
    for (const x of timers.filter((x) => x.at <= t).sort((a, b) => a.at - b.at)) {
      timers.splice(timers.indexOf(x), 1);
      x.f();
    }
  };
  const p = (id: number, x: number, y: number, kind: "mouse" | "touch" = "mouse") => ({ id, x, y, kind, button: 0, t });
  return { g, out, advance, p, now: () => t };
}
const drag = (o: Partial<NonNullable<GestureConfig["drag"]>> = {}) => ({ axis: "both" as const, minDistance: 8, activation: "immediate" as const, start: true, change: true, end: true, cancel: true, ...o });

describe("tap and long press", () => {
  it("a press and release without moving is a tap at that place", () => {
    const r = rig({ tap: true });
    r.g.down(r.p(1, 10, 20));
    r.g.up(r.p(1, 10, 20));
    expect(r.out).toEqual([{ type: "tap", x: 10, y: 20 }]);
  });
  it("a wander past the slop is no tap", () => {
    const r = rig({ tap: true });
    r.g.down(r.p(1, 0, 0));
    r.g.move(r.p(1, 20, 0));
    r.g.up(r.p(1, 20, 0));
    expect(r.out).toEqual([]);
  });
  it("holding 500 ms is a long press, and its release is no tap", () => {
    const r = rig({ tap: true, longPress: true });
    r.g.down(r.p(1, 5, 5));
    r.advance(LONG_PRESS_MS - 1);
    expect(r.out).toEqual([]);
    r.advance(1);
    r.g.up(r.p(1, 5, 5));
    expect(r.out).toEqual([{ type: "longPress", x: 5, y: 5 }]);
  });
  it("a long press on touch opens the context menu; the mouse uses right click instead", () => {
    const touch = rig({ menu: true });
    touch.g.down(touch.p(1, 1, 2, "touch"));
    touch.advance(LONG_PRESS_MS);
    expect(touch.out).toEqual([{ type: "menu", x: 1, y: 2 }]);
    const mouse = rig({ menu: true });
    mouse.g.down(mouse.p(1, 1, 2));
    mouse.advance(LONG_PRESS_MS * 2);
    expect(mouse.out).toEqual([]);
  });
  it("ignores other mouse buttons", () => {
    const r = rig({ tap: true });
    r.g.down({ id: 1, x: 0, y: 0, kind: "mouse", button: 2 });
    r.g.up({ id: 1, x: 0, y: 0, kind: "mouse", button: 2 });
    expect(r.out).toEqual([]);
  });
});

describe("drag", () => {
  it("starts after minDistance, reports the translation, and ends with the drop and the velocity", () => {
    const r = rig({ drag: drag({ minDistance: 10 }) });
    r.g.down(r.p(1, 100, 100));
    r.g.move(r.p(1, 104, 100));
    expect(r.out).toEqual([]);
    r.advance(10);
    r.g.move(r.p(1, 120, 110));
    r.advance(10);
    r.g.move(r.p(1, 140, 130));
    r.advance(10);
    r.g.up(r.p(1, 160, 150));
    expect(r.out[0]).toEqual({ type: "dragStart", x: 100, y: 100 });
    expect(r.out[1]).toMatchObject({ type: "dragChange", dx: 20, dy: 10 });
    const end = r.out[r.out.length - 1]!;
    expect(end).toMatchObject({ type: "dragEnd", dx: 60, dy: 50, x: 160, y: 150 });
    expect((end as { vx: number }).vx).toBeGreaterThan(0);
  });
  it("an axis keeps only that component, and counts only that distance", () => {
    const r = rig({ drag: drag({ axis: "x", minDistance: 40 }) });
    r.g.down(r.p(1, 0, 0));
    r.g.move(r.p(1, 20, 90));
    expect(r.out).toEqual([]);
    r.g.move(r.p(1, 50, 90));
    r.g.up(r.p(1, 60, 95));
    expect(r.out.at(-1)).toMatchObject({ type: "dragEnd", dx: 60, dy: 0 });
  });
  it("with activation longPress, nothing moves until the 500 ms hold; moving before it cancels the drag", () => {
    const r = rig({ drag: drag({ activation: "longPress" }) });
    r.g.down(r.p(1, 0, 0));
    r.g.move(r.p(1, 30, 0));
    r.advance(LONG_PRESS_MS);
    r.g.move(r.p(1, 60, 0));
    r.g.up(r.p(1, 60, 0));
    expect(r.out).toEqual([]);
    const ok = rig({ drag: drag({ activation: "longPress" }) });
    ok.g.down(ok.p(1, 0, 0));
    ok.advance(LONG_PRESS_MS);
    ok.g.move(ok.p(1, 48, 96));
    ok.g.up(ok.p(1, 48, 96));
    expect(ok.out.map((o) => o.type)).toEqual(["dragStart", "dragChange", "dragEnd"]);
    expect(ok.out.at(-1)).toMatchObject({ dx: 48, dy: 96 });
  });
  it("a drag on a scroll view's own axis needs the long press, whatever activation says", () => {
    const r = rig({ drag: drag({ axis: "y" }), scrolls: { x: false, y: true } });
    r.g.down(r.p(1, 0, 0));
    r.g.move(r.p(1, 0, 80));
    r.g.up(r.p(1, 0, 80));
    expect(r.out).toEqual([]);
    const across = rig({ drag: drag({ axis: "x" }), scrolls: { x: false, y: true } });
    across.g.down(across.p(1, 0, 0));
    across.g.move(across.p(1, 80, 0));
    across.g.up(across.p(1, 80, 0));
    expect(across.out.map((o) => o.type)).toEqual(["dragStart", "dragChange", "dragEnd"]);
  });
  it("cancel runs when the system takes the gesture; end doesn't", () => {
    const r = rig({ drag: drag() });
    r.g.down(r.p(1, 0, 0));
    r.g.move(r.p(1, 30, 0));
    r.g.cancel(1);
    expect(r.out.map((o) => o.type)).toEqual(["dragStart", "dragChange", "dragCancel"]);
    expect(r.g.mode).toBe("idle");
  });
  it("swallows the click that follows a drag", () => {
    const r = rig({ tap: true, drag: drag() });
    r.g.down(r.p(1, 0, 0));
    r.g.move(r.p(1, 30, 0));
    r.g.up(r.p(1, 30, 0));
    expect(r.g.swallowClick).toBe(true);
  });
});

describe("pinch", () => {
  it("two pointers give the scale from 1 and the centre, and an end", () => {
    const r = rig({ pinch: true });
    r.g.down(r.p(1, 0, 0, "touch"));
    r.g.down(r.p(2, 100, 0, "touch"));
    r.g.move(r.p(2, 200, 0, "touch"));
    r.g.up(r.p(2, 200, 0, "touch"));
    expect(r.out[0]).toEqual({ type: "pinchChange", scale: 2, x: 100, y: 0 });
    expect(r.out.at(-1)).toMatchObject({ type: "pinchEnd", scale: 2 });
  });
  it("cancels a drag already running when a second finger arrives", () => {
    const r = rig({ pinch: true, drag: drag() });
    r.g.down(r.p(1, 0, 0, "touch"));
    r.g.move(r.p(1, 30, 0, "touch"));
    r.g.down(r.p(2, 100, 0, "touch"));
    expect(r.out.map((o) => o.type)).toEqual(["dragStart", "dragChange", "dragCancel"]);
  });
});

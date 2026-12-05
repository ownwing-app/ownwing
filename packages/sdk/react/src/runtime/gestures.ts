// Gestures from pointer events (packages/contracts/ui/README.md § 4.6): tap, long press (500 ms), drag
// (immediate or after a long press, an axis, a minimum distance, with a velocity at the end), pinch
// (two pointers) and the context menu (a long press on touch). Pure of the DOM: coordinates in,
// results out, timers injected, so the rules are tested without a browser.

export const LONG_PRESS_MS = 500;
/** how far a pointer may wander before a tap or a long press is off */
export const SLOP = 8;

export interface GestureConfig {
  tap: boolean;
  longPress: boolean;
  menu: boolean;
  drag?: { axis: "x" | "y" | "both"; minDistance: number; activation: "immediate" | "longPress"; start: boolean; change: boolean; end: boolean; cancel: boolean };
  pinch: boolean;
  /** the axes of the scroll views the block is inside: a drag on one of them needs the long press first */
  scrolls: { x: boolean; y: boolean };
}

export type Out =
  | { type: "tap"; x: number; y: number }
  | { type: "longPress"; x: number; y: number }
  | { type: "menu"; x: number; y: number }
  | { type: "dragStart"; x: number; y: number }
  | { type: "dragChange"; dx: number; dy: number; x: number; y: number }
  | { type: "dragEnd"; dx: number; dy: number; x: number; y: number; vx: number; vy: number }
  | { type: "dragCancel" }
  | { type: "pinchChange"; scale: number; x: number; y: number }
  | { type: "pinchEnd"; scale: number; x: number; y: number };

export interface PointerIn {
  id: number;
  x: number;
  y: number;
  kind: "mouse" | "touch" | "pen";
  /** 0: primary (mouse) */
  button?: number;
  t?: number;
}

interface P {
  x0: number;
  y0: number;
  x: number;
  y: number;
  kind: PointerIn["kind"];
  samples: { x: number; y: number; t: number }[];
}

type Mode = "idle" | "pending" | "dragging" | "pinching" | "dead";

export interface Timers {
  set(f: () => void, ms: number): unknown;
  clear(h: unknown): void;
}

export class GestureEngine {
  mode: Mode = "idle";
  private pts = new Map<number, P>();
  private timer: unknown;
  private longDone = false;
  private pinchStart = 0;
  private lastScale = 1;
  /** true once the gesture moved the pointer: a click that follows it must be swallowed */
  moved = false;

  constructor(
    private cfg: () => GestureConfig,
    private emit: (o: Out) => void,
    private timers: Timers = { set: (f, ms) => setTimeout(f, ms), clear: (h) => clearTimeout(h as ReturnType<typeof setTimeout>) },
  ) {}

  /** Whether a drag begins at once or only after the long press. */
  private activation(): "immediate" | "longPress" {
    const c = this.cfg();
    const d = c.drag;
    if (!d) return "immediate";
    if (d.activation === "longPress") return "longPress";
    const onScrollAxis = (d.axis === "y" && c.scrolls.y) || (d.axis === "x" && c.scrolls.x) || (d.axis === "both" && (c.scrolls.x || c.scrolls.y));
    return onScrollAxis ? "longPress" : "immediate";
  }

  /** The pointer started on the block; true when the engine wants the pointer captured. */
  down(e: PointerIn): boolean {
    if (e.kind === "mouse" && (e.button ?? 0) !== 0) return false;
    const c = this.cfg();
    const t = e.t ?? Date.now();
    this.pts.set(e.id, { x0: e.x, y0: e.y, x: e.x, y: e.y, kind: e.kind, samples: [{ x: e.x, y: e.y, t }] });
    if (this.pts.size === 2 && c.pinch) {
      this.clear();
      if (this.mode === "dragging") this.emit({ type: "dragCancel" });
      const [a, b] = [...this.pts.values()] as [P, P];
      this.mode = "pinching";
      this.pinchStart = Math.hypot(a.x - b.x, a.y - b.y) || 1;
      this.lastScale = 1;
      return true;
    }
    if (this.pts.size > 1) return false;
    this.mode = "pending";
    this.longDone = false;
    this.moved = false;
    const needsTimer = c.longPress || (c.menu && e.kind !== "mouse") || (c.drag && this.activation() === "longPress");
    if (needsTimer) this.timer = this.timers.set(() => this.longPressed(e.id), LONG_PRESS_MS);
    return false;
  }

  private clear() {
    if (this.timer !== undefined) this.timers.clear(this.timer);
    this.timer = undefined;
  }

  private longPressed(id: number) {
    const p = this.pts.get(id);
    if (!p || this.mode !== "pending") return;
    const c = this.cfg();
    this.longDone = true;
    if (c.longPress) this.emit({ type: "longPress", x: p.x, y: p.y });
    if (c.menu && p.kind !== "mouse") this.emit({ type: "menu", x: p.x, y: p.y });
    if (c.drag && this.activation() === "longPress") {
      this.mode = "dragging";
      this.p0 = { x: p.x, y: p.y };
      this.emit({ type: "dragStart", x: p.x, y: p.y });
    }
  }
  /** where the drag's translation is measured from (where it began) */
  private p0 = { x: 0, y: 0 };
  /** whether the engine just took the pointer for a drag (the hook then captures it) */
  get dragging() {
    return this.mode === "dragging";
  }

  move(e: PointerIn): void {
    const p = this.pts.get(e.id);
    if (!p) return;
    const t = e.t ?? Date.now();
    p.x = e.x;
    p.y = e.y;
    p.samples.push({ x: e.x, y: e.y, t });
    while (p.samples.length > 2 && t - p.samples[0]!.t > 100) p.samples.shift();
    const c = this.cfg();
    if (this.mode === "pinching") {
      const [a, b] = [...this.pts.values()] as [P, P];
      if (!b) return;
      this.lastScale = (Math.hypot(a.x - b.x, a.y - b.y) || 1) / this.pinchStart;
      this.moved = true;
      this.emit({ type: "pinchChange", scale: this.lastScale, x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
      return;
    }
    const dist = Math.hypot(e.x - p.x0, e.y - p.y0);
    if (this.mode === "pending") {
      if (dist <= SLOP) return;
      this.moved = true;
      const d = c.drag;
      if (d && this.activation() === "immediate") {
        const along = d.axis === "x" ? Math.abs(e.x - p.x0) : d.axis === "y" ? Math.abs(e.y - p.y0) : dist;
        if (along >= Math.max(d.minDistance, 1)) {
          this.clear();
          this.mode = "dragging";
          this.p0 = { x: p.x0, y: p.y0 };
          this.emit({ type: "dragStart", x: p.x0, y: p.y0 });
        } else return;
      } else {
        this.clear();
        this.mode = "dead";
        return;
      }
    }
    if (this.mode === "dragging") {
      this.moved = true;
      const { dx, dy } = this.delta(p);
      this.emit({ type: "dragChange", dx, dy, x: e.x, y: e.y });
    }
  }

  private delta(p: P) {
    const d = this.cfg().drag;
    return { dx: d?.axis === "y" ? 0 : p.x - this.p0.x, dy: d?.axis === "x" ? 0 : p.y - this.p0.y };
  }

  up(e: PointerIn): void {
    const p = this.pts.get(e.id);
    if (!p) return;
    p.x = e.x;
    p.y = e.y;
    this.pts.delete(e.id);
    this.clear();
    const c = this.cfg();
    if (this.mode === "pinching") {
      const [other] = [...this.pts.values()];
      this.emit({ type: "pinchEnd", scale: this.lastScale, x: (p.x + (other?.x ?? p.x)) / 2, y: (p.y + (other?.y ?? p.y)) / 2 });
      this.pts.clear();
      this.mode = "dead";
      return;
    }
    if (this.mode === "dragging") {
      const { dx, dy } = this.delta(p);
      const s = p.samples;
      const a = s[0]!;
      const b = s[s.length - 1]!;
      const dt = Math.max(b.t - a.t, 1) / 1000;
      const d = c.drag;
      this.emit({ type: "dragEnd", dx, dy, x: e.x, y: e.y, vx: d?.axis === "y" ? 0 : (b.x - a.x) / dt, vy: d?.axis === "x" ? 0 : (b.y - a.y) / dt });
    } else if (this.mode === "pending" && !this.longDone && c.tap) {
      this.emit({ type: "tap", x: e.x, y: e.y });
    }
    this.mode = this.pts.size ? "dead" : "idle";
  }

  /** The system took the pointer (a call, a scroll, the pointer left the window): `end` doesn't run. */
  cancel(id: number): void {
    if (!this.pts.has(id)) return;
    this.pts.delete(id);
    this.clear();
    if (this.mode === "dragging") this.emit({ type: "dragCancel" });
    if (this.mode === "pinching") this.emit({ type: "pinchEnd", scale: this.lastScale, x: 0, y: 0 });
    this.mode = this.pts.size ? "dead" : "idle";
  }

  /** Whether a click that follows this gesture is a duplicate of it (a tap already ran, or a drag moved). */
  get swallowClick() {
    return this.moved || this.longDone;
  }

  dispose() {
    this.clear();
    this.pts.clear();
  }
}

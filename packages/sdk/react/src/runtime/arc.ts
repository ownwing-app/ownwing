// The geometry of the donut and gauge charts (README § 4.12.4): angles are degrees, 0 at the top, clockwise (as the
// fills' angles are); right-to-left mirrors them. Pure.

export interface Pt {
  x: number;
  y: number;
}

/** The point at `deg` on the circle of radius `r` around (cx, cy). */
export function polar(cx: number, cy: number, r: number, deg: number): Pt {
  const a = (deg * Math.PI) / 180;
  return { x: cx + r * Math.sin(a), y: cy - r * Math.cos(a) };
}

const f = (n: number) => +n.toFixed(3);

/** An SVG path along a circle from `a0` to `a1` (clockwise, `a1 - a0` from 0 to 360). A full turn is two half arcs. */
export function arcPath(cx: number, cy: number, r: number, a0: number, a1: number, move = true): string {
  const span = Math.max(0, Math.min(360, a1 - a0));
  const m = move ? "M" : "L";
  if (span >= 359.999) {
    const p0 = polar(cx, cy, r, a0);
    const p1 = polar(cx, cy, r, a0 + 180);
    return `${m} ${f(p0.x)} ${f(p0.y)} A ${f(r)} ${f(r)} 0 1 1 ${f(p1.x)} ${f(p1.y)} A ${f(r)} ${f(r)} 0 1 1 ${f(p0.x)} ${f(p0.y)}`;
  }
  const p0 = polar(cx, cy, r, a0);
  const p1 = polar(cx, cy, r, a0 + span);
  return `${m} ${f(p0.x)} ${f(p0.y)} A ${f(r)} ${f(r)} 0 ${span > 180 ? 1 : 0} 1 ${f(p1.x)} ${f(p1.y)}`;
}

/** One slice of a donut (or a pie when `inner` is 0): outer arc clockwise, back along the inner. */
export function slicePath(cx: number, cy: number, outer: number, inner: number, a0: number, a1: number): string {
  const span = a1 - a0;
  if (span >= 359.999) {
    // a ring (or a disc): two paths in one, the inner one drawn the other way so even-odd leaves the hole
    const o = arcPath(cx, cy, outer, a0, a0 + 360) + " Z";
    return inner > 0 ? `${o} ${arcPath(cx, cy, inner, a0, a0 + 360)} Z` : o;
  }
  const o0 = polar(cx, cy, outer, a0);
  const o1 = polar(cx, cy, outer, a1);
  const big = span > 180 ? 1 : 0;
  if (inner <= 0) return `M ${f(cx)} ${f(cy)} L ${f(o0.x)} ${f(o0.y)} A ${f(outer)} ${f(outer)} 0 ${big} 1 ${f(o1.x)} ${f(o1.y)} Z`;
  const i0 = polar(cx, cy, inner, a0);
  const i1 = polar(cx, cy, inner, a1);
  return `M ${f(o0.x)} ${f(o0.y)} A ${f(outer)} ${f(outer)} 0 ${big} 1 ${f(o1.x)} ${f(o1.y)} L ${f(i1.x)} ${f(i1.y)} A ${f(inner)} ${f(inner)} 0 ${big} 0 ${f(i0.x)} ${f(i0.y)} Z`;
}

/** The slices of a donut: each value's share, in data order, clockwise from the top (counter-clockwise in right-to-left). */
export function donutSlices(values: number[], rtl = false): { a0: number; a1: number }[] {
  const v = values.map((n) => Math.max(0, n));
  const sum = v.reduce((a, b) => a + b, 0) || 1;
  let at = 0;
  return v.map((n) => {
    const a0 = at;
    at += (n / sum) * 360;
    return rtl ? { a0: 360 - at, a1: 360 - a0 } : { a0, a1: at };
  });
}

/** The inner radius as a fraction of the outer one: 0 to 0.9, default 0.6. */
export const innerRadiusOf = (v: unknown): number => (typeof v === "number" && Number.isFinite(v) ? Math.max(0, Math.min(0.9, v)) : 0.6);

export interface GaugeShape {
  /** the angle the arc starts and ends at, clockwise from the top */
  start: number;
  end: number;
  /** the box the drawing needs: the width is the diameter, the height shorter for a half gauge */
  heightRatio: number;
}
/** 180: a half gauge, open at the bottom; 270: open at the bottom; 360: a ring from the top. */
export function gaugeShape(arc: unknown): GaugeShape {
  if (arc === 270) return { start: -135, end: 135, heightRatio: 1 };
  if (arc === 360) return { start: 0, end: 360, heightRatio: 1 };
  return { start: -90, end: 90, heightRatio: 0.5 };
}

/** Where `value` sits between `min` and `max`, clamped to 0–1 (a degenerate range is 0). */
export function gaugeFraction(value: number, min: number, max: number): number {
  if (!(max > min) || !Number.isFinite(value)) return 0;
  return Math.max(0, Math.min(1, (value - min) / (max - min)));
}

/** The track and the value's arc of a gauge of `diameter`, with its line width (default 12 % of the size), as SVG paths. */
export function gaugeArc(arc: unknown, fraction: number, diameter: number, lineWidth?: number, rtl = false) {
  const g = gaugeShape(arc);
  const lw = typeof lineWidth === "number" && lineWidth > 0 ? Math.min(lineWidth, diameter / 2) : diameter * 0.12;
  const r = (diameter - lw) / 2;
  const c = diameter / 2;
  const total = g.end - g.start;
  // mirrored: the arc starts at the mirrored angle and runs the other way, which is the same arc drawn from its end
  const span = total * fraction;
  const [a0, a1] = rtl ? [-g.end + (total - span), -g.end + total] : [g.start, g.start + span];
  const [t0, t1] = rtl ? [-g.end, -g.start] : [g.start, g.end];
  return {
    lineWidth: lw,
    radius: r,
    center: c,
    width: diameter,
    height: g.heightRatio === 1 ? diameter : diameter / 2 + lw / 2 + 2,
    track: arcPath(c, c, r, t0, t1),
    value: fraction > 0 ? arcPath(c, c, r, a0, a1) : "",
  };
}

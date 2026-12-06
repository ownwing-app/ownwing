// Fills (packages/contracts/ui/README.md § 3): a colour or a gradient as CSS and as SVG paint, and the ink a
// gradient asks for. Pure: nothing here reads the DOM (the appearance's colours come in as a resolver).
import { checkFill, inkOn, INK_ON, PATTERN_DEFAULTS, type Json, type ResolveColor, type RGBA } from "@ownwing/sdk/ui";
import { color } from "./style.ts";
import { isMap } from "./values.ts";

export { checkFill };

export interface Stop {
  color: string;
  at: number;
}
export interface Gradient {
  kind: "linear" | "radial";
  angle: number;
  center: { x: number; y: number };
  radius: number;
  stops: Stop[];
}
export interface Pattern {
  kind: "stripes" | "dots" | "grid";
  color: string;
  /** the colour under the lines or dots; null: clear */
  background: string | null;
  angle: number;
  gap: number;
  width: number;
}
export type Fill = { kind: "color"; value: Json } | { kind: "gradient"; value: Json; gradient: Gradient } | { kind: "pattern"; value: Json; pattern: Pattern };
export interface Box {
  w: number;
  h: number;
}

/** A fill value (already evaluated, nested expressions too) as a drawable: null when it is none or isn't a valid one. */
export function readFill(v: Json | undefined, log?: (m: string) => void): Fill | null {
  if (v === undefined || v === null) return null;
  const c = checkFill(v);
  if (!c.ok) {
    log?.(`fill: ${c.error ?? "invalid"}: nothing is drawn`);
    return null;
  }
  if (typeof v === "string") return { kind: "color", value: v };
  if ("pattern" in (v as object)) {
    const p = (v as { pattern: Record<string, Json> }).pattern;
    const kind = p.kind as Pattern["kind"];
    const bg = p.background as string | undefined;
    return {
      kind: "pattern",
      value: v,
      pattern: {
        kind,
        color: p.color as string,
        background: bg === undefined || bg === "clear" ? null : bg,
        angle: typeof p.angle === "number" ? p.angle : PATTERN_DEFAULTS.angle,
        gap: typeof p.gap === "number" ? p.gap : PATTERN_DEFAULTS.gap,
        width: typeof p.width === "number" ? p.width : kind === "dots" ? PATTERN_DEFAULTS.widthDots : PATTERN_DEFAULTS.widthLines,
      },
    };
  }
  const g = (v as { gradient: Record<string, Json> }).gradient;
  const center = isMap(g.center as Json) ? (g.center as Record<string, Json>) : {};
  return {
    kind: "gradient",
    value: v,
    gradient: {
      kind: g.kind as "linear" | "radial",
      angle: typeof g.angle === "number" ? g.angle : 180,
      center: { x: typeof center.x === "number" ? center.x : 0.5, y: typeof center.y === "number" ? center.y : 0.5 },
      radius: typeof g.radius === "number" ? g.radius : 0.5,
      stops: (g.stops as { color: string; at: number }[]).map((s) => ({ color: s.color, at: s.at })),
    },
  };
}

const pct = (n: number) => `${+(n * 100).toFixed(3)}%`;
const stopsCss = (g: Gradient) => g.stops.map((s) => `${color(s.color) ?? "transparent"} ${pct(s.at)}`).join(", ");

/** The angle as drawn: it mirrors as `360 - angle` in right-to-left. */
export const mirroredAngle = (angle: number, rtl: boolean) => (rtl ? 360 - angle : angle);

/** A CSS `background` value. A radial gradient's radius is a share of the box's longer side, so it needs the box: null without it. */
export function fillCss(f: Fill | null, rtl: boolean, box?: Box | null): string | undefined {
  if (!f) return undefined;
  if (f.kind === "color") return color(f.value);
  if (f.kind === "pattern") return patternCss(f.pattern, rtl);
  const g = f.gradient;
  if (g.kind === "linear") return `linear-gradient(${+mirroredAngle(g.angle, rtl).toFixed(3)}deg, ${stopsCss(g)})`;
  if (!box || box.w <= 0 || box.h <= 0) return undefined;
  const r = Math.max(0.5, g.radius * Math.max(box.w, box.h));
  return `radial-gradient(circle ${+r.toFixed(2)}px at ${pct(rtl ? 1 - g.center.x : g.center.x)} ${pct(g.center.y)}, ${stopsCss(g)})`;
}

const px = (n: number) => `${+n.toFixed(3)}px`;

/** The CSS background of a pattern fill (README § 3, Pattern fills): lines run in `angle`'s direction (0 toward the top, clockwise,
 * mirrored in right-to-left), so a repeating gradient's axis, which crosses the lines, is 90° further. It starts at the box's
 * top-start corner for the diagonals, so it moves with the block. */
export function patternCss(p: Pattern, rtl: boolean): string {
  const c = color(p.color) ?? "currentColor";
  const lines = (dir: number) => `repeating-linear-gradient(${+((((mirroredAngle(dir, rtl) + 90) % 360) + 360) % 360).toFixed(3)}deg, ${c} 0, ${c} ${px(p.width)}, transparent ${px(p.width)}, transparent ${px(p.gap)})`;
  const layers: string[] = [];
  if (p.kind === "stripes") layers.push(lines(p.angle));
  else if (p.kind === "grid") layers.push(lines(p.angle), lines(p.angle + 90));
  else {
    const r = p.width / 2;
    layers.push(`radial-gradient(circle at ${px(p.gap / 2)} ${px(p.gap / 2)}, ${c} ${px(r)}, transparent ${px(r + 0.6)}) ${rtl ? "right" : "left"} top / ${px(p.gap)} ${px(p.gap)}`);
  }
  const bg = p.background === null ? null : color(p.background);
  return bg ? [...layers, bg].join(", ") : layers.join(", ");
}

/** An SVG `<pattern>` for a pattern fill (`patternUnits="userSpaceOnUse"`, turned by `patternTransform`), as plain data. */
export interface SvgPattern {
  attrs: Record<string, string | number>;
  /** the tile's own marks: a background rect, then lines or dots */
  marks: { tag: "rect" | "line" | "circle"; attrs: Record<string, string | number> }[];
}
export function patternSvg(p: Pattern, rtl: boolean): SvgPattern {
  const c = color(p.color) ?? "currentColor";
  const g = p.gap;
  const marks: SvgPattern["marks"] = [];
  const bg = p.background === null ? null : color(p.background);
  if (bg) marks.push({ tag: "rect", attrs: { x: 0, y: 0, width: g, height: g, fill: bg } });
  const vline = { tag: "line" as const, attrs: { x1: g / 2, y1: 0, x2: g / 2, y2: g, stroke: c, strokeWidth: p.width } };
  const hline = { tag: "line" as const, attrs: { x1: 0, y1: g / 2, x2: g, y2: g / 2, stroke: c, strokeWidth: p.width } };
  if (p.kind === "stripes") marks.push(vline);
  else if (p.kind === "grid") marks.push(vline, hline);
  else marks.push({ tag: "circle", attrs: { cx: g / 2, cy: g / 2, r: p.width / 2, fill: c } });
  return {
    attrs: { patternUnits: "userSpaceOnUse", width: g, height: g, ...(p.kind === "dots" ? {} : { patternTransform: `rotate(${+mirroredAngle(p.angle, rtl).toFixed(3)})` }) },
    marks,
  };
}

/** The gradient line of a linear gradient in a box (CSS's rule: its length is |w sin a| + |h cos a|, through the middle). */
export function gradientLine(angle: number, box: Box): { x1: number; y1: number; x2: number; y2: number } {
  const a = (angle * Math.PI) / 180;
  const dx = Math.sin(a);
  const dy = -Math.cos(a);
  const half = (Math.abs(box.w * dx) + Math.abs(box.h * dy)) / 2;
  const cx = box.w / 2;
  const cy = box.h / 2;
  return { x1: cx - dx * half, y1: cy - dy * half, x2: cx + dx * half, y2: cy + dy * half };
}

/** The attributes of an SVG `<linearGradient>`/`<radialGradient>` and its stops. In the shape's own box (objectBoundingBox) unless `rect` gives user space. */
export interface SvgPaint {
  tag: "linearGradient" | "radialGradient";
  attrs: Record<string, string | number>;
  stops: { offset: string; color: string }[];
}
export function fillSvg(f: Fill & { kind: "gradient" }, rtl: boolean, rect?: { x: number; y: number; w: number; h: number }): SvgPaint {
  const g = f.gradient;
  const stops = g.stops.map((s) => ({ offset: pct(s.at), color: color(s.color) ?? "transparent" }));
  const box = rect ?? { x: 0, y: 0, w: 1, h: 1 };
  const units = rect ? "userSpaceOnUse" : "objectBoundingBox";
  if (g.kind === "linear") {
    const l = gradientLine(mirroredAngle(g.angle, rtl), { w: box.w, h: box.h });
    return { tag: "linearGradient", attrs: { gradientUnits: units, x1: box.x + l.x1, y1: box.y + l.y1, x2: box.x + l.x2, y2: box.y + l.y2 }, stops };
  }
  return {
    tag: "radialGradient",
    attrs: { gradientUnits: units, cx: box.x + (rtl ? 1 - g.center.x : g.center.x) * box.w, cy: box.y + g.center.y * box.h, r: g.radius * Math.max(box.w, box.h) },
    stops,
  };
}

export type Ink = { ink: string; ink2: string; ink3: string };

/** The ink a gradient fill asks for (README § 3, the ink rule), or null when a colour can't be resolved. */
export function gradientInk(f: Fill | null, resolve: ResolveColor, surface: RGBA): Ink | null {
  if (!f || (f.kind !== "gradient" && f.kind !== "pattern")) return null;
  const which = inkOn(f.value, resolve, surface);
  return which ? INK_ON[which] : null;
}

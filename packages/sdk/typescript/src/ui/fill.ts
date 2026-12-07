// Fills: colours and gradients (packages/contracts/ui/README.md § 3, Fills): what a fill value must look like, and the
// ink rule (which ink a gradient asks for). Held equal across platforms by `fills` in packages/contracts/ui/vectors.json.

export const COLOR_TOKEN_NAMES = [
  "accent", "accentSoft", "ink", "ink2", "ink3", "canvas", "surface", "surface2", "surface3", "line", "lineStrong",
  "primary", "primaryInk", "danger", "success", "warning", "clear",
  "red", "orange", "yellow", "green", "mint", "teal", "cyan", "blue", "indigo", "purple", "pink", "brown", "gray",
];

/** red, green, blue (0–255) and alpha (0–1) */
export type RGBA = [number, number, number, number];

/** `#RRGGBB` or `#RRGGBBAA`; null for anything else. */
export function parseHex(s: string): RGBA | null {
  const m = /^#([0-9A-Fa-f]{6})([0-9A-Fa-f]{2})?$/.exec(s);
  if (!m) return null;
  const n = parseInt(m[1]!, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255, m[2] ? parseInt(m[2], 16) / 255 : 1];
}

/** WCAG relative luminance (0–1) of an sRGB colour. */
export function relativeLuminance(r: number, g: number, b: number): number {
  const lin = (c: number) => {
    const x = c / 255;
    return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

/** Above this average luminance a fill takes dark ink: where black and white text have the same WCAG contrast. */
export const INK_THRESHOLD = 0.179;

/** The ink tokens as drawn on a fill that takes light or dark ink (README § 3, The ink rule). */
export const INK_ON: Record<"light" | "dark", { ink: string; ink2: string; ink3: string }> = {
  light: { ink: "#FFFFFF", ink2: "#FFFFFFCC", ink3: "#FFFFFF99" },
  dark: { ink: "#000000", ink2: "#000000B3", ink3: "#0000008C" },
};

export interface FillCheck {
  ok: boolean;
  /** what is wrong, when it isn't ok (wording is not part of the contract) */
  error?: string;
}

const isMap = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v);
const num = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

/** Is `v` a colour (a token or a hex), as a stop or a solid fill? Expressions are not looked at here. */
export function isColorValue(v: unknown): boolean {
  return typeof v === "string" && (COLOR_TOKEN_NAMES.includes(v) || parseHex(v) !== null);
}

/** The pattern's defaults (README § 3, Pattern fills). */
export const PATTERN_DEFAULTS = { angle: 45, gap: 6, widthLines: 1.5, widthDots: 2 };

/** Checks `{pattern: {kind, color, background, angle, gap, width}}`'s inside (revision 3). */
function checkPattern(p: unknown): FillCheck {
  if (!isMap(p)) return { ok: false, error: "a pattern fill is {pattern: {kind, color, ...}}" };
  for (const k of Object.keys(p)) if (!["kind", "color", "background", "angle", "gap", "width"].includes(k)) return { ok: false, error: `${k} isn't a pattern property` };
  if (p.kind !== "stripes" && p.kind !== "dots" && p.kind !== "grid") return { ok: false, error: "kind is stripes, dots or grid" };
  if (!isColorValue(p.color)) return { ok: false, error: "a pattern's color is a token or #RRGGBB[AA], never a gradient" };
  if (p.background !== undefined && !isColorValue(p.background)) return { ok: false, error: "a pattern's background is a token or #RRGGBB[AA]" };
  if (p.angle !== undefined && !(num(p.angle) && Math.abs(p.angle) <= 3600)) return { ok: false, error: "angle is a number from -3600 to 3600" };
  if (p.gap !== undefined && !(num(p.gap) && p.gap >= 2 && p.gap <= 64)) return { ok: false, error: "gap is from 2 to 64" };
  const gap = (p.gap as number | undefined) ?? PATTERN_DEFAULTS.gap;
  if (p.width !== undefined && !(num(p.width) && p.width >= 0.5 && p.width <= gap)) return { ok: false, error: "width is from 0.5 to the gap" };
  return { ok: true };
}

/** Checks an evaluated fill value (README § 3, Fills): a colour, `{gradient: {...}}` or (revision 3) `{pattern: {...}}`. A renderer draws nothing for
 * a fill that isn't ok and logs it. */
export function checkFill(v: unknown): FillCheck {
  if (typeof v === "string") return isColorValue(v) ? { ok: true } : { ok: false, error: "not a colour token or #RRGGBB[AA]" };
  if (!isMap(v)) return { ok: false, error: "not a colour or a gradient" };
  const keys = Object.keys(v);
  if (keys.length === 1 && keys[0] === "pattern") return checkPattern(v.pattern);
  if (keys.length !== 1 || keys[0] !== "gradient" || !isMap(v.gradient)) return { ok: false, error: "a gradient fill is {gradient: {...}}, a pattern fill {pattern: {...}}" };
  const g = v.gradient;
  if (g.kind !== "linear" && g.kind !== "radial") return { ok: false, error: "kind is linear or radial" };
  const allowed = g.kind === "linear" ? ["kind", "angle", "stops"] : ["kind", "center", "radius", "stops"];
  for (const k of Object.keys(g)) if (!allowed.includes(k)) return { ok: false, error: `${k} doesn't go with ${g.kind}` };
  if (g.angle !== undefined && !(num(g.angle) && Math.abs(g.angle) <= 3600)) return { ok: false, error: "angle is a number from -3600 to 3600" };
  if (g.radius !== undefined && !(num(g.radius) && g.radius > 0 && g.radius <= 4)) return { ok: false, error: "radius is above 0 and at most 4" };
  if (g.center !== undefined) {
    const c = g.center;
    if (!isMap(c) || Object.keys(c).some((k) => k !== "x" && k !== "y") || [c.x, c.y].some((n) => n !== undefined && !(num(n) && n >= 0 && n <= 1))) return { ok: false, error: "center is {x, y} from 0 to 1" };
  }
  if (!Array.isArray(g.stops) || g.stops.length < 2 || g.stops.length > 8) return { ok: false, error: "a gradient has 2 to 8 stops" };
  let last = 0;
  for (const s of g.stops) {
    if (!isMap(s) || Object.keys(s).some((k) => k !== "color" && k !== "at")) return { ok: false, error: "a stop is {color, at}" };
    if (!isColorValue(s.color)) return { ok: false, error: "a stop's color is a token or #RRGGBB[AA]" };
    if (!(num(s.at) && s.at >= 0 && s.at <= 1)) return { ok: false, error: "a stop's at is from 0 to 1" };
    if (s.at < last) return { ok: false, error: "stops go in order of at" };
    last = s.at;
  }
  return { ok: true };
}

/** How a renderer gives the sRGB value of a colour string (a token in the current appearance, or a hex). */
export type ResolveColor = (color: string) => RGBA | null;

/** The luminance of a colour drawn over `backdrop` (a stop with alpha below 1 is composited over it). */
export function colorLuminance(c: RGBA, backdrop: RGBA): number {
  const mix = (i: 0 | 1 | 2) => c[i] * c[3] + backdrop[i] * (1 - c[3]);
  return relativeLuminance(mix(0), mix(1), mix(2));
}

/** The average luminance of a fill (README § 3, The ink rule): each stop's luminance (over `backdrop`, the
 * `surface` token), averaged along the stops: the first stop's colour fills [0, first at], the last the rest,
 * between two stops the mean of their luminances over the gap. A solid colour is a one-colour gradient.
 * Geometry (angle, centre, radius) plays no part. Null when a colour can't be resolved or the fill is invalid. */
export function fillLuminance(fill: unknown, resolve: ResolveColor, backdrop: RGBA): number | null {
  if (!checkFill(fill).ok) return null;
  if (typeof fill === "string") {
    const c = resolve(fill);
    return c ? colorLuminance(c, backdrop) : null;
  }
  // a pattern is texture: the ink follows its background (`clear` is the surface)
  if ("pattern" in (fill as object)) {
    const bg = resolve((fill as { pattern: { background?: string } }).pattern.background ?? "clear");
    return bg ? colorLuminance(bg, backdrop) : null;
  }
  const stops = (fill as { gradient: { stops: { color: string; at: number }[] } }).gradient.stops;
  const ls: number[] = [];
  for (const s of stops) {
    const c = resolve(s.color);
    if (!c) return null;
    ls.push(colorLuminance(c, backdrop));
  }
  let sum = stops[0]!.at * ls[0]!;
  for (let i = 0; i + 1 < stops.length; i++) sum += (stops[i + 1]!.at - stops[i]!.at) * ((ls[i]! + ls[i + 1]!) / 2);
  sum += (1 - stops[stops.length - 1]!.at) * ls[ls.length - 1]!;
  return sum;
}

/** Which ink a fill asks for: `"dark"` when its average luminance is above `INK_THRESHOLD`, else `"light"`. */
export function inkOn(fill: unknown, resolve: ResolveColor, backdrop: RGBA): "light" | "dark" | null {
  const l = fillLuminance(fill, resolve, backdrop);
  return l === null ? null : l > INK_THRESHOLD ? "dark" : "light";
}

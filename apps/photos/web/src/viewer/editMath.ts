// The editor's on-device preview math: a port of the server's renderer (apps/photos/server/src/edit.rs),
// same constants, same order, so what the editor shows is what Save writes. Checked against
// packages/contracts/photos/edit-golden.json (editMath.test.ts, within 1 of 255). The WebGL shader in
// glPreview.ts runs `shadePixel` per pixel; keep the two in step.

export type Levels = [black: number, white: number, gamma: number];
export const NO_LEVELS: Levels = [0, 1, 1];

/** The adjustable values, as the server's `Edit` has them (missing = 0, filter_amount = 1). */
export type Adjust = {
  exposure: number; brilliance: number; highlights: number; shadows: number; contrast: number; brightness: number;
  blacks: number; saturation: number; vibrance: number; warmth: number; tint: number; vignette: number;
  auto: boolean; filter: string | null; filter_amount: number;
};
const NUMS = ["exposure", "brilliance", "highlights", "shadows", "contrast", "brightness", "blacks", "saturation", "vibrance", "warmth", "tint", "vignette"] as const;

export function adjustOf(e: Partial<Adjust>): Adjust {
  const o = { auto: !!e.auto, filter: e.filter ?? null, filter_amount: e.filter_amount ?? 1 } as Adjust;
  for (const k of NUMS) o[k] = e[k] ?? 0;
  return o;
}

type Look = Partial<Record<"exposure" | "contrast" | "highlights" | "shadows" | "saturation" | "vibrance" | "warmth" | "tint" | "blacks" | "vignette" | "mono", number>>;
const VIVID: Look = { contrast: 0.12, saturation: 0.12, vibrance: 0.4 };
const DRAMATIC: Look = { contrast: 0.32, highlights: -0.35, shadows: -0.15, saturation: -0.18, blacks: 0.15, vignette: 0.18 };
/** `look()` / `FILTERS` on the server. */
export const LOOKS: Record<string, Look> = {
  vivid: VIVID,
  "vivid-warm": { ...VIVID, warmth: 0.38, tint: 0.05 },
  "vivid-cool": { ...VIVID, warmth: -0.38 },
  dramatic: DRAMATIC,
  "dramatic-warm": { ...DRAMATIC, warmth: 0.32 },
  "dramatic-cool": { ...DRAMATIC, warmth: -0.32 },
  mono: { mono: 1, contrast: 0.08 },
  silvertone: { mono: 1, contrast: 0.18, highlights: -0.25, shadows: 0.12, warmth: 0.06 },
  noir: { mono: 1, contrast: 0.55, blacks: 0.3, highlights: -0.1, vignette: 0.3 },
};

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** `effective()`: the filter (× its amount) and brilliance folded into the other values; mono from the filter. */
export function effective(input: Partial<Adjust>): { e: Adjust; mono: number } {
  const e = adjustOf(input);
  let mono = 0;
  const l = e.filter ? LOOKS[e.filter] : undefined;
  if (l) {
    const a = clamp(e.filter_amount, 0, 1);
    e.exposure += (l.exposure ?? 0) * a;
    e.contrast += (l.contrast ?? 0) * a;
    e.highlights += (l.highlights ?? 0) * a;
    e.shadows += (l.shadows ?? 0) * a;
    e.saturation += (l.saturation ?? 0) * a;
    e.vibrance += (l.vibrance ?? 0) * a;
    e.warmth += (l.warmth ?? 0) * a;
    e.tint += (l.tint ?? 0) * a;
    e.blacks += (l.blacks ?? 0) * a;
    e.vignette += (l.vignette ?? 0) * a;
    mono = (l.mono ?? 0) * a;
  }
  e.shadows += e.brilliance * 0.55;
  e.highlights -= e.brilliance * 0.4;
  e.contrast += e.brilliance * 0.08;
  return { e, mono };
}

/** Whether the server touches the pixels at all (it leaves them exactly as they are otherwise). */
export function adjusting(e: Adjust, mono: number) {
  return e.auto || mono > 1e-3 || [e.exposure, e.contrast, e.highlights, e.shadows, e.warmth, e.saturation, e.brightness, e.blacks, e.vibrance, e.tint, e.vignette].some((v) => Math.abs(v) > 1e-3);
}

/** `tone()`: the tone curve for one 8-bit value (0..255, not rounded). */
export function tone(v: number, e: Adjust, [black, white, gamma]: Levels) {
  let x = clamp((v / 255 - black) / Math.max(white - black, 1e-3), 0, 1);
  x = x ** gamma;
  x *= 2 ** (e.exposure * 1.5);
  if (e.blacks > 0) {
    const bp = e.blacks * 0.15;
    x = Math.max((x - bp) / (1 - bp), 0);
  } else if (e.blacks < 0) {
    const l = -e.blacks * 0.12;
    x = x * (1 - l) + l;
  }
  if (Math.abs(e.brightness) > 1e-3) x = clamp(x, 0, 1) ** (1 / (1 + e.brightness * 0.6));
  const c = 1 + e.contrast * 0.6;
  x = (x - 0.5) * c + 0.5;
  x += e.shadows * 0.35 * (1 - x) * (1 - x) * (1 - x) * Math.sqrt(clamp(x, 0, 1));
  x += e.highlights * 0.35 * x * x * x * Math.sqrt(clamp(1 - x, 0, 1));
  return clamp(x, 0, 1) * 255;
}

export function toneLut(e: Adjust, lv: Levels) {
  const lut = new Uint8Array(256);
  for (let v = 0; v < 256; v++) lut[v] = Math.round(tone(v, e, lv));
  return lut;
}

/** Photos histogram of 8-bit pixels with `bands` channels (RGBA canvas data: 4). */
export function lumaHistogram(px: ArrayLike<number>, bands: number) {
  const hist = new Float64Array(256);
  for (let i = 0; i + 2 < px.length; i += bands) {
    const y = Math.trunc(0.2126 * px[i] + 0.7152 * px[i + 1] + 0.0722 * px[i + 2]);
    hist[Math.min(y, 255)] += 1;
  }
  return hist;
}

/** `auto_levels()`: black and white points at 0.4 % / 99.6 % of photos, gamma toward a 0.46 mean. */
export function autoLevels(hist: ArrayLike<number>): Levels {
  let n = 0;
  for (let i = 0; i < 256; i++) n += hist[i];
  const at = (q: number) => {
    const target = Math.trunc(n * q);
    let acc = 0;
    for (let i = 0; i < 256; i++) {
      acc += hist[i];
      if (acc >= target) return i / 255;
    }
    return 1;
  };
  const b = Math.min(at(0.004), 0.2), w = Math.max(at(0.996), 0.8);
  let sum = 0;
  for (let i = 0; i < 256; i++) sum += clamp((i / 255 - b) / (w - b), 0, 1) * hist[i];
  const mean = sum / Math.max(n, 1);
  const gamma = mean > 0.02 && mean < 0.98 ? clamp(Math.log(0.46) / Math.log(mean), 0.7, 1.4) : 1;
  return [b, w, gamma];
}

/** Everything the per-pixel step needs; the shader takes the same values as uniforms. */
export type Shade = { adjusting: boolean; lut: Uint8Array; sat: number; vib: number; warm: number; tint: number; vig: number; mono: number };

/** `Shade::new` on the server: `edit` as the editor holds it, `lv` the levels (auto or none). */
export function shadeOf(edit: Partial<Adjust>, lv: Levels): Shade {
  const { e, mono } = effective(edit);
  return {
    adjusting: adjusting(e, mono),
    lut: toneLut(e, e.auto ? lv : NO_LEVELS),
    sat: Math.max(1 + e.saturation + (e.auto ? 0.06 : 0), 0),
    vib: e.vibrance,
    warm: e.warmth * 14,
    tint: e.tint * 10,
    vig: clamp(e.vignette, -1, 1),
    mono,
  };
}

/**
 * Where the vignette is measured from, in output pixels: the cropped image's centre, and per axis the
 * factor that turns an offset into a fraction of its half-diagonal. `vignetteFrame(w, h)` is the
 * server's own case (the output is the cropped image itself).
 */
export type VigFrame = { cx: number; cy: number; kx: number; ky: number };
export function vignetteFrame(w: number, h: number): VigFrame {
  const cx = w / 2, cy = h / 2;
  const inv = 1 / Math.max(Math.sqrt(cx * cx + cy * cy), 1);
  return { cx, cy, kx: inv, ky: inv };
}

/** The per-pixel step (`Shade::pixel`) on one pixel at column `x`, row `y`; writes into `out`. */
export function shadePixel(s: Shade, r0: number, g0: number, b0: number, x: number, y: number, f: VigFrame, out: number[] | Uint8ClampedArray, o = 0) {
  if (!s.adjusting) {
    out[o] = r0; out[o + 1] = g0; out[o + 2] = b0;
    return;
  }
  const lut = s.lut;
  let r = lut[r0] + s.warm + s.tint * 0.5;
  let g = lut[g0] + s.warm * 0.25 - s.tint;
  let b = lut[b0] - s.warm + s.tint * 0.5;
  const l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  let sat = s.sat;
  if (Math.abs(s.vib) > 1e-3) {
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b);
    const cur = mx > 0 ? (mx - mn) / mx : 0;
    sat *= 1 + s.vib * (1 - cur) * 0.9;
  }
  sat *= 1 - s.mono;
  r = l + (r - l) * sat;
  g = l + (g - l) * sat;
  b = l + (b - l) * sat;
  if (Math.abs(s.vig) > 1e-3) {
    const dx = (x - f.cx) * f.kx, dy = (y - f.cy) * f.ky;
    const d = Math.sqrt(dx * dx + dy * dy);
    let t = clamp((d - 0.35) / 0.65, 0, 1);
    t = t * t * (3 - 2 * t);
    if (s.vig > 0) {
      const k = 1 - s.vig * 0.65 * t;
      r *= k; g *= k; b *= k;
    } else {
      const k = -s.vig * 0.6 * t;
      r += (255 - r) * k; g += (255 - g) * k; b += (255 - b) * k;
    }
  }
  out[o] = Math.trunc(clamp(r, 0, 255));
  out[o + 1] = Math.trunc(clamp(g, 0, 255));
  out[o + 2] = Math.trunc(clamp(b, 0, 255));
}

/** Shade RGBA canvas pixels in place (`w` wide). */
export function shadeImage(s: Shade, px: Uint8ClampedArray, w: number, f: VigFrame) {
  if (!s.adjusting) return;
  for (let i = 0, n = px.length / 4; i < n; i++) shadePixel(s, px[i * 4], px[i * 4 + 1], px[i * 4 + 2], i % w, Math.floor(i / w), f, px, i * 4);
}

// ---------- geometry: quarter turns → flip → straighten (inscribed) → crop ----------

/** A 2D affine map in canvas order: x' = a·x + c·y + e, y' = b·x + d·y + f. */
export type Mat = [a: number, b: number, c: number, d: number, e: number, f: number];
/** `m2 ∘ m1`: apply m1, then m2. */
export const compose = (m1: Mat, m2: Mat): Mat => [
  m2[0] * m1[0] + m2[2] * m1[1], m2[1] * m1[0] + m2[3] * m1[1],
  m2[0] * m1[2] + m2[2] * m1[3], m2[1] * m1[2] + m2[3] * m1[3],
  m2[0] * m1[4] + m2[2] * m1[5] + m2[4], m2[1] * m1[4] + m2[3] * m1[5] + m2[5],
];
export function invert([a, b, c, d, e, f]: Mat): Mat {
  const det = a * d - b * c;
  return [d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det];
}

/** `inscribed()`: the largest axis-aligned rectangle inside a w × h image rotated by `deg`. */
export function inscribed(w: number, h: number, deg: number): [number, number] {
  const a = Math.abs((deg * Math.PI) / 180);
  const sin = Math.sin(a), cos = Math.cos(a);
  const [long, short] = w >= h ? [w, h] : [h, w];
  let wr: number, hr: number;
  if (short <= 2 * sin * cos * long || Math.abs(sin - cos) < 1e-10) {
    const x = 0.5 * short;
    [wr, hr] = w >= h ? [x / sin, x / cos] : [x / cos, x / sin];
  } else {
    const cos2 = cos * cos - sin * sin;
    [wr, hr] = [(w * cos - h * sin) / cos2, (h * cos - w * sin) / cos2];
  }
  return [Math.abs(wr), Math.abs(hr)];
}

export type Rect = [x: number, y: number, w: number, h: number];
export type Geometry = {
  /** base image pixels → straightened image pixels */
  m: Mat;
  /** the straightened image's size, in base pixels (what the crop is normalised to) */
  w: number;
  h: number;
  /** the base image's width (sources may be smaller copies of it) */
  bw: number;
};

/** Turns, flip and straighten of a `w` × `h` upright base, as the server applies them. */
export function geometry(w: number, h: number, g: { turns: number; flip: boolean; straighten: number }): Geometry {
  const k = ((g.turns % 4) + 4) % 4;
  const turn: Mat[] = [[1, 0, 0, 1, 0, 0], [0, 1, -1, 0, h, 0], [-1, 0, 0, -1, w, h], [0, -1, 1, 0, 0, w]];
  let m = turn[k];
  const [w1, h1] = k % 2 ? [h, w] : [w, h];
  if (g.flip) m = compose(m, [-1, 0, 0, 1, w1, 0]);
  if (Math.abs(g.straighten) <= 0.05) return { m, w: w1, h: h1, bw: w };
  // vips_rotate: pixel indices turned clockwise about the origin, shifted so the bounding box starts
  // at 0, the output round(bbox) wide; then the server cuts the inscribed rectangle from its middle,
  // all in whole pixels (measured against vips: within 0.05 px)
  const deg = clamp(g.straighten, -45, 45);
  const t = (deg * Math.PI) / 180, sin = Math.sin(t), cos = Math.cos(t);
  const xs = [0, cos * w1, -sin * h1, cos * w1 - sin * h1], ys = [0, sin * w1, cos * h1, sin * w1 + cos * h1];
  const [minX, minY] = [Math.min(...xs), Math.min(...ys)];
  const [rw, rh] = [Math.round(Math.max(...xs) - minX), Math.round(Math.max(...ys) - minY)];
  const [iw, ih] = inscribed(w1, h1, g.straighten);
  const [ox, oy] = [Math.trunc((rw - iw) / 2), Math.trunc((rh - ih) / 2)];
  // on pixel indices q = R·p − min − o; in the continuous coordinates used here (pixel i spans i..i+1)
  // that is Q = R·P + (0.5 − R·(0.5, 0.5) − min − o)
  const tx = 0.5 - (cos * 0.5 - sin * 0.5) - minX - ox, ty = 0.5 - (sin * 0.5 + cos * 0.5) - minY - oy;
  m = compose(m, [cos, sin, -sin, cos, tx, ty]);
  return { m, w: Math.trunc(iw), h: Math.trunc(ih), bw: w };
}

/** A normalised rect snapped to the whole pixels the server crops (`(x * w) as i32` …). */
function snap(r: Rect, g: Geometry): Rect {
  const x = Math.trunc(r[0] * g.w), y = Math.trunc(r[1] * g.h);
  return [x / g.w, y / g.h, Math.max(Math.trunc(r[2] * g.w), 1) / g.w, Math.max(Math.trunc(r[3] * g.h), 1) / g.h];
}

/** The server's crop clamping, as a normalised rect (`null` = the whole image). */
export function cropRect(c: Rect | null | undefined): Rect {
  if (!c) return [0, 0, 1, 1];
  const x = clamp(c[0], 0, 1), y = clamp(c[1], 0, 1);
  return [x, y, clamp(c[2], 0.01, 1 - x), clamp(c[3], 0.01, 1 - y)];
}

/**
 * A view of the straightened image: `region` (normalised) drawn into `outW` × `outH`, with the
 * vignette measured from `vignetteOf` (the crop). `toOut` maps base pixels to output pixels.
 */
export type View = { toOut: Mat; outW: number; outH: number; vig: VigFrame; baseW: number };
export function view(g: Geometry, regionIn: Rect, vignetteIn: Rect, longEdge: number): View {
  const region = snap(regionIn, g), vignetteOf = snap(vignetteIn, g);
  const rw = region[2] * g.w, rh = region[3] * g.h;
  const s = longEdge / Math.max(rw, rh);
  const outW = Math.max(1, Math.round(rw * s)), outH = Math.max(1, Math.round(rh * s));
  const sx = outW / rw, sy = outH / rh;
  const toOut = compose(g.m, [sx, 0, 0, sy, -region[0] * g.w * sx, -region[1] * g.h * sy]);
  const cw = vignetteOf[2] * g.w, ch = vignetteOf[3] * g.h;
  const inv = 1 / Math.max(Math.sqrt((cw / 2) ** 2 + (ch / 2) ** 2), 1);
  const vig = {
    cx: ((vignetteOf[0] - region[0]) * g.w + cw / 2) * sx,
    cy: ((vignetteOf[1] - region[1]) * g.h + ch / 2) * sy,
    kx: inv / sx,
    ky: inv / sy,
  };
  return { toOut, outW, outH, vig, baseW: g.bw };
}

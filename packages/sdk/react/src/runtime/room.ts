// The room an extension's one colour paints: a port of `app()` in docs/brand/system/tokens.mjs (test/room.test.ts holds the
// two equal) and the variables docs/brand/system/styles.mjs writes for the core apps. Everything about a colour (the paint,
// what stands on it, the same colour as text, its soft ground, by day and by night) is worked out from that one value.
import type { CSSProperties } from "react";

const INK = "#14183D";
const NIGHT = "#0A0D26";
const WHITE = "#FFFFFF";
const DAY_GROUNDS = ["#FFFFFF", "#F5F7FF", "#EAEFFD"];
const NIGHT_SURFACE = "#151A3D";
const NIGHT_GROUNDS = [NIGHT_SURFACE, NIGHT, "#20264F"];

type Pair = readonly [day: string, night: string];
export interface Room {
  piece: string;
  paint: Pair;
  on: Pair;
  text: Pair;
  soft: Pair;
}

const channels = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
const toHex = (a: number[]) => `#${a.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`.toUpperCase();

export function mix(a: string, b: string, t: number): string {
  const from = channels(a);
  const to = channels(b);
  return toHex(from.map((v, i) => v + (to[i]! - v) * t));
}
function luminance(h: string): number {
  const [r, g, b] = channels(h).map((n) => {
    const v = n / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((p, q) => q - p) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}
/** The first shade on the way from one colour to another that reads on every ground. */
function until(from: string, to: string, grounds: string[], min: number): string {
  for (let t = 0; t <= 1; t += 0.02) {
    const c = mix(from, to, t);
    if (grounds.every((g) => contrast(c, g) >= min)) return c;
  }
  return to;
}

/** OwnWing's grey-blue: the colour of an extension that names none (or one that isn't a colour). */
export const STEEL = "#8FA9CC";
const HEX = /^#[0-9a-f]{6}([0-9a-f]{2})?$/i;
const rooms = new Map<string, Room>();

export function roomOf(given: string): Room {
  const from = (HEX.test(given) ? given.slice(0, 7) : STEEL).toUpperCase();
  const known = rooms.get(from);
  if (known) return known;
  // a colour too dark to carry ink is lightened first, so any extension's one colour works
  const c = until(from, WHITE, [INK], 4.5);
  const soft: Pair = [mix(c, WHITE, 0.82), mix(c, NIGHT_SURFACE, 0.76)];
  const room: Room = {
    piece: c,
    paint: [c, until(mix(c, NIGHT, 0.3), NIGHT, [WHITE], 5.2)],
    on: [INK, WHITE],
    text: [until(mix(c, INK, 0.1), INK, [...DAY_GROUNDS, soft[0]], 4.6), until(mix(c, WHITE, 0.1), WHITE, [...NIGHT_GROUNDS, soft[1]], 4.6)],
    soft,
  };
  rooms.set(from, room);
  return room;
}

const ld = ([day, night]: Pair) => (day === night ? day : `light-dark(${day}, ${night})`);
const tick = (stroke: string) =>
  `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' fill='none' stroke='%23${stroke.slice(1)}' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M4 8.4l2.6 2.6L12 5.6'/%3E%3C/svg%3E")`;

/** The room's variables (styles/tokens.css names them), for the page's root or a screen with an accent of its own. */
export function roomVars(color: string): Record<string, string> {
  const r = roomOf(color);
  return {
    "--piece": r.piece,
    "--accent": ld(r.paint),
    "--accent-hover": ld([mix(r.paint[0], INK, 0.08), mix(r.paint[1], WHITE, 0.1)]),
    "--accent-ink": ld(r.on),
    "--accent-text": ld(r.text),
    "--accent-soft": ld(r.soft),
    "--accent-wash": "color-mix(in srgb, var(--accent-text) 18%, transparent)",
    "--accent-tick": tick(r.on[0]),
  };
}

/** The colours a document can name (packages/contracts/ui/README.md § 3), each one of the brand's pieces. */
export const PIECES = {
  red: "#FF6152", orange: "#FF9A3D", yellow: "#FFC83D", green: "#2DBE8D", mint: "#A3D43B", teal: "#17B8C4", cyan: "#36A9FF",
  blue: "#3B6CFF", indigo: "#323B78", purple: "#9A7BFF", pink: "#FF7FA8", brown: "#D9A066", gray: STEEL,
} as const;
export type PieceName = keyof typeof PIECES;
export const isPiece = (v: unknown): v is PieceName => typeof v === "string" && Object.hasOwn(PIECES, v);

/** A chart's colours when it names none: the accent, then the pieces, without the one the accent already is. */
export function chartColors(accent: string): string[] {
  const own = roomOf(accent).piece;
  const rest: PieceName[] = ["cyan", "yellow", "green", "pink", "teal", "orange", "purple", "brown", "mint", "gray"];
  return ["accent", ...rest.filter((n) => roomOf(PIECES[n]).piece !== own)];
}

/** Each named colour three ways: `--c-red` (a solid), `--c-red-text` (words and thin icons), `--c-red-soft` (a ground). */
export function pieceVars(): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [name, hex] of Object.entries(PIECES)) {
    const r = roomOf(hex);
    out[`--c-${name}`] = ld(r.paint);
    out[`--c-${name}-text`] = ld(r.text);
    out[`--c-${name}-soft`] = ld(r.soft);
  }
  return out;
}

/** A hex colour's text and soft ground, for a tile or a chip given one. */
export function shadesOf(hex: string): CSSProperties {
  const r = roomOf(hex);
  return { color: ld(r.text), background: ld(r.soft) };
}

/** Paint the page: the extension's colour and the named ones on the root. */
export function paintRoom(color: string, root: HTMLElement = document.documentElement): void {
  for (const [k, v] of Object.entries({ ...pieceVars(), ...roomVars(color) })) root.style.setProperty(k, v);
  // the browser's own bar takes the room's pale colour
  const r = roomOf(color);
  for (const [i, scheme] of (["light", "dark"] as const).entries()) {
    let meta = document.head.querySelector<HTMLMetaElement>(`meta[name="theme-color"][media*="${scheme}"]`);
    if (!meta) {
      meta = document.createElement("meta");
      meta.name = "theme-color";
      meta.media = `(prefers-color-scheme: ${scheme})`;
      document.head.appendChild(meta);
    }
    const forced = root.dataset.theme;
    meta.content = r.soft[forced === "dark" ? 1 : forced === "light" ? 0 : i]!;
  }
}

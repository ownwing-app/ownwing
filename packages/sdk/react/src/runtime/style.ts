// Tokens of the document (packages/contracts/ui/README.md § 3) as CSS: colours, spaces, radii, sizes, text
// styles, animations. A token is a variable of styles/tokens.css (or of runtime/room.ts, for the page's own colour); a raw value
// passes when it is a hex colour; anything else is ignored.
import type { CSSProperties } from "react";
import type { Animation, Json } from "@ownwing/sdk/ui";
import { PIECES, isPiece, shadesOf } from "./room.ts";

const COLORS: Record<string, string> = {
  accent: "var(--accent)", accentSoft: "var(--accent-soft)", ink: "var(--ink)", ink2: "var(--ink-2)", ink3: "var(--ink-3)",
  // the page is the sheet; a card on it is the ground, a quiet fill the well, a track the line
  canvas: "var(--surface)", surface: "var(--card, var(--ground))", surface2: "var(--well)", surface3: "var(--line)",
  line: "var(--line)", lineStrong: "var(--line-strong)", primary: "var(--ink)", primaryInk: "var(--primary-ink, var(--on-ink))",
  danger: "var(--danger)", success: "var(--success)", warning: "var(--gold)", clear: "transparent",
};
for (const n of Object.keys(PIECES)) COLORS[n] = `var(--c-${n})`;

export const COLOR_TOKENS = Object.keys(COLORS);
const HEX = /^#([0-9a-f]{6}|[0-9a-f]{8})$/i;

/** A colour as a fill: a background, a bar, a ring, a line. */
export function color(v: Json | undefined): string | undefined {
  if (typeof v !== "string") return undefined;
  if (Object.hasOwn(COLORS, v)) return COLORS[v];
  return HEX.test(v) ? v : undefined;
}

/** The same colour as words and thin icons: the accent and the named colours have a shade that reads on the page. */
export function textColor(v: Json | undefined): string | undefined {
  if (v === "accent") return "var(--accent-text)";
  if (v === "warning") return "var(--c-yellow-text)";
  return isPiece(v) ? `var(--c-${v}-text)` : color(v);
}

/** A body of colour: what stands on it is ink by day and white by night (styles/ui.css `.ow-on-solid`). */
export const isSolid = (v: unknown) => v === "accent" || isPiece(v);

/** An icon's tile, a tag: the colour's text on its soft ground. */
export function tileColors(v: Json | undefined): CSSProperties {
  if (isPiece(v)) return { color: `var(--c-${v}-text)`, background: `var(--c-${v}-soft)` };
  if (v === "danger" || v === "success") return { color: `var(--${v})`, background: `var(--${v}-soft)` };
  if (v === "warning") return { color: "var(--ink)", background: "var(--gold-soft)" };
  if (typeof v === "string" && /^(ink[23]?|primary|line|lineStrong|surface[23]?|canvas)$/.test(v)) return { color: v === "ink" || v === "primary" ? "var(--ink)" : "var(--ink-3)", background: "var(--well)" };
  if (typeof v === "string" && HEX.test(v)) return shadesOf(v);
  return { color: "var(--accent-text)", background: "var(--accent-soft)" };
}

const SPACES: Record<string, number> = { none: 0, xxs: 2, xs: 4, sm: 8, md: 12, lg: 16, xl: 24, xxl: 32 };
export function space(v: Json | undefined): number | undefined {
  if (typeof v === "number") return Number.isFinite(v) ? v : undefined;
  return typeof v === "string" ? SPACES[v] : undefined;
}

const RADII: Record<string, number> = { none: 0, small: 10, control: 14, card: 20, sheet: 28 };
/** a radius in px; `pill` is a huge one (half the height) */
export function radius(v: Json | undefined): number | undefined {
  if (typeof v === "number") return v;
  if (v === "pill") return 9999;
  return typeof v === "string" ? RADII[v] : undefined;
}

/** The text styles on the web (the README's web column): titles in the display face, reading text in Geist, nothing under 13 px */
export const TEXT_STYLES: Record<string, { size: number; weight: number; lh: number; display?: true }> = {
  largeTitle: { size: 40, weight: 800, lh: 1, display: true },
  title: { size: 28, weight: 800, lh: 1.1, display: true },
  title2: { size: 24, weight: 800, lh: 1.15, display: true },
  title3: { size: 20, weight: 800, lh: 1.2, display: true },
  headline: { size: 17, weight: 800, lh: 1.25, display: true },
  body: { size: 15, weight: 400, lh: 1.5 },
  callout: { size: 16, weight: 400, lh: 1.45 },
  subheadline: { size: 15, weight: 400, lh: 1.4 },
  footnote: { size: 14, weight: 400, lh: 1.4 },
  caption: { size: 13, weight: 400, lh: 1.4 },
  caption2: { size: 13, weight: 400, lh: 1.4 },
};

export const WEIGHTS: Record<string, number> = { ultraLight: 100, thin: 200, light: 300, regular: 400, medium: 500, semibold: 600, bold: 700, heavy: 800, black: 900 };

export const EASE = "cubic-bezier(0.23, 1, 0.32, 1)";
/** CSS `transition-timing-function` for an animation (a spring with bounce overshoots) */
export function timing(a: Animation): string {
  if (a.type === "linear") return "linear";
  if (a.type === "spring") return (a.bounce ?? 0) > 0 ? `cubic-bezier(0.34, ${(1 + (a.bounce ?? 0) * 2.2).toFixed(2)}, 0.64, 1)` : EASE;
  return EASE;
}
export function transition(a: Animation | null | undefined, props: string, reduced: boolean): string | undefined {
  if (!a || a.type === "none" || reduced) return undefined;
  const d = Math.max(0, Math.min(2000, a.duration ?? 300));
  return props.split(",").map((p) => `${p.trim()} ${d}ms ${timing(a)}`).join(", ");
}

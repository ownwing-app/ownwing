// Tokens of the document (packages/contracts/ui/README.md § 3) as CSS: colours, spaces, radii, sizes, text
// styles, animations. A token is a variable of the shell's tokens (styles/ui.css); a raw value
// passes when it is a hex colour; anything else is ignored.
import type { Animation, Json } from "@ownwing/sdk/ui";

const COLORS: Record<string, string> = {
  accent: "var(--accent)", accentSoft: "var(--accent-soft)", ink: "var(--ink)", ink2: "var(--ink-2)", ink3: "var(--ink-3)",
  canvas: "var(--canvas)", surface: "var(--surface)", surface2: "var(--surface-2)", surface3: "var(--surface-3)",
  line: "var(--line)", lineStrong: "var(--line-strong)", primary: "var(--primary)", primaryInk: "var(--primary-ink)",
  danger: "var(--danger)", success: "var(--success)", warning: "var(--warning)", clear: "transparent",
};
for (const n of ["red", "orange", "yellow", "green", "mint", "teal", "cyan", "blue", "indigo", "purple", "pink", "brown", "gray"]) COLORS[n] = `var(--c-${n})`;

export const COLOR_TOKENS = Object.keys(COLORS);

export function color(v: Json | undefined): string | undefined {
  if (typeof v !== "string") return undefined;
  if (COLORS[v]) return COLORS[v];
  return /^#([0-9a-f]{6}|[0-9a-f]{8})$/i.test(v) ? v : undefined;
}

const SPACES: Record<string, number> = { none: 0, xxs: 2, xs: 4, sm: 8, md: 12, lg: 16, xl: 24, xxl: 32 };
export function space(v: Json | undefined): number | undefined {
  if (typeof v === "number") return Number.isFinite(v) ? v : undefined;
  return typeof v === "string" ? SPACES[v] : undefined;
}

const RADII: Record<string, number> = { none: 0, small: 8, control: 14, card: 24, sheet: 28 };
/** a radius in px; `pill` is a huge one (half the height) */
export function radius(v: Json | undefined): number | undefined {
  if (typeof v === "number") return v;
  if (v === "pill") return 9999;
  return typeof v === "string" ? RADII[v] : undefined;
}

/** The text styles on the web: OwnWing's type (ownwing-design references/brand.md § 4, Geist), the README's web column */
export const TEXT_STYLES: Record<string, { size: number; weight: number; lh: number }> = {
  largeTitle: { size: 34, weight: 650, lh: 1.12 },
  title: { size: 28, weight: 650, lh: 1.15 },
  title2: { size: 24, weight: 650, lh: 1.25 },
  title3: { size: 20, weight: 640, lh: 1.25 },
  headline: { size: 16, weight: 600, lh: 1.3 },
  body: { size: 15, weight: 400, lh: 1.5 },
  callout: { size: 15.5, weight: 400, lh: 1.45 },
  subheadline: { size: 14.5, weight: 400, lh: 1.4 },
  footnote: { size: 13, weight: 400, lh: 1.4 },
  caption: { size: 12.5, weight: 400, lh: 1.33 },
  caption2: { size: 11.5, weight: 400, lh: 1.3 },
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

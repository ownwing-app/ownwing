// The editor's tool glyphs: one geometric family (a 24-unit grid, a 1.4 line, round ends, tones as light tints) so the
// row of tools reads as a set, quieter than a mixed icon library.
import type { ReactNode } from "react";

export type GlyphName =
  | "auto" | "exposure" | "brilliance" | "highlights" | "shadows" | "contrast" | "brightness" | "blacks"
  | "saturation" | "vibrance" | "warmth" | "tint" | "vignette" | "adjust" | "filters" | "crop";

const paths: Record<GlyphName, ReactNode> = {
  // a four-point spark
  auto: <path d="M12 4.5c.6 3.9 3.6 6.9 7.5 7.5-3.9.6-6.9 3.6-7.5 7.5-.6-3.9-3.6-6.9-7.5-7.5 3.9-.6 6.9-3.6 7.5-7.5Z" />,
  // a circle split, plus above and minus below
  exposure: (
    <>
      <circle cx="12" cy="12" r="8" />
      <path d="M6.4 17.6 17.6 6.4M8 9.5h3M9.5 8v3M13.5 15h3" />
    </>
  ),
  // light gathered in the centre
  brilliance: (
    <>
      <circle cx="12" cy="12" r="8" />
      <circle cx="12" cy="12" r="3" fill="currentColor" fillOpacity={0.28} stroke="none" />
    </>
  ),
  highlights: (
    <>
      <circle cx="12" cy="12" r="8" />
      <path d="M4 12a8 8 0 0 1 16 0Z" fill="currentColor" fillOpacity={0.28} stroke="none" />
    </>
  ),
  shadows: (
    <>
      <circle cx="12" cy="12" r="8" />
      <path d="M4 12a8 8 0 0 0 16 0Z" fill="currentColor" fillOpacity={0.28} stroke="none" />
    </>
  ),
  contrast: (
    <>
      <circle cx="12" cy="12" r="8" />
      <path d="M12 4a8 8 0 0 0 0 16Z" fill="currentColor" fillOpacity={0.28} stroke="none" />
    </>
  ),
  brightness: (
    <>
      <circle cx="12" cy="12" r="3.6" />
      <path d="M12 3.5v2M12 18.5v2M3.5 12h2M18.5 12h2M6 6l1.4 1.4M16.6 16.6 18 18M6 18l1.4-1.4M16.6 7.4 18 6" />
    </>
  ),
  blacks: (
    <>
      <circle cx="12" cy="12" r="8" />
      <circle cx="12" cy="12" r="5" fill="currentColor" fillOpacity={0.6} stroke="none" />
    </>
  ),
  saturation: (
    <>
      <circle cx="12" cy="9" r="4.6" />
      <circle cx="9" cy="14.2" r="4.6" />
      <circle cx="15" cy="14.2" r="4.6" />
    </>
  ),
  vibrance: (
    <>
      <circle cx="9.5" cy="12" r="5.5" />
      <circle cx="14.5" cy="12" r="5.5" />
    </>
  ),
  warmth: (
    <>
      <path d="M10 13.6V6a2 2 0 0 1 4 0v7.6a4 4 0 1 1-4 0Z" />
      <path d="M12 10v5" />
    </>
  ),
  tint: <path d="M12 4.2c2.8 3.4 5.2 6.4 5.2 9.3a5.2 5.2 0 0 1-10.4 0c0-2.9 2.4-5.9 5.2-9.3Z" />,
  vignette: (
    <>
      <rect x="4" y="4" width="16" height="16" rx="4.5" />
      <circle cx="12" cy="12" r="4.5" />
    </>
  ),
  adjust: <path d="M5 8h8M17 8h2M5 16h2M11 16h8M15 6v4M9 14v4" />,
  filters: (
    <>
      <circle cx="9.5" cy="10" r="5" />
      <circle cx="14.5" cy="14" r="5" />
    </>
  ),
  crop: <path d="M7 3.5V17h13.5M3.5 7H17v13.5" />,
};

export function Glyph({ name, size = 22 }: { name: GlyphName; size?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" strokeWidth={1.4} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      {paths[name]}
    </svg>
  );
}

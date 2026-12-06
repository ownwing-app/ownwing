// Ambient screens (packages/contracts/ui/README.md § 2.3, revision 4): the document's `ambient` read with its defaults,
// and the burn-in shift. Pure: the React side (ui/ambient.tsx) does the wake lock, the dimming and the Close button.
import type { Json } from "@ownwing/sdk/ui";
import { isMap } from "./values.ts";

export interface AmbientSpec {
  /** the display stays on while the screen is in front (default true) */
  keepAwake: boolean;
  /** seconds without a touch, click or key before the body fades to 35 %; 0: never (else 10–3600) */
  dim: number;
  /** the burn-in shift each minute (default true) */
  shift: boolean;
}

/** The opacity of a dimmed body. */
export const DIM_OPACITY = 0.35;
/** How long the Close button stays after a touch or a mouse move (ms). */
export const CLOSE_SHOWN_MS = 3000;

/**
 * The burn-in shift: eight offsets in points `[x, y]` (x toward the right edge, y down, never mirrored: it is about the
 * glass, not the reading order), at most 6 points from the centre (README § 2.3, the same on every platform). The step is the wall clock's minute:
 * `floor(epoch ms / 60000) mod 8`, so every renderer and every screen moves together.
 */
export const SHIFT_CYCLE: readonly (readonly [number, number])[] = [
  [0, 0],
  [4, -4],
  [6, 0],
  [4, 4],
  [0, 6],
  [-4, 4],
  [-6, 0],
  [-4, -4],
];

/** The offset at the instant `nowMs` (epoch ms). */
export function shiftAt(nowMs: number): readonly [number, number] {
  const step = ((Math.floor(nowMs / 60000) % 8) + 8) % 8;
  return SHIFT_CYCLE[step]!;
}

/** Milliseconds until the next minute of the wall clock (the next shift). */
export function msToNextMinute(nowMs: number): number {
  return 60000 - (((nowMs % 60000) + 60000) % 60000);
}

/** The document's `ambient` (already evaluated) with its defaults; null when the screen isn't ambient. */
export function ambientSpec(v: Json | undefined): AmbientSpec | null {
  if (!isMap(v)) return null;
  const dimRaw = v.dim;
  let dim = typeof dimRaw === "number" && Number.isFinite(dimRaw) && dimRaw > 0 ? dimRaw : 0;
  if (dim) dim = Math.min(3600, Math.max(10, dim));
  return { keepAwake: v.keepAwake !== false, dim, shift: v.shift !== false };
}

import type { CSSProperties } from "react";
import { ICONS } from "./icons.generated.ts";

/** Directional glyphs mirror in right-to-left (README § 3). */
const MIRRORED = new Set(["chevronStart", "chevronEnd", "arrowStart", "arrowEnd", "undo", "redo"]);

/** A glyph of the document's icon set (Material Symbols Rounded); an unknown name draws `circle`. */
export function Icon({ name, size = 20, label, style }: { name: string | undefined; size?: number; label?: string; style?: CSSProperties }) {
  const key = name && ICONS[name] ? name : "circle";
  return (
    <svg
      className={MIRRORED.has(key) ? "ow-icon ow-mirror" : "ow-icon"}
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="currentColor"
      role={label ? "img" : undefined}
      aria-label={label || undefined}
      aria-hidden={label ? undefined : true}
      focusable="false"
      style={style}
    >
      <path d={ICONS[key]} />
    </svg>
  );
}

// What the page's CSS says: a token's colour in the current appearance (for the ink rule) and the theme's own ink.
import { parseHex, type ResolveColor, type RGBA } from "@ownwing/sdk/ui";

let canvas: CanvasRenderingContext2D | null | undefined;
function pixel(css: string): RGBA | null {
  if (canvas === undefined) {
    try {
      canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    } catch {
      canvas = null;
    }
  }
  if (!canvas) return null;
  canvas.clearRect(0, 0, 1, 1);
  canvas.fillStyle = "#000";
  canvas.fillStyle = css;
  canvas.fillRect(0, 0, 1, 1);
  const d = canvas.getImageData(0, 0, 1, 1).data;
  return [d[0]!, d[1]!, d[2]!, d[3]! / 255];
}

const TOKEN_VAR: Record<string, string> = { accentSoft: "--accent-soft", lineStrong: "--line-strong", primaryInk: "--primary-ink", surface2: "--surface-2", surface3: "--surface-3", ink2: "--ink-2", ink3: "--ink-3" };
const cache = new Map<string, RGBA | null>();
let cacheKey = "";

/** A colour token or hex in the current appearance (`scheme` keys the cache: it is the theme the page is in). */
export function resolveColor(scheme: string): ResolveColor {
  if (cacheKey !== scheme) {
    cache.clear();
    cacheKey = scheme;
  }
  return (c) => {
    const hex = parseHex(c);
    if (hex) return hex;
    if (cache.has(c)) return cache.get(c) ?? null;
    if (c === "clear") return [0, 0, 0, 0];
    const name = /^(red|orange|yellow|green|mint|teal|cyan|blue|indigo|purple|pink|brown|gray)$/.test(c) ? `--c-${c}` : (TOKEN_VAR[c] ?? `--${c}`);
    const probe = document.createElement("span");
    probe.style.color = `var(${name})`;
    probe.style.display = "none";
    document.documentElement.appendChild(probe);
    const css = getComputedStyle(probe).color;
    probe.remove();
    const rgba = css ? pixel(css) : null;
    cache.set(c, rgba);
    return rgba;
  };
}

/** The theme's own `--ink`, `--ink-2` and `--ink-3` (what a block with a plain background inside a gradient puts back). */
export function themeInk(): { ink: string; ink2: string; ink3: string } {
  const s = getComputedStyle(document.documentElement);
  return { ink: s.getPropertyValue("--ink").trim(), ink2: s.getPropertyValue("--ink-2").trim(), ink3: s.getPropertyValue("--ink-3").trim() };
}

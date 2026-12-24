// Rich text the renderer draws (packages/contracts/ui/README.md § 4.10): the checks it makes itself on every link,
// image and colour (the validator is not the only line of defence) and the budget of a document.
import { RICHTEXT_LIMITS, safeHref } from "@ownwing/sdk/ui";
import { textColor } from "./style.ts";

export { safeHref };

export const RT = {
  ...RICHTEXT_LIMITS,
  /** characters of one text run */
  run: 100_000,
  inlines: 1000,
  linkInlines: 200,
  items: 500,
  rows: 200,
  cells: 20,
  spacer: 200,
};

/** A link target: http, https or mailto only; null means the text is drawn without a link. */
// eslint-disable-next-line no-control-regex
const SPACE_OR_CONTROL = /[\s\u0000-\u001f\u007f-\u009f]/;
/** Stricter than the converters (which strip whitespace the way a browser reads a scheme): a renderer links only an address as written, with no space or control character in it. */
export const linkHref = (raw: unknown): string | null => (typeof raw === "string" && !SPACE_OR_CONTROL.test(raw) ? safeHref(raw) : null);

const DATA_IMAGE = /^data:image\/(png|jpeg|gif|webp);base64,[A-Za-z0-9+/=]+$/;
// control characters, the bidirectional overrides, the byte order mark: never in a path
// eslint-disable-next-line no-control-regex
const UNSAFE_PATH_CHARS = /[\u0000-\u001f\u007f-\u009f\u200e\u200f\u202a-\u202e\u2066-\u2069\ufeff]/;
/** An image's source: a path on the extension (fetched with the person's session) or a small `data:` image; nothing else is ever loaded. */
export function imageSrc(raw: unknown): { kind: "path" | "data"; src: string } | null {
  if (typeof raw !== "string") return null;
  if (DATA_IMAGE.test(raw) && raw.length <= RT.dataImage) return { kind: "data", src: raw };
  if (/^\/([^/\s\\][^\s\\]*)?$/.test(raw) && raw.length <= 2000 && !UNSAFE_PATH_CHARS.test(raw)) return { kind: "path", src: raw };
  return null;
}

/** A run's colour: a token or `#RRGGBB[AA]` as given; anything else (an expression, a gradient, `red; x:y`) is the default ink. */
export const runColor = (v: unknown): string | undefined => (typeof v === "string" ? textColor(v) : undefined);

export const ALIGNS = new Set(["start", "center", "end", "justify"]);
export const align = (v: unknown): "start" | "center" | "end" | "justify" | undefined => (typeof v === "string" && ALIGNS.has(v) ? (v as "start" | "center" | "end" | "justify") : undefined);

/** What is left to draw: nodes, images, bytes of data images. A renderer draws what fits and drops the rest. */
export class Budget {
  nodes = RT.nodes;
  images = RT.images;
  data = RT.dataTotal;
  take(n = 1): boolean {
    if (this.nodes < n) return false;
    this.nodes -= n;
    return true;
  }
  image(src: { kind: "path" | "data"; src: string }): boolean {
    if (this.images < 1) return false;
    if (src.kind === "data") {
      if (this.data < src.src.length) return false;
      this.data -= src.src.length;
    }
    this.images--;
    return true;
  }
}

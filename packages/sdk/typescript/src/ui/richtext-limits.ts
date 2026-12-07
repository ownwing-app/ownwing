// What the schema can't say about a rich text document (packages/contracts/ui/README.md § 4.10.3 and § 15): how many
// nodes, how deep, how many bytes, which data images, and that an image has alt text. Used by the validator.
import type { Problem } from "./validate.js";

export const RICHTEXT_LIMITS = {
  /** nodes: blocks, items, cells, inline nodes and strings together */
  nodes: 2000,
  /** blocks inside blocks (quotes, list items, ...) */
  depth: 8,
  /** bytes of the document's JSON */
  bytes: 200 * 1024,
  images: 50,
  /** characters of one `data:` image */
  dataImage: 262144,
  /** characters of all `data:` images together */
  dataTotal: 1048576,
};

const DATA_IMAGE = /^data:image\/(png|jpeg|gif|webp);base64,[A-Za-z0-9+/=]+$/;
const isMap = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v);

/** The problems of a literal rich text document beyond the schema's. `path` is where the document is. */
export function richTextProblems(content: unknown, path: string): Problem[] {
  const out: Problem[] = [];
  if (!isMap(content)) return out;
  if (new TextEncoder().encode(JSON.stringify(content)).length > RICHTEXT_LIMITS.bytes) out.push({ path, message: `rich text larger than ${RICHTEXT_LIMITS.bytes} bytes` });
  let nodes = 0;
  let images = 0;
  let data = 0;
  let tooDeep = false;
  const inline = (list: unknown, p: string) => {
    if (!Array.isArray(list)) return;
    nodes += list.length;
    list.forEach((n, i) => {
      if (isMap(n) && n.type === "link") inline(n.inline, `${p}/${i}/inline`);
    });
  };
  const blocks = (list: unknown, p: string, depth: number) => {
    if (!Array.isArray(list)) return;
    if (depth > RICHTEXT_LIMITS.depth) {
      if (!tooDeep) out.push({ path: p, message: `rich text blocks nested deeper than ${RICHTEXT_LIMITS.depth}` });
      tooDeep = true;
      return;
    }
    nodes += list.length;
    list.forEach((b, i) => {
      if (!isMap(b)) return;
      const q = `${p}/${i}`;
      switch (b.type) {
        case "paragraph":
        case "heading":
          inline(b.inline, `${q}/inline`);
          break;
        case "quote":
          blocks(b.blocks, `${q}/blocks`, depth + 1);
          break;
        case "bulletList":
        case "numberedList":
          if (Array.isArray(b.items)) {
            nodes += b.items.length;
            b.items.forEach((it, j) => isMap(it) && blocks(it.blocks, `${q}/items/${j}/blocks`, depth + 1));
          }
          break;
        case "table": {
          const rows = [b.header, ...(Array.isArray(b.rows) ? b.rows : [])];
          for (const r of rows) {
            if (!Array.isArray(r)) continue;
            nodes += r.length;
            r.forEach((c) => isMap(c) && inline(c.inline, q));
          }
          break;
        }
        case "image": {
          images++;
          if (typeof b.src === "string" && b.src.startsWith("data:")) {
            if (!DATA_IMAGE.test(b.src)) out.push({ path: `${q}/src`, message: "a data: image is png, jpeg, gif or webp in base64" });
            if (b.src.length > RICHTEXT_LIMITS.dataImage) out.push({ path: `${q}/src`, message: `a data: image of more than ${RICHTEXT_LIMITS.dataImage} characters` });
            data += b.src.length;
          }
          if (!b.alt && b.decorative !== true) out.push({ path: q, message: "an image needs alt (or decorative: true)" });
          break;
        }
        default:
      }
    });
  };
  blocks(content.blocks, `${path}/blocks`, 1);
  if (nodes > RICHTEXT_LIMITS.nodes) out.push({ path, message: `more than ${RICHTEXT_LIMITS.nodes} rich text nodes` });
  if (images > RICHTEXT_LIMITS.images) out.push({ path, message: `more than ${RICHTEXT_LIMITS.images} images in one rich text` });
  if (data > RICHTEXT_LIMITS.dataTotal) out.push({ path, message: `data: images beyond ${RICHTEXT_LIMITS.dataTotal} characters in all` });
  return out;
}

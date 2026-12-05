// Whether a screen document may be drawn at all (packages/contracts/ui/README.md §§ 13, 15), and whether
// the renderer must scroll its body (§ 5.4). Pure.
import type { Block } from "@ownwing/sdk/ui";
import { DOCUMENT_LIMITS } from "@ownwing/sdk/ui";
import { isMap } from "./values.ts";

export const SUPPORTED_VERSION = 1;
export type Verdict = { ok: true } | { ok: false; why: "version" | "size" | "shape" };

/** Blocks in a document, counting each nested one (template, then/else, cases, tabs, content…). */
export function countBlocks(v: unknown, depth = 0): { count: number; depth: number } {
  let count = 0;
  let deepest = depth;
  const walk = (n: unknown, d: number) => {
    if (Array.isArray(n)) return n.forEach((x) => walk(x, d));
    if (!isMap(n as never)) return;
    const o = n as Record<string, unknown>;
    const isBlock = typeof o.type === "string";
    if (isBlock) {
      count++;
      deepest = Math.max(deepest, d + 1);
    }
    for (const [k, x] of Object.entries(o)) if (x && typeof x === "object" && k !== "a11y" && k !== "frame") walk(x, isBlock ? d + 1 : d);
  };
  walk(v, depth);
  return { count, depth: deepest };
}

export function judge(doc: unknown, bytes: number): Verdict {
  if (!isMap(doc as never)) return { ok: false, why: "shape" };
  const d = doc as Record<string, unknown>;
  if (typeof d.version !== "number" || d.version > SUPPORTED_VERSION) return { ok: false, why: "version" };
  if (!isMap(d.body as never)) return { ok: false, why: "shape" };
  if (bytes > DOCUMENT_LIMITS.bytes) return { ok: false, why: "size" };
  const { count, depth } = countBlocks(d.body);
  if (count > DOCUMENT_LIMITS.blocks || depth > DOCUMENT_LIMITS.depth) return { ok: false, why: "size" };
  return { ok: true };
}

const SELF_SCROLLING = new Set(["list", "settings", "form", "tabs", "scroll"]);

/**
 * A body that isn't a list, settings, form, tabs or scroll goes in a vertical scroll (§ 5.4), unless
 * it is a stack that arranges a scroll or list of its own among its children (a header above a
 * scrolling week: wrapping it would leave that scroll no height to fill).
 */
export function bodyNeedsScroll(body: Block): boolean {
  if (SELF_SCROLLING.has(body.type)) return false;
  if ((body.type === "vstack" || body.type === "hstack") && Array.isArray(body.children)) {
    const fills = (c: Block) => SELF_SCROLLING.has(c.type) || (c.grow !== undefined && c.grow !== 0);
    if ((body.children as Block[]).some(fills)) return false;
  }
  return true;
}

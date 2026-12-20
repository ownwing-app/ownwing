// Which blocks a parent really has (packages/contracts/ui/README.md § 4.2): a `repeat` is replaced by its
// items' blocks, `if` and `switch` by the block they choose, and a block whose own `if` is falsy is
// absent. Pure: a scope in, entries out, each entry with the scope its block reads.
import { str, type Block, type Env, type Json } from "@ownwing/sdk/ui";
import { ev, isMap, truthyJson, warn, type Logger, type Scope } from "./values.ts";

export interface Entry {
  block: Block;
  scope: Scope;
  /** unique among the siblings; stable across updates (the item's `key` for a repeat) */
  key: string;
}

export const LIMIT_ITEMS = 5000;

/** Every block type this renderer draws (the schema's, all of them). */
export const KNOWN_BLOCKS = new Set([
  "vstack", "hstack", "zstack", "overlay", "absolute", "grid", "scroll", "spacer", "divider", "text", "image", "icon", "shape", "path",
  "repeat", "if", "switch", "list", "settings", "section", "row", "detail", "form", "field", "button", "tabs", "segmented", "chart", "map",
  "media", "empty", "sheet", "alert", "menuButton", "progress", "timer", "document", "table", "richtext", "scanner",
]);

export function expand(children: Block[] | undefined, scope: Scope, env: Env, log: Logger = warn, prefix = ""): Entry[] {
  const out: Entry[] = [];
  (children ?? []).forEach((block, i) => {
    if (!isMap(block as unknown as Json)) return;
    if (block.if !== undefined && !truthyJson(ev(block.if, scope, env, log))) return;
    const key = `${prefix}${i}`;
    switch (block.type) {
      case "repeat": {
        const items = ev(block.items, scope, env, log);
        const list = Array.isArray(items) ? items : [];
        if (list.length > LIMIT_ITEMS) log(`repeat: ${list.length} items, the first ${LIMIT_ITEMS} are drawn`);
        const as = typeof block.as === "string" ? block.as : "item";
        const indexAs = typeof block.indexAs === "string" ? block.indexAs : "index";
        const seen = new Set<string>();
        list.slice(0, LIMIT_ITEMS).forEach((item, n) => {
          const inner: Scope = { ...scope, [as]: item, [indexAs]: n };
          const k = block.key === undefined ? String(n) : str(ev(block.key, inner, env, log));
          if (seen.has(k)) return log(`repeat: two items with the key ${k}: the second is dropped`);
          seen.add(k);
          if (isMap(block.template as unknown as Json)) out.push(...expand([block.template as Block], inner, env, log, `${key}:${k}:`));
        });
        break;
      }
      case "if": {
        const pick = truthyJson(ev(block.cond, scope, env, log)) ? block.then : block.else;
        if (isMap(pick as Json)) out.push(...expand([pick as Block], scope, env, log, `${key}:`));
        break;
      }
      case "switch": {
        const v = ev(block.value, scope, env, log);
        const cases = isMap(block.cases as Json) ? (block.cases as Record<string, Block>) : {};
        const pick = (typeof v === "string" || typeof v === "number" || typeof v === "boolean" ? cases[String(v)] : undefined) ?? block.default;
        if (isMap(pick as Json)) out.push(...expand([pick as Block], scope, env, log, `${key}:`));
        break;
      }
      default:
        out.push({ block, scope, key });
    }
  });
  return out;
}

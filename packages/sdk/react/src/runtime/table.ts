// The `table` block's logic (packages/contracts/ui/README.md § 4.9), without React: rows and their keys, cell text through
// the helpers of § 8.4, the stable sort (nulls last), the sort cycle, widths and where they are remembered.
import { str, type Block, type Env, type Json } from "@ownwing/sdk/ui";
import { ev, isMap, warn, type Logger, type Scope } from "./values.ts";

export const NARROW = 600;
export const MAX_WIDTH = 2000;
export const MAX_REMEMBERED = 200;

export interface Column {
  id: string;
  title: string;
  value: unknown;
  width?: number | "fill";
  minWidth?: number;
  align?: string;
  format?: string;
  currency?: unknown;
  decimals?: unknown;
  sign?: unknown;
  dateStyle?: unknown;
  durationFormat?: unknown;
  sortable?: boolean;
  sortValue?: unknown;
}
export interface Row {
  key: string;
  item: Json;
  /** position in the `rows` list, source order */
  index: number;
  /** the roots a row's expressions read: `item`, `index` */
  scope: Scope;
}
export interface Sort {
  by: string | null;
  dir: "asc" | "desc";
}

const NUMERIC = new Set(["number", "currency", "percent", "duration"]);
export const columnsOf = (block: Block): Column[] =>
  (Array.isArray(block.columns) ? (block.columns as unknown[]) : []).filter((c): c is Column => isMap(c as Json) && typeof (c as Column).id === "string").slice(0, 50);
export const alignOf = (c: Column): "start" | "center" | "end" => (c.align === "start" || c.align === "center" || c.align === "end" ? c.align : NUMERIC.has(c.format ?? "text") ? "end" : "start");
export const minWidthOf = (c: Column) => (typeof c.minWidth === "number" && c.minWidth > 0 ? Math.min(c.minWidth, MAX_WIDTH) : 80);

/** The rows of the `rows` list, each with its key (a second equal key is dropped, like a `repeat`'s). */
export function buildRows(block: Block, scope: Scope, env: Env, log: Logger = warn): Row[] {
  const list = ev(block.rows, scope, env, log);
  if (!Array.isArray(list)) return [];
  const seen = new Set<string>();
  const out: Row[] = [];
  list.forEach((item, index) => {
    const s: Scope = { ...scope, item, index };
    const key = str(ev(block.key, s, env, log));
    if (seen.has(key)) return log(`table: two rows with the key ${key}: the second is dropped`);
    seen.add(key);
    out.push({ key, item, index, scope: s });
  });
  return out;
}

/** A cell's text: `format` through the helpers of § 8.4; null is an empty cell; a failing format shows the raw `str(value)`. */
export function cellText(c: Column, value: Json, scope: Scope, env: Env, log: Logger = warn): string {
  if (value === null || value === undefined) return "";
  const format = c.format ?? "text";
  if (format === "text") return str(value);
  const opt = (v: unknown) => (v === undefined ? undefined : ev(v, scope, env, log));
  let src: string;
  const vars: Scope = { v: value };
  if (format === "number" || format === "currency" || format === "percent") {
    const o: Record<string, Json> = {};
    if (format === "currency") {
      o.style = "currency";
      o.currency = opt(c.currency) ?? null;
    } else if (format === "percent") o.style = "percent";
    const d = opt(c.decimals);
    if (typeof d === "number") o.decimals = d;
    const sg = opt(c.sign);
    if (typeof sg === "string") o.sign = sg;
    vars.o = o;
    src = "=formatNumber(v, o)";
  } else if (format === "date" || format === "datetime") {
    const st = opt(c.dateStyle);
    vars.s = typeof st === "string" ? st : format;
    src = "=formatDate(v, s)";
  } else if (format === "duration") {
    const f = opt(c.durationFormat);
    vars.f = typeof f === "string" ? f : "auto";
    src = "=formatDuration(v, f)";
  } else return str(value);
  const problems: string[] = [];
  const out = ev(src, vars, env, (m) => problems.push(m));
  if (typeof out === "string") return out;
  log(`table: column ${c.id}: the ${format} format failed (${problems[0] ?? "no value"}): the raw value is shown`);
  return str(value);
}

const rank = (v: Json): number => (v === null ? 4 : typeof v === "number" ? 0 : typeof v === "string" ? 1 : typeof v === "boolean" ? 2 : 3);
function cmpStr(a: string, b: string): number {
  let i = 0;
  let j = 0;
  while (i < a.length && j < b.length) {
    const x = a.codePointAt(i)!;
    const y = b.codePointAt(j)!;
    if (x !== y) return x < y ? -1 : 1;
    i += x > 0xffff ? 2 : 1;
    j += y > 0xffff ? 2 : 1;
  }
  return i < a.length ? 1 : j < b.length ? -1 : 0;
}
/** `sort()`'s order of § 8.4: numbers, strings (by code point), booleans (false first), other values (equal); null is ranked last by the caller. */
export function compareKeys(x: Json, y: Json): number {
  const a = rank(x);
  const b = rank(y);
  if (a !== b) return a - b;
  if (a === 0) return (x as number) < (y as number) ? -1 : (x as number) > (y as number) ? 1 : 0;
  if (a === 1) return cmpStr(x as string, y as string);
  if (a === 2) return (x ? 1 : 0) - (y ? 1 : 0);
  return 0;
}

/** Rows in the sort's order. Stable (equal keys keep source order, also in `desc`); a null key is always last. */
export function sortRows<T extends { index: number }>(rows: T[], keyOf: (r: T) => Json, dir: "asc" | "desc"): T[] {
  const sign = dir === "desc" ? -1 : 1;
  const keyed = rows.map((r) => ({ r, k: keyOf(r) }));
  keyed.sort((p, q) => {
    const rp = rank(p.k);
    const rq = rank(q.k);
    if (rp === 4 || rq === 4) return rp === rq ? p.r.index - q.r.index : rp === 4 ? 1 : -1;
    return sign * compareKeys(p.k, q.k) || p.r.index - q.r.index;
  });
  return keyed.map((e) => e.r);
}

/** A header tap on a sortable column: not sorted by it, `asc`; `asc`, `desc`; `desc`, back to source order. */
export function nextSort(cur: Sort, id: string): Sort {
  if (cur.by !== id) return { by: id, dir: "asc" };
  return cur.dir === "asc" ? { by: id, dir: "desc" } : { by: null, dir: "asc" };
}

/** The state's `{by, dir}` as a Sort (anything else is source order). */
export function readSort(v: Json | undefined, columns: Column[]): Sort {
  if (!isMap(v as Json)) return { by: null, dir: "asc" };
  const m = v as Record<string, Json>;
  const by = typeof m.by === "string" && columns.some((c) => c.id === m.by && c.sortable) ? m.by : null;
  return { by, dir: m.dir === "desc" ? "desc" : "asc" };
}

export const clampWidth = (w: number, min: number) => Math.round(Math.max(min, Math.min(MAX_WIDTH, w)));

/** Widths people chose are kept per device, per screen: the extension's id, the screen's path without its query, the table's id and the column's id. */
export const widthKey = (ext: string, screenPath: string, table: string, column: string) => `${ext}\n${screenPath.split("?")[0]!.split("#")[0]}\n${table}\n${column}`;

const STORE = "ownwing-ui:table-widths";
interface Stored {
  w: number;
  t: number;
}
/** localStorage, never trusted: every access is guarded, and a store that can't be reached just forgets. */
export class WidthStore {
  constructor(private storage: () => Pick<Storage, "getItem" | "setItem" | "removeItem"> | null = () => (typeof localStorage === "undefined" ? null : localStorage), private now: () => number = Date.now) {}
  private read(): Record<string, Stored> {
    try {
      const raw = this.storage()?.getItem(STORE);
      const v = raw ? (JSON.parse(raw) as unknown) : null;
      if (!isMap(v as Json)) return {};
      const out: Record<string, Stored> = {};
      for (const [k, e] of Object.entries(v as Record<string, unknown>)) if (isMap(e as Json) && typeof (e as Stored).w === "number" && typeof (e as Stored).t === "number") out[k] = e as Stored;
      return out;
    } catch {
      return {};
    }
  }
  private write(all: Record<string, Stored>) {
    try {
      const keys = Object.keys(all);
      if (keys.length > MAX_REMEMBERED) for (const k of keys.sort((a, b) => all[a]!.t - all[b]!.t).slice(0, keys.length - MAX_REMEMBERED)) delete all[k];
      this.storage()?.setItem(STORE, JSON.stringify(all));
    } catch {
      /* private window, quota, blocked: widths aren't remembered */
    }
  }
  get(key: string): number | undefined {
    const w = this.read()[key]?.w;
    return typeof w === "number" && Number.isFinite(w) && w >= 20 && w <= MAX_WIDTH ? w : undefined;
  }
  set(key: string, w: number) {
    const all = this.read();
    all[key] = { w, t: this.now() };
    this.write(all);
  }
  delete(key: string) {
    const all = this.read();
    delete all[key];
    this.write(all);
  }
  /** on sign-out */
  clear() {
    try {
      this.storage()?.removeItem(STORE);
    } catch {
      /* nothing to clear */
    }
  }
}
export const widthStore = new WidthStore();

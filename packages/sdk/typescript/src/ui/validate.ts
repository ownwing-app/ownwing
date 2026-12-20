// Checks a screen document (packages/contracts/ui/README.md § Validating): the JSON Schema
// (packages/contracts/ui/schema.json, a copy beside this file), then what a schema can't say: every
// expression parses, ids are unique, interactive blocks have a label, sources named exist, limits.
// The schema part is a small JSON Schema 2020-12 interpreter for the keywords schema.json uses, so
// the SDK stays dependency-free and runs in a browser.
import schemaJson from "./schema.json" with { type: "json" };
import { parse, ParseError } from "./expr.js";
import { richTextProblems } from "./richtext-limits.js";
import { parseShortcut } from "./shortcut.js";
import { pathProblem } from "./pathdata.js";

export interface Problem {
  /** JSON Pointer to the value, e.g. /body/children/0/text */
  path: string;
  message: string;
}

export interface Validation {
  ok: boolean;
  errors: Problem[];
  /** worth fixing, never fatal: a renderer draws the screen anyway */
  warnings: Problem[];
}

export const DOCUMENT_LIMITS = {
  /** bytes of the document's JSON */
  bytes: 512 * 1024,
  /** blocks in one document */
  blocks: 5000,
  /** blocks inside blocks */
  depth: 48,
};

/** The roots an expression may read (README § Context); `repeat` adds its own names. */
export const ROOTS = ["state", "data", "status", "params", "env", "form", "value", "event", "result", "box", "item", "index", "rows"];

type Schema = Record<string, unknown> | boolean;
const SCHEMA = schemaJson as unknown as Record<string, unknown>;
export const schema = SCHEMA;

// --- JSON Schema (the subset schema.json uses) ----------------------------------------------------

const regexes = new Map<string, RegExp>();
function re(p: string): RegExp {
  let r = regexes.get(p);
  if (!r) {
    r = new RegExp(p, "u");
    regexes.set(p, r);
  }
  return r;
}

function resolveRef(ref: string): Schema {
  if (!ref.startsWith("#/")) throw new Error(`only local $ref: ${ref}`);
  let at: unknown = SCHEMA;
  for (const part of ref.slice(2).split("/")) at = (at as Record<string, unknown>)[part.replace(/~1/g, "/").replace(/~0/g, "~")];
  return at as Schema;
}

function jsonType(v: unknown): string {
  if (v === null) return "null";
  if (Array.isArray(v)) return "array";
  if (typeof v === "number") return Number.isInteger(v) ? "integer" : "number";
  return typeof v;
}

function deepEqual(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** Errors of `v` against `s`, with the most specific (deepest) first. */
function check(s: Schema, v: unknown, path: string, out: Problem[]): void {
  if (s === true) return;
  if (s === false) {
    out.push({ path, message: "isn't allowed here" });
    return;
  }
  if (typeof s.$ref === "string") check(resolveRef(s.$ref), v, path, out);
  const t = jsonType(v);
  if (s.type !== undefined) {
    const types = Array.isArray(s.type) ? (s.type as string[]) : [s.type as string];
    if (!types.some((x) => x === t || (x === "number" && t === "integer"))) {
      out.push({ path, message: `is a ${t}, not a ${types.join(" or ")}` });
      return;
    }
  }
  if ("const" in s && !deepEqual(s.const, v)) out.push({ path, message: `must be ${JSON.stringify(s.const)}` });
  if (Array.isArray(s.enum) && !s.enum.some((e) => deepEqual(e, v))) {
    const near = typeof v === "string" ? didYouMean(v, s.enum.filter((e): e is string => typeof e === "string")) : "";
    out.push({ path, message: `must be one of ${s.enum.slice(0, 40).map((e) => JSON.stringify(e)).join(", ")}${s.enum.length > 40 ? ", …" : ""}${near}` });
  }
  if (typeof v === "string") {
    const n = [...v].length;
    if (typeof s.minLength === "number" && n < s.minLength) out.push({ path, message: `is shorter than ${s.minLength}` });
    if (typeof s.maxLength === "number" && n > s.maxLength) out.push({ path, message: `is longer than ${s.maxLength}` });
    if (typeof s.pattern === "string" && !re(s.pattern).test(v)) out.push({ path, message: `doesn't match ${s.pattern}` });
  }
  if (typeof v === "number") {
    if (typeof s.minimum === "number" && v < s.minimum) out.push({ path, message: `is below ${s.minimum}` });
    if (typeof s.maximum === "number" && v > s.maximum) out.push({ path, message: `is above ${s.maximum}` });
    if (typeof s.exclusiveMinimum === "number" && v <= s.exclusiveMinimum) out.push({ path, message: `must be above ${s.exclusiveMinimum}` });
  }
  if (Array.isArray(v)) {
    if (typeof s.minItems === "number" && v.length < s.minItems) out.push({ path, message: `has fewer than ${s.minItems} items` });
    if (typeof s.maxItems === "number" && v.length > s.maxItems) out.push({ path, message: `has more than ${s.maxItems} items` });
    if (s.uniqueItems === true && new Set(v.map((x) => JSON.stringify(x))).size !== v.length) out.push({ path, message: "has an item twice" });
    if (s.items !== undefined) v.forEach((x, i) => check(s.items as Schema, x, `${path}/${i}`, out));
  }
  if (t === "object") {
    const o = v as Record<string, unknown>;
    const keys = Object.keys(o);
    if (typeof s.minProperties === "number" && keys.length < s.minProperties) out.push({ path, message: `has fewer than ${s.minProperties} keys` });
    if (typeof s.maxProperties === "number" && keys.length > s.maxProperties) out.push({ path, message: `has more than ${s.maxProperties} keys` });
    for (const r of (s.required as string[] | undefined) ?? []) if (!(r in o)) out.push({ path, message: `needs ${r}` });
    const props = (s.properties as Record<string, Schema> | undefined) ?? {};
    for (const k of keys) {
      const p = `${path}/${k.replace(/~/g, "~0").replace(/\//g, "~1")}`;
      if (s.propertyNames !== undefined) check(s.propertyNames as Schema, k, p, out);
      if (k in props) check(props[k]!, o[k], p, out);
      else if (s.additionalProperties !== undefined) {
        if (s.additionalProperties === false) out.push({ path: p, message: `isn't a property here${didYouMean(k, Object.keys(props))}` });
        else check(s.additionalProperties as Schema, o[k], p, out);
      }
    }
  }
  if (Array.isArray(s.allOf)) for (const sub of s.allOf as Schema[]) check(sub, v, path, out);
  if (Array.isArray(s.anyOf)) {
    const tries = (s.anyOf as Schema[]).map((sub) => {
      const e: Problem[] = [];
      check(sub, v, path, e);
      return e;
    });
    if (!tries.some((e) => e.length === 0)) {
      // the one alternative of the value's own type says what is wrong with it (a number out of range, a missing property)
      const own = typeof v !== "number" && !(v && typeof v === "object") ? [] : tries.filter((e) => e.length > 0 && !e.some((p) => p.path === path && /^(is an? [a-z]+, not |must be one of)/.test(p.message)));
      if (own.length === 1) {
        out.push(...own[0]!);
        return;
      }
      // the alternative that got furthest says the most
      const best = tries.reduce((a, b) => (depthOf(b) > depthOf(a) ? b : a));
      out.push(...(depthOf(best) > path.length ? best : [{ path, message: describeAnyOf(s.anyOf as Schema[], v) }]));
    }
  }
  if (s.if !== undefined) {
    const e: Problem[] = [];
    check(s.if as Schema, v, path, e);
    if (e.length === 0 && s.then !== undefined) check(s.then as Schema, v, path, out);
    else if (e.length > 0 && s.else !== undefined) check(s.else as Schema, v, path, out);
  }
}

/** ` (did you mean x?)` when `word` is a near miss of one of `known`. */
function didYouMean(word: string, known: string[]): string {
  let best = "";
  let bestD = 3;
  for (const k of known) {
    const d = distance(word.toLowerCase(), k.toLowerCase());
    if (d < bestD) {
      bestD = d;
      best = k;
    }
  }
  return best && best !== word ? ` (did you mean ${best}?)` : "";
}

function distance(a: string, b: string): number {
  if (Math.abs(a.length - b.length) > 2) return 99;
  let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const cur = [i];
    for (let j = 1; j <= b.length; j++) cur[j] = Math.min(prev[j]! + 1, cur[j - 1]! + 1, prev[j - 1]! + (a[i - 1] === b[j - 1] ? 0 : 1));
    prev = cur;
  }
  return prev[b.length]!;
}

function depthOf(e: Problem[]): number {
  return Math.max(0, ...e.map((p) => p.path.length));
}

function describeAnyOf(alts: Schema[], v: unknown): string {
  // an address is a string starting with / or an expression: say it as the pattern does
  alts = alts.flatMap((a) => (typeof a === "object" && a.$ref === "#/$defs/path" ? (resolveRef("#/$defs/path") as { anyOf: Schema[] }).anyOf : [a]));
  if (alts.every((a) => typeof a === "object" && Object.keys(a).join() === "required")) {
    return `needs ${alts.map((a) => ((a as { required: string[] }).required).join(" and ")).join(" or ")}`;
  }
  const words = alts.map((a) => {
    if (typeof a !== "object") return "something else";
    if (a.$ref === "#/$defs/expr") return "an expression (=…)";
    if (a.$ref) return String(a.$ref).split("/").pop()!;
    if (a.enum) return `one of ${(a.enum as unknown[]).map((e) => JSON.stringify(e)).join(", ")}`;
    if ("const" in a) return JSON.stringify(a.const);
    if (a.pattern) return `a ${a.type ?? "value"} matching ${a.pattern}`;
    return `a ${a.type ?? "value"}`;
  });
  const names = alts.flatMap((a) => (typeof a === "object" && Array.isArray(a.enum) ? (a.enum as unknown[]).filter((e): e is string => typeof e === "string") : []));
  return `${JSON.stringify(v)?.slice(0, 40)} isn't ${words.join(", or ")}${typeof v === "string" ? didYouMean(v, names) : ""}`;
}

// --- beyond the schema ----------------------------------------------------------------------------

const INTERACTIVE = ["onTap", "onLongPress", "onDrag"];
const TEXTUAL = new Set(["text", "button", "row", "field", "menuButton", "segmented", "detail", "empty", "tabs", "list", "settings", "section", "form", "vstack", "hstack", "zstack", "overlay", "absolute", "grid", "scroll", "repeat", "if", "switch", "timer", "table", "richtext", "document"]);

interface Walk {
  errors: Problem[];
  warnings: Problem[];
  ids: Map<string, string>;
  blocks: number;
  sources: Set<string>;
  state: Set<string>;
  /** revision 3: the photo fields (`<form id>.<name>` and bind paths), the state roots bound to a secret field, the `capture` actions, whether a text field is drawn */
  photoFields: Set<string>;
  secretBinds: Set<string>;
  captures: { field: string; path: string }[];
  textField: boolean;
  /** revision 5: where each scanner is */
  scanners: string[];
}

const TEXT_KINDS = new Set(["text", "multiline", "number", "email", "url", "phone", "secret", "tokens"]);

function expressionAt(w: Walk, src: string, path: string, names: string[]): void {
  try {
    const p = parse(src.slice(1));
    for (const n of p.names) if (!ROOTS.includes(n) && !names.includes(n)) w.warnings.push({ path, message: `reads ${n}, which nothing here names (${[...ROOTS, ...names].join(", ")})` });
  } catch (e) {
    const at = e instanceof ParseError ? ` at ${e.at + 1}` : "";
    w.errors.push({ path, message: `the expression doesn't parse${at}: ${(e as Error).message}` });
  }
}

/** Every string starting with "=" under `v`, checked; `names` are the repeat names in scope. */
function expressions(w: Walk, v: unknown, path: string, names: string[]): void {
  if (typeof v === "string") {
    if (v.startsWith("=")) expressionAt(w, v, path, names);
  } else if (Array.isArray(v)) v.forEach((x, i) => expressions(w, x, `${path}/${i}`, names));
  else if (v && typeof v === "object") for (const [k, x] of Object.entries(v)) expressions(w, x, `${path}/${k}`, names);
}

function actions(w: Walk, v: unknown, path: string): void {
  const list = Array.isArray(v) ? v : v ? [v] : [];
  list.forEach((a, i) => {
    if (!a || typeof a !== "object") return;
    const p = Array.isArray(v) ? `${path}/${i}` : path;
    const o = a as Record<string, unknown>;
    const named = (o.do === "more" ? [o.source] : o.do === "refresh" ? ((o.sources as unknown[]) ?? []) : o.do === "http" && Array.isArray(o.refresh) ? o.refresh : []) as unknown[];
    for (const s of named) if (typeof s === "string" && !w.sources.has(s)) w.errors.push({ path: p, message: `no data source named ${s}` });
    const keys = o.do === "set" ? [o.state, ...Object.keys((o.values as object) ?? {})] : o.do === "http" ? [o.busy] : [];
    for (const k of keys) if (typeof k === "string" && !w.state.has(k.split(".")[0]!)) w.warnings.push({ path: p, message: `sets ${k}, which the document's state doesn't declare` });
    if ((o.do === "http" || o.do === "download") && typeof o.progress === "string" && !w.state.has(o.progress.split(".")[0]!)) {
      w.warnings.push({ path: `${p}/progress`, message: `sets ${o.progress}, which the document's state doesn't declare (the progress path)` });
    }
    if (o.do === "allowNotifications" && path.startsWith("/onAppear")) {
      w.warnings.push({ path: p, message: "notifications-on-appear: allowNotifications asks for a permission, which browsers only allow from a tap or key and which a person should choose: run it from a button or a toggle" });
    }
    if (o.do === "capture" && typeof o.field === "string") w.captures.push({ field: o.field, path: `${p}/field` });
    if (o.do === "toast" && o.action && typeof o.action === "object") actions(w, (o.action as Record<string, unknown>).action, `${p}/action/action`);
    for (const k of ["then", "catch"]) if (o[k]) actions(w, o[k], `${p}/${k}`);
  });
}

function hasLabel(n: Record<string, unknown>): boolean {
  const a = n.a11y as Record<string, unknown> | undefined;
  return !!(a && (a.label || a.hidden === true)) || (n.type === "icon" && !!n.label) || TEXTUAL.has(String(n.type));
}

/** A gradient's stops go in order of `at` (the schema checks the rest). */
function fillChecks(w: Walk, v: unknown, path: string): void {
  const pat = v && typeof v === "object" ? (v as { pattern?: unknown }).pattern : undefined;
  if (pat && typeof pat === "object") {
    const { gap, width } = pat as { gap?: unknown; width?: unknown };
    const g = gap === undefined ? 6 : gap;
    if (typeof width === "number" && typeof g === "number" && width > g) w.errors.push({ path: `${path}/pattern/width`, message: `a pattern's width is at most its gap (${g})` });
  }
  const g = v && typeof v === "object" ? (v as { gradient?: { stops?: unknown } }).gradient : undefined;
  if (!g || !Array.isArray(g.stops)) return;
  let last = 0;
  g.stops.forEach((s, i) => {
    const at = (s as { at?: unknown } | null)?.at;
    if (typeof at !== "number") return;
    if (at < last) w.errors.push({ path: `${path}/gradient/stops/${i}/at`, message: "gradient stops go in order of at" });
    last = Math.max(last, at);
  });
}

function bound(w: Walk, v: unknown, path: string, what: string): void {
  if (typeof v === "string" && !w.state.has(v.split(".")[0]!)) w.warnings.push({ path, message: `${what} ${v}, which the document's state doesn't declare` });
}

/** What the revision 2 blocks need beyond their schema (README § 4.7–4.10). */
function newBlockChecks(w: Walk, o: Record<string, unknown>, path: string): void {
  switch (o.type) {
    case "timer":
      if ("since" in o && "until" in o) w.errors.push({ path, message: "a timer counts up from since or down to until, not both" });
      if (typeof o.size === "number" && !(o.size >= 8 && o.size <= 400)) w.errors.push({ path: `${path}/size`, message: "a timer's size is 8 to 400 points" });
      if (o.ring && typeof o.ring === "object") {
        const width = (o.ring as { width?: unknown }).width;
        if (typeof width === "number" && !(width >= 1 && width <= 40)) w.errors.push({ path: `${path}/ring/width`, message: "a ring's width is 1 to 40 points" });
      }
      break;
    case "document":
      for (const k of ["onTap", "onLongPress", "onDrag", "onPinch"]) if (k in o) w.warnings.push({ path: `${path}/${k}`, message: "a document viewer handles its own gestures: this is ignored" });
      bound(w, o.page, `${path}/page`, "binds");
      break;
    case "table": {
      const cols = Array.isArray(o.columns) ? (o.columns as Record<string, unknown>[]) : [];
      const ids = new Set<string>();
      cols.forEach((c, i) => {
        if (!c || typeof c !== "object") return;
        if (typeof c.id === "string") {
          if (ids.has(c.id)) w.errors.push({ path: `${path}/columns/${i}/id`, message: `the column id ${c.id} is used twice` });
          ids.add(c.id);
        }
        if (c.format === "currency" && c.currency === undefined) w.errors.push({ path: `${path}/columns/${i}`, message: "a currency column needs currency (an ISO 4217 code, or an expression)" });
        if (c.currency !== undefined && c.format !== "currency") w.errors.push({ path: `${path}/columns/${i}/currency`, message: "currency goes with format currency" });
        if (c.dateStyle !== undefined && c.format !== "date" && c.format !== "datetime") w.errors.push({ path: `${path}/columns/${i}/dateStyle`, message: "dateStyle goes with format date or datetime" });
        if (c.durationFormat !== undefined && c.format !== "duration") w.errors.push({ path: `${path}/columns/${i}/durationFormat`, message: "durationFormat goes with format duration" });
        if (c.sortValue !== undefined && c.sortable !== true) w.warnings.push({ path: `${path}/columns/${i}/sortValue`, message: "sortValue does nothing unless the column is sortable" });
      });
      const footer = o.footer as { cells?: Record<string, unknown> } | undefined;
      for (const k of Object.keys(footer?.cells ?? {})) if (!ids.has(k)) w.errors.push({ path: `${path}/footer/cells/${k}`, message: `no column with the id ${k}` });
      const mode = o.selection ?? "none";
      if (mode !== "none" && o.onRowTap !== undefined) w.errors.push({ path: `${path}/onRowTap`, message: "a table with a selection uses a tap to select: open a row from rowActions instead" });
      if (mode !== "none" && o.selected === undefined) w.errors.push({ path, message: "a selection needs selected (the state path that holds the chosen keys)" });
      if (mode === "none" && o.selected !== undefined) w.warnings.push({ path: `${path}/selected`, message: "selected does nothing without a selection" });
      if (o.id === undefined && o.resizable !== false) w.warnings.push({ path, message: "give the table an id so the column widths people choose are remembered" });
      bound(w, o.sort, `${path}/sort`, "binds");
      bound(w, o.selected, `${path}/selected`, "binds");
      break;
    }
    case "chart": {
      if (o.kind === "gauge" || o.kind === "donut" || o.compact === true) {
        if (!(o.a11y as Record<string, unknown> | undefined)?.label) w.warnings.push({ path, message: `a ${o.kind === "gauge" || o.kind === "donut" ? o.kind : "compact chart"} needs a11y.label (what it shows)` });
      }
      if (o.kind === "gauge") {
        const lo = typeof o.min === "number" ? o.min : o.min === undefined ? 0 : null;
        const hi = typeof o.max === "number" ? o.max : o.max === undefined ? 1 : null;
        if (lo !== null && hi !== null && !(lo < hi)) w.errors.push({ path, message: "a gauge's min is below its max" });
      }
      break;
    }
    case "path":
      if (typeof o.d === "string" && !o.d.startsWith("=")) {
        const why = pathProblem(o.d);
        if (why) w.errors.push({ path: `${path}/d`, message: `the path data ${why}` });
      }
      break;
    case "field": {
      if (o.kind === "secret" && "value" in o) w.warnings.push({ path: `${path}/value`, message: "a secret field's first value would travel in the screen document: leave it out" });
      if (o.kind === "picker") {
        if (o.options === undefined && o.optionsFrom === undefined) w.errors.push({ path, message: "a picker needs options or optionsFrom" });
        if (o.options !== undefined && o.optionsFrom !== undefined) w.errors.push({ path, message: "a picker takes options or optionsFrom, not both" });
      }
      const from = o.optionsFrom as { source?: unknown } | undefined;
      if (from && typeof from.source === "string" && !w.sources.has(from.source)) w.errors.push({ path: `${path}/optionsFrom/source`, message: `no data source named ${from.source}` });
      if (o.kind === "tokens" && o.suggestions !== undefined && o.optionsFrom !== undefined) w.errors.push({ path, message: "tokens take suggestions or optionsFrom, not both" });
      if (typeof o.search === "string") bound(w, o.search, `${path}/search`, "binds");
      break;
    }
    case "richtext":
      if (o.content && typeof o.content === "object") w.errors.push(...richTextProblems(o.content, `${path}/content`));
      break;
    case "scanner":
      w.scanners.push(path);
      bound(w, o.bind, `${path}/bind`, "binds");
      if (o.fallback === undefined) w.warnings.push({ path, message: "scanner-fallback: give the scanner a fallback (a text field for the code): an app before revision 5, or a device without a camera, draws it instead" });
      if (o.bind === undefined && o.onScan === undefined) w.warnings.push({ path, message: "a scanner without bind or onScan reads codes nobody gets" });
      break;
    default:
  }
}

function walkNode(w: Walk, n: unknown, path: string, names: string[], depth: number, form?: string): void {
  if (!n || typeof n !== "object" || Array.isArray(n)) return;
  const o = n as Record<string, unknown>;
  w.blocks++;
  if (depth > DOCUMENT_LIMITS.depth) {
    w.errors.push({ path, message: `blocks nested deeper than ${DOCUMENT_LIMITS.depth}` });
    return;
  }
  if (typeof o.id === "string") {
    const seen = w.ids.get(o.id);
    if (seen && !names.length) w.errors.push({ path, message: `the id ${o.id} is also at ${seen}` });
    else w.ids.set(o.id, path);
  }
  // accessibility: what a screen reader says (README § Accessibility)
  if (o.type === "image" && !o.alt && o.decorative !== true) w.errors.push({ path, message: "an image needs alt (or decorative: true)" });
  if (o.type === "button" && o.iconOnly && !o.icon) w.errors.push({ path, message: "iconOnly needs an icon" });
  if (INTERACTIVE.some((k) => k in o) && !hasLabel(o)) w.errors.push({ path, message: "something people can tap or drag needs a11y.label" });
  if (o.type === "chart" && !(o.a11y as Record<string, unknown> | undefined)?.label) w.warnings.push({ path, message: "a chart reads better with a11y.label (what it shows)" });
  if (o.type === "repeat" && typeof o.key === "string" && o.key.startsWith("=")) {
    try {
      const reads = parse(o.key.slice(1)).names;
      if (!reads.includes(String(o.as ?? "item")) && !reads.includes(String(o.indexAs ?? "index"))) {
        w.warnings.push({ path: `${path}/key`, message: `doesn't read ${String(o.as ?? "item")}, so every item gets the same key and all but the first are dropped` });
      }
    } catch {
      // reported with the other expressions
    }
  }
  newBlockChecks(w, o, path);
  if (o.type === "field") {
    if (typeof o.kind === "string" && TEXT_KINDS.has(o.kind)) w.textField = true;
    if (o.kind === "photo") {
      if (typeof o.name === "string" && form) w.photoFields.add(`${form}.${o.name}`);
      if (typeof o.bind === "string") w.photoFields.add(o.bind);
    }
    if (o.kind === "secret" && typeof o.bind === "string") w.secretBinds.add(o.bind.split(".")[0]!);
  }
  const here = o.type === "form" && typeof o.id === "string" ? o.id : form;
  fillChecks(w, o.color, `${path}/color`);
  fillChecks(w, o.background, `${path}/background`);
  fillChecks(w, o.fill, `${path}/fill`);
  if (Array.isArray(o.colors)) o.colors.forEach((c, i) => fillChecks(w, c, `${path}/colors/${i}`));
  const inner = o.type === "repeat" ? [...names, String(o.as ?? "item"), String(o.indexAs ?? "index")] : names;
  for (const [k, v] of Object.entries(o)) {
    const p = `${path}/${k}`;
    // rich text is literal data: nothing in it is an expression
    if (k === "content" && o.type === "richtext" && v && typeof v === "object") continue;
    if (k === "children" && Array.isArray(v)) v.forEach((c, i) => walkNode(w, c, `${p}/${i}`, inner, depth + 1, here));
    else if (["template", "then", "else", "default", "body", "content", "trailing", "leading", "fallback", "empty", "compact"].includes(k) && v && typeof v === "object" && !Array.isArray(v) && "type" in (v as object)) {
      walkNode(w, v, p, k === "template" ? inner : names, depth + 1, here);
    } else if (k === "cases" && v && typeof v === "object") for (const [c, x] of Object.entries(v)) walkNode(w, x, `${p}/${c}`, names, depth + 1, here);
    else if (k === "tabs" && Array.isArray(v)) v.forEach((t, i) => walkNode(w, (t as Record<string, unknown>)?.body, `${p}/${i}/body`, names, depth + 1, here));
    else {
      expressions(w, v, p, k === "items" ? names : inner);
      if (["onTap", "onLongPress", "onRefresh", "onEnd", "onChange", "onDismiss", "action", "onPin", "onRowTap", "onScan"].includes(k)) actions(w, v, p);
      if ((k === "onDrag" || k === "onPinch") && v && typeof v === "object") for (const [x, a] of Object.entries(v)) actions(w, a, `${p}/${x}`);
    }
  }
}

/** Every `shortcut` string of a document (toolbar items, menu items, buttons) and each `shortcuts[].keys`, with where it is. */
function shortcutsOf(v: unknown, path: string, out: { keys: string; path: string }[]): void {
  if (Array.isArray(v)) v.forEach((x, i) => shortcutsOf(x, `${path}/${i}`, out));
  else if (v && typeof v === "object") {
    for (const [k, x] of Object.entries(v)) {
      if (k === "shortcut" && typeof x === "string") out.push({ keys: x, path: `${path}/${k}` });
      else if (k === "shortcuts" && path === "" && Array.isArray(x)) x.forEach((s, i) => typeof (s as { keys?: unknown })?.keys === "string" && out.push({ keys: (s as { keys: string }).keys, path: `/shortcuts/${i}/keys` }));
      else shortcutsOf(x, `${path}/${k.replace(/~/g, "~0").replace(/\//g, "~1")}`, out);
    }
  }
}

export interface ValidateOptions {
  /** the document is an accessory (README § 2.1): only version, state, data, events, onAppear, cache and body */
  accessory?: boolean;
}

/** Validates a screen document: the schema, then the rest of README § Validating. */
export function validateDocument(doc: unknown, opts: ValidateOptions = {}): Validation {
  const errors: Problem[] = [];
  const warnings: Problem[] = [];
  const text = JSON.stringify(doc) ?? "";
  if (new TextEncoder().encode(text).length > DOCUMENT_LIMITS.bytes) errors.push({ path: "", message: `larger than ${DOCUMENT_LIMITS.bytes} bytes` });
  if (doc && typeof doc === "object" && typeof (doc as { version?: unknown }).version === "number" && (doc as { version: number }).version > 1) {
    errors.push({ path: "/version", message: "a newer version than this validator knows (1)" });
    return { ok: false, errors, warnings };
  }
  check(opts.accessory ? resolveRef("#/$defs/accessory") : SCHEMA, doc, "", errors);
  if (doc && typeof doc === "object" && !Array.isArray(doc)) {
    const d = doc as Record<string, unknown>;
    const w: Walk = { errors, warnings, ids: new Map(), blocks: 0, sources: new Set(Object.keys((d.data as object) ?? {})), state: new Set(Object.keys((d.state as object) ?? {})), photoFields: new Set(), secretBinds: new Set(), captures: [], textField: false, scanners: [] };
    for (const k of ["title", "subtitle", "state", "data", "events", "search", "toolbar", "onAppear", "accent"]) if (d[k] !== undefined) expressions(w, d[k], `/${k}`, []);
    if (d.onAppear) actions(w, d.onAppear, "/onAppear");
    for (const [i, t] of ((d.toolbar as unknown[]) ?? []).entries()) actions(w, (t as Record<string, unknown>)?.action, `/toolbar/${i}/action`);
    if (d.search && typeof d.search === "object") {
      const b = (d.search as Record<string, unknown>).bind;
      if (typeof b === "string" && !w.state.has(b.split(".")[0]!)) warnings.push({ path: "/search/bind", message: `binds ${b}, which the document's state doesn't declare` });
    }
    for (const [i, sc] of (Array.isArray(d.shortcuts) ? d.shortcuts : []).entries()) {
      expressions(w, (sc as Record<string, unknown>)?.if, `/shortcuts/${i}/if`, []);
      actions(w, (sc as Record<string, unknown>)?.action, `/shortcuts/${i}/action`);
    }
    walkNode(w, d.body, "/body", [], 1);
    // revision 4: ambient screens
    if (d.ambient && typeof d.ambient === "object") {
      expressions(w, d.ambient, "/ambient", []);
      const dim = (d.ambient as { dim?: unknown }).dim;
      if (typeof dim === "number" && dim !== 0 && !(dim >= 10 && dim <= 3600)) errors.push({ path: "/ambient/dim", message: "dim is 0 (never) or 10 to 3600 seconds" });
    }
    // revision 3: persisted state, capture targets, shortcuts
    if (d.persist && typeof d.persist === "object") {
      for (const k of Object.keys(d.persist)) {
        if (!w.state.has(k.split(".")[0]!)) errors.push({ path: `/persist/${k}`, message: `persists ${k}, which the document's state doesn't declare` });
        else if (w.secretBinds.has(k.split(".")[0]!)) errors.push({ path: `/persist/${k}`, message: `${k} is bound to a secret field: a secret is never persisted` });
      }
    }
    // revision 5: one camera at a time
    if (w.scanners.length > 1) for (const at of w.scanners.slice(1)) warnings.push({ path: at, message: `a screen runs one camera: only one scanner shows at a time (the first is at ${w.scanners[0]})` });
    for (const c of w.captures) if (!w.photoFields.has(c.field)) errors.push({ path: c.path, message: `${c.field} names no photo field of this document (<form id>.<name>, or the field's bind)` });
    const keys: { keys: string; path: string }[] = [];
    shortcutsOf(d, "", keys);
    const seenKeys = new Map<string, string>();
    for (const sc of keys) {
      const r = parseShortcut(sc.keys);
      if (!r.ok) {
        errors.push({ path: sc.path, message: `the shortcut ${JSON.stringify(sc.keys)} is refused: ${r.message}` });
        continue;
      }
      const prev = seenKeys.get(r.canonical);
      if (prev) errors.push({ path: sc.path, message: `the shortcut ${r.canonical} is also at ${prev}` });
      else seenKeys.set(r.canonical, sc.path);
      if (r.bare && (d.search || w.textField)) warnings.push({ path: sc.path, message: `${r.canonical} is a single key: it never fires while a text field has focus, and this screen has one` });
    }
    if (w.blocks > DOCUMENT_LIMITS.blocks) errors.push({ path: "/body", message: `more than ${DOCUMENT_LIMITS.blocks} blocks` });
  }
  // one problem per place: the schema's alternatives can say the same thing twice
  const seen = new Set<string>();
  const unique = errors.filter((e) => {
    const k = e.path + "\n" + e.message;
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  });
  return { ok: unique.length === 0, errors: unique, warnings };
}

/** Validates an accessory document (README § 2.1): the same checks, and only the keys an accessory may have. */
export function validateAccessory(doc: unknown): Validation {
  return validateDocument(doc, { accessory: true });
}

/** Same as `validateDocument`: the name authors reach for. */
export const validate = validateDocument;

/** One problem per line, readable: `error /body/children/0/text: needs text`. Warnings after the errors. */
export function formatProblems(v: Validation): string {
  const line = (kind: string, p: Problem) => `${kind} ${p.path || "/"}: ${p.message}`;
  return [...v.errors.map((p) => line("error", p)), ...v.warnings.map((p) => line("warning", p))].join("\n");
}

/** Thrown by `assertValid`: `message` lists every problem, `validation` has them as data. */
export class ScreenInvalid extends Error {
  constructor(readonly validation: Validation) {
    super(`the screen document is invalid:\n${formatProblems(validation)}`);
    this.name = "ScreenInvalid";
  }
}

/** `assertValid` for an accessory document. */
export function assertValidAccessory<T>(doc: T): T {
  const v = validateAccessory(doc);
  if (!v.ok) throw new ScreenInvalid(v);
  return doc;
}

/** Throws `ScreenInvalid` when the document has errors (warnings don't throw); returns the document, typed. */
export function assertValid<T>(doc: T): T {
  const v = validateDocument(doc);
  if (!v.ok) throw new ScreenInvalid(v);
  return doc;
}

// --- the live document (README § 2.2, revision 4) ----------------------------------------------------------

/** The live document's limits (README § 2.2). */
export const LIVE_LIMITS = {
  /** bytes of the activity's JSON (the Live Activity's budget) */
  activityBytes: 4096,
  actions: 3,
  alerts: 16,
  title: 80,
  subtitle: 120,
  label: 80,
  body: 240,
};
const LIVE_ID = /^[A-Za-z][A-Za-z0-9_-]{0,63}$/;
const ALERT_ID = /^[A-Za-z0-9_.:-]{1,64}$/;
const HEX6 = /^#[0-9A-Fa-f]{6}$/;
const ICON_NAMES = new Set((SCHEMA.$defs as Record<string, { anyOf: { enum?: string[] }[] }>).icon!.anyOf[0]!.enum ?? []);
const isObj = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v);
const isNum = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

/** Validates a live document (README § 2.2). It is plain data: a string that starts with "=" is text, not an expression. */
export function validateLive(doc: unknown): Validation {
  const errors: Problem[] = [];
  const warnings: Problem[] = [];
  const bad = (path: string, message: string) => errors.push({ path, message });
  const keys = (o: Record<string, unknown>, path: string, known: string[]) => {
    for (const k of Object.keys(o)) if (!known.includes(k)) bad(`${path}/${k}`, `no property ${k} here`);
  };
  const text = (v: unknown, path: string, max: number, required = false) => {
    if (v === undefined) return required && bad(path, "is required");
    if (typeof v !== "string") return bad(path, "isn't text");
    if ([...v].length > max) bad(path, `is longer than ${max} characters`);
  };
  const path = (v: unknown, at: string) => {
    if (v === undefined) return bad(at, "needs a path starting with /");
    if (typeof v !== "string" || !/^\/[^\s]*$/.test(v) || v.length > 2000) bad(at, `${JSON.stringify(v)?.slice(0, 40)} isn't a path starting with /`);
  };
  const icon = (v: unknown, at: string) => {
    if (v !== undefined && !(typeof v === "string" && ICON_NAMES.has(v))) bad(at, `${JSON.stringify(v)?.slice(0, 40)} isn't an icon of packages/contracts/ui/icons.json`);
  };
  if (!isObj(doc)) {
    bad("", "a live document is an object");
    return { ok: false, errors, warnings };
  }
  if (typeof doc.version === "number" && doc.version > 1) {
    bad("/version", "a newer version than this validator knows (1)");
    return { ok: false, errors, warnings };
  }
  if (doc.version !== 1) bad("/version", "version is 1");
  keys(doc, "", ["$schema", "version", "activity", "alerts", "refreshAt"]);
  if (doc.refreshAt !== undefined && !isNum(doc.refreshAt)) bad("/refreshAt", "isn't a number (epoch milliseconds)");
  let controls = false;
  const a = doc.activity;
  if (a !== undefined && a !== null) {
    if (!isObj(a)) bad("/activity", "is an object, or null when nothing runs");
    else {
      keys(a, "/activity", ["id", "title", "subtitle", "icon", "color", "timer", "actions", "open", "sound", "volume"]);
      if (typeof a.id !== "string" || !LIVE_ID.test(a.id)) bad("/activity/id", "is required: a name of letters, digits, _ and -, starting with a letter, at most 64");
      text(a.title, "/activity/title", LIVE_LIMITS.title, true);
      text(a.subtitle, "/activity/subtitle", LIVE_LIMITS.subtitle);
      icon(a.icon, "/activity/icon");
      if (a.color !== undefined && !(typeof a.color === "string" && HEX6.test(a.color))) bad("/activity/color", "isn't a #RRGGBB colour");
      if (a.open !== undefined) path(a.open, "/activity/open");
      if (a.sound !== undefined && a.sound !== null && !["white", "pink", "brown", "tick"].includes(a.sound as string)) bad("/activity/sound", "is white, pink, brown, tick or null");
      if (a.volume !== undefined && !(isNum(a.volume) && a.volume >= 0 && a.volume <= 1)) bad("/activity/volume", "is a number from 0 to 1");
      if (a.timer !== undefined) {
        const t = a.timer;
        if (!isObj(t)) bad("/activity/timer", "is an object {since | until, running, base, total}");
        else {
          keys(t, "/activity/timer", ["since", "until", "running", "base", "total"]);
          if (("since" in t) === ("until" in t)) bad("/activity/timer", "has exactly one of since (count up) and until (countdown)");
          for (const k of ["since", "until", "base", "total"]) if (t[k] !== undefined && !isNum(t[k])) bad(`/activity/timer/${k}`, "isn't a number (epoch milliseconds, or milliseconds for base and total)");
          if (t.running !== undefined && typeof t.running !== "boolean") bad("/activity/timer/running", "isn't true or false");
        }
      }
      if (a.actions !== undefined) {
        if (!Array.isArray(a.actions)) bad("/activity/actions", "is a list");
        else {
          if (a.actions.length > LIVE_LIMITS.actions) bad("/activity/actions", `has more than ${LIVE_LIMITS.actions} controls`);
          controls = a.actions.length > 0;
          const ids = new Set<string>();
          a.actions.forEach((c, i) => {
            const at = `/activity/actions/${i}`;
            if (!isObj(c)) return bad(at, "is an object {id, label, path}");
            keys(c, at, ["id", "label", "icon", "path", "method", "body"]);
            if (typeof c.id !== "string" || !LIVE_ID.test(c.id)) bad(`${at}/id`, "is required: a name of letters, digits, _ and -");
            else if (ids.has(c.id)) bad(`${at}/id`, `the control id ${c.id} is used twice`);
            else ids.add(c.id);
            if (typeof c.label !== "string" || c.label === "") bad(`${at}/label`, "needs a label: the control's text, spoken by screen readers");
            else text(c.label, `${at}/label`, LIVE_LIMITS.label);
            icon(c.icon, `${at}/icon`);
            path(c.path, `${at}/path`);
            if (c.method !== undefined && !["POST", "PUT", "PATCH", "DELETE"].includes(c.method as string)) bad(`${at}/method`, "is POST, PUT, PATCH or DELETE");
          });
        }
      }
      if (new TextEncoder().encode(JSON.stringify(a)).length > LIVE_LIMITS.activityBytes) bad("/activity", `larger than ${LIVE_LIMITS.activityBytes} bytes of JSON`);
    }
  }
  if (doc.alerts !== undefined) {
    if (!Array.isArray(doc.alerts)) bad("/alerts", "is a list");
    else {
      if (doc.alerts.length > LIVE_LIMITS.alerts) bad("/alerts", `has more than ${LIVE_LIMITS.alerts} alerts`);
      const ids = new Set<string>();
      doc.alerts.forEach((al, i) => {
        const at = `/alerts/${i}`;
        if (!isObj(al)) return bad(at, "is an object {id, at, title}");
        keys(al, at, ["id", "at", "title", "body", "sound", "actions"]);
        if (typeof al.id !== "string" || !ALERT_ID.test(al.id)) bad(`${at}/id`, "is required: letters, digits and _ . : -, at most 64");
        else if (ids.has(al.id)) bad(`${at}/id`, `the alert id ${al.id} is used twice`);
        else ids.add(al.id);
        if (!isNum(al.at)) bad(`${at}/at`, "is required: a number (epoch milliseconds)");
        text(al.title, `${at}/title`, LIVE_LIMITS.title, true);
        text(al.body, `${at}/body`, LIVE_LIMITS.body);
        for (const k of ["sound", "actions"]) if (al[k] !== undefined && typeof al[k] !== "boolean") bad(`${at}/${k}`, "isn't true or false");
        if (al.actions === true && !controls) warnings.push({ path: `${at}/actions`, message: "asks for the activity's controls, and the activity has none" });
      });
    }
  }
  return { ok: errors.length === 0, errors, warnings };
}

/** Throws `ScreenInvalid` when the live document has errors; returns it, typed. */
export function assertValidLive<T>(doc: T): T {
  const v = validateLive(doc);
  if (!v.ok) throw new ScreenInvalid(v);
  return doc;
}

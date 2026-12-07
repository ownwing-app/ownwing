// The adaptive UI's expression language (packages/contracts/ui/README.md § Expressions): a closed,
// side-effect-free language over JSON values. Parse once, evaluate many times; every runtime error
// gives null and a warning, never an exception. Held equal to the Swift and Kotlin evaluators by
// packages/contracts/ui/vectors.json.
import { formatDateStyle, formatDurationMs, formatNumberOpts, formatRelativeTo } from "./format.js";
import * as D from "./dates.js";

export type Json = null | boolean | number | string | Json[] | { [k: string]: Json };

/** What a runtime error is: the warning's code (the vectors name them). */
export type WarningCode = "parse" | "name" | "type" | "math" | "range" | "date" | "budget";

export interface Warning {
  code: WarningCode;
  message: string;
}

/** The person and device an expression runs for (packages/contracts/ui/README.md § Context). */
export interface Env {
  locale: string;
  timeZone: string;
  /** The current instant, fixed for one evaluation pass (a frame), so a screen agrees with itself. */
  now: string;
  /** ISO weekday the person's week starts on: 1 Monday … 7 Sunday. */
  firstWeekday?: number;
  /** The device's 12/24-hour choice when it overrides the locale's; absent: the locale's. */
  hour12?: boolean | null;
  /** The locale's decimal separator, "." or "," (revision 3); parseNumber's default. */
  decimal?: string;
  /** Points the screen's body gets (README § 8.3, § 5.6); `height`, `orientation` and `notifications` are revision 4. */
  width?: number;
  height?: number;
  /** `landscape` when the width is greater than the height, else `portrait` (revision 4). */
  orientation?: "landscape" | "portrait";
  /** `granted`, `denied`, `default` (not asked yet) or `unsupported` (revision 4). */
  notifications?: "granted" | "denied" | "default" | "unsupported";
  [k: string]: Json | undefined;
}

export class ParseError extends Error {
  constructor(
    message: string,
    readonly at: number,
  ) {
    super(message);
  }
}

export const LIMITS = {
  /** characters in one expression's source */
  source: 4000,
  /** nesting of the parse tree */
  depth: 64,
  /** evaluation steps for one expression */
  budget: 10000,
  /** items a helper may build (range, days, repeat) */
  items: 10000,
  /** code points in a string a helper builds */
  string: 100000,
};

// --- lexer ------------------------------------------------------------------------------------

type Tok =
  | { t: "num"; v: number; at: number }
  | { t: "str"; v: string; at: number }
  | { t: "id"; v: string; at: number }
  | { t: "op"; v: string; at: number }
  | { t: "end"; at: number };

const OPS = ["=>", "==", "!=", "<=", ">=", "??", "&&", "||", "<", ">", "+", "-", "*", "/", "%", "(", ")", "[", "]", "{", "}", ",", ".", ":", "!"];

function lex(src: string): Tok[] {
  const out: Tok[] = [];
  let i = 0;
  while (i < src.length) {
    const c = src[i]!;
    if (c === " " || c === "\t" || c === "\n" || c === "\r") {
      i++;
      continue;
    }
    const at = i;
    if (c >= "0" && c <= "9") {
      const m = /^[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?/.exec(src.slice(i))!;
      if (/^[A-Za-z_]/.test(src.slice(i + m[0].length))) throw new ParseError("a number runs into a name", at);
      out.push({ t: "num", v: Number(m[0]), at });
      i += m[0].length;
      continue;
    }
    if (c === '"' || c === "'") {
      let s = "";
      i++;
      for (;;) {
        if (i >= src.length) throw new ParseError("a string isn't closed", at);
        const ch = src[i]!;
        if (ch === c) {
          i++;
          break;
        }
        if (ch === "\n") throw new ParseError("a string runs past the line", at);
        if (ch === "\\") {
          const e = src[i + 1];
          const simple: Record<string, string> = { "\\": "\\", "'": "'", '"': '"', n: "\n", t: "\t", r: "\r" };
          if (e !== undefined && e in simple) {
            s += simple[e];
            i += 2;
          } else if (e === "u" && /^[0-9A-Fa-f]{4}$/.test(src.slice(i + 2, i + 6))) {
            s += String.fromCharCode(parseInt(src.slice(i + 2, i + 6), 16));
            i += 6;
          } else throw new ParseError("an unknown escape", i);
          continue;
        }
        s += ch;
        i++;
      }
      out.push({ t: "str", v: s, at });
      continue;
    }
    if (/[A-Za-z_]/.test(c)) {
      const m = /^[A-Za-z_][A-Za-z0-9_]*/.exec(src.slice(i))!;
      out.push({ t: "id", v: m[0], at });
      i += m[0].length;
      continue;
    }
    const op = OPS.find((o) => src.startsWith(o, i));
    if (!op) throw new ParseError(`an unexpected ${JSON.stringify(c)}`, at);
    out.push({ t: "op", v: op, at });
    i += op.length;
  }
  out.push({ t: "end", at: src.length });
  return out;
}

// --- parser -----------------------------------------------------------------------------------

export type Node =
  | { k: "lit"; v: Json }
  | { k: "name"; n: string }
  | { k: "member"; o: Node; n: string }
  | { k: "index"; o: Node; i: Node }
  | { k: "call"; f: string; a: Node[] }
  | { k: "lambda"; p: string[]; b: Node }
  | { k: "list"; e: Node[] }
  | { k: "map"; e: [string, Node][] }
  | { k: "un"; op: "-" | "not"; x: Node }
  | { k: "bin"; op: string; l: Node; r: Node };

const KEYWORDS = new Set(["true", "false", "null", "and", "or", "not"]);

export interface Parsed {
  src: string;
  root: Node;
  /** the root names it reads (state, data, item, …), for the validator */
  names: string[];
}

const cache = new Map<string, Parsed>();

/** Parses one expression (its source without the leading "="). Throws ParseError. */
export function parse(src: string): Parsed {
  const hit = cache.get(src);
  if (hit) return hit;
  if (src.length > LIMITS.source) throw new ParseError(`longer than ${LIMITS.source} characters`, 0);
  const toks = lex(src);
  let p = 0;
  const names = new Set<string>();
  const scopes: string[][] = [];
  let depth = 0;
  const peek = () => toks[p]!;
  const isOp = (v: string) => {
    const t = peek();
    return t.t === "op" && t.v === v;
  };
  const isWord = (v: string) => {
    const t = peek();
    return t.t === "id" && t.v === v;
  };
  const expect = (v: string) => {
    if (!isOp(v)) throw new ParseError(`expected ${v}`, peek().at);
    p++;
  };
  const enter = () => {
    if (++depth > LIMITS.depth) throw new ParseError(`nested deeper than ${LIMITS.depth}`, peek().at);
  };

  function expression(): Node {
    enter();
    const n = coalesce();
    depth--;
    return n;
  }
  function coalesce(): Node {
    let l = or();
    while (isOp("??")) {
      p++;
      l = { k: "bin", op: "??", l, r: or() };
    }
    return l;
  }
  function or(): Node {
    let l = and();
    while (isWord("or") || isOp("||")) {
      p++;
      l = { k: "bin", op: "or", l, r: and() };
    }
    return l;
  }
  function and(): Node {
    let l = not();
    while (isWord("and") || isOp("&&")) {
      p++;
      l = { k: "bin", op: "and", l, r: not() };
    }
    return l;
  }
  function not(): Node {
    if (isWord("not") || isOp("!")) {
      p++;
      enter();
      const x = not();
      depth--;
      return { k: "un", op: "not", x };
    }
    return comparison();
  }
  function comparison(): Node {
    const l = additive();
    const t = peek();
    if (t.t === "op" && ["==", "!=", "<", "<=", ">", ">="].includes(t.v)) {
      p++;
      const r = additive();
      const u = peek();
      if (u.t === "op" && ["==", "!=", "<", "<=", ">", ">="].includes(u.v)) throw new ParseError("comparisons don't chain: use and", u.at);
      return { k: "bin", op: t.v, l, r };
    }
    return l;
  }
  function additive(): Node {
    let l = multiplicative();
    while (isOp("+") || isOp("-")) {
      const op = (peek() as { v: string }).v;
      p++;
      l = { k: "bin", op, l, r: multiplicative() };
    }
    return l;
  }
  function multiplicative(): Node {
    let l = unary();
    while (isOp("*") || isOp("/") || isOp("%")) {
      const op = (peek() as { v: string }).v;
      p++;
      l = { k: "bin", op, l, r: unary() };
    }
    return l;
  }
  function unary(): Node {
    if (isOp("-")) {
      p++;
      enter();
      const x = unary();
      depth--;
      if (x.k === "lit" && typeof x.v === "number") return { k: "lit", v: -x.v || 0 };
      return { k: "un", op: "-", x };
    }
    return postfix();
  }
  function postfix(): Node {
    let n = primary();
    for (;;) {
      if (isOp(".")) {
        p++;
        const t = peek();
        if (t.t !== "id") throw new ParseError("expected a name after .", t.at);
        p++;
        n = { k: "member", o: n, n: t.v };
      } else if (isOp("[")) {
        p++;
        const i = expression();
        expect("]");
        n = { k: "index", o: n, i };
      } else if (isOp("(")) {
        throw new ParseError("only a helper's name can be called", peek().at);
      } else return n;
    }
  }
  function lambdaAhead(): string[] | null {
    const t = peek();
    if (t.t === "id" && !KEYWORDS.has(t.v)) {
      const n = toks[p + 1]!;
      if (n.t === "op" && n.v === "=>") {
        p += 2;
        return [t.v];
      }
    }
    if (isOp("(")) {
      let q = p + 1;
      const params: string[] = [];
      for (;;) {
        const a = toks[q]!;
        if (a.t !== "id" || KEYWORDS.has(a.v)) return null;
        params.push(a.v);
        const b = toks[q + 1]!;
        if (b.t === "op" && b.v === ",") {
          q += 2;
          continue;
        }
        if (b.t === "op" && b.v === ")") {
          const c = toks[q + 2]!;
          if (c.t === "op" && c.v === "=>") {
            p = q + 3;
            return params;
          }
        }
        return null;
      }
    }
    return null;
  }
  function call(f: string, at: number): Node {
    const h = HELPERS[f];
    if (!h) throw new ParseError(`no helper named ${f}`, at);
    const args: Node[] = [];
    if (!isOp(")")) {
      for (;;) {
        const pos = args.length;
        const params = lambdaAhead();
        if (params) {
          if (!h.fn.includes(pos)) throw new ParseError(`${f} takes no function in place ${pos + 1}`, peek().at);
          if (params.length > 2) throw new ParseError("a function takes one or two names", peek().at);
          for (const n of params) if (!/^[a-z_][A-Za-z0-9_]*$/.test(n)) throw new ParseError("a function's names start with a small letter", peek().at);
          scopes.push(params);
          const b = expression();
          scopes.pop();
          args.push({ k: "lambda", p: params, b });
        } else {
          if (h.fn.includes(pos)) throw new ParseError(`${f} takes a function in place ${pos + 1} (x => …)`, peek().at);
          args.push(expression());
        }
        if (isOp(",")) {
          p++;
          continue;
        }
        break;
      }
    }
    expect(")");
    if (args.length < h.min || args.length > h.max) {
      throw new ParseError(`${f} takes ${h.min === h.max ? h.min : `${h.min} to ${h.max === Infinity ? "any number of" : h.max}`} values`, at);
    }
    return { k: "call", f, a: args };
  }
  function primary(): Node {
    const t = peek();
    if (t.t === "num") {
      p++;
      return { k: "lit", v: t.v };
    }
    if (t.t === "str") {
      p++;
      return { k: "lit", v: t.v };
    }
    if (t.t === "id") {
      p++;
      if (t.v === "true") return { k: "lit", v: true };
      if (t.v === "false") return { k: "lit", v: false };
      if (t.v === "null") return { k: "lit", v: null };
      if (KEYWORDS.has(t.v)) throw new ParseError(`${t.v} where a value goes`, t.at);
      if (isOp("(")) {
        p++;
        return call(t.v, t.at);
      }
      if (!scopes.some((s) => s.includes(t.v))) names.add(t.v);
      return { k: "name", n: t.v };
    }
    if (t.t === "op" && t.v === "(") {
      p++;
      const n = expression();
      expect(")");
      return n;
    }
    if (t.t === "op" && t.v === "[") {
      p++;
      const e: Node[] = [];
      while (!isOp("]")) {
        e.push(expression());
        if (!isOp(",")) break;
        p++;
      }
      expect("]");
      return { k: "list", e };
    }
    if (t.t === "op" && t.v === "{") {
      p++;
      const e: [string, Node][] = [];
      while (!isOp("}")) {
        const key = peek();
        if (key.t !== "id" && key.t !== "str") throw new ParseError("a key is a name or a string", key.at);
        p++;
        expect(":");
        if (e.some(([k]) => k === key.v)) throw new ParseError(`the key ${key.v} twice`, key.at);
        e.push([key.v, expression()]);
        if (!isOp(",")) break;
        p++;
      }
      expect("}");
      return { k: "map", e };
    }
    if (t.t === "end") throw new ParseError("the expression ends too soon", t.at);
    throw new ParseError(`an unexpected ${(t as { v: string }).v}`, t.at);
  }

  const root = expression();
  if (peek().t !== "end") throw new ParseError(`an unexpected ${(peek() as { v?: string }).v ?? "end"}`, peek().at);
  const parsed = { src, root, names: [...names] };
  if (cache.size > 5000) cache.clear();
  cache.set(src, parsed);
  return parsed;
}

// --- values -----------------------------------------------------------------------------------

export function typeOf(v: Json): "null" | "boolean" | "number" | "string" | "list" | "map" {
  if (v === null) return "null";
  if (Array.isArray(v)) return "list";
  const t = typeof v;
  if (t === "object") return "map";
  return t as "boolean" | "number" | "string";
}

export function truthy(v: Json): boolean {
  if (v === null || v === false || v === 0 || v === "") return false;
  if (Array.isArray(v)) return v.length > 0;
  if (typeof v === "object") return Object.keys(v).length > 0;
  return true;
}

export function equal(a: Json, b: Json): boolean {
  if (a === b) return true;
  if (typeof a === "number" && typeof b === "number") return a === b;
  const ta = typeOf(a);
  if (ta !== typeOf(b)) return false;
  if (ta === "list") {
    const x = a as Json[];
    const y = b as Json[];
    return x.length === y.length && x.every((v, i) => equal(v, y[i]!));
  }
  if (ta === "map") {
    const x = a as Record<string, Json>;
    const y = b as Record<string, Json>;
    const kx = Object.keys(x);
    return kx.length === Object.keys(y).length && kx.every((k) => Object.hasOwn(y, k) && equal(x[k]!, y[k]!));
  }
  return false;
}

/** Unicode code point order (not UTF-16's). */
export function compareStrings(a: string, b: string): number {
  const x = [...a];
  const y = [...b];
  const n = Math.min(x.length, y.length);
  for (let i = 0; i < n; i++) {
    const d = x[i]!.codePointAt(0)! - y[i]!.codePointAt(0)!;
    if (d) return d < 0 ? -1 : 1;
  }
  return x.length === y.length ? 0 : x.length < y.length ? -1 : 1;
}

/** str(): text of any value. Numbers as ECMAScript's Number::toString, lists and maps as compact JSON. */
export function str(v: Json): string {
  if (v === null) return "";
  if (typeof v === "string") return v;
  if (typeof v === "number") return String(v);
  if (typeof v === "boolean") return v ? "true" : "false";
  return JSON.stringify(v);
}

function cp(s: string): string[] {
  return [...s];
}

// --- evaluation -------------------------------------------------------------------------------

class Abort extends Error {}

interface Run {
  scope: Record<string, Json>;
  env: Env;
  warnings: Warning[];
  steps: number;
  budget: number;
  locals: Record<string, Json>[];
}

function warn(r: Run, code: WarningCode, message: string): null {
  r.warnings.push({ code, message });
  return null;
}

function step(r: Run, n = 1) {
  r.steps += n;
  if (r.steps > r.budget) {
    r.warnings.push({ code: "budget", message: `more than ${r.budget} steps` });
    throw new Abort();
  }
}

function num(r: Run, v: number): number | null {
  if (!Number.isFinite(v)) return warn(r, "math", "not a finite number");
  return v === 0 ? 0 : v;
}

export interface Result {
  value: Json;
  warnings: Warning[];
}

/** Evaluates an expression (source without "=", or parsed) against named values; `env` is also the root `env`. */
export function evaluate(expr: string | Parsed, scope: Record<string, Json>, env: Env, opts: { budget?: number } = {}): Result {
  const r: Run = { scope, env, warnings: [], steps: 0, budget: opts.budget ?? LIMITS.budget, locals: [] };
  let parsed: Parsed;
  try {
    parsed = typeof expr === "string" ? parse(expr) : expr;
  } catch (e) {
    return { value: null, warnings: [{ code: "parse", message: `doesn't parse: ${(e as Error).message}` }] };
  }
  try {
    return { value: ev(r, parsed.root), warnings: r.warnings };
  } catch (e) {
    if (e instanceof Abort) return { value: null, warnings: r.warnings };
    throw e;
  }
}

function lookup(r: Run, n: string): Json {
  for (let i = r.locals.length - 1; i >= 0; i--) {
    const l = r.locals[i]!;
    if (Object.hasOwn(l, n)) return l[n]!;
  }
  if (n === "env") return envValue(r.env);
  if (Object.hasOwn(r.scope, n)) return r.scope[n] ?? null;
  return warn(r, "name", `nothing named ${n} here`);
}

function envValue(env: Env): Json {
  const o: Record<string, Json> = {};
  for (const [k, v] of Object.entries(env)) if (v !== undefined) o[k] = v as Json;
  return o;
}

function ev(r: Run, n: Node): Json {
  step(r);
  switch (n.k) {
    case "lit":
      return n.v;
    case "name":
      return lookup(r, n.n);
    case "member": {
      const o = ev(r, n.o);
      if (o === null) return null;
      if (typeOf(o) !== "map") return warn(r, "type", `.${n.n} of a ${typeOf(o)}`);
      const m = o as Record<string, Json>;
      return Object.hasOwn(m, n.n) ? m[n.n]! : null;
    }
    case "index": {
      const o = ev(r, n.o);
      const i = ev(r, n.i);
      if (o === null || i === null) return null;
      if (Array.isArray(o)) {
        if (typeof i !== "number" || !Number.isInteger(i)) return warn(r, "type", "a list's index is a whole number");
        return i >= 0 && i < o.length ? o[i]! : null;
      }
      if (typeOf(o) === "map") {
        if (typeof i !== "string") return warn(r, "type", "a map's key is a string");
        const m = o as Record<string, Json>;
        return Object.hasOwn(m, i) ? m[i]! : null;
      }
      return warn(r, "type", `[…] of a ${typeOf(o)}`);
    }
    case "list":
      return n.e.map((x) => ev(r, x));
    case "map": {
      const o: Record<string, Json> = {};
      for (const [k, x] of n.e) o[k] = ev(r, x);
      return o;
    }
    case "un": {
      const x = ev(r, n.x);
      if (n.op === "not") return !truthy(x);
      if (x === null) return null;
      if (typeof x !== "number") return warn(r, "type", `-${typeOf(x)}`);
      return num(r, -x);
    }
    case "lambda":
      return warn(r, "type", "a function where a value goes");
    case "call":
      return callHelper(r, n.f, n.a);
    case "bin":
      return binary(r, n.op, n.l, n.r);
  }
}

function binary(r: Run, op: string, ln: Node, rn: Node): Json {
  if (op === "and") return truthy(ev(r, ln)) ? truthy(ev(r, rn)) : false;
  if (op === "or") return truthy(ev(r, ln)) ? true : truthy(ev(r, rn));
  if (op === "??") {
    const l = ev(r, ln);
    return l !== null ? l : ev(r, rn);
  }
  const a = ev(r, ln);
  const b = ev(r, rn);
  switch (op) {
    case "==":
      return equal(a, b);
    case "!=":
      return !equal(a, b);
    case "<":
    case "<=":
    case ">":
    case ">=": {
      if (a === null || b === null) return null;
      let c: number;
      if (typeof a === "number" && typeof b === "number") c = a < b ? -1 : a > b ? 1 : 0;
      else if (typeof a === "string" && typeof b === "string") c = compareStrings(a, b);
      else return warn(r, "type", `${typeOf(a)} ${op} ${typeOf(b)}`);
      return op === "<" ? c < 0 : op === "<=" ? c <= 0 : op === ">" ? c > 0 : c >= 0;
    }
    case "+": {
      if (typeof a === "string" || typeof b === "string") {
        const s = str(a) + str(b);
        return checkString(r, s);
      }
      if (a === null || b === null) return null;
      if (typeof a === "number" && typeof b === "number") return num(r, a + b);
      if (Array.isArray(a) && Array.isArray(b)) {
        if (a.length + b.length > LIMITS.items) return warn(r, "range", `more than ${LIMITS.items} items`);
        step(r, a.length + b.length);
        return [...a, ...b];
      }
      return warn(r, "type", `${typeOf(a)} + ${typeOf(b)}`);
    }
    default: {
      if (a === null || b === null) return null;
      if (typeof a !== "number" || typeof b !== "number") return warn(r, "type", `${typeOf(a)} ${op} ${typeOf(b)}`);
      if ((op === "/" || op === "%") && b === 0) return warn(r, "math", "divided by zero");
      return num(r, op === "-" ? a - b : op === "*" ? a * b : op === "/" ? a / b : a % b);
    }
  }
}

function checkString(r: Run, s: string): Json {
  if (s.length > LIMITS.string && cp(s).length > LIMITS.string) return warn(r, "range", `a string longer than ${LIMITS.string}`);
  return s;
}

// --- helpers ----------------------------------------------------------------------------------

type Fn = (x: Json, i: number) => Json;
interface Args {
  r: Run;
  /** evaluated arguments (lambdas as null) */
  v: Json[];
  /** a lambda argument as a function */
  fn(i: number): Fn | null;
}
interface Helper {
  min: number;
  max: number;
  /** argument places that take a function */
  fn: number[];
  /** arguments evaluated by the helper itself (if, coalesce) */
  lazy?: (r: Run, a: Node[]) => Json;
  run?: (a: Args) => Json;
}

function callHelper(r: Run, f: string, nodes: Node[]): Json {
  const h = HELPERS[f]!;
  if (h.lazy) return h.lazy(r, nodes);
  const v = nodes.map((n) => (n.k === "lambda" ? null : ev(r, n)));
  return h.run!({
    r,
    v,
    fn(i) {
      const n = nodes[i];
      if (!n || n.k !== "lambda") return null;
      return (x, idx) => {
        step(r);
        const l: Record<string, Json> = { [n.p[0]!]: x };
        if (n.p[1]) l[n.p[1]] = idx;
        r.locals.push(l);
        try {
          return ev(r, n.b);
        } finally {
          r.locals.pop();
        }
      };
    },
  });
}

const H = (min: number, max: number, run: (a: Args) => Json, fn: number[] = []): Helper => ({ min, max, run, fn });

function wantNum(a: Args, i: number, what = "a number"): number | null | undefined {
  const x = a.v[i];
  if (x === undefined || x === null) return null;
  if (typeof x !== "number") {
    warn(a.r, "type", `${what} where a ${typeOf(x)} is`);
    return undefined;
  }
  return x;
}
function wantInt(a: Args, i: number): number | null | undefined {
  const x = wantNum(a, i, "a whole number");
  if (typeof x === "number" && !Number.isInteger(x)) {
    warn(a.r, "type", "a whole number where a fraction is");
    return undefined;
  }
  return x;
}
function wantList(a: Args, i: number): Json[] | null | undefined {
  const x = a.v[i];
  if (x === undefined || x === null) return null;
  if (!Array.isArray(x)) {
    warn(a.r, "type", `a list where a ${typeOf(x)} is`);
    return undefined;
  }
  return x;
}
function wantMap(a: Args, i: number): Record<string, Json> | null | undefined {
  const x = a.v[i];
  if (x === undefined || x === null) return null;
  if (typeOf(x) !== "map") {
    warn(a.r, "type", `a map where a ${typeOf(x)} is`);
    return undefined;
  }
  return x as Record<string, Json>;
}
function wantStr(a: Args, i: number): string | null | undefined {
  const x = a.v[i];
  if (x === undefined || x === null) return null;
  if (typeof x !== "string") {
    warn(a.r, "type", `a string where a ${typeOf(x)} is`);
    return undefined;
  }
  return x;
}

/** Each element of a list through its function; null when the list isn't one. */
function each(a: Args, cb: (l: Json[], f: Fn | null) => Json): Json {
  const l = wantList(a, 0);
  if (l == null) return l === null ? null : null;
  step(a.r, l.length);
  return cb(l, a.fn(1));
}

function roundHalfAway(x: number, d: number): number {
  const p = 10 ** d;
  return (Math.sign(x) * Math.floor(Math.abs(x) * p + 0.5)) / p;
}

/** Sort keys: numbers, then strings, then booleans, then other values; null always last. */
function rank(v: Json): number {
  return v === null ? 4 : typeof v === "number" ? 0 : typeof v === "string" ? 1 : typeof v === "boolean" ? 2 : 3;
}
function compareKeys(x: Json, y: Json): number {
  const a = rank(x);
  const b = rank(y);
  if (a !== b) return a - b;
  if (a === 0) return (x as number) < (y as number) ? -1 : (x as number) > (y as number) ? 1 : 0;
  if (a === 1) return compareStrings(x as string, y as string);
  if (a === 2) return (x ? 1 : 0) - (y ? 1 : 0);
  return 0;
}

function sliceIdx(i: number, n: number): number {
  return i < 0 ? Math.max(0, n + i) : Math.min(i, n);
}

// dates

interface DateArg {
  p: D.Parsed;
}
function wantDate(a: Args, i: number): DateArg | null | undefined {
  const x = a.v[i];
  if (x === undefined || x === null) return null;
  const p = D.parseDate(x);
  if (!p) {
    warn(a.r, "date", `${JSON.stringify(x)} isn't a date`);
    return undefined;
  }
  return { p };
}
function zone(r: Run): string | null {
  const tz = r.env.timeZone;
  if (typeof tz !== "string" || !D.validZone(tz)) return warn(r, "date", `no time zone ${String(tz)}`);
  return tz;
}
/** The wall clock of any date form in the person's zone. */
function wall(r: Run, p: D.Parsed): D.Fields | null {
  if (p.kind !== "instant") return p.f;
  const tz = zone(r);
  return tz ? D.toZone(p.ms, tz) : null;
}
/** An instant from any form (local forms in the person's zone). */
function instant(r: Run, p: D.Parsed): number | null {
  if (p.kind === "instant") return p.ms;
  const tz = zone(r);
  return tz ? D.fromZone(p.f, tz) : null;
}
/** A changed wall clock back in the input's form. */
function sameForm(r: Run, p: D.Parsed, f: D.Fields): Json {
  if (f.y < D.MIN_YEAR || f.y > D.MAX_YEAR) return warn(r, "range", "a year outside 1–9999");
  if (p.kind === "date") return D.formatLocalDate(f);
  if (p.kind === "local") return D.formatLocal(f);
  const tz = zone(r);
  return tz ? D.formatInstant(D.fromZone(f, tz)) : null;
}
function shiftDays(f: D.Fields, n: number): D.Fields {
  const c = D.civilFromDays(D.daysFromCivil(f.y, f.mo, f.d) + n);
  return { ...f, ...c };
}
function dateOf(f: { y: number; mo: number; d: number }): string {
  return D.formatLocalDate(f);
}
function isoWeekday(f: { y: number; mo: number; d: number }): number {
  const z = D.daysFromCivil(f.y, f.mo, f.d); // 1970-01-01 was a Thursday (4)
  return ((((z + 3) % 7) + 7) % 7) + 1;
}
function startOfWeek(f: D.Fields, first: number): D.Fields {
  const back = (isoWeekday(f) - first + 7) % 7;
  return shiftDays({ ...f, h: 0, mi: 0, s: 0, ms: 0 }, -back);
}
function firstWeekday(a: Args, i: number): number | undefined {
  const x = a.v.length > i ? a.v[i] : (a.r.env.firstWeekday ?? 1);
  if (typeof x !== "number" || !Number.isInteger(x) || x < 1 || x > 7) {
    warn(a.r, "range", "a week starts on a day from 1 (Monday) to 7 (Sunday)");
    return undefined;
  }
  return x;
}
function isoWeek(f: { y: number; mo: number; d: number }): number {
  const wd = isoWeekday(f);
  const thursday = D.civilFromDays(D.daysFromCivil(f.y, f.mo, f.d) + 4 - wd);
  const jan1 = D.daysFromCivil(thursday.y, 1, 1);
  return Math.floor((D.daysFromCivil(thursday.y, thursday.mo, thursday.d) - jan1) / 7) + 1;
}

function dateHelper(get: (f: D.Fields, a: Args, p: D.Parsed) => Json, extra = 0): Helper {
  return H(1, 1 + extra, (a) => {
    const d = wantDate(a, 0);
    if (!d) return null;
    const f = wall(a.r, d.p);
    return f ? get(f, a, d.p) : null;
  });
}

function nowParsed(r: Run): D.Parsed | null {
  const p = D.parseDate(r.env.now);
  if (!p || p.kind !== "instant") return warn(r, "date", "env.now isn't an instant");
  return p;
}

export const HELPERS: Record<string, Helper> = {
  // logic
  if: {
    min: 2,
    max: 3,
    fn: [],
    lazy: (r, a) => (truthy(ev(r, a[0]!)) ? ev(r, a[1]!) : a[2] ? ev(r, a[2]) : null),
  },
  coalesce: {
    min: 1,
    max: Infinity,
    fn: [],
    lazy: (r, a) => {
      for (const n of a) {
        const v = ev(r, n);
        if (v !== null) return v;
      }
      return null;
    },
  },
  type: H(1, 1, (a) => typeOf(a.v[0]!)),
  isEmpty: H(1, 1, (a) => {
    const x = a.v[0]!;
    return x === null || x === "" || (Array.isArray(x) && x.length === 0) || (typeOf(x) === "map" && Object.keys(x as object).length === 0);
  }),
  bool: H(1, 1, (a) => truthy(a.v[0]!)),
  str: H(1, 1, (a) => checkString(a.r, str(a.v[0]!))),
  num: H(1, 1, (a) => {
    const x = a.v[0]!;
    if (x === null || typeof x === "number") return x;
    if (typeof x !== "string") return warn(a.r, "type", `num of a ${typeOf(x)}`);
    const t = x.replace(/^[ \t\n\r]+|[ \t\n\r]+$/g, "");
    if (!/^[+-]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?$/.test(t)) return null;
    const n = Number(t);
    return Number.isFinite(n) ? (n === 0 ? 0 : n) : null;
  }),

  // numbers
  abs: H(1, 1, (a) => {
    const x = wantNum(a, 0);
    return x == null ? null : num(a.r, Math.abs(x));
  }),
  floor: H(1, 1, (a) => {
    const x = wantNum(a, 0);
    return x == null ? null : num(a.r, Math.floor(x));
  }),
  ceil: H(1, 1, (a) => {
    const x = wantNum(a, 0);
    return x == null ? null : num(a.r, Math.ceil(x));
  }),
  trunc: H(1, 1, (a) => {
    const x = wantNum(a, 0);
    return x == null ? null : num(a.r, Math.trunc(x));
  }),
  round: H(1, 2, (a) => {
    const x = wantNum(a, 0);
    const d = a.v.length > 1 ? wantInt(a, 1) : 0;
    if (x == null || d == null) return null;
    if (d < 0 || d > 10) return warn(a.r, "range", "round to 0–10 decimals");
    return num(a.r, roundHalfAway(x, d));
  }),
  pow: H(2, 2, (a) => {
    const x = wantNum(a, 0);
    const y = wantNum(a, 1);
    return x == null || y == null ? null : num(a.r, x ** y);
  }),
  sqrt: H(1, 1, (a) => {
    const x = wantNum(a, 0);
    if (x == null) return null;
    return x < 0 ? warn(a.r, "math", "the square root of a negative number") : num(a.r, Math.sqrt(x));
  }),
  sin: H(1, 1, (a) => {
    const x = wantNum(a, 0);
    return x == null ? null : num(a.r, Math.sin(x));
  }),
  cos: H(1, 1, (a) => {
    const x = wantNum(a, 0);
    return x == null ? null : num(a.r, Math.cos(x));
  }),
  atan2: H(2, 2, (a) => {
    const y = wantNum(a, 0);
    const x = wantNum(a, 1);
    return y == null || x == null ? null : num(a.r, Math.atan2(y, x));
  }),
  pi: H(0, 0, () => Math.PI),
  min: H(1, Infinity, (a) => extreme(a, -1)),
  max: H(1, Infinity, (a) => extreme(a, 1)),
  clamp: H(3, 3, (a) => {
    const [x, lo, hi] = [wantNum(a, 0), wantNum(a, 1), wantNum(a, 2)];
    if (x == null || lo == null || hi == null) return null;
    if (lo > hi) return warn(a.r, "range", "clamp's low is above its high");
    return Math.min(Math.max(x, lo), hi);
  }),
  sum: H(1, 2, (a) => each(a, (l, f) => total(a, l, f, false)), [1]),
  avg: H(1, 2, (a) => each(a, (l, f) => total(a, l, f, true)), [1]),
  fixed: H(2, 2, (a) => {
    const x = wantNum(a, 0);
    const d = wantInt(a, 1);
    if (x == null || d == null) return null;
    if (d < 0 || d > 10) return warn(a.r, "range", "fixed to 0–10 decimals");
    if (Math.abs(x) >= 1e21) return warn(a.r, "range", "too large for fixed");
    const v = roundHalfAway(x, d);
    return (v === 0 ? 0 : v).toFixed(d);
  }),
  padStart: H(2, 3, (a) => {
    const s = cp(str(a.v[0]!));
    const n = wantInt(a, 1);
    const ch = a.v.length > 2 ? wantStr(a, 2) : " ";
    if (n == null || ch == null) return null;
    if (cp(ch).length !== 1) return warn(a.r, "range", "padStart pads with one character");
    if (n > LIMITS.string) return warn(a.r, "range", "too long");
    return ch.repeat(Math.max(0, n - s.length)) + s.join("");
  }),

  // strings and lists
  len: H(1, 1, (a) => {
    const x = a.v[0]!;
    if (x === null) return 0;
    if (typeof x === "string") return cp(x).length;
    if (Array.isArray(x)) return x.length;
    if (typeOf(x) === "map") return Object.keys(x as object).length;
    return warn(a.r, "type", `len of a ${typeOf(x)}`);
  }),
  upper: H(1, 1, (a) => {
    const s = wantStr(a, 0);
    return s == null ? null : s.toUpperCase();
  }),
  lower: H(1, 1, (a) => {
    const s = wantStr(a, 0);
    return s == null ? null : s.toLowerCase();
  }),
  trim: H(1, 1, (a) => {
    const s = wantStr(a, 0);
    return s == null ? null : s.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");
  }),
  contains: H(2, 2, (a) => {
    const [x, y] = a.v as [Json, Json];
    if (x === null) return false;
    if (typeof x === "string") return typeof y === "string" ? x.includes(y) : warn(a.r, "type", "contains in a string takes a string");
    if (Array.isArray(x)) {
      step(a.r, x.length);
      return x.some((e) => equal(e, y));
    }
    if (typeOf(x) === "map") return typeof y === "string" ? Object.hasOwn(x as object, y) : warn(a.r, "type", "a map's key is a string");
    return warn(a.r, "type", `contains in a ${typeOf(x)}`);
  }),
  startsWith: H(2, 2, (a) => {
    const [s, t] = [wantStr(a, 0), wantStr(a, 1)];
    return s == null || t == null ? null : s.startsWith(t);
  }),
  endsWith: H(2, 2, (a) => {
    const [s, t] = [wantStr(a, 0), wantStr(a, 1)];
    return s == null || t == null ? null : s.endsWith(t);
  }),
  split: H(2, 2, (a) => {
    const [s, sep] = [wantStr(a, 0), wantStr(a, 1)];
    if (s == null || sep == null) return null;
    const out = sep === "" ? cp(s) : s.split(sep);
    if (out.length > LIMITS.items) return warn(a.r, "range", `more than ${LIMITS.items} items`);
    step(a.r, out.length);
    return out;
  }),
  join: H(1, 2, (a) => {
    const l = wantList(a, 0);
    const sep = a.v.length > 1 ? wantStr(a, 1) : "";
    if (l == null || sep == null) return null;
    step(a.r, l.length);
    return checkString(a.r, l.map(str).join(sep));
  }),
  replace: H(3, 3, (a) => {
    const [s, f, w] = [wantStr(a, 0), wantStr(a, 1), wantStr(a, 2)];
    if (s == null || f == null || w == null) return null;
    return f === "" ? s : checkString(a.r, s.split(f).join(w));
  }),
  slice: H(2, 3, (a) => {
    const x = a.v[0]!;
    const st = wantInt(a, 1);
    const en = a.v.length > 2 ? wantInt(a, 2) : null;
    if (x === null || st === undefined || st === null || en === undefined) return null;
    const items: Json[] | string[] | null = typeof x === "string" ? cp(x) : Array.isArray(x) ? x : null;
    if (!items) return warn(a.r, "type", `slice of a ${typeOf(x)}`);
    const s = sliceIdx(st, items.length);
    const e = en === null ? items.length : sliceIdx(en, items.length);
    const out = items.slice(s, Math.max(s, e));
    step(a.r, out.length);
    return typeof x === "string" ? (out as string[]).join("") : out;
  }),
  indexOf: H(2, 2, (a) => {
    const [x, y] = a.v as [Json, Json];
    if (x === null) return -1;
    if (typeof x === "string") {
      if (typeof y !== "string") return warn(a.r, "type", "indexOf in a string takes a string");
      const i = x.indexOf(y);
      return i < 0 ? -1 : cp(x.slice(0, i)).length;
    }
    if (Array.isArray(x)) {
      step(a.r, x.length);
      return x.findIndex((e) => equal(e, y));
    }
    return warn(a.r, "type", `indexOf in a ${typeOf(x)}`);
  }),

  // lists
  first: H(1, 1, (a) => {
    const l = wantList(a, 0);
    return l ? (l[0] ?? null) : null;
  }),
  last: H(1, 1, (a) => {
    const l = wantList(a, 0);
    return l ? (l[l.length - 1] ?? null) : null;
  }),
  filter: H(2, 2, (a) => each(a, (l, f) => l.filter((x, i) => truthy(f!(x, i)))), [1]),
  map: H(2, 2, (a) => each(a, (l, f) => l.map((x, i) => f!(x, i))), [1]),
  find: H(2, 2, (a) => each(a, (l, f) => l.find((x, i) => truthy(f!(x, i))) ?? null), [1]),
  findIndex: H(2, 2, (a) => each(a, (l, f) => l.findIndex((x, i) => truthy(f!(x, i)))), [1]),
  some: H(2, 2, (a) => each(a, (l, f) => l.some((x, i) => truthy(f!(x, i)))), [1]),
  every: H(2, 2, (a) => each(a, (l, f) => l.every((x, i) => truthy(f!(x, i)))), [1]),
  count: H(1, 2, (a) => each(a, (l, f) => (f ? l.filter((x, i) => truthy(f(x, i))).length : l.length)), [1]),
  sort: H(1, 3, (a) => {
    const l = wantList(a, 0);
    if (l == null) return null;
    const order = a.v.length > 2 ? wantStr(a, 2) : "asc";
    if (order == null) return null;
    if (order !== "asc" && order !== "desc") return warn(a.r, "range", 'sort\'s order is "asc" or "desc"');
    const f = a.fn(1);
    step(a.r, l.length);
    const keyed = l.map((x, i) => ({ x, k: f ? f(x, i) : x, i }));
    const dir = order === "desc" ? -1 : 1;
    keyed.sort((p, q) => {
      const rp = rank(p.k);
      const rq = rank(q.k);
      if (rp === 4 || rq === 4) return rp === rq ? p.i - q.i : rp === 4 ? 1 : -1;
      return dir * compareKeys(p.k, q.k) || p.i - q.i;
    });
    return keyed.map((e) => e.x);
  }, [1]),
  reverse: H(1, 1, (a) => {
    const x = a.v[0]!;
    if (typeof x === "string") return cp(x).reverse().join("");
    const l = wantList(a, 0);
    return l ? [...l].reverse() : null;
  }),
  unique: H(1, 1, (a) => {
    const l = wantList(a, 0);
    if (!l) return null;
    step(a.r, l.length);
    const out: Json[] = [];
    for (const x of l) {
      step(a.r, out.length);
      if (!out.some((y) => equal(x, y))) out.push(x);
    }
    return out;
  }),
  flatten: H(1, 1, (a) => {
    const l = wantList(a, 0);
    if (!l) return null;
    const out: Json[] = [];
    for (const x of l) Array.isArray(x) ? out.push(...x) : out.push(x);
    if (out.length > LIMITS.items) return warn(a.r, "range", `more than ${LIMITS.items} items`);
    step(a.r, out.length);
    return out;
  }),
  range: H(1, 3, (a) => {
    const n = a.v.map((_, i) => wantInt(a, i));
    if (n.some((x) => x == null)) return null;
    const [from, to, by] = n.length === 1 ? [0, n[0]!, 1] : [n[0]!, n[1]!, n[2] ?? 1];
    if (by === 0) return warn(a.r, "range", "range's step is 0");
    const count = Math.max(0, Math.ceil((to - from) / by));
    if (count > LIMITS.items) return warn(a.r, "range", `more than ${LIMITS.items} items`);
    step(a.r, count);
    return Array.from({ length: count }, (_, i) => from + i * by);
  }),
  groupBy: H(2, 2, (a) => each(a, (l, f) => {
    const out: { key: Json; items: Json[] }[] = [];
    l.forEach((x, i) => {
      const k = f!(x, i);
      const g = out.find((e) => equal(e.key, k));
      if (g) g.items.push(x);
      else out.push({ key: k, items: [x] });
    });
    return out;
  }), [1]),
  append: H(2, 2, (a) => {
    const l = wantList(a, 0);
    if (l === undefined) return null;
    if ((l?.length ?? 0) >= LIMITS.items) return warn(a.r, "range", `more than ${LIMITS.items} items`);
    step(a.r, l?.length ?? 0);
    return [...(l ?? []), a.v[1]!];
  }),
  remove: H(2, 2, (a) => {
    const l = wantList(a, 0);
    if (!l) return l === null ? null : null;
    step(a.r, l.length);
    return l.filter((x) => !equal(x, a.v[1]!));
  }),
  removeAt: H(2, 2, (a) => {
    const l = wantList(a, 0);
    const i = wantInt(a, 1);
    if (!l || i == null) return null;
    step(a.r, l.length);
    return i >= 0 && i < l.length ? l.filter((_, j) => j !== i) : [...l];
  }),
  setAt: H(3, 3, (a) => {
    const l = wantList(a, 0);
    const i = wantInt(a, 1);
    if (!l || i == null) return null;
    if (i < 0 || i >= l.length) return warn(a.r, "range", `no item ${i}`);
    step(a.r, l.length);
    return l.map((x, j) => (j === i ? a.v[2]! : x));
  }),
  keys: H(1, 1, (a) => {
    const m = wantMap(a, 0);
    return m ? Object.keys(m) : null;
  }),
  values: H(1, 1, (a) => {
    const m = wantMap(a, 0);
    return m ? Object.values(m) : null;
  }),
  entries: H(1, 1, (a) => {
    const m = wantMap(a, 0);
    return m ? Object.entries(m).map(([key, value]) => ({ key, value })) : null;
  }),
  get: H(2, 3, (a) => {
    const [x, k] = a.v as [Json, Json];
    const dflt = a.v[2] ?? null;
    if (x === null || k === null) return dflt;
    let v: Json = null;
    if (Array.isArray(x)) {
      if (typeof k !== "number" || !Number.isInteger(k)) return warn(a.r, "type", "a list's index is a whole number");
      v = x[k] ?? null;
    } else if (typeOf(x) === "map") {
      if (typeof k !== "string") return warn(a.r, "type", "a map's key is a string");
      v = Object.hasOwn(x as object, k) ? (x as Record<string, Json>)[k]! : null;
    } else return warn(a.r, "type", `get from a ${typeOf(x)}`);
    return v === null ? dflt : v;
  }),
  set: H(3, 3, (a) => {
    const m = wantMap(a, 0);
    const k = wantStr(a, 1);
    if (m === undefined || k == null) return null;
    return { ...(m ?? {}), [k]: a.v[2]! };
  }),
  merge: H(1, Infinity, (a) => {
    const out: Record<string, Json> = {};
    for (let i = 0; i < a.v.length; i++) {
      const m = wantMap(a, i);
      if (m === undefined) return null;
      if (m) Object.assign(out, m);
    }
    return out;
  }),

  // dates
  now: H(0, 0, (a) => {
    const p = nowParsed(a.r);
    return p && p.kind === "instant" ? D.formatInstant(p.ms) : null;
  }),
  today: H(0, 0, (a) => {
    const p = nowParsed(a.r);
    const f = p && wall(a.r, p);
    return f ? dateOf(f) : null;
  }),
  date: dateHelper((f) => dateOf(f)),
  instant: H(1, 1, (a) => {
    const d = wantDate(a, 0);
    const ms = d ? instant(a.r, d.p) : null;
    return ms === null ? null : D.formatInstant(ms);
  }),
  toLocal: dateHelper((f) => D.formatLocal(f)),
  year: dateHelper((f) => f.y),
  month: dateHelper((f) => f.mo),
  day: dateHelper((f) => f.d),
  weekday: dateHelper((f) => isoWeekday(f)),
  hour: dateHelper((f) => f.h),
  minute: dateHelper((f) => f.mi),
  minutes: dateHelper((f) => f.h * 60 + f.mi),
  week: dateHelper((f) => isoWeek(f)),
  daysInMonth: dateHelper((f) => D.monthLength(f.y, f.mo)),
  startOfMonth: dateHelper((f) => dateOf({ ...f, d: 1 })),
  endOfMonth: dateHelper((f) => dateOf({ ...f, d: D.monthLength(f.y, f.mo) })),
  startOfWeek: dateHelper((f, a) => {
    const first = firstWeekday(a, 1);
    return first === undefined ? null : dateOf(startOfWeek(f, first));
  }, 1),
  monthGrid: dateHelper((f, a) => {
    const first = firstWeekday(a, 1);
    if (first === undefined) return null;
    const start = startOfWeek({ ...f, d: 1 }, first);
    step(a.r, 42);
    return Array.from({ length: 42 }, (_, i) => dateOf(shiftDays(start, i)));
  }, 1),
  days: H(2, 2, (a) => {
    const d = wantDate(a, 0);
    const n = wantInt(a, 1);
    if (!d || n == null) return null;
    if (n < 0 || n > LIMITS.items) return warn(a.r, "range", `0–${LIMITS.items} days`);
    const f = wall(a.r, d.p);
    if (!f) return null;
    step(a.r, n);
    return Array.from({ length: n }, (_, i) => dateOf(shiftDays(f, i)));
  }),
  addDays: H(2, 2, (a) => {
    const d = wantDate(a, 0);
    const n = wantInt(a, 1);
    if (!d || n == null) return null;
    const f = wall(a.r, d.p);
    return f ? sameForm(a.r, d.p, shiftDays(f, n)) : null;
  }),
  addMonths: H(2, 2, (a) => {
    const d = wantDate(a, 0);
    const n = wantInt(a, 1);
    if (!d || n == null) return null;
    const f = wall(a.r, d.p);
    if (!f) return null;
    const total = f.y * 12 + (f.mo - 1) + n;
    const y = Math.floor(total / 12);
    const mo = total - y * 12 + 1;
    if (y < D.MIN_YEAR || y > D.MAX_YEAR) return warn(a.r, "range", "a year outside 1–9999");
    return sameForm(a.r, d.p, { ...f, y, mo, d: Math.min(f.d, D.monthLength(y, mo)) });
  }),
  addMinutes: H(2, 2, (a) => {
    const d = wantDate(a, 0);
    const n = wantNum(a, 1);
    if (!d || n == null) return null;
    if (d.p.kind === "instant") {
      const out = D.formatInstant(Math.round(d.p.ms + n * 60000));
      return out ?? warn(a.r, "range", "a year outside 1–9999");
    }
    const f = D.utcToFields(Math.round(D.fieldsToUtc(d.p.f) + n * 60000));
    if (f.y < D.MIN_YEAR || f.y > D.MAX_YEAR) return warn(a.r, "range", "a year outside 1–9999");
    return D.formatLocal(f);
  }),
  diffDays: H(2, 2, (a) => {
    const [x, y] = [wantDate(a, 0), wantDate(a, 1)];
    if (!x || !y) return null;
    const [f, g] = [wall(a.r, x.p), wall(a.r, y.p)];
    if (!f || !g) return null;
    return D.daysFromCivil(g.y, g.mo, g.d) - D.daysFromCivil(f.y, f.mo, f.d);
  }),
  diffMinutes: H(2, 2, (a) => {
    const [x, y] = [wantDate(a, 0), wantDate(a, 1)];
    if (!x || !y) return null;
    const [p, q] = [instant(a.r, x.p), instant(a.r, y.p)];
    if (p === null || q === null) return null;
    return num(a.r, (q - p) / 60000);
  }),
  compareDates: H(2, 2, (a) => {
    const [x, y] = [wantDate(a, 0), wantDate(a, 1)];
    if (!x || !y) return null;
    const [p, q] = [instant(a.r, x.p), instant(a.r, y.p)];
    if (p === null || q === null) return null;
    return p < q ? -1 : p > q ? 1 : 0;
  }),
  sameDay: H(2, 2, (a) => {
    const [x, y] = [wantDate(a, 0), wantDate(a, 1)];
    if (!x || !y) return null;
    const [f, g] = [wall(a.r, x.p), wall(a.r, y.p)];
    return f && g ? f.y === g.y && f.mo === g.mo && f.d === g.d : null;
  }),
  at: H(2, 2, (a) => {
    const d = wantDate(a, 0);
    const m = wantNum(a, 1);
    if (!d || m == null) return null;
    const f = wall(a.r, d.p);
    const tz = zone(a.r);
    if (!f || !tz) return null;
    const local = D.utcToFields(D.daysFromCivil(f.y, f.mo, f.d) * 86400000 + Math.round(m * 60000));
    if (local.y < D.MIN_YEAR || local.y > D.MAX_YEAR) return warn(a.r, "range", "a year outside 1–9999");
    return D.formatInstant(D.fromZone(local, tz));
  }),

  // formatting in the person's language and time zone
  formatDate: H(1, 2, (a) => {
    const d = wantDate(a, 0);
    const style = a.v.length > 1 ? wantStr(a, 1) : "date";
    if (!d || style == null) return null;
    const f = wall(a.r, d.p);
    if (!f) return null;
    const out = formatDateStyle(f, style, a.r.env);
    return out ?? warn(a.r, "range", `no date style ${style}`);
  }),
  formatNumber: H(1, 2, (a) => {
    const x = wantNum(a, 0);
    const o = a.v.length > 1 ? wantMap(a, 1) : {};
    if (x == null || o === undefined) return null;
    const out = formatNumberOpts(x, o ?? {}, a.r.env);
    return typeof out === "string" ? out : warn(a.r, "range", out.error);
  }),
  formatRelative: H(1, 1, (a) => {
    const d = wantDate(a, 0);
    const now = nowParsed(a.r);
    if (!d || !now || now.kind !== "instant") return null;
    const ms = instant(a.r, d.p);
    const f = wall(a.r, d.p);
    const n = wall(a.r, now);
    if (ms === null || !f || !n) return null;
    const days = D.daysFromCivil(f.y, f.mo, f.d) - D.daysFromCivil(n.y, n.mo, n.d);
    return formatRelativeTo((ms - now.ms) / 1000, days, a.r.env);
  }),

  // parsing (README § 8.4, revision 3)
  parseNumber: H(1, 2, (a) => {
    const t = wantStr(a, 0);
    if (t == null) return null;
    const dec = a.v.length > 1 ? a.v[1] : (a.r.env.decimal ?? ".");
    if (dec !== "." && dec !== ",") return warn(a.r, "range", 'the decimal separator is "." or ","');
    return parseNumberText(t, dec);
  }),
  parseDuration: H(1, 1, (a) => {
    const t = wantStr(a, 0);
    return t == null ? null : parseDurationText(t);
  }),
  urlEncode: H(1, 1, (a) => {
    const x = a.v[0]!;
    return x === null ? "" : checkString(a.r, urlEncodeText(typeof x === "string" ? x : str(x)));
  }),

  // durations (a timer's text; README § 8.4)
  durationSince: H(1, 1, (a) => {
    const d = wantDate(a, 0);
    const now = nowParsed(a.r);
    if (!d || !now || now.kind !== "instant") return null;
    const ms = instant(a.r, d.p);
    return ms === null ? null : num(a.r, now.ms - ms);
  }),
  formatDuration: H(1, 2, (a) => {
    const ms = wantNum(a, 0);
    const format = a.v.length > 1 ? wantStr(a, 1) : "auto";
    if (ms == null || format == null) return null;
    if (ms > 8.64e15) return warn(a.r, "range", "a duration beyond 8.64e15 ms");
    return formatDurationMs(ms, format, a.r.env) ?? warn(a.r, "range", `no duration format ${format}`);
  }),
};

/** parseNumber's steps (README § 8.4): remove spaces and apostrophes, the grouping separator, turn the decimal into ".", then match. */
export function parseNumberText(text: string, decimal: "." | ","): number | null {
  let t = text.replace(/[\p{Zs}\t'\u2019]/gu, "");
  t = t.split(decimal === "." ? "," : ".").join("");
  t = t.split(decimal).join(".");
  if (t.startsWith("\u2212")) t = "-" + t.slice(1);
  if (!/^[+-]?([0-9]+(\.[0-9]+)?|\.[0-9]+)$/.test(t)) return null;
  const n = Number(t);
  return Number.isFinite(n) ? (n === 0 ? 0 : n) : null;
}

const MAX_PARSED_MS = 8.64e15;

/** parseDuration's forms (README § 8.4): H:MM, H:MM:SS, h/m/s units (the last number bare is minutes after h, seconds after m), a bare number of hours. */
export function parseDurationText(text: string): number | null {
  const t = text.replace(/^[ \t]+|[ \t]+$/g, "").toLowerCase();
  let ms: number | null = null;
  let m: RegExpExecArray | null;
  if ((m = /^([0-9]+):([0-9]{2})$/.exec(t))) ms = Number(m[2]) < 60 ? (Number(m[1]) * 60 + Number(m[2])) * 60000 : null;
  else if ((m = /^([0-9]+):([0-9]{2}):([0-9]{2})$/.exec(t))) ms = Number(m[2]) < 60 && Number(m[3]) < 60 ? ((Number(m[1]) * 60 + Number(m[2])) * 60 + Number(m[3])) * 1000 : null;
  else if ((m = /^([0-9]+)(?:[.,]([0-9]+))?$/.exec(t))) ms = Math.round(Number(m[1] + (m[2] ? "." + m[2] : "")) * 3600000);
  else if ((m = /^(?:([0-9]+)[ \t]*h[ \t]*)?(?:([0-9]+)[ \t]*(?:min|m)[ \t]*)?(?:([0-9]+)[ \t]*s)?$/.exec(t)) && (m[1] || m[2] || m[3])) {
    ms = (Number(m[1] ?? 0) * 3600 + Number(m[2] ?? 0) * 60 + Number(m[3] ?? 0)) * 1000;
  } else if ((m = /^(?:([0-9]+)[ \t]*h[ \t]*)?([0-9]+)$/.exec(t)) && m[1] !== undefined) ms = (Number(m[1]) * 3600 + Number(m[2]) * 60) * 1000;
  else if ((m = /^(?:([0-9]+)[ \t]*h[ \t]*)?([0-9]+)[ \t]*(?:min|m)[ \t]*([0-9]+)$/.exec(t))) ms = (Number(m[1] ?? 0) * 3600 + Number(m[2]) * 60 + Number(m[3])) * 1000;
  return ms !== null && Number.isFinite(ms) && ms <= MAX_PARSED_MS ? ms : null;
}

/** Percent-encodes every UTF-8 byte except A-Z a-z 0-9 - . _ ~ (README § 8.4). */
export function urlEncodeText(text: string): string {
  let out = "";
  for (const b of new TextEncoder().encode(text)) {
    out += (b >= 0x30 && b <= 0x39) || (b >= 0x41 && b <= 0x5a) || (b >= 0x61 && b <= 0x7a) || b === 0x2d || b === 0x2e || b === 0x5f || b === 0x7e ? String.fromCharCode(b) : "%" + b.toString(16).toUpperCase().padStart(2, "0");
  }
  return out;
}

function extreme(a: Args, dir: number): Json {
  const items = a.v.length === 1 && Array.isArray(a.v[0]) ? (a.v[0] as Json[]) : a.v;
  step(a.r, items.length);
  let best: number | null = null;
  for (const x of items) {
    if (x === null) continue;
    if (typeof x !== "number") return warn(a.r, "type", `${dir < 0 ? "min" : "max"} of a ${typeOf(x)}`);
    if (best === null || (dir < 0 ? x < best : x > best)) best = x;
  }
  return best;
}

function total(a: Args, l: Json[], f: Fn | null, mean: boolean): Json {
  let s = 0;
  let n = 0;
  for (let i = 0; i < l.length; i++) {
    const x = f ? f(l[i]!, i) : l[i]!;
    if (x === null) continue;
    if (typeof x !== "number") return warn(a.r, "type", `${mean ? "avg" : "sum"} of a ${typeOf(x)}`);
    s += x;
    n++;
  }
  if (mean) return n ? num(a.r, s / n) : null;
  return num(a.r, s);
}

/** The helpers' names, for editors and the validator. */
export const HELPER_NAMES = Object.keys(HELPERS);

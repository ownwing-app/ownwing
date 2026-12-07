// Evaluating a document's values: any property may be an expression (a string starting with "=",
// packages/contracts/ui/README.md § 2), and an expression never throws: a failure gives null and a warning.
import { evaluate, type Env, type Json } from "@ownwing/sdk/ui";

export type Scope = Record<string, Json>;
export type Logger = (message: string) => void;

const seen = new Set<string>();
/** A warning once per distinct message, to the console (debug level: it is for the author). */
export const warn: Logger = (m) => {
  if (seen.size > 500 || seen.has(m)) return;
  seen.add(m);
  console.debug(`[ownwing-ui] ${m}`);
};

export const isExpr = (v: unknown): v is string => typeof v === "string" && v.charCodeAt(0) === 61;

/** A property's value: an expression evaluated against `scope`, anything else as it is. */
export function ev(v: unknown, scope: Scope, env: Env, log: Logger = warn): Json {
  if (!isExpr(v)) return (v ?? null) as Json;
  const src = v.slice(1);
  const r = evaluate(src, scope, env);
  for (const w of r.warnings) log(`${w.code}: ${w.message} in =${src.length > 80 ? `${src.slice(0, 80)}…` : src}`);
  return r.value;
}

/** Like `ev`, inside lists and maps too (an `http` body, `set`'s `values`). */
export function evDeep(v: unknown, scope: Scope, env: Env, log: Logger = warn): Json {
  if (isExpr(v)) return ev(v, scope, env, log);
  if (Array.isArray(v)) return v.map((x) => evDeep(x, scope, env, log));
  if (v && typeof v === "object") {
    const o: Record<string, Json> = {};
    for (const [k, x] of Object.entries(v)) o[k] = evDeep(x, scope, env, log);
    return o;
  }
  return (v ?? null) as Json;
}

/** README § 8.2: the SDK's truthiness. */
export { truthy as truthyJson } from "@ownwing/sdk/ui";

export const isMap = (v: unknown): v is Record<string, Json> => !!v && typeof v === "object" && !Array.isArray(v);

/** The value at a dotted path (`items`, `data.items`); null when any step is missing. */
export function getPath(root: Json | undefined, path: string | undefined): Json {
  if (!path) return (root ?? null) as Json;
  let at: Json = (root ?? null) as Json;
  for (const key of path.split(".")) {
    if (isMap(at)) at = at[key] ?? null;
    else if (Array.isArray(at) && /^\d+$/.test(key)) at = at[Number(key)] ?? null;
    else return null;
  }
  return at;
}

/** A copy of the map with `value` at the dotted path, creating maps on the way (README § 7). */
export function setPath(root: Record<string, Json>, path: string, value: Json): Record<string, Json> {
  const keys = path.split(".");
  const go = (node: Json | undefined, i: number): Json => {
    const k = keys[i]!;
    const base = isMap(node) ? node : {};
    return { ...base, [k]: i === keys.length - 1 ? value : go(base[k], i + 1) };
  };
  return go(root, 0) as Record<string, Json>;
}

/** A path on the extension's own address: `/…`, never another host (README § 1.4). */
export const isLocalPath = (p: unknown): p is string => typeof p === "string" && /^\/(?![/\\])[^\s\\]*$/.test(p);

/** `to`'s query parameters, as the screen's `params`. */
export function paramsOf(path: string): Record<string, string> {
  const q = path.split("?")[1]?.split("#")[0];
  const out: Record<string, string> = {};
  if (!q) return out;
  for (const [k, v] of new URLSearchParams(q)) out[k] = v;
  return out;
}

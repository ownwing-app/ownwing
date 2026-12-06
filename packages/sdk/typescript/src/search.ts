// Search: show up in OwnWing ID's Home search (packages/contracts/workspace/README.md § Search; docs/extensions.md).
// OwnWing ID asks `GET <path>?q=<text>&limit=<1..50>` as the person, with their own session of your app;
// you answer `{app, items}`. The Rust twin is `ownwing::search`: same clamping, same ranking order
// (keep them identical: change one, change the other and both test files).

/** One hit. `url` and `thumb` are paths on your app's own address; `date` is milliseconds since 1970. */
export interface SearchHit {
  id: string;
  title: string;
  subtitle?: string;
  /** one short word: `note`, `link`, `pdf`… */
  kind: string;
  url: string;
  date?: number;
  thumb?: string;
}

export interface SearchAnswer {
  app: string;
  items: SearchHit[];
}

export const SEARCH_DEFAULT_LIMIT = 20;
export const SEARCH_MAX_LIMIT = 50;
export const SEARCH_MAX_QUERY = 200;

/** The query of a search request: `q` trimmed and cut to 200 characters, `limit` clamped to 1..50 (default 20). */
export function searchQuery(from: string | URL | URLSearchParams): { q: string; limit: number } {
  let params: URLSearchParams;
  if (from instanceof URLSearchParams) params = from;
  else if (from instanceof URL) params = from.searchParams;
  else {
    try {
      params = new URL(from, "http://localhost").searchParams;
    } catch {
      params = new URLSearchParams();
    }
  }
  const q = Array.from((params.get("q") ?? "").trim()).slice(0, SEARCH_MAX_QUERY).join("").trim();
  const raw = /^\s*[+-]?\d+\s*$/.test(params.get("limit") ?? "") ? Number.parseInt(params.get("limit")!, 10) : SEARCH_DEFAULT_LIMIT;
  return { q, limit: Math.min(SEARCH_MAX_LIMIT, Math.max(1, raw)) };
}

const isPath = (v: unknown): v is string => typeof v === "string" && v.startsWith("/") && !v.startsWith("//");
const isText = (v: unknown): v is string => typeof v === "string" && v.length > 0;

/** The answer: malformed hits dropped (no id, title, kind or path `url`; a bad optional field is left out), cut to `limit`, in order. */
export function searchAnswer(app: string, hits: readonly unknown[], limit: number = SEARCH_DEFAULT_LIMIT): SearchAnswer {
  const max = Math.min(SEARCH_MAX_LIMIT, Math.max(1, Math.trunc(limit) || SEARCH_DEFAULT_LIMIT));
  const items: SearchHit[] = [];
  for (const h of hits) {
    if (items.length >= max) break;
    if (typeof h !== "object" || h === null) continue;
    const x = h as Record<string, unknown>;
    if (!isText(x.id) || !isText(x.title) || !isText(x.kind) || !isPath(x.url)) continue;
    const hit: SearchHit = { id: x.id, title: x.title, kind: x.kind, url: x.url };
    if (isText(x.subtitle)) hit.subtitle = x.subtitle;
    if (typeof x.date === "number" && Number.isFinite(x.date)) hit.date = Math.trunc(x.date);
    if (isPath(x.thumb)) hit.thumb = x.thumb;
    items.push(hit);
  }
  return { app, items };
}

/** Lower case, accents removed (`Café` and `cafe` match). */
export function fold(s: string): string {
  return s.normalize("NFD").replace(/\p{M}+/gu, "").toLowerCase();
}

const alnum = /[\p{L}\p{N}]/u;

/** A field of an item: a key holding a string, or a function giving text. */
export type SearchField<T> = (keyof T & string) | ((item: T) => string | null | undefined);

/**
 * Items matching `q`, best first. The first field is the title: a title starting with the query comes first,
 * then one with a word starting with it, then one containing it, then a match in any other field.
 * Accent- and case-insensitive; stable (ties keep their order); an empty query matches nothing.
 */
export function rank<T>(items: readonly T[], q: string, fields: readonly SearchField<T>[]): T[] {
  const needle = fold(q.trim());
  if (!needle) return [];
  const text = (item: T, f: SearchField<T>): string => {
    const v = typeof f === "function" ? f(item) : (item as Record<string, unknown>)[f];
    return typeof v === "string" ? fold(v) : "";
  };
  const scored: { item: T; tier: number; i: number }[] = [];
  items.forEach((item, i) => {
    const title = fields.length ? text(item, fields[0]!) : "";
    let tier = -1;
    if (title.startsWith(needle)) tier = 0;
    else if (title.includes(needle)) {
      tier = 2;
      for (let at = title.indexOf(needle); at >= 0; at = title.indexOf(needle, at + 1)) {
        const prev = Array.from(title.slice(0, at)).pop();
        if (prev === undefined || !alnum.test(prev)) {
          tier = 1;
          break;
        }
      }
    } else if (fields.slice(1).some((f) => text(item, f).includes(needle))) tier = 3;
    if (tier >= 0) scored.push({ item, tier, i });
  });
  return scored.sort((a, b) => a.tier - b.tier || a.i - b.i).map((s) => s.item);
}

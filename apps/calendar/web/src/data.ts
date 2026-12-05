// A small shared cache of what the server answered, by key ("calendars", "events:<from>:<to>",
// "reminders:list:<id>"): screens read it with useData, keep showing the last answer while asking again,
// and changes write into it at once (optimistic) before the server confirms.
import { useEffect, useSyncExternalStore } from "react";

interface Entry {
  data?: unknown;
  error?: Error;
  loading?: Promise<void>;
  stale: boolean;
}

const cache = new Map<string, Entry>();
const fetchers = new Map<string, () => Promise<unknown>>();
const listeners = new Set<() => void>();
let version = 0;
const notify = () => {
  version++;
  listeners.forEach((l) => l());
};

function load(key: string) {
  const fetcher = fetchers.get(key);
  if (!fetcher) return;
  const e = cache.get(key) ?? { stale: true };
  if (e.loading) return;
  e.stale = false;
  // asked again while this answer was on its way: ask once more after it
  const done = (next: Entry) => {
    const again = e.stale;
    cache.set(key, next);
    if (again) load(key);
    notify();
  };
  e.loading = fetcher().then(
    (data) => done({ data, stale: false }),
    (error: Error) => done({ data: e.data, error, stale: false }),
  );
  cache.set(key, e);
}

/** What the server says for `key` (asked with `fetcher` when missing or stale), the last answer meanwhile. */
export function useData<T>(key: string | null, fetcher: () => Promise<T>): { data: T | undefined; error: Error | undefined } {
  useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => version,
  );
  if (key) fetchers.set(key, fetcher);
  const e = key ? cache.get(key) : undefined;
  useEffect(() => {
    if (!key) return;
    const cur = cache.get(key);
    if (!cur || (cur.stale && !cur.loading)) load(key);
  });
  return { data: e?.data as T | undefined, error: e?.error };
}

/** Peek without subscribing. */
export const peek = <T>(key: string) => cache.get(key)?.data as T | undefined;

/** Ask again for every key starting with one of these prefixes (all keys when none given). */
export function invalidate(...prefixes: string[]) {
  for (const [k, e] of cache) {
    if (prefixes.length && !prefixes.some((p) => k.startsWith(p))) continue;
    e.stale = true;
    if (!e.loading) load(k);
  }
  notify();
}

/** Change the cached answers of every key starting with `prefix` at once (an optimistic change). */
export function mutate<T>(prefix: string, fn: (old: T) => T) {
  for (const [k, e] of cache) {
    if (!k.startsWith(prefix) || e.data === undefined) continue;
    e.data = fn(e.data as T);
  }
  notify();
}

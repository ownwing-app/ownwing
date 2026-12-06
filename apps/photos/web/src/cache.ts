// Pages keep what they last showed: coming back to a page paints its last data at once, then
// refreshes it. A page refreshes when the library changes ("photos:changed") while it is open.
import { useCallback, useEffect, useState } from "react";
import { api } from "./api";

const store = new Map<string, unknown>();
const inflight = new Map<string, Promise<unknown>>();

/** One request at a time per address: two parts of a page asking for the same thing share it. */
export function getShared<T>(url: string): Promise<T> {
  let p = inflight.get(url) as Promise<T> | undefined;
  if (!p) {
    p = api.get<T>(url).then((v) => {
      store.set(url, v);
      return v;
    }).finally(() => inflight.delete(url));
    inflight.set(url, p);
  }
  return p;
}

/** The data at `url` (null until the first answer), and a function to fetch it again. */
export function useCached<T>(url: string | null): [T | null, () => void] {
  const [got, setGot] = useState<{ url: string; v: T } | null>(() => (url && store.has(url) ? { url, v: store.get(url) as T } : null));
  const load = useCallback(() => {
    if (!url) return;
    getShared<T>(url).then((v) => setGot({ url, v })).catch(() => {});
  }, [url]);
  useEffect(() => {
    load();
    window.addEventListener("photos:changed", load);
    return () => window.removeEventListener("photos:changed", load);
  }, [load]);
  if (!url) return [null, load];
  if (got?.url === url) return [got.v, load];
  return [store.has(url) ? (store.get(url) as T) : null, load];
}


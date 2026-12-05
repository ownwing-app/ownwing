// The read-only offline cache (packages/contracts/ui/README.md § 12): for each person and extension, the
// last document of each screen and its sources' values, in IndexedDB; at most 50 MB per person per
// extension, the least recently opened go first; signing out deletes the person's.
import type { Json, ScreenDocument } from "@ownwing/sdk/ui";

export const CACHE_LIMIT = 50 * 1024 * 1024;

export interface CachedScreen {
  doc: ScreenDocument;
  data: Record<string, Json>;
  /** an instant */
  updatedAt: string;
}

export interface Entry {
  key: string;
  size: number;
  opened: number;
}

/** Which keys to delete so the rest fits in `limit`: the least recently opened first. */
export function pickEvictions(entries: Entry[], limit = CACHE_LIMIT): string[] {
  let total = entries.reduce((n, e) => n + e.size, 0);
  const out: string[] = [];
  for (const e of [...entries].sort((a, b) => a.opened - b.opened)) {
    if (total <= limit) break;
    out.push(e.key);
    total -= e.size;
  }
  return out;
}

export interface ScreenCache {
  get(path: string): Promise<CachedScreen | null>;
  put(path: string, screen: CachedScreen): Promise<void>;
  /** the person's whole cache (signing out) */
  clear(): Promise<void>;
}

/** A cache that remembers nothing (a screen or source that says `cache: false`, or no IndexedDB). */
export const noCache: ScreenCache = { get: async () => null, put: async () => {}, clear: async () => {} };

/** In memory: tests, and the fallback when IndexedDB is refused (a private window). */
export function memoryCache(limit = CACHE_LIMIT): ScreenCache & { entries(): Entry[] } {
  const m = new Map<string, { screen: CachedScreen; size: number; opened: number }>();
  return {
    async get(path) {
      const e = m.get(path);
      if (!e) return null;
      e.opened = Date.now();
      return e.screen;
    },
    async put(path, screen) {
      m.set(path, { screen, size: JSON.stringify(screen).length, opened: Date.now() });
      for (const k of pickEvictions(this.entries(), limit)) m.delete(k);
    },
    async clear() {
      m.clear();
    },
    entries: () => [...m].map(([key, v]) => ({ key, size: v.size, opened: v.opened })),
  };
}

const DB = "ownwing-ui";
const STORE = "screens";

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE);
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

const done = <T,>(r: IDBRequest<T>) =>
  new Promise<T>((resolve, reject) => {
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });

/** IndexedDB, keyed by `<person>|<extension>|<path>`; any failure behaves as an empty cache. */
export function idbCache(person: string, app: string, limit = CACHE_LIMIT): ScreenCache {
  const prefix = `${person}|${app}|`;
  type Row = { screen: CachedScreen; size: number; opened: number };
  return {
    async get(path) {
      try {
        const db = await open();
        const tx = db.transaction(STORE, "readwrite");
        const row = (await done(tx.objectStore(STORE).get(prefix + path))) as Row | undefined;
        if (row) tx.objectStore(STORE).put({ ...row, opened: Date.now() }, prefix + path);
        return row?.screen ?? null;
      } catch {
        return null;
      }
    },
    async put(path, screen) {
      try {
        const db = await open();
        const tx = db.transaction(STORE, "readwrite");
        const store = tx.objectStore(STORE);
        store.put({ screen, size: JSON.stringify(screen).length, opened: Date.now() } satisfies Row, prefix + path);
        const range = IDBKeyRange.bound(prefix, `${prefix}￿`);
        const keys = (await done(store.getAllKeys(range))) as string[];
        const rows = (await done(store.getAll(range))) as Row[];
        const entries = keys.map((key, i) => ({ key, size: rows[i]!.size, opened: rows[i]!.opened }));
        for (const k of pickEvictions(entries, limit)) store.delete(k);
      } catch {
        /* a full or refused store: nothing is kept */
      }
    },
    async clear() {
      try {
        const db = await open();
        db.transaction(STORE, "readwrite").objectStore(STORE).delete(IDBKeyRange.bound(prefix, `${prefix}￿`));
      } catch {
        /* nothing to clear */
      }
    },
  };
}

/** What the renderer is online or offline as: set by every request's outcome (README § 12). */
export class Connectivity {
  offline = typeof navigator !== "undefined" && navigator.onLine === false;
  private subs = new Set<(offline: boolean) => void>();
  set(offline: boolean) {
    if (offline === this.offline) return;
    this.offline = offline;
    for (const f of this.subs) f(offline);
  }
  subscribe(f: (offline: boolean) => void) {
    this.subs.add(f);
    return () => {
      this.subs.delete(f);
    };
  }
}

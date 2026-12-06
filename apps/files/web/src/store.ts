// What the app knows about the drive, kept between pages so going back is instant: every folder
// seen (shown at once, then checked with the server's ETag), and the lists (Recent, Starred, Trash,
// search). The server's event stream says which folders changed anywhere (another tab, the phone,
// an upload finishing, the NAS itself), and only those are fetched again.
import { useEffect, useSyncExternalStore } from "react";
import { api, ApiError, type Listing, type Node } from "./api";
import { viewer } from "./ui";
import { t } from "./i18n";

type Entry = { data?: Listing; error?: string; loading: boolean; at: number };

const folders = new Map<number, Entry>();
const lists = new Map<string, { items?: Node[]; error?: string; loading: boolean; at: number }>();
const listeners = new Set<() => void>();
let version = 0;
const bump = () => {
  version++;
  listeners.forEach((l) => l());
};

export function subscribe(l: () => void) {
  listeners.add(l);
  return () => listeners.delete(l);
}
const snapshot = () => version;
export const useStoreVersion = () => useSyncExternalStore(subscribe, snapshot);

const inflight = new Map<number, Promise<void>>();
/** Folders asked for again while a fetch was running: that fetch may predate the change. */
const again = new Set<number>();
/** Changes made on screen per folder; a fetch that started before one never overwrites it. */
const edits = new Map<number, number>();
const PAGE = 2000;

/** Fetches a folder (every page of it); a folder already shown stays on screen meanwhile. */
export function loadFolder(id: number): Promise<void> {
  const running = inflight.get(id);
  if (running) {
    // the running fetch may have left before the change that asks for this one: fetch once more after it
    again.add(id);
    return running.then(() => inflight.get(id));
  }
  const mark = edits.get(id) ?? 0;
  const e = folders.get(id) ?? { loading: true, at: 0 };
  e.loading = true;
  folders.set(id, e);
  const p = (async () => {
    try {
      const first = await api.get<Listing>(`/api/nodes/${id}/children?limit=${PAGE}`);
      let items = first.items;
      // big folders arrive page by page; the first page is shown while the rest come
      if (first.total > items.length) {
        folders.set(id, { data: { ...first, items }, loading: true, at: Date.now() });
        bump();
        for (let off = items.length; off < first.total; off += PAGE) {
          const next = await api.get<Listing>(`/api/nodes/${id}/children?limit=${PAGE}&offset=${off}`);
          items = items.concat(next.items);
          if (!next.items.length) break;
        }
      }
      if ((edits.get(id) ?? 0) !== mark && folders.get(id)?.data) again.add(id);
      else folders.set(id, { data: { ...first, items }, loading: false, at: Date.now() });
    } catch (err) {
      folders.set(id, { ...folders.get(id), error: (err as Error).message, loading: false, at: Date.now() });
      if (err instanceof ApiError && err.status === 404) folders.get(id)!.data = undefined;
    } finally {
      inflight.delete(id);
      if (again.delete(id)) void loadFolder(id);
      bump();
    }
  })();
  inflight.set(id, p);
  return p;
}

export function useFolder(id: number) {
  useStoreVersion();
  useEffect(() => {
    const e = folders.get(id);
    if (!e || Date.now() - e.at > 1000) void loadFolder(id);
  }, [id]);
  return folders.get(id) ?? { loading: true, at: 0 };
}

export const peekFolder = (id: number) => folders.get(id)?.data;

/** Changes a folder on screen before the server answers (and back, if it refuses). */
export function patchFolder(id: number, fn: (items: Node[]) => Node[]) {
  const e = folders.get(id);
  if (!e?.data) return;
  edits.set(id, (edits.get(id) ?? 0) + 1);
  const items = fn(e.data.items);
  folders.set(id, { ...e, data: { ...e.data, items, total: items.length } });
  bump();
}

/** Applies a change to an item wherever it is shown. */
export function patchNode(id: number, patch: Partial<Node>) {
  for (const [fid, e] of folders) {
    if (e.data?.items.some((n) => n.id === id)) patchFolder(fid, (items) => items.map((n) => (n.id === id ? { ...n, ...patch } : n)));
  }
  for (const [k, l] of lists) {
    if (l.items?.some((n) => n.id === id)) lists.set(k, { ...l, items: l.items.map((n) => (n.id === id ? { ...n, ...patch } : n)) });
  }
  // the open viewer holds its own copy of the list it came from
  const v = viewer.get();
  if (v?.items.some((n) => n.id === id)) viewer.set({ ...v, items: v.items.map((n) => (n.id === id ? { ...n, ...patch } : n)) });
  bump();
}

/** Takes items out of every list on screen (trashed, moved away). */
export function dropNodes(ids: number[], from?: number) {
  const gone = new Set(ids);
  for (const [fid, e] of folders) {
    if ((from === undefined || fid === from) && e.data?.items.some((n) => gone.has(n.id))) patchFolder(fid, (items) => items.filter((n) => !gone.has(n.id)));
  }
  for (const [k, l] of lists) if (l.items?.some((n) => gone.has(n.id))) lists.set(k, { ...l, items: l.items.filter((n) => !gone.has(n.id)) });
  // trashed or moved from the viewer: show the next file, or close when none is left
  const v = viewer.get();
  if (v?.items.some((n) => gone.has(n.id))) {
    const items = v.items.filter((n) => !gone.has(n.id));
    viewer.set(items.length ? { items, index: Math.min(v.index, items.length - 1) } : null);
  }
  bump();
}

export function refreshFolders(ids: number[]) {
  for (const id of ids) if (folders.has(id)) void loadFolder(id);
}

/** Recent, Starred, Trash and searches: fetched when shown, again when anything changes. */
export function useList(url: string | null) {
  useStoreVersion();
  const l = url ? lists.get(url) : undefined;
  const stale = !l || l.at === 0;
  useEffect(() => {
    if (!url || !stale) return;
    lists.set(url, { ...(lists.get(url) ?? {}), loading: true, at: Date.now() });
    api
      .get<{ items: Node[] }>(url)
      .then((r) => lists.set(url, { items: r.items, loading: false, at: Date.now() }))
      .catch((e) => lists.set(url, { ...(lists.get(url) ?? {}), error: (e as Error).message, loading: false, at: Date.now() }))
      .finally(bump);
  }, [url, stale]);
  return url ? (l ?? { loading: true, at: 0 }) : { loading: false, at: 0, items: [] as Node[] };
}

/** Something changed: every list is fetched again when next shown (the one on screen now). */
export function staleLists() {
  for (const [k, l] of lists) lists.set(k, { ...l, at: 0 });
  bump();
}

// ---------- the server's live changes ----------

let es: EventSource | null = null;
export function listen() {
  if (es || typeof EventSource === "undefined") return;
  es = new EventSource("/api/events");
  es.onmessage = (m) => {
    try {
      const ev = JSON.parse(m.data) as { type: string; folders?: number[]; shared?: string };
      // sharing (sharing.ts) follows the same stream: what is shared with this person changed
      dispatchEvent(new CustomEvent("files:event", { detail: ev }));
      if (ev.type === "shared") {
        // a new grant's folder is followed from a new stream
        es?.close();
        es = null;
        setTimeout(listen, 300);
        return;
      }
      if (ev.shared) return;
      if (ev.type === "changed") {
        refreshFolders((ev.folders ?? []).filter((f) => f > 0));
        staleLists();
      }
      if (ev.type === "hello") {
        // (re)connected: anything may have changed while away
        refreshFolders([...folders.keys()]);
        staleLists();
      }
    } catch {
      /* ignore */
    }
  };
}

/** The folders shown in the move dialog: folder children only. */
export async function subfolders(id: number): Promise<Listing> {
  const cached = folders.get(id)?.data;
  if (cached) return { ...cached, items: cached.items.filter((n) => n.folder) };
  await loadFolder(id);
  const d = folders.get(id)?.data;
  if (!d) throw new Error(folders.get(id)?.error ?? t("files.error.folder_gone", "That folder isn't here any more."));
  return { ...d, items: d.items.filter((n) => n.folder) };
}

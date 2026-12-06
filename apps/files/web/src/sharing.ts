// Sharing (P2, packages/contracts/files/README.md § Sharing): grants to people and the family, Shared with
// me and its shortcuts, the family space, links, and activity. What is shared with this person is
// kept here between pages and fetched again when the server's event stream says it changed
// (`{"type":"shared"}`, or `{"type":"changed","shared":<key>}` for a shared folder).
import { useEffect, useSyncExternalStore } from "react";
import { api, type Crumb, type Node } from "./api";

export type Role = "viewer" | "editor";

/** The suite's sharing shape (tools/agent/design/workspace.md § 3.4). */
export interface Grantee {
  kind: "person" | "family";
  sub: string;
  name?: string;
}

export interface Grant {
  id: string;
  grantee: Grantee;
  role: Role;
  createdAt: number;
}

export interface Someone {
  sub: string;
  username: string;
  name: string;
  family: boolean;
}

export interface Link {
  id: string;
  kind: "view" | "request";
  space: "own" | "family";
  node: { id: number; name: string; folder: boolean; kind: string } | null;
  expiresAt: number | null;
  expired: boolean;
  password: boolean;
  downloads: boolean;
  by: string;
  createdAt: number;
  opened: number;
  uploads: number;
  /** only in the answer that made it: the address, shown once */
  url?: string;
}

export interface Sharing {
  grants: Grant[];
  links: Link[];
  canShare: boolean;
  canLink: boolean;
}

export interface SharedItem {
  id: string;
  role: Role;
  owner: { sub: string; name: string };
  node: Node;
  sharedAt: number;
  shortcut: boolean;
  viaFamily: boolean;
}

export interface SharedListing {
  folder: Node;
  path: Crumb[];
  items: Node[];
  total: number;
  role: Role;
  downloads: boolean;
}

export interface Activity {
  id: number;
  at: number;
  node: number;
  item: string;
  who: { sub?: string; name: string; link?: boolean };
  what: "upload" | "folder" | "rename" | "move" | "trash" | "restore" | "version" | "share" | "unshare" | "link" | "unlink" | "request" | string;
  detail?: string;
}

/** Where a shared item's API lives: `family` or a grant's id. */
export const sharedBase = (key: string) => `/api/shared/${encodeURIComponent(key)}`;
export const sharedFileUrl = (key: string, n: Pick<Node, "id" | "ver">, download = false) => `${sharedBase(key)}/files/${n.id}?v=${n.ver}${download ? "&download=1" : ""}`;
export const sharedThumbUrl = (key: string, n: Pick<Node, "id" | "ver">) => `${sharedBase(key)}/t/${n.id}/s?v=${n.ver}`;
export const sharedZipUrl = (key: string, ids: (number | "root")[]) => `${sharedBase(key)}/zip?ids=${ids.join(",")}`;

// ---------- a small store ----------

const listeners = new Set<() => void>();
let version = 0;
const bump = () => {
  version++;
  listeners.forEach((l) => l());
};
const useVersion = () =>
  useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => version,
  );

let shared: { items?: SharedItem[]; family?: boolean; error?: string; at: number } = { at: 0 };
let sharedLoading = false;

export function loadShared() {
  if (sharedLoading) return;
  sharedLoading = true;
  api
    .get<{ items: SharedItem[]; family: boolean }>("/api/shared")
    .then(
      (r) => (shared = { items: r.items, family: r.family, at: Date.now() }),
      (e) => (shared = { ...shared, error: (e as Error).message, at: Date.now() }),
    )
    .finally(() => {
      sharedLoading = false;
      bump();
    });
}

/** Shared with me, and whether the family space is this person's. */
export function useShared() {
  useVersion();
  useEffect(() => {
    if (!shared.at) loadShared();
  }, []);
  return shared;
}

const folders = new Map<string, { data?: SharedListing; error?: string; at: number }>();
const fkey = (key: string, id: number | "root") => `${key}:${id}`;

export function loadSharedFolder(key: string, id: number | "root") {
  const k = fkey(key, id);
  const e = folders.get(k) ?? { at: 0 };
  folders.set(k, { ...e, at: e.at || 1 });
  api.get<SharedListing>(`${sharedBase(key)}/nodes/${id}/children`).then(
    (r) => {
      folders.set(k, { data: r, at: Date.now() });
      // the root is also kept under its own id, so a live change to it finds it
      if (id === "root") folders.set(fkey(key, r.folder.id), { data: r, at: Date.now() });
      bump();
    },
    (err) => {
      folders.set(k, { error: (err as Error).message, at: Date.now() });
      bump();
    },
  );
}

export function useSharedFolder(key: string, id: number | "root") {
  useVersion();
  const k = fkey(key, id);
  useEffect(() => {
    const e = folders.get(k);
    if (!e || Date.now() - e.at > 1000) loadSharedFolder(key, id);
  }, [k, key, id]);
  return folders.get(k) ?? { at: 0 };
}

/** The server's live changes (store.ts passes them on as `files:event`). */
addEventListener("files:event", (e) => {
  const ev = (e as CustomEvent<{ type: string; shared?: string; folders?: number[] }>).detail;
  if (ev.type === "shared" || ev.type === "hello") {
    loadShared();
    if (ev.type === "hello") for (const k of folders.keys()) folders.set(k, { ...folders.get(k)!, at: 0 });
    bump();
  }
  if (ev.type === "changed" && ev.shared) {
    for (const f of ev.folders ?? []) {
      const hit = folders.get(fkey(ev.shared, f));
      if (hit) loadSharedFolder(ev.shared, f);
      // the root may be shown as "root"
      const root = folders.get(fkey(ev.shared, "root"));
      if (root?.data?.folder.id === f) loadSharedFolder(ev.shared, "root");
    }
    loadShared();
  }
});

// ---------- calls ----------

export const people = () => api.get<{ people: Someone[]; family: boolean }>("/api/people");
/** The share sheet's data: an own item's, or (`family`) a family space item's. */
export const sharingOf = (id: number, family = false) => api.get<Sharing>(family ? `${sharedBase("family")}/nodes/${id}/sharing` : `/api/nodes/${id}/sharing`);
export const grant = (id: number, grantee: Grantee, role: Role) => api.post<{ grant: Grant }>(`/api/nodes/${id}/grants`, { grantee: { kind: grantee.kind, sub: grantee.sub }, role });
export const setRole = (grantId: string, role: Role) => api.patch<{ grant: Grant }>(`/api/grants/${grantId}`, { role });
export const ungrant = (grantId: string) => api.del<{ ok: true }>(`/api/grants/${grantId}`);
export const shortcut = (key: string, on: boolean) => (on ? api.put(`${sharedBase(key)}/shortcut`, new Blob([])) : api.del(`${sharedBase(key)}/shortcut`)).then(() => loadShared());
export const links = () => api.get<{ links: Link[] }>("/api/links");
export const makeLink = (b: { node: number; space?: "family"; kind: "view" | "request"; expiresAt?: number | null; password?: string | null; downloads?: boolean }) =>
  api.post<{ link: Link }>("/api/links", b);
export const changeLink = (id: string, b: { expiresAt?: number | null; password?: string | null; downloads?: boolean }) => api.patch<{ link: Link }>(`/api/links/${id}`, b);
export const removeLink = (id: string) => api.del<{ ok: true }>(`/api/links/${id}`);
export const activityOf = (id: number, key?: string) => api.get<{ items: Activity[] }>(key ? `${sharedBase(key)}/nodes/${id}/activity` : `/api/nodes/${id}/activity`);

/** Uploads one file through `<base>/uploads` (a shared folder's, a file request's): the manifest,
 * then each chunk with its SHA-256, in order. `onProgress` gets 0…1; `http` is the public page's
 * client on a link (no sign-in). */
export async function uploadVia(base: string, file: File, body: Record<string, unknown>, onProgress?: (f: number) => void, http: Pick<typeof api, "post" | "put"> = api): Promise<{ done: boolean; node?: Node }> {
  const st = await http.post<{ id: string; chunk: number; chunks: number }>(`${base}/uploads`, { name: file.name, size: file.size, mtime: file.lastModified, ...body });
  let last: { done: boolean; node?: Node } = { done: false };
  for (let n = 0; n < st.chunks; n++) {
    const part = await file.slice(n * st.chunk, Math.min(file.size, (n + 1) * st.chunk)).arrayBuffer();
    const headers: Record<string, string> = {};
    if (globalThis.crypto?.subtle) {
      const d = new Uint8Array(await crypto.subtle.digest("SHA-256", part));
      let s = "";
      for (const b of d) s += String.fromCharCode(b);
      headers["Content-Digest"] = `sha-256=:${btoa(s)}:`;
    }
    last = await http.put<{ done: boolean; node?: Node }>(`${base}/uploads/${st.id}/${n}`, part, { headers });
    onProgress?.((n + 1) / st.chunks);
  }
  return last;
}

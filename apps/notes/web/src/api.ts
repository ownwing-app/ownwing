// The typed client for Notes' server (packages/contracts/notes/README.md). Every change sends X-Notes: 1
// (the server refuses changes without it: a cross-site form can't add a header). A 401 means
// OwnWing ID must vouch again: the browser goes through /auth/login and comes back to the same page.
import { t } from "./i18n";

export type Role = "owner" | "editor" | "viewer";

export interface Person {
  sub: string;
  username: string;
  name: string;
  scopes?: string[];
}

export interface Me {
  person: Person & { scopes: string[] };
  scopes: string[];
  theme?: "system" | "light" | "dark";
  locale?: string | null;
  storage?: { used: number; notes: number; attachments: number; versions: number };
  trashDays?: number;
}

export interface Owner {
  sub: string;
  name: string;
}

export interface Folder {
  id: string;
  parent: string | null;
  name: string;
  count: number;
  createdAt: number;
  updatedAt: number;
  role: Role;
  shared: boolean;
  owner?: Owner;
}

export interface NoteSummary {
  id: string;
  folder: string | null;
  title: string;
  snippet: string;
  tags: string[];
  pinned: boolean;
  locked: boolean;
  createdAt: number;
  updatedAt: number;
  trashedAt?: number;
  thumb?: string;
  role: Role;
  shared: boolean;
  owner?: Owner;
  words: number;
}

export interface Run {
  text: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
  code?: boolean;
  color?: string;
  link?: string;
}

export type Block =
  | { type: "paragraph" | "quote"; runs: Run[] }
  | { type: "heading"; level: number; runs: Run[] }
  | { type: "bullet" | "ordered"; indent?: number; runs: Run[] }
  | { type: "check"; checked: boolean; indent?: number; runs: Run[] }
  | { type: "code"; language?: string; text: string }
  | { type: "divider" }
  | { type: "image"; attachment: string; name?: string }
  | { type: "file"; attachment: string; name?: string; size?: number; mime?: string }
  | { type: "table"; rows: string[][] };

export interface Note extends NoteSummary {
  doc: string;
  version: string;
  blocks: Block[];
}

export interface Grantee {
  kind: "person" | "family";
  sub: string;
}

export interface Grant {
  grantee: Grantee;
  role: "viewer" | "editor";
}

export interface Version {
  id: string;
  createdAt: number;
  by: { sub: string; name: string };
  title: string;
  words: number;
}

export interface Attachment {
  id: string;
  name: string;
  mime: string;
  size: number;
}

export type View = "all" | "pinned" | "recent" | "trash" | "shared" | "locked";

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
    /** a locked note: the session needs a fresh check with OwnWing ID first */
    public stepUp = false,
  ) {
    super(message);
  }
}

/** What OwnWing ID's logout hands back (`?state=signedout`) so Notes shows its signed-out card. */
const SIGNED_OUT = "signedout";

let leaving = false;

/** Off to OwnWing ID, to come back here (silently when its session is still fresh). */
export function signIn() {
  if (leaving) return;
  leaving = true;
  const q = new URLSearchParams(location.search);
  if (q.get("state") === SIGNED_OUT) q.delete("state");
  const rest = q.toString();
  const back = location.pathname + (rest ? `?${rest}` : "");
  location.href = `/auth/login?next=${encodeURIComponent(back)}`;
}

/** A fresh check at OwnWing ID (Face ID or the passcode again), back on this note to unlock it. */
export function confirmIdentity(noteId: string) {
  const back = `/note/${noteId}?unlock=1`;
  location.href = `/auth/login?prompt=login&max_age=0&next=${encodeURIComponent(back)}`;
}

/** Still here after leaving for OwnWing ID (it's slow or out of reach): stop, and let the button
 * start a new sign-in. */
export function stayHere() {
  window.stop();
  leaving = false;
}

async function request<T>(method: string, url: string, body?: unknown, extra?: { headers?: Record<string, string>; signal?: AbortSignal }): Promise<T> {
  const headers: Record<string, string> = { "X-Notes": "1" };
  const raw = body instanceof Blob || body instanceof ArrayBuffer || body instanceof Uint8Array;
  if (body !== undefined && !raw) headers["Content-Type"] = "application/json";
  let res: Response;
  try {
    res = await fetch(url, {
      method,
      headers: { ...headers, ...extra?.headers },
      body: body === undefined ? undefined : raw ? (body as BodyInit) : JSON.stringify(body),
      credentials: "same-origin",
      signal: extra?.signal,
    });
  } catch (e) {
    if ((e as Error).name === "AbortError") throw e;
    throw new ApiError(0, t("notes.error.offline", "The server isn't answering. Check your connection."));
  }
  if (res.status === 401 && !url.startsWith("/api/me")) signIn();
  if (!res.ok) {
    let msg = `${res.status} ${res.statusText}`;
    let stepUp = false;
    try {
      const j = await res.json();
      msg = j.error ?? msg;
      stepUp = j.stepUp === true;
    } catch {
      /* not JSON */
    }
    throw new ApiError(res.status, msg, stepUp);
  }
  return (await res.json()) as T;
}

/** OwnWing ID: the account, reached through Notes' server, which knows its address. */
export const OWNWING_ID_ACCOUNT = "/auth/account";
/** OwnWing ID's launcher: the avatar menu's All apps. */
export const OWNWING_ID_APPS = "/auth/apps";

/** Back from signing out: the signed-out card, not straight into a new sign-in. */
export function signedOut(search: string): boolean {
  return new URLSearchParams(search).get("state") === SIGNED_OUT;
}

/** Sign out: end Notes' session, then this browser's OwnWing sign-in, back on the signed-out card. */
export function signOut() {
  void api.post("/api/logout").finally(() => {
    location.href = "/auth/logout";
  });
}

export const api = {
  get: <T>(url: string, init?: { signal?: AbortSignal }) => request<T>("GET", url, undefined, init),
  post: <T>(url: string, body?: unknown, init?: { headers?: Record<string, string> }) => request<T>("POST", url, body ?? {}, init),
  put: <T>(url: string, body: unknown) => request<T>("PUT", url, body),
  patch: <T>(url: string, body: unknown) => request<T>("PATCH", url, body),
  del: <T>(url: string) => request<T>("DELETE", url),
};

export const attachmentUrl = (id: string) => `/api/attachments/${id}`;
export const exportUrl = (kind: "note" | "folder", id: string, format: "md" | "pdf") => `/api/${kind === "note" ? "notes" : "folders"}/${id}/export?format=${format}`;

/** Sends a file to the note; the server keeps it beside the note. */
export function upload(noteId: string, file: File) {
  return api.post<{ attachment: Attachment }>(`/api/attachments?note=${encodeURIComponent(noteId)}`, file, {
    headers: { "Content-Type": file.type || "application/octet-stream", "X-Filename": encodeURIComponent(file.name || "file") },
  });
}

/** Starts a download without leaving the page. */
export function download(url: string) {
  const a = document.createElement("a");
  a.href = url;
  a.rel = "noopener";
  a.download = "";
  document.body.appendChild(a);
  a.click();
  a.remove();
}

/** Base64 of bytes, and back (the live socket's Yjs and awareness updates). */
export function toB64(u: Uint8Array): string {
  let s = "";
  for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode(...u.subarray(i, i + 0x8000));
  return btoa(s);
}

export function fromB64(s: string): Uint8Array {
  const bin = atob(s);
  const u = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
  return u;
}

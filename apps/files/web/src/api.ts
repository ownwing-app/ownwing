// The typed client for Files' server (packages/contracts/files/README.md). Every change sends X-Files: 1 (the
// server refuses changes without it: a cross-site form can't add a header). A 401 means OwnWing ID
// must vouch again: the browser goes through /auth/login and comes back to the same page.

import { t } from "./i18n";

export type Kind = "folder" | "image" | "video" | "audio" | "pdf" | "doc" | "sheet" | "slides" | "text" | "code" | "archive" | "other";

export interface Node {
  id: number;
  parent: number | null;
  name: string;
  folder: boolean;
  size: number;
  mtime: number;
  added: number;
  kind: Kind;
  mime: string;
  starred: boolean;
  color?: string;
  emoji?: string;
  trashed_at?: number;
  opened_at?: number;
  ver: string;
  thumb: boolean;
  /** in a top-level folder another OwnWing app uses: that app's id ("photos", an extension's) */
  app?: string;
  /** Files only reads it (a read-only app folder): open, download, star; no rename, move or trash */
  readonly?: boolean;
  /** lists outside a folder (Recent, Starred, Trash, search) name the item's folder */
  folderName?: string | null;
  /** its tags, as typed (P3) */
  tags?: string[];
  /** the person's Vault (P3): it opens after a fresh OwnWing ID check */
  vault?: boolean;
  /** a search hit inside the file: the passage, each match between U+0002 and U+0003 */
  snippet?: string;
  /** P4, search only: found by its words, by its meaning, or both (absent: words only) */
  match?: "words" | "meaning" | "both";
  /** P4: what the document is, when the rules recognise it */
  doctype?: DocType;
  /** P4: why the guard flagged it */
  sensitive?: Sensitive[];
  /** P4, similar files: how alike (0–1), and whether it's an exact copy */
  similarity?: number;
  copy?: boolean;
}

export interface Crumb {
  id: number;
  name: string;
}

export interface Listing {
  folder: Node;
  path: Crumb[];
  items: Node[];
  total: number;
  offset: number;
}

export interface Me {
  person: { sub: string; username: string; name: string; scopes: string[] };
  scopes: string[];
  drive: boolean;
  storage?: { used: number; trash: number; quota: number | null; diskFree: number; diskTotal: number };
  location?: string;
  trashDays?: number;
  chunk?: number;
  /** the suite's light or dark, set in OwnWing ID (look.ts applies it) */
  theme?: "system" | "light" | "dark";
  /** the person's language (a BCP 47 tag) set in OwnWing ID; null or absent = automatic */
  locale?: string | null;
}

export interface Details {
  node: Node;
  path: Crumb[];
  where: string;
  contents?: { files: number; folders: number; bytes: number };
}

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

/** What OwnWing ID's logout hands back (`?state=signedout`) so Files shows its signed-out card. */
const SIGNED_OUT = "signedout";

let leaving = false;

/** Off to OwnWing ID, to come back here (silently when its session is still fresh). */
export function signIn() {
  if (leaving) return;
  leaving = true;
  // back to this page, but not to the signed-out card
  const q = new URLSearchParams(location.search);
  q.delete("signedout");
  if (q.get("state") === SIGNED_OUT) q.delete("state");
  const rest = q.toString();
  const back = location.pathname + (rest ? `?${rest}` : "");
  location.href = `/auth/login?next=${encodeURIComponent(back)}`;
}

/** Still here after leaving for OwnWing ID (it's slow or out of reach): stop, and let the button
 * start a new sign-in. */
export function stayHere() {
  window.stop();
  leaving = false;
}

async function request<T>(method: string, url: string, body?: unknown, extra?: RequestInit): Promise<T> {
  const headers: Record<string, string> = { "X-Files": "1" };
  if (body !== undefined && !(body instanceof Blob) && !(body instanceof ArrayBuffer)) headers["Content-Type"] = "application/json";
  let res: Response;
  try {
    res = await fetch(url, {
      method,
      headers: { ...headers, ...(extra?.headers as Record<string, string> | undefined) },
      body: body === undefined ? undefined : body instanceof Blob || body instanceof ArrayBuffer ? body : JSON.stringify(body),
      credentials: "same-origin",
      signal: extra?.signal,
    });
  } catch (e) {
    if ((e as Error).name === "AbortError") throw e;
    throw new ApiError(0, t("files.error.offline", "The server isn't answering. Check your connection."));
  }
  if (res.status === 401 && !url.startsWith("/api/me")) signIn();
  if (!res.ok) {
    let msg = `${res.status} ${res.statusText}`;
    try {
      msg = (await res.json()).error ?? msg;
    } catch {
      /* not JSON */
    }
    throw new ApiError(res.status, msg);
  }
  return (await res.json()) as T;
}

/** OwnWing ID: the account (passcode, passkeys, devices, light or dark), reached through Files' server, which knows its address. */
export const OWNWING_ID_ACCOUNT = "/auth/account";

/** OwnWing ID's launcher, every app this person may open: the avatar menu's All apps, through Files' server. */
export const OWNWING_ID_APPS = "/auth/apps";

/** Back from signing out: the signed-out card, not straight into a new sign-in. `?signedout` is the
 * older address of it (before OpenID Connect logout), still honoured. */
export function signedOut(search: string): boolean {
  const q = new URLSearchParams(search);
  return q.has("signedout") || q.get("state") === SIGNED_OUT;
}

/** Sign out: end Files' session, then this browser's OwnWing sign-in (OpenID Connect logout), and
 * come back to Files' signed-out card (`/?state=signedout`), not straight into a new sign-in. */
export function signOut() {
  void api.post("/api/logout").finally(() => {
    // the server knows OwnWing ID's address: it sends the browser there, and back with ?state=signedout
    location.href = "/auth/logout";
  });
}

export const api = {
  get: <T>(url: string, init?: RequestInit) => request<T>("GET", url, undefined, init),
  post: <T>(url: string, body?: unknown, init?: RequestInit) => request<T>("POST", url, body ?? {}, init),
  put: <T>(url: string, body: Blob | ArrayBuffer, init?: RequestInit) => request<T>("PUT", url, body, init),
  patch: <T>(url: string, body: unknown) => request<T>("PATCH", url, body),
  putJson: <T>(url: string, body: unknown) => request<T>("PUT", url, body),
  del: <T>(url: string) => request<T>("DELETE", url),
};

export const fileUrl = (n: Pick<Node, "id" | "ver">, download = false) => `/api/files/${n.id}?v=${n.ver}${download ? "&download=1" : ""}`;
export const thumbUrl = (n: Pick<Node, "id" | "ver">, size: "s" | "m" | "l" = "s") => `/t/${n.id}/${size}?v=${n.ver}`;
export const zipUrl = (ids: number[]) => `/api/zip?ids=${ids.join(",")}`;
/** What a ZIP of these items would hold, or the server's refusal (413: too much for one ZIP). */
export const zipCheck = (ids: number[]) => api.get<{ items: number; bytes: number }>(`${zipUrl(ids)}&check=1`);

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

// ---------- phase 3: versions, comments, tags, Office previews, the Vault (packages/contracts/files § Phase 3) ----------

export interface Version {
  id: number;
  size: number;
  mtime: number;
  /** when it was replaced and kept */
  created: number;
  by?: string;
  /** the tool that did it for them ("Claude Code"), when a coding agent replaced the file */
  via?: string;
  /** kept forever */
  keep: boolean;
}

/** An earlier day of a folder (a filesystem snapshot), packages/contracts/files § Earlier days. */
export interface SnapshotDay {
  /** 2026-12-01 */
  day: string;
  snapshot: string;
  items: number;
}

export interface SnapshotItem {
  name: string;
  folder: boolean;
  size: number;
  mtime: number;
  /** against the folder now: not there, there but different, there and the same */
  state: "missing" | "changed" | "same";
}

export interface Comment {
  id: number;
  body: string;
  created: number;
  author: { sub: string; name: string; username: string };
  mine: boolean;
}

export interface Run {
  text: string;
  bold?: boolean;
  italic?: boolean;
}

export type Block =
  | { type: "heading"; level: number; runs: Run[] }
  | { type: "paragraph"; runs: Run[] }
  | { type: "item"; ordered: boolean; level: number; runs: Run[] }
  | { type: "table"; rows: string[][] };

export interface OfficePreview {
  kind: "doc" | "sheet" | "slides";
  format: string;
  blocks?: Block[];
  sheets?: { name: string; rows: string[][]; totalRows: number }[];
  slides?: { n: number; title?: string; blocks: Block[]; images: { name: string; url?: string }[] }[];
  truncated: boolean;
}

export interface VaultState {
  node: Node | null;
  open: boolean;
  /** ms */
  until: number | null;
  openMinutes: number;
}

/** The Office kinds the server previews. */
export const OFFICE = /\.(docx|xlsx|pptx|odt|ods|odp)$/i;

/** Saves a text in place; the file's `ver` is the one the editor opened (409 when it changed since). */
export function saveText(n: Pick<Node, "id" | "ver">, text: string) {
  return request<{ node: Node }>("PUT", `/api/nodes/${n.id}/content`, new Blob([text], { type: "text/plain;charset=utf-8" }), { headers: { "If-Match": `"${n.ver}"` } });
}

/** Opens the Vault on the web: a fresh sign-in at OwnWing ID, back on the Vault. */
export function openVault(next = "/vault") {
  location.href = `/auth/login?prompt=login&next=${encodeURIComponent(next)}`;
}

// ---------- phase 4: AI (packages/contracts/files § Phase 4) ----------

export type DocType = "invoice" | "receipt" | "contract" | "id" | "payslip" | "tax" | "statement" | "letter" | "manual" | "screenshot" | "photo";
export type Sensitive = "id" | "iban" | "card";

export interface AiStatus {
  on: boolean;
  /** the models answer: meaning, OCR, similar files */
  ml: boolean;
  /** a GPU with the local language model: ask and summaries */
  gpu: boolean;
  total: number;
  indexed: number;
  running: boolean;
  types: { type: DocType; count: number }[];
  sensitive: number;
}

export interface AiNode {
  indexed: boolean;
  sensitive: Sensitive[];
  ocr: boolean;
  doctype?: DocType;
  summary?: string;
  vault?: boolean;
}

export interface DupGroup {
  kind: "copies" | "similar";
  wasted: number;
  items: Node[];
}

export interface Tips {
  largest: Node[];
  duplicates: { groups: number; wasted: number };
  oldDownloads: { items: Node[]; bytes: number };
  installers: { items: Node[]; bytes: number };
  trash: { items: number; bytes: number };
}

export interface Suggestion {
  item: Node;
  folder: { id: number | null; name: string; path: string; new: boolean };
  why: "meaning" | "type";
}

export interface Answer {
  answer: string;
  sources: { n: number; id: number; name: string; kind: Kind; folderName: string | null; passage: string }[];
}

export const ai = {
  status: () => api.get<AiStatus>("/api/ai"),
  setOn: (on: boolean) => api.putJson<AiStatus>("/api/ai", { on }),
  rebuild: () => api.post<AiStatus>("/api/ai/rebuild"),
  node: (id: number) => api.get<AiNode>(`/api/nodes/${id}/ai`),
  similar: (id: number) => api.get<{ items: Node[] }>(`/api/nodes/${id}/similar`),
  duplicates: () => api.get<{ groups: DupGroup[]; wasted: number }>("/api/ai/duplicates"),
  tips: () => api.get<Tips>("/api/ai/tips"),
  suggestions: () => api.get<{ items: Suggestion[] }>("/api/ai/suggestions"),
  accept: (s: Suggestion) => api.post<{ node: Node }>(`/api/ai/suggestions/${s.item.id}/accept`, s.folder.id != null ? { folder: s.folder.id } : { name: s.folder.name }),
  dismiss: (id: number) => api.post<{ ok: boolean }>(`/api/ai/suggestions/${id}/dismiss`),
  /** 409 (ApiError) without a GPU */
  ask: (question: string) => api.post<Answer>("/api/ai/ask", { question }),
  summary: (id: number) => api.post<{ summary: string; cached: boolean }>(`/api/nodes/${id}/summary`),
};

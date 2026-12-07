// The typed client for the Contacts server (packages/contracts/contacts/README.md). Every change sends
// X-Contacts: 1 (the server refuses changes without it: a cross-site form can't add a header). A 401
// means OwnWing must vouch again: the browser goes through /auth/login and comes back to the same
// page. Ids are "<owner>/<slug>" (a book) and "<owner>/<slug>/<name>" (a contact); each part is
// URL-encoded in paths.

import { t } from "./i18n";
import type { NoticeList } from "./notifications";

export type Role = "owner" | "editor" | "viewer";

export interface Person {
  sub: string;
  username: string;
  name: string;
}

export interface Settings {
  sortBy: "given" | "family";
  displayOrder: "given" | "family";
}

export interface Me {
  person: Person & { scopes: string[] };
  scopes: string[];
  app: "contacts";
  theme?: "system" | "light" | "dark";
  locale?: string | null;
  dav: { url: string; username: string };
  settings: Settings;
}

export interface Grant {
  grantee: { kind: "person" | "family"; sub: string };
  role: "viewer" | "editor";
}

export interface Book {
  id: string;
  owner: Person;
  slug: string;
  name: string;
  color: string;
  role: Role;
  readonly: boolean;
  family: boolean;
  grants: Grant[];
  ctag: string;
  count: number;
}

export interface Labeled {
  label: string;
  value: string;
}
export interface Address {
  label: string;
  street: string;
  city: string;
  region: string;
  postalCode: string;
  country: string;
}
export interface NameParts {
  prefix: string;
  given: string;
  middle: string;
  family: string;
  suffix: string;
  nickname: string;
  phoneticGiven: string;
  phoneticFamily: string;
}

export interface Contact {
  id: string;
  uid: string;
  book: string;
  kind: "person" | "company";
  displayName: string;
  name: NameParts;
  company: string;
  department: string;
  title: string;
  phones: Labeled[];
  emails: Labeled[];
  addresses: Address[];
  urls: Labeled[];
  social: Labeled[];
  /** YYYY-MM-DD, or --MM-DD without a year */
  birthday: string | null;
  dates: Labeled[];
  relations: { label: string; name: string }[];
  notes: string;
  groups: string[];
  favorite: boolean;
  hasPhoto: boolean;
  photoTag: string;
  photosPerson: { id: number; name: string } | null;
  role: Role;
  readonly: boolean;
  etag: string;
  updated: number;
}

/** What a write may carry: every editable field (left out stays as it is; a list replaces the list). */
export type ContactInput = Partial<Pick<Contact, "kind" | "name" | "company" | "department" | "title" | "phones" | "emails" | "addresses" | "urls" | "social" | "birthday" | "dates" | "relations" | "notes" | "groups" | "favorite">>;
export type ContactCreate = ContactInput & { book: string };
export type ContactPatch = ContactInput & { etag?: string; book?: string };

export interface Group {
  name: string;
  count: number;
}

export interface DuplicateSet {
  reason: "name" | "email" | "phone";
  contacts: Contact[];
}

export interface PhotosPerson {
  id: number;
  name: string | null;
  count: number;
  face: number;
}

export interface SearchItem {
  id: string;
  title: string;
  subtitle: string;
  kind: "contact";
  url: string;
}

export type ImportResult = {
  imported: number;
  merged: number;
  skipped: number;
};

export type Format = "vcard" | "csv";
export type ImportFormat = "auto" | "vcard" | "google" | "outlook";

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

/** What OwnWing's logout hands back (`?state=signedout`) so the app shows its signed-out card. */
const SIGNED_OUT = "signedout";
let leaving = false;

/** Off to OwnWing, to come back here (silently when its session is still fresh). */
export function signIn() {
  if (leaving) return;
  leaving = true;
  const q = new URLSearchParams(location.search);
  if (q.get("state") === SIGNED_OUT) q.delete("state");
  const rest = q.toString();
  const back = location.pathname + (rest ? `?${rest}` : "");
  location.href = `/auth/login?next=${encodeURIComponent(back)}`;
}

/** Still here after leaving for OwnWing (it's slow or out of reach): stop, and let the button start again. */
export function stayHere() {
  window.stop();
  leaving = false;
}

export const signedOut = (search: string) => new URLSearchParams(search).get("state") === SIGNED_OUT;

async function send(method: string, url: string, body?: unknown, contentType?: string): Promise<Response> {
  const headers: Record<string, string> = {};
  if (method !== "GET") headers["X-Contacts"] = "1";
  if (body !== undefined) headers["Content-Type"] = contentType ?? "application/json";
  let res: Response;
  try {
    res = await fetch(url, {
      method,
      headers,
      body: body === undefined ? undefined : typeof body === "string" || body instanceof Blob ? body : JSON.stringify(body),
      credentials: "same-origin",
    });
  } catch {
    throw new ApiError(0, t("contacts.shell.offline", "The server isn't answering. Check your connection."));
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
  return res;
}

const request = async <T>(method: string, url: string, body?: unknown, contentType?: string) => (await send(method, url, body, contentType)).json() as Promise<T>;
const get = <T>(url: string) => request<T>("GET", url);
const post = <T>(url: string, body: unknown = {}) => request<T>("POST", url, body);
const patch = <T>(url: string, body: unknown) => request<T>("PATCH", url, body);
const put = <T>(url: string, body: unknown) => request<T>("PUT", url, body);
const del = <T>(url: string) => request<T>("DELETE", url);

/** "alex/contacts/abc" → the same with each part URL-encoded. */
export const idPath = (id: string) => id.split("/").map(encodeURIComponent).join("/");
/** The book part of a contact's id. */
export const bookOf = (id: string) => id.split("/").slice(0, -1).join("/");

/** OwnWing's account page and launcher, reached through this app's server (it knows the address). */
export const OWNWING_ID_ACCOUNT = "/auth/account";
export const OWNWING_ID_APPS = "/auth/apps";

/** End this app's session, then this browser's OwnWing sign-in, back to the signed-out card. */
export function signOut() {
  void post("/api/logout").finally(() => {
    location.href = "/auth/logout";
  });
}

const qs = (o: Record<string, string | number | undefined | null>) => {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(o)) if (v !== undefined && v !== null && v !== "") p.set(k, String(v));
  return p.toString();
};

export const api = {
  me: () => get<Me>("/api/me"),
  people: () => get<{ people: Person[] }>("/api/people").then((r) => r.people),
  settings: () => get<Settings>("/api/settings"),
  saveSettings: (s: Partial<Settings>) => put<Settings>("/api/settings", s),

  notifications: (q: { since?: number; before?: number; limit?: number }) => get<NoticeList>(`/api/notifications?${qs(q)}`),
  readNotifications: (ids?: string[]) => post<{ unread: number }>("/api/notifications/read", ids ? { ids } : {}),
  clearNotifications: (ids?: string[]) => post<{ unread: number }>("/api/notifications/clear", ids ? { ids } : {}),

  books: () => get<{ books: Book[] }>("/api/books").then((r) => r.books),
  createBook: (b: { name: string; color?: string; family?: boolean }) => post<Book>("/api/books", b),
  updateBook: (id: string, b: { name?: string; color?: string }) => patch<Book>(`/api/books/${idPath(id)}`, b),
  deleteBook: (id: string) => del<{ ok: boolean }>(`/api/books/${idPath(id)}`),
  setGrants: (id: string, grants: Grant[]) => put<Book>(`/api/books/${idPath(id)}/grants`, { grants }),
  bookExportUrl: (id: string, format: Format) => `/api/books/${idPath(id)}/export?format=${format}`,
  importFile: (id: string, file: Blob, format: ImportFormat = "auto") => request<ImportResult>("POST", `/api/books/${idPath(id)}/import?format=${format}`, file, file.type || "application/octet-stream"),

  contacts: () => get<{ contacts: Contact[] }>("/api/contacts").then((r) => r.contacts),
  contact: (id: string) => get<Contact>(`/api/contacts/${idPath(id)}`),
  createContact: (b: ContactCreate) => post<Contact>("/api/contacts", b),
  updateContact: (id: string, b: ContactPatch) => patch<Contact>(`/api/contacts/${idPath(id)}`, b),
  deleteContact: (id: string) => del<{ ok: boolean }>(`/api/contacts/${idPath(id)}`),
  photoUrl: (c: Pick<Contact, "id" | "photoTag">) => `/api/contacts/${idPath(c.id)}/photo?v=${encodeURIComponent(c.photoTag)}`,
  setPhoto: (id: string, file: Blob) => request<Contact>("PUT", `/api/contacts/${idPath(id)}/photo`, file, file.type || "image/jpeg"),
  removePhoto: (id: string) => del<Contact>(`/api/contacts/${idPath(id)}/photo`),
  contactExportUrl: (id: string, format: Format) => `/api/contacts/${idPath(id)}/export?format=${format}`,
  exportAllUrl: (format: Format, book?: string) => `/api/contacts/export?${qs({ format, book })}`,
  linkPhotos: (id: string, personId: number | null, usePhoto = true) => post<Contact>(`/api/contacts/${idPath(id)}/photos-link`, { personId, usePhoto }),
  photosPeople: () => get<{ available: boolean; url?: string; people: PhotosPerson[] }>("/api/photos/people"),
  faceUrl: (id: number) => `/api/photos/faces/${id}`,

  groups: () => get<{ groups: Group[] }>("/api/groups").then((r) => r.groups),
  renameGroup: (from: string, to: string) => post<{ ok: boolean; changed: number }>("/api/groups/rename", { from, to }),
  deleteGroup: (name: string) => post<{ ok: boolean; changed: number }>("/api/groups/delete", { name }),
  groupMembers: (name: string, add: string[], remove: string[]) => put<{ ok: boolean; changed: number }>("/api/groups/members", { name, add, remove }),

  duplicates: () => get<{ groups: DuplicateSet[] }>("/api/duplicates").then((r) => r.groups),
  merge: (ids: string[], keep?: string) => post<Contact>("/api/duplicates/merge", { ids, keep }),

  search: (q: string, limit = 30) => get<{ app: "contacts"; items: SearchItem[] }>(`/api/search?${qs({ q, limit })}`).then((r) => r.items),
};

/** Download a URL the server answers with a file. */
export function download(url: string, filename: string) {
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.rel = "noopener";
  document.body.appendChild(a);
  a.click();
  a.remove();
}

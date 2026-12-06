// Thin client for the Photos API. JSON for everything except the timeline index, which is a compact
// binary list (32 bytes per photo) parsed into typed arrays so 100k photos cost ~3 MB and no objects.

export class ApiError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

/** On every call that changes something: the server takes a browser's write only from Photos' own
 * page with this header (a form or another site's page can't send it; server/src/auth.rs). */
export const SAME_APP = { "x-photos": "1" } as const;

async function req<T>(method: string, path: string, body?: unknown): Promise<T> {
  const r = await fetch(path, {
    method,
    headers: body !== undefined ? { ...SAME_APP, "content-type": "application/json" } : SAME_APP,
    body: body !== undefined ? JSON.stringify(body) : undefined,
    credentials: "same-origin",
  });
  if (r.status === 401 && !path.startsWith("/api/session")) {
    window.dispatchEvent(new CustomEvent("photos:signed-out"));
  }
  if (!r.ok) {
    let msg = r.statusText;
    try {
      msg = (await r.json()).error ?? msg;
    } catch {
      /* not JSON */
    }
    throw new ApiError(r.status, msg);
  }
  const text = await r.text();
  return (text ? JSON.parse(text) : null) as T;
}

export const api = {
  get: <T>(p: string) => req<T>("GET", p),
  post: <T>(p: string, b?: unknown) => req<T>("POST", p, b ?? {}),
  patch: <T>(p: string, b?: unknown) => req<T>("PATCH", p, b ?? {}),
  del: <T>(p: string, b?: unknown) => req<T>("DELETE", p, b),
};

export const FLAG = { video: 1, live: 2, favorite: 4, archived: 8, trashed: 16, noThumb: 32, undated: 64, stack: 128 } as const;

export interface Timeline {
  n: number;
  ids: Uint32Array;
  keyLo: Uint32Array;
  keyHi: Uint32Array;
  taken: Float64Array; // local wall-clock seconds
  w: Uint16Array;
  h: Uint16Array;
  dur: Uint16Array;
  flags: Uint8Array;
  flags2: Uint8Array; // 1 = screenshot/graphic/document
  color: Uint32Array;
  etag: string | null;
  /** a search's reading of the query (language, translation), carried with its results */
  search?: SearchInfo;
}

export function parseTimeline(buf: ArrayBuffer, etag: string | null): Timeline {
  const n = Math.floor(buf.byteLength / 32);
  const dv = new DataView(buf);
  const t: Timeline = {
    n,
    ids: new Uint32Array(n),
    keyLo: new Uint32Array(n),
    keyHi: new Uint32Array(n),
    taken: new Float64Array(n),
    w: new Uint16Array(n),
    h: new Uint16Array(n),
    dur: new Uint16Array(n),
    flags: new Uint8Array(n),
    flags2: new Uint8Array(n),
    color: new Uint32Array(n),
    etag,
  };
  for (let i = 0, o = 0; i < n; i++, o += 32) {
    t.ids[i] = dv.getUint32(o, true);
    t.keyLo[i] = dv.getUint32(o + 4, true);
    t.keyHi[i] = dv.getUint32(o + 8, true);
    t.taken[i] = Number(dv.getBigInt64(o + 12, true));
    t.w[i] = dv.getUint16(o + 20, true);
    t.h[i] = dv.getUint16(o + 22, true);
    t.dur[i] = dv.getUint16(o + 24, true);
    t.flags[i] = dv.getUint8(o + 26);
    t.flags2[i] = dv.getUint8(o + 27);
    t.color[i] = dv.getUint32(o + 28, true);
  }
  return t;
}

const hex8 = (v: number) => v.toString(16).padStart(8, "0");
export const keyHex = (t: Timeline, i: number) => hex8(t.keyHi[i]) + hex8(t.keyLo[i]);

// Media URLs: the person's app, a share link's public routes, or a shared album's (same media,
// checked per share or per album at the gateway).
let shareBase: string | null = null;
export const setShareToken = (t: string | null) => (shareBase = t ? `/api/public/${t}` : null);
/** A shared album's page: its photos come from the album's own routes (`/api/shared-albums/{id}/…`). */
export const setSharedAlbum = (id: number | null) => (shareBase = id ? `/api/shared-albums/${id}` : null);
export const isShare = () => shareBase !== null;
const pub = () => shareBase;
export const thumbUrl = (key: string, size: "s" | "m" | "l" | "p") => (shareBase ? `${pub()}/t/${key}/${size}` : `/t/${key}/${size}`);
export const fullUrl = (id: number) => (shareBase ? `${pub()}/full/${id}` : `/api/full/${id}`);
export const videoUrl = (id: number, hevc: boolean) => `${shareBase ? `${pub()}/video` : "/api/video"}/${id}?hevc=${hevc ? 1 : 0}`;
export const originalUrl = (id: number) => (shareBase ? `${pub()}/original/${id}` : `/api/original/${id}`);

/** A family-library photo's id, as the gateway sends it in `space=family|both` timelines (spaces.rs). */
export const FAMILY_BIT = 0x80000000;
export const isFamily = (id: number) => id >= FAMILY_BIT;

/** The sharing shape every OwnWing app uses. */
export interface Grant {
  grantee: { kind: "person" | "family"; sub: string };
  role: "viewer" | "editor";
}
export type SharedRole = "owner" | "editor" | "viewer";
/** `GET /api/shared-albums` */
export interface SharedAlbum {
  id: number;
  name: string;
  owner: { sub: string; name: string | null };
  role: SharedRole;
  count: number;
  cover: string | null;
  color: number | null;
  from: number | null;
  to: number | null;
  updated_at: number;
}
/** `GET /api/shared-albums/{id}`: who's in it and who added what. */
export interface SharedAlbumDetail {
  id: number;
  name: string;
  owner: string;
  role: SharedRole;
  grants: Grant[];
  items: { id: number; added_by: string; added_at: number }[];
  names: Record<string, string | null>;
}
/** `GET /api/sharing/people` */
export interface SharingPerson {
  sub: string;
  name: string | null;
  username: string;
}
/** `GET|POST /api/family/auto`: the phone backup's rules for the family library. */
export interface FamilyRules {
  on: boolean;
  home: { lat: number; lon: number; radius_m: number } | null;
  people: number[];
}

export interface SearchChip {
  kind: "person" | "place" | "when" | "kind";
  /** English text; the page words `code` and the values below itself, in the person's language (Search.tsx) */
  label: string;
  /** when: today | yesterday | this_week | last_week | this_month | last_month | year | years | month | season;
   *  kind: video | favorite | screenshot | live */
  code?: string;
  year?: number;
  year_to?: number;
  month?: number;
  season?: string;
  /** the words of the question it came from */
  source: string;
}
export interface SearchInfo {
  lang: string | null;
  translated: string | null;
  count: number;
  /** how the question was read: people, places, dates, kinds, and what is left for the image model */
  read?: { chips: SearchChip[]; rest: string } | null;
}

/** Same photos, same order, same flags: a refresh that changed nothing keeps the old list (no re-render). */
const sameList = (a: Timeline, b: Timeline) => {
  if (a.n !== b.n) return false;
  for (let i = 0; i < a.n; i++) if (a.ids[i] !== b.ids[i] || a.flags[i] !== b.flags[i] || a.keyLo[i] !== b.keyLo[i]) return false;
  return true;
};

export async function fetchTimeline(query: string, prev?: Timeline | null): Promise<Timeline> {
  if (query.startsWith("search:")) {
    const r = await fetch(`/api/search?${query.slice(7)}`, { credentials: "same-origin" });
    if (r.status === 401) window.dispatchEvent(new CustomEvent("photos:signed-out"));
    if (!r.ok) throw new ApiError(r.status, (await r.json().catch(() => ({}))).error ?? r.statusText);
    const tr = r.headers.get("x-search-translated");
    const t = parseTimeline(await r.arrayBuffer(), null);
    const rd = r.headers.get("x-search-read");
    const read = ((): SearchInfo["read"] => {
      try {
        return rd ? JSON.parse(decodeURIComponent(rd)) : null;
      } catch {
        return null;
      }
    })();
    t.search = { lang: r.headers.get("x-search-lang"), translated: tr ? decodeURIComponent(tr) : null, count: Number(r.headers.get("x-search-count") ?? 0), read };
    return prev && sameList(prev, t) ? prev : t;
  }
  if (query.startsWith("share:") || query.startsWith("shared:")) {
    const url = query.startsWith("share:") ? `/api/public/${query.slice(6)}/timeline` : `/api/shared-albums/${query.slice(7)}/timeline`;
    const r = await fetch(url, { credentials: "same-origin" });
    if (!r.ok) throw new ApiError(r.status, r.statusText);
    const t = parseTimeline(await r.arrayBuffer(), null);
    return prev && sameList(prev, t) ? prev : t;
  }
  const r = await fetch(`/api/timeline?${query}`, {
    headers: prev?.etag ? { "if-none-match": prev.etag } : undefined,
    credentials: "same-origin",
  });
  if (r.status === 304 && prev) return prev;
  if (r.status === 401) window.dispatchEvent(new CustomEvent("photos:signed-out"));
  if (!r.ok) throw new ApiError(r.status, r.statusText);
  return parseTimeline(await r.arrayBuffer(), r.headers.get("etag"));
}

export interface AssetFile {
  path: string;
  size: number;
  role: string;
  mtime: number;
}
export interface Asset {
  id: number;
  kind: "photo" | "video" | "live";
  status: string;
  taken_at: number;
  tz_offset: number | null;
  taken_src: string;
  width: number;
  height: number;
  orientation: number;
  duration_ms: number | null;
  mime: string;
  make: string | null;
  model: string | null;
  lens: string | null;
  fnumber: number | null;
  exposure: number | null;
  iso: number | null;
  focal: number | null;
  lat: number | null;
  lon: number | null;
  alt: number | null;
  description: string | null;
  video_codec: string | null;
  favorite: boolean;
  archived: boolean;
  key: string;
  live_video_id: number | null;
  live_video_codec?: string | null;
  trashed_at: number | null;
  /** an ID document, a card...: kept off Home, Memories and share links */
  private?: boolean;
  private_by?: "auto" | "owner" | null;
  private_reason?: string | null;
  /** the text Photos read in the picture */
  text?: string | null;
  /** the text can be selected on the photo itself (see /api/asset/{id}/lines) */
  lines?: boolean;
  /** what the description model sees (English, in the catalogue only) */
  caption?: string | null;
  thumbs_ok: boolean;
  files: AssetFile[];
  trash_files: AssetFile[];
  albums: { id: number; name: string }[];
  /** sent by the phone backup: which device, and when (unix seconds) */
  backup?: { device: string; at: number } | null;
  edited?: boolean;
  raw_id?: number | null;
  place: { name: string; name_fr: string | null; name_ar: string | null; admin1: string | null; country: string | null } | null;
  faces: { id: number; person_id: number | null; name: string | null; x: number; y: number; w: number; h: number }[];
}

export interface Person {
  id: number;
  name: string | null;
  hidden: boolean;
  count: number;
  face: number | null;
}

export interface Album {
  id: number;
  name: string;
  description: string | null;
  count: number;
  from: number | null;
  to: number | null;
  cover: string | null;
  color: number | null;
}

export interface FolderList {
  path: string;
  count: number;
  folders: { name: string; path: string; count: number; latest: number; cover: string | null }[];
}

export interface Status {
  photos: number;
  videos: number;
  favorites: number;
  archived: number;
  trashed: number;
  missing: number;
  jobs: { thumbs: number; proxy: number; embed: number; faces: number; failed: number };
  last_scan: number | null;
  scan_guard: { at: number; would_miss: number; present: number } | null;
  generation: number;
}

/** Can this browser play HEVC (Safari, recent Chrome on macOS/Windows with hardware support)? */
export const canPlayHevc = (() => {
  try {
    const v = document.createElement("video");
    return v.canPlayType('video/mp4; codecs="hvc1"') !== "" || v.canPlayType('video/quicktime; codecs="hvc1"') !== "";
  } catch {
    return false;
  }
})();

export interface Memory {
  kind: "on_this_day";
  year: number;
  years_ago: number;
  count: number;
  place: string | null;
  cover: string;
  color: number | null;
  from: number;
  to: number;
}

import { t, tr } from "./i18n";
export type Result<T> = { ok: true; data: T } | { ok: false; error: string; reauth?: boolean; mfa?: "totp"; restart?: boolean; retryAfter?: number; setupNeeded?: boolean; status?: number };

export async function call<T>(method: string, path: string, body?: unknown): Promise<Result<T>> {
  try {
    const res = await fetch(path, {
      method,
      headers: body === undefined ? undefined : { "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
      credentials: "same-origin",
    });
    const json = (await res.json().catch(() => null)) as Result<T> | null;
    // an admin change after more than half an hour: confirm it's you, then come back here
    if (json && !json.ok && json.reauth) location.assign(`/signin?return=${encodeURIComponent(location.pathname + location.search)}`);
    if (json && !json.ok) json.status = res.status;
    return json ?? { ok: false, error: t("api.status", "OwnWing answered {status}.", { status: String(res.status) }), status: res.status };
  } catch {
    return { ok: false, error: t("api.offline", "OwnWing isn't answering. Can this device reach your server?") };
  }
}

/** A person (ADR 0006): `sub` is "owner" or `u_…`. */
export type User = { sub: string; username: string; name: string; kind: AccountKind };
export type AccountKind = "admin" | "member" | "child" | "guest";
/** An application's client id: `photos`, `files`, or an extension's own (its
 * manifest's `id`). */
export type AppId = string;

/** The names of the apps this page has seen (`/api/me`): an extension's comes from its manifest. */
const seenNames: Record<string, string> = {};
export function rememberApps(apps: { id: string; name: string }[] | undefined) {
  for (const a of apps ?? []) seenNames[a.id] = a.name;
}

/** An app's name in a sentence: the core apps' own words, else the name OwnWing gave it. */
export function appName(id: string): string | undefined {
  const core: Record<string, string> = { photos: "Photos", files: "Files", calendar: "Calendar", reminders: "Reminders", contacts: "Contacts", "ownwing-ios": t("app.ios", "the OwnWing app") };
  return core[id] ?? seenNames[id];
}

/** A core app's own words as the server sends them (its tile's detail, what a scope or a built-in
 * role lets someone do), in the page's language. An extension's, and a role someone made, stay as
 * they were written. */
export function coreText(english: string): string {
  switch (english) {
    case "Photos and videos":
      return t("core.photos.detail", "Photos and videos");
    case "Your drive":
      return t("core.files.detail", "Your drive");
    case "Their own photo library and phone backup":
      return t("core.photos.library", "Their own photo library and phone backup");
    case "Delete photos for good":
      return t("core.photos.purge", "Delete photos for good");
    case "Make public links":
      return t("core.links", "Make public links");
    case "See albums shared with them":
      return t("core.photos.shared", "See albums shared with them");
    case "Their own drive":
      return t("core.files.files", "Their own drive");
    case "Share with family members":
      return t("core.files.share", "Share with family members");
    case "Make public links and file requests":
      return t("core.files.links", "Make public links and file requests");
    case "See what others share with them":
      return t("core.files.shared", "See what others share with them");
    case "Own library":
      return t("core.role.photos.library", "Own library");
    case "Child library":
      return t("core.role.photos.child", "Child library");
    case "Shared albums only":
      return t("core.role.photos.shared", "Shared albums only");
    case "Own drive":
      return t("core.role.files.drive", "Own drive");
    case "Child drive":
      return t("core.role.files.child", "Child drive");
    case "Shared files only":
      return t("core.role.files.shared", "Shared files only");
    case "Calendars and events":
      return t("core.calendar.detail", "Calendars and events");
    case "Their own calendars":
      return t("core.calendar.calendar", "Their own calendars");
    case "See calendars shared with them":
      return t("core.calendar.shared", "See calendars shared with them");
    case "Own calendars":
      return t("core.role.calendar.calendar", "Own calendars");
    case "Shared calendars only":
      return t("core.role.calendar.shared", "Shared calendars only");
    case "Lists and to-dos":
      return t("core.reminders.detail", "Lists and to-dos");
    case "Their own lists":
      return t("core.reminders.reminders", "Their own lists");
    case "See lists shared with them":
      return t("core.reminders.shared", "See lists shared with them");
    case "Own lists":
      return t("core.role.reminders.reminders", "Own lists");
    case "Shared lists only":
      return t("core.role.reminders.shared", "Shared lists only");
    case "Address books and contacts":
      return t("core.contacts.detail", "Address books and contacts");
    case "Their own address books":
      return t("core.contacts.contacts", "Their own address books");
    case "See address books shared with them":
      return t("core.contacts.shared", "See address books shared with them");
    case "Own address books":
      return t("core.role.contacts.contacts", "Own address books");
    case "Shared address books only":
      return t("core.role.contacts.shared", "Shared address books only");
    default:
      return english;
  }
}

/** An app this person may open, and what they may do in it. */
export type AppAccess = { id: AppId; name: string; detail: string; url: string; scopes: string[]; /** one of OwnWing's own apps (else an extension) */ core?: boolean; /** its launcher colour (`#RRGGBB`) */ color?: string; /** what it speaks besides English (BCP 47 tags); absent: OwnWing doesn't know */ languages?: string[] };
export type Me = { signedIn: boolean; authTime?: number; amr?: string; hasPasskeys: boolean; setupNeeded?: boolean; user?: User; apps?: AppAccess[]; admin?: boolean; theme?: "system" | "light" | "dark"; locale?: string | null; mfa?: boolean; sites?: { id: string; name: string; url: string }[] };

/** A sign-in flow's current challenge (`POST /api/flows/<slug>`, the server's `flows.rs`). */
export type Challenge =
  | { id: string; flow: string; stage: "identification"; passkey: boolean }
  | { id: string; flow: string; stage: "passcode"; username: string }
  | { id: string; flow: string; stage: "passkey"; options: unknown }
  | { id: string; flow: string; stage: "totp" }
  | { id: string; flow: string; stage: "done"; redirect: string; offerPasskey: boolean; user: User };

/** What an admin sees about a person. */
export type Person = User & {
  status: "invited" | "active" | "suspended";
  apps: Partial<Record<AppId, string>>;
  access: AppAccess[];
  createdAt: number;
  updatedAt: number;
  quotaBytes: number | null;
  hasPasscode: boolean;
  passkeys: number;
  devices: number;
  owner: boolean;
  setup?: { purpose: "invite" | "reset"; expiresAt: number };
  /** two-step codes on, and the groups they are in */
  mfa?: boolean;
  groups?: string[];
};

/** A group: its members get these app roles on top of their own. */
export type Group = { id: string; name: string; apps: Partial<Record<AppId, string>>; members: string[]; createdAt: number };

/** An application registered at OwnWing (`applications.rs`), as admins see it. */
export type Application = {
  id: string;
  name: string;
  kind: "web" | "native" | "proxy";
  redirectUris: string[];
  postLogoutUris: string[];
  clientAuth: "none" | "secret";
  hasSecret: boolean;
  idTokenSeconds: number;
  accessTokenSeconds: number;
  refreshIdleDays: number;
  refreshMaxDays: number;
  consent: "implicit" | "explicit";
  multiUser: boolean;
  eventsUrl?: string | null;
  sessionLogout: boolean;
  enabled: boolean;
  updatedAt: number;
  people: number;
  scopes: { id: string; label: string }[];
  builtin: boolean;
  /** proxy (a protected site): its host, who may open it, and what NPM needs */
  host?: string;
  allow?: { admins: boolean; groups: string[]; people: string[] };
  npmSnippet?: string;
};
export type Role = { id: string; app: AppId; name: string; scopes: string[]; builtin: boolean };
/** An app's roles for the admin pages (`GET /api/admin/roles`): a core app's or an extension's,
 * shown the same way; `defaults`: the role a new account of each kind gets. */
export type AppCatalog = { id: AppId; name: string; detail: string; ready: boolean; scopes: { id: string; label: string; adminOnly: boolean }[]; defaults?: Partial<Record<AccountKind, string>> };
export type AuditEvent = { at: number; event: string; actor?: string; subject?: string; ip?: string; detail?: Record<string, unknown> };

/** One notification (packages/contracts/notifications/README.md, `list.json`): `app` is the client id
 * of the app that posted it, `ownwing` for OwnWing's own; `url` and each action's are absolute. */
export type NotificationAction = { id: string; title: string; url: string };
export type AppNotification = { id: string; app: AppId; kind: string; title: string; body?: string; url?: string; time: number; read: boolean; actions?: NotificationAction[] };
/** An app present in the person's notifications, in the launcher's order (OwnWing's own first). */
export type NotificationApp = { app: AppId; name: string; url: string; color?: string; unread: number };
/** `GET /api/notifications?app=&since=&before=&limit=`; `next`: the `before` of the next (older) page. */
export type NotificationList = { items: AppNotification[]; unread: number; apps: NotificationApp[]; next: number | null };
/** `GET/PUT /api/notifications/settings` (`settings.json`): every app that may notify the person. */
export type NotificationSetting = { app: AppId; name: string; url: string; color?: string; on: boolean };
export type NotificationSettings = { apps: NotificationSetting[] };

export const kindLabel = (k: AccountKind): string =>
  k === "admin" ? t("kind.admin", "Admin") : k === "member" ? t("kind.member", "Member") : k === "child" ? t("kind.child", "Child") : t("kind.guest", "Guest");
export const kindAbout = (k: AccountKind): string =>
  k === "admin"
    ? t("kind.admin.about", "Their own apps and data, and they manage people.")
    : k === "member"
      ? t("kind.member.about", "Their own apps and data; they manage their own sign-in.")
      : k === "child"
        ? t("kind.child.about", "Only what you allow; you look after their sign-in.")
        : t("kind.guest.about", "No space of their own; only what is shared with them.");

/** Whether an account of `kind` may hold `scope` (the server's `kind_allows`, for showing choices). */
export function kindAllows(kind: AccountKind, app: AppId, scope: string, adminOnly: boolean): boolean {
  if (kind === "admin") return true;
  if (adminOnly) return false;
  if (kind === "member") return true;
  if (kind === "child") return !((app === "photos" || app === "files") && (scope === "purge" || scope === "links"));
  return (app === "photos" || app === "files" || app === "calendar" || app === "reminders" || app === "contacts") && scope === "shared";
}

/** "Sam Lee" → "SL"; a stable tone from the name. */
export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  return ((parts[0]?.[0] ?? "?") + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase();
}
// the pieces' colours: a person's initials stand on one in ink
const tones = ["#FF7FA8", "#36A9FF", "#9A7BFF", "#FF9A3D", "#2DBE8D", "#17B8C4", "#D9A066", "#D986EA"];
export function tone(seed: string): string {
  let h = 0;
  for (const c of seed) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return tones[h % tones.length];
}
/** What a browser, an app or a passkey is on (the server's `KINDS`). */
export type Kind = "iphone" | "ipad" | "mac" | "windows" | "android" | "linux" | "chromeos" | "other";
export type Passkey = { id: string; name: string; synced: boolean; createdAt: number; lastUsedAt?: number; device: Kind; usedOn: { device: Kind; lastUsedAt: number }[] };
/** The OwnWing app signed in on an iPhone, an iPad or an Android phone. */
export type Device = { id: string; name: string; kind?: Kind; createdAt: number; expiresAt: number; lastUsedAt?: number | null; unlock?: string | null; faceSignIn?: boolean };
/** A browser signed in to OwnWing. */
export type Browser = { id: string; device: Kind; browser: string; amr: string; createdAt: number; expiresAt: number; lastUsedAt?: number | null };

export const kindName = (k: Kind): string => {
  const names: Record<Exclude<Kind, "other">, string> = { iphone: "iPhone", ipad: "iPad", mac: "Mac", windows: "Windows PC", android: "Android", linux: "Linux", chromeos: "Chromebook" };
  return k === "other" ? t("kind.device", "Device") : names[k];
};
/** The built-in unlock a passkey uses on each kind of device, in words. */
export const kindUnlock = (k: Kind): string =>
  k === "iphone" || k === "ipad" ? "Face ID" : k === "mac" ? "Touch ID" : k === "windows" ? "Windows Hello" : k === "android" ? t("kind.fingerprint", "Fingerprint") : t("kind.passkey", "Passkey");
/** The same, in the English `unlockGlyph` matches on (never shown). */
export const unlockEnglish = (k: Kind): string => (k === "iphone" || k === "ipad" ? "Face ID" : k === "mac" ? "Touch ID" : k === "android" ? "Fingerprint" : k === "windows" ? "Windows Hello" : "Passkey");

/** This device's kind; Safari on an iPad says "Macintosh", the touch screen gives it away. */
export function deviceKind(): Kind {
  const ua = navigator.userAgent;
  if (/iPhone|iPod/.test(ua)) return "iphone";
  if (/iPad/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1)) return "ipad";
  if (/Android/.test(ua)) return "android";
  if (/Macintosh/.test(ua)) return "mac";
  if (/Windows/.test(ua)) return "windows";
  if (/CrOS/.test(ua)) return "chromeos";
  if (/Linux|X11/.test(ua)) return "linux";
  return "other";
}

/** "now", "5 min ago", "yesterday", "Nov 3". */
export function ago(ms?: number | null): string {
  if (!ms) return t("time.not_yet", "not yet");
  const s = (Date.now() - ms) / 1000;
  if (s < 120) return t("time.now", "now");
  const rel = (n: number, unit: Intl.RelativeTimeFormatUnit) => tr().relative(-n, unit, { style: "short" });
  if (s < 3600) return rel(Math.round(s / 60), "minute");
  if (s < 86400) return rel(Math.round(s / 3600), "hour");
  if (s < 7 * 86400) return rel(Math.round(s / 86400), "day");
  return tr().date(ms, { month: "short", day: "numeric" });
}

const unlockName = (u: string | null | undefined): string | undefined =>
  u === "faceid" ? "Face ID" : u === "touchid" ? "Touch ID" : u === "opticid" ? "Optic ID" : u === "passcode" ? t("device.passcode", "the iPhone passcode") : undefined;
/** How a phone opens and signs in, as it reported it: "Opens with Face ID · signs in with Face ID". */
export function deviceSecurity(d: Device): string | null {
  const how = unlockName(d.unlock);
  if (!how) return null;
  return d.faceSignIn ? t("device.opens_signs", "Opens with {how} · signs in with {how}", { how }) : t("device.opens", "Opens with {how}", { how });
}

/** Only a path on this site may be a return target (never another site, never "//"). */
export function safeReturn(raw: string | null): string | null {
  return raw && /^\/(?![/\\])[^\s\\]*$/.test(raw) ? raw : null;
}

/** What this device calls its built-in unlock: Touch ID on a Mac, Face ID on an iPhone, … */
export function unlockMethod(): string {
  const ua = navigator.userAgent;
  const ipad = /iPad/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1);
  if (/iPhone/.test(ua) || ipad) return "Face ID";
  if (/Macintosh/.test(ua)) return "Touch ID";
  if (/Windows/.test(ua)) return "Windows Hello";
  if (/Android/.test(ua)) return t("signin.method.fingerprint", "your fingerprint");
  return t("signin.method.passkey", "a passkey");
}

export function deviceName(): string {
  const k = deviceKind();
  return k === "other" ? t("device.this", "This device") : kindName(k);
}

/** The last username typed on this browser (a convenience; never needed). */
export const lastUsername = {
  get(): string {
    try {
      return localStorage.getItem("hid.username") ?? "";
    } catch {
      return "";
    }
  },
  set(u: string) {
    try {
      localStorage.setItem("hid.username", u);
    } catch {
      /* private mode: fine */
    }
  },
};

/** Where a sign-in is headed, from its return address: an app's authorize request (`client_id`,
 * its redirect address: a protected site's ends in `/.ownwing-auth/callback`) or its consent page. */
export type Target = { id: string; name: string; site: boolean; host: string };
export function targetOf(ret: string | null | undefined): Target | null {
  if (!ret) return null;
  let u: URL;
  try {
    u = new URL(ret, location.origin);
  } catch {
    return null;
  }
  if (u.origin !== location.origin) return null;
  const inner = u.pathname === "/consent" ? targetOf(u.searchParams.get("return")) : null;
  if (inner) return inner;
  const id = u.pathname === "/oauth/authorize" ? u.searchParams.get("client_id") : u.pathname === "/consent" ? u.searchParams.get("client") : null;
  if (!id || id === "ownwing-ios") return null;
  const redirect = u.searchParams.get("redirect_uri") ?? "";
  let host = "";
  try {
    host = new URL(redirect).host;
  } catch {
    /* no address: the name alone */
  }
  return { id, name: appName(id) ?? (host || id), site: redirect.includes("/.ownwing-auth/callback"), host };
}

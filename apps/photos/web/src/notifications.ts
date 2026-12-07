// Notifications (decision 0019, packages/contracts/notifications/README.md): this app's own list from
// its own server (the person of the session, this app only), the unread count the sidebar shows, and
// the browser alerts. A 60 s poll runs while the app is open: the count (`limit=0`) always, and, once
// the person turned alerts on, what is new since the newest one seen, each shown as a browser
// notification (tag = id, so two tabs show it once). Alerts are never asked for on load.
import { useSyncExternalStore } from "react";
import { api } from "./api";
import { navigate } from "./router";
import { t, tr } from "./i18n";

const APP = "photos";
const NAME = "Photos";

export interface NoteAction {
  id: string;
  title: string;
  url: string;
}
export interface Note {
  id: string;
  app: string;
  kind: string;
  title: string;
  body?: string;
  url?: string;
  time: number;
  read: boolean;
  actions?: NoteAction[];
}
export interface NoteList {
  items: Note[];
  unread: number;
  next: number | null;
}

const LIST = "/api/notifications";
export const PAGE = 50;
const EVERY = 60_000;

/* ---------- what this browser keeps: the alerts choice and the newest notification seen ---------- */

const CHOICE = `${APP}-alerts`;
const SEEN = `${APP}-notify-seen`;
const read = (k: string) => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};
const write = (k: string, v: string) => {
  try {
    localStorage.setItem(k, v);
  } catch {
    /* private mode: it lasts for this visit only */
  }
};

/* ---------- a small store: the unread count, the alerts state, a revision for the open page ---------- */

type State = { unread: number; rev: number; alerts: number };
let state: State = { unread: 0, rev: 0, alerts: 0 };
const listeners = new Set<() => void>();
const set = (patch: Partial<State>) => {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
};
const use = () =>
  useSyncExternalStore(
    (fn) => {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    () => state,
  );

/** The unread count for the sidebar's badge (0: none). */
export const useUnread = () => use().unread;
/** Changes whenever the poll saw something new: the open page asks for what it lacks. */
export const useRevision = () => use().rev;
export const setUnread = (unread: number) => unread !== state.unread && set({ unread });

/* ---------- alerts ---------- */

const supported = () => typeof Notification !== "undefined";
const permission = (): NotificationPermission | "none" => (supported() ? Notification.permission : "none");
/** On: the person turned them on here and the browser agrees. */
const alertsOn = () => read(CHOICE) === "on" && permission() === "granted";

/** Whether the quiet banner shows: never once the person answered, nor when the browser already did. */
export function useAskAlerts() {
  const { alerts } = use();
  void alerts;
  return supported() && permission() === "default" && read(CHOICE) === null;
}

const newest = () => Number(read(SEEN)) || 0;
const seeNewest = (time: number) => {
  if (time > newest()) write(SEEN, String(time));
};

/** The newest notification there is, so only later ones alert (turning alerts on says nothing of the past). */
async function startFromNow() {
  const l = await api.get<NoteList>(`${LIST}?limit=1`).catch(() => null);
  seeNewest(l?.items[0]?.time ?? 0);
  if (read(SEEN) === null) write(SEEN, "0");
}

export async function turnOnAlerts() {
  const answer = supported() ? await Notification.requestPermission().catch(() => "denied" as const) : "denied";
  write(CHOICE, answer === "granted" ? "on" : "off");
  if (answer === "granted") await startFromNow();
  set({ alerts: state.alerts + 1 });
  void poll();
}
export function notNow() {
  write(CHOICE, "off");
  set({ alerts: state.alerts + 1 });
}

/** Opens a notification's address: this app's own pages through its router, anything else as a page. */
export function open(url: string) {
  try {
    const u = new URL(url, location.href);
    if (u.origin === location.origin) navigate(u.pathname + u.search + u.hash);
    else location.assign(u.href);
  } catch {
    /* not an address */
  }
}

function show(n: Note) {
  try {
    const shown = new Notification(`${NAME}: ${n.title}`, { body: n.body, tag: n.id, dir: tr().dir, lang: tr().lang });
    shown.onclick = () => {
      window.focus();
      shown.close();
      void markRead([n.id]);
      if (n.url) open(n.url);
    };
  } catch {
    /* some browsers only allow them from a service worker */
  }
}

function showMore(count: number) {
  try {
    const shown = new Notification(NAME, { body: t("photos.notifications.more", "{count} more notifications", { count }), tag: `${APP}-more`, dir: tr().dir, lang: tr().lang });
    shown.onclick = () => {
      window.focus();
      shown.close();
      navigate("/notifications");
    };
  } catch {
    /* see show() */
  }
}

/* ---------- the server ---------- */

export async function loadPage(before?: number): Promise<NoteList> {
  const l = await api.get<NoteList>(`${LIST}?limit=${PAGE}${before ? `&before=${before}` : ""}`);
  setUnread(l.unread);
  return l;
}

/** What is newer than `since`, for the open page. */
export const loadSince = (since: number) => api.get<NoteList>(`${LIST}?since=${since}&limit=100`);

export async function markRead(ids?: string[]) {
  const r = await api.post<{ unread: number }>(`${LIST}/read`, ids ? { ids } : {});
  setUnread(r.unread);
}
export async function clear(ids?: string[]) {
  const r = await api.post<{ unread: number }>(`${LIST}/clear`, ids ? { ids } : {});
  setUnread(r.unread);
}

/* ---------- the poll ---------- */

let polling = false;
async function poll() {
  if (polling) return;
  polling = true;
  try {
    const alerts = alertsOn();
    if (alerts && read(SEEN) === null) await startFromNow();
    const [count, fresh] = await Promise.all([
      api.get<NoteList>(`${LIST}?limit=0`),
      alerts ? api.get<NoteList>(`${LIST}?since=${newest()}&limit=100`) : Promise.resolve(null),
    ]);
    const changed = count.unread !== state.unread || !!fresh?.items.length;
    set({ unread: count.unread, ...(changed ? { rev: state.rev + 1 } : {}) });
    if (fresh) {
      // at most five at a time, then one line for the rest
      const unread = fresh.items.filter((n) => !n.read);
      for (const n of unread.slice(0, 5).reverse()) show(n);
      if (unread.length > 5) showMore(unread.length - 5);
      for (const n of fresh.items) seeNewest(n.time);
    }
  } catch {
    /* offline, or signed out: the next round asks again */
  } finally {
    polling = false;
  }
}

/** Starts the poll for as long as the app is open (called once, from the signed-in app). */
export function startPolling() {
  void poll();
  const timer = window.setInterval(poll, EVERY);
  const wake = () => document.visibilityState === "visible" && void poll();
  document.addEventListener("visibilitychange", wake);
  return () => {
    clearInterval(timer);
    document.removeEventListener("visibilitychange", wake);
  };
}

/** The accessible label of the sidebar item: its name and, when there is any, the unread count. */
export const unreadLabel = (count: number) => (count > 0 ? t("photos.notifications.unread_label", "Notifications, {count} unread", { count }) : t("photos.notifications.title", "Notifications"));

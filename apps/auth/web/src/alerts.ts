// The notifications' poller and this computer's alerts (.claude/skills/ownwing-design/references/
// notifications.md § Alerts; tools/agent/decisions/0019-notifications.md). Started once by the frame
// (Settings.tsx): every 60 s while a page is open it asks OwnWing for the unread count (Home's bell,
// the sidebar) and, when the person turned alerts on, for what's new since the newest it showed,
// each new unread one a browser notification (`tag` = its id, so two tabs show it once). Alerts are
// this browser's own switch, never asked on load: the inbox's banner or Settings › Notifications.
import { useSyncExternalStore } from "react";
import { call, type AppNotification, type NotificationApp, type NotificationList } from "./api";
import { navigate } from "./router";
import { t } from "./i18n";

const EVERY = 60_000;
/** at most this many alerts at once, then one "{count} more notifications" (the phones do the same) */
const AT_ONCE = 5;
const KEY_ON = "ownwing.alerts"; // "on" | "off": this browser's switch
const KEY_ASKED = "ownwing.alerts.asked"; // the inbox's banner was answered
const KEY_SEEN = "ownwing.notifications.seen"; // the newest time already shown, shared by the tabs

function load(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function save(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // private windows and blocked storage: the switch lasts as long as the page
  }
}

// --- one small store: the unread count and the alerts' state -------------------------------------------

let unread: number | null = null;
let version = 0;
const listeners = new Set<() => void>();
const changed = () => {
  version++;
  for (const l of listeners) l();
};
function subscribe(l: () => void) {
  listeners.add(l);
  const storage = (e: StorageEvent) => (e.key === KEY_ON || e.key === KEY_ASKED) && changed();
  addEventListener("storage", storage);
  return () => {
    listeners.delete(l);
    removeEventListener("storage", storage);
  };
}

/** The unread count for the bell (null until the first answer). */
export function useUnread(): number | null {
  return useSyncExternalStore(subscribe, () => unread);
}

/** A page that changed what's read (the inbox) says the new count. */
export function setUnread(n: number) {
  if (n === unread) return;
  unread = n;
  changed();
}

export type AlertsState = "on" | "off" | "denied" | "unsupported";

const supported = () => typeof window !== "undefined" && "Notification" in window;

/** On when the browser allows them and the person didn't turn them off here. */
export function alertsState(): AlertsState {
  if (!supported()) return "unsupported";
  if (Notification.permission === "denied") return "denied";
  return Notification.permission === "granted" && load(KEY_ON) !== "off" ? "on" : "off";
}

/** The alerts' state, redrawn when it changes (here or in another tab). */
export function useAlerts(): { state: AlertsState; banner: boolean } {
  useSyncExternalStore(subscribe, () => version);
  return { state: alertsState(), banner: bannerWanted() };
}

/** The inbox's banner: until it was answered, and only while the browser hasn't said yes or no. */
function bannerWanted(): boolean {
  return supported() && Notification.permission === "default" && load(KEY_ASKED) === null;
}

/** Turn alerts on: the browser asks (only ever from the person's own tap). */
export async function turnAlertsOn(): Promise<AlertsState> {
  save(KEY_ASKED, "1");
  if (supported()) {
    const answer = await Notification.requestPermission().catch(() => Notification.permission);
    if (answer === "granted") {
      save(KEY_ON, "on");
      // from now on: what arrives after this moment, not what was already there
      save(KEY_SEEN, null);
    }
  }
  changed();
  void poll();
  return alertsState();
}

export function turnAlertsOff() {
  save(KEY_ON, "off");
  changed();
}

/** The banner's `Not now`: hidden for good. */
export function notNow() {
  save(KEY_ASKED, "1");
  changed();
}

// --- marking read and opening ------------------------------------------------------------------------

/** Mark some read, surviving the page being left for the notification's address. */
export function markRead(ids: string[]) {
  void fetch("/api/notifications/read", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ ids }),
    credentials: "same-origin",
    keepalive: true,
  })
    .then((r) => r.json())
    .then((j: { ok?: boolean; data?: { unread: number } }) => j?.ok && j.data && setUnread(j.data.unread))
    .catch(() => undefined);
}

/** Open an address: OwnWing's own pages in place, another app's as a new page. */
export function openUrl(url: string) {
  try {
    const u = new URL(url, location.href);
    if (u.origin === location.origin) return navigate(u.pathname + u.search + u.hash);
  } catch {
    return;
  }
  location.assign(url);
}

// --- the poller --------------------------------------------------------------------------------------

let timer = 0;
let running = 0;
let busy = false;

async function poll() {
  if (busy) return;
  busy = true;
  try {
    if (alertsState() !== "on") {
      const r = await call<NotificationList>("GET", "/api/notifications?limit=0");
      if (r.ok) setUnread(r.data.unread);
      return;
    }
    let seen = load(KEY_SEEN);
    if (seen === null) {
      // the first look after turning them on: only what comes later is shown
      const r = await call<NotificationList>("GET", "/api/notifications?limit=1");
      if (!r.ok) return;
      setUnread(r.data.unread);
      save(KEY_SEEN, String(r.data.items[0]?.time ?? 0));
      return;
    }
    const r = await call<NotificationList>("GET", `/api/notifications?since=${encodeURIComponent(seen)}&limit=20`);
    if (!r.ok) return;
    setUnread(r.data.unread);
    // another tab may have shown them meanwhile; the tag keeps one of each either way
    seen = load(KEY_SEEN) ?? seen;
    const after = Number(seen) || 0;
    const fresh = r.data.items.filter((n) => n.time > after);
    if (fresh.length === 0) return;
    save(KEY_SEEN, String(Math.max(after, ...fresh.map((n) => n.time))));
    show(fresh.filter((n) => !n.read), r.data.apps);
  } finally {
    busy = false;
  }
}

/** Each new unread one as a browser notification: the app's name and its title, its body. */
function show(items: AppNotification[], apps: NotificationApp[]) {
  const name = (id: string) => apps.find((a) => a.app === id)?.name ?? id;
  const shown = items.slice(0, AT_ONCE);
  for (const n of shown) {
    try {
      const note = new Notification(t("notifications.alert_title", "{app}: {title}", { app: name(n.app), title: n.title }), { body: n.body ?? "", tag: n.id, icon: "/icon-192.png" });
      note.onclick = () => {
        window.focus();
        note.close();
        markRead([n.id]);
        if (n.url) openUrl(n.url);
        else navigate("/notifications");
      };
    } catch {
      // a browser that only shows them from a service worker: the inbox still has them
    }
  }
  const more = items.length - shown.length;
  if (more > 0) {
    try {
      const note = new Notification(t("notifications.more", "{count, plural, one {# more notification} other {# more notifications}}", { count: more }), { tag: "ownwing-more", icon: "/icon-192.png" });
      note.onclick = () => {
        window.focus();
        note.close();
        navigate("/notifications");
      };
    } catch {
      // as above
    }
  }
}

/** Start the poller (the frame, once); the returned function stops it. */
export function startNotifications(): () => void {
  if (running++ === 0) {
    void poll();
    timer = window.setInterval(() => void poll(), EVERY);
  }
  return () => {
    if (--running === 0) clearInterval(timer);
  };
}

// An extension's own Notifications place (packages/contracts/notifications/README.md § An app's own Notifications
// place; ownwing-design references/notifications.md): the list read through the extension's relay
// (`/api/notifications`, `@ownwing/sdk/notify` notificationsRoutes), sections by day, 60 s polling while the page is
// open, and the browser's notifications for what is new, after the person turned them on (never asked on load).

export interface NotificationAction {
  id: string;
  title: string;
  url: string;
}
export interface NotificationItem {
  id: string;
  app: string;
  kind: string;
  title: string;
  body?: string;
  /** absolute, on the app's own address */
  url?: string;
  /** ms since 1970 */
  time: number;
  read: boolean;
  actions?: NotificationAction[];
}
export interface NotificationsAnswer {
  items: NotificationItem[];
  unread: number;
  next: number | null;
}

export const NOTIFICATIONS_PATH = "/api/notifications";
export const PAGE = 50;
export const POLL_MS = 60_000;
/** This browser's answer to the banner (`Turn on` or `Not now`): asked once, then never again. */
export const ASKED_KEY = "ownwing-alerts-asked";

const isItem = (v: unknown): v is NotificationItem => {
  const o = v as Record<string, unknown> | null;
  return !!o && typeof o.id === "string" && typeof o.title === "string" && typeof o.time === "number" && typeof o.read === "boolean";
};

/** An answer from the relay, checked: malformed rows dropped. */
export function readAnswer(v: unknown): NotificationsAnswer {
  const o = (v ?? {}) as Record<string, unknown>;
  const items = Array.isArray(o.items) ? o.items.filter(isItem) : [];
  return { items, unread: typeof o.unread === "number" ? Math.max(0, Math.trunc(o.unread)) : items.filter((i) => !i.read).length, next: typeof o.next === "number" ? o.next : null };
}

/** The bell's badge: nothing at 0, `99+` above 99. */
export const unreadBadge = (n: number): string => (n <= 0 ? "" : n > 99 ? "99+" : String(n));

/** Midnight of `t`'s day, in this browser's zone. */
const dayOf = (t: number) => {
  const d = new Date(t);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
};

export type DayWords = { today: string; yesterday: string; date: (t: number, withYear: boolean) => string };

/** Sections by day, newest first: `Today`, `Yesterday`, then the date (the year only when it isn't this year). */
export function sectionsByDay(items: readonly NotificationItem[], now: number, words: DayWords): { key: number; title: string; items: NotificationItem[] }[] {
  const today = dayOf(now);
  const yesterday = dayOf(today - 12 * 3600_000);
  const year = new Date(now).getFullYear();
  const out: { key: number; title: string; items: NotificationItem[] }[] = [];
  for (const it of [...items].sort((a, b) => b.time - a.time)) {
    const key = dayOf(it.time);
    let s = out[out.length - 1];
    if (!s || s.key !== key) {
      const title = key === today ? words.today : key === yesterday ? words.yesterday : words.date(it.time, new Date(it.time).getFullYear() !== year);
      s = { key, title, items: [] };
      out.push(s);
    }
    s.items.push(it);
  }
  return out;
}

export interface FeedState {
  items: NotificationItem[];
  unread: number;
  next: number | null;
  /** the first page arrived */
  loaded: boolean;
  /** the last request failed */
  failed: boolean;
  /** when it last changed (ms): what "Today" is */
  at: number;
}

type Get = (path: string) => Promise<unknown>;
type Post = (path: string, body: Record<string, unknown>) => Promise<unknown>;

/**
 * The feed: the first page, older pages, what's new since the newest (each poll), and the changes the person
 * makes (read, clear), with the unread count the relay answers. `onNew` gets each poll's new unread ones.
 */
export class Feed {
  state: FeedState;
  private subs = new Set<() => void>();
  /** the newest time seen: polls ask `since` it */
  private newest = 0;
  constructor(
    private get: Get,
    private post: Post,
    private onNew: (items: NotificationItem[]) => void = () => undefined,
    private path = NOTIFICATIONS_PATH,
    private now: () => number = Date.now,
  ) {
    this.state = { items: [], unread: 0, next: null, loaded: false, failed: false, at: now() };
  }

  subscribe(f: () => void) {
    this.subs.add(f);
    return () => void this.subs.delete(f);
  }
  private set(p: Partial<FeedState>) {
    this.state = { ...this.state, ...p, at: this.now() };
    for (const f of this.subs) f();
  }

  /** The first page (again). */
  async load() {
    try {
      const a = readAnswer(await this.get(`${this.path}?limit=${PAGE}`));
      this.newest = Math.max(this.newest, ...a.items.map((i) => i.time), 0);
      this.set({ items: a.items, unread: a.unread, next: a.next, loaded: true, failed: false });
    } catch {
      this.set({ loaded: true, failed: true });
    }
  }

  /** The next page, older ones (`next`). */
  async more() {
    const before = this.state.next;
    if (before === null) return;
    try {
      const a = readAnswer(await this.get(`${this.path}?limit=${PAGE}&before=${before}`));
      const have = new Set(this.state.items.map((i) => i.id));
      this.set({ items: [...this.state.items, ...a.items.filter((i) => !have.has(i.id))], next: a.next, unread: a.unread });
    } catch {
      this.set({ failed: true });
    }
  }

  /** What's new since the last look; the first poll before anything was loaded only learns the newest time. */
  async poll() {
    try {
      const first = !this.state.loaded && this.newest === 0;
      const a = readAnswer(await this.get(first ? `${this.path}?limit=1` : `${this.path}?since=${this.newest}&limit=${PAGE}`));
      const fresh = first ? [] : a.items.filter((i) => i.time > this.newest || !this.state.items.some((x) => x.id === i.id));
      this.newest = Math.max(this.newest, ...a.items.map((i) => i.time), 0);
      if (first) return this.set({ unread: a.unread });
      // a row replaced by its key comes back unread with a new time: it moves to the top
      const ids = new Set(fresh.map((i) => i.id));
      this.set({ items: [...fresh, ...this.state.items.filter((i) => !ids.has(i.id))].sort((x, y) => y.time - x.time), unread: a.unread });
      const unseen = fresh.filter((i) => !i.read);
      if (unseen.length) this.onNew(unseen);
    } catch {
      /* the next poll tries again */
    }
  }

  async markRead(ids?: string[]) {
    const pick = ids ? new Set(ids) : null;
    this.set({ items: this.state.items.map((i) => (!pick || pick.has(i.id) ? { ...i, read: true } : i)) });
    try {
      const r = (await this.post(`${this.path}/read`, ids ? { ids } : {})) as { unread?: unknown };
      this.set({ unread: typeof r?.unread === "number" ? r.unread : this.state.items.filter((i) => !i.read).length });
    } catch {
      this.set({ failed: true });
    }
  }

  async clear(ids?: string[]) {
    const pick = ids ? new Set(ids) : null;
    this.set({ items: pick ? this.state.items.filter((i) => !pick.has(i.id)) : [], next: pick ? this.state.next : null });
    try {
      const r = (await this.post(`${this.path}/clear`, ids ? { ids } : {})) as { unread?: unknown };
      this.set({ unread: typeof r?.unread === "number" ? r.unread : this.state.items.filter((i) => !i.read).length });
    } catch {
      this.set({ failed: true });
    }
  }
}

export interface AlertsEnv {
  N?: { permission: string; requestPermission?: () => Promise<string>; new (title: string, o?: NotificationOptions): Notification };
  storage?: Pick<Storage, "getItem" | "setItem"> | null;
}

const notif = (e: AlertsEnv) => e.N ?? (typeof Notification === "undefined" ? undefined : Notification);
const store = (e: AlertsEnv) => {
  if (e.storage !== undefined) return e.storage;
  try {
    return localStorage;
  } catch {
    return null;
  }
};

/** Whether to show the banner: the browser hasn't answered yet and the person hasn't either. */
export function shouldAsk(e: AlertsEnv = {}): boolean {
  const N = notif(e);
  if (!N || N.permission !== "default") return false;
  try {
    return store(e)?.getItem(ASKED_KEY) === null;
  } catch {
    return true;
  }
}

/** The banner's answer, kept for good; `Turn on` asks the browser. */
export async function answerAsk(on: boolean, e: AlertsEnv = {}): Promise<boolean> {
  try {
    store(e)?.setItem(ASKED_KEY, on ? "on" : "no");
  } catch {
    /* private mode: asked again next time */
  }
  const N = notif(e);
  if (!on || !N?.requestPermission) return false;
  try {
    return (await N.requestPermission()) === "granted";
  } catch {
    return false;
  }
}

/** A browser notification for each new unread one: the app's name before its title, its id as the tag (two tabs
 * show it once); a click focuses the page and opens it. */
export function showAlerts(items: readonly NotificationItem[], appName: string, open: (it: NotificationItem) => void, e: AlertsEnv = {}): number {
  const N = notif(e);
  if (!N || N.permission !== "granted") return 0;
  let shown = 0;
  for (const it of items) {
    try {
      const n = new N(`${appName}: ${it.title}`, { body: it.body ?? "", tag: it.id });
      n.onclick = () => {
        window.focus();
        n.close();
        open(it);
      };
      shown++;
    } catch {
      /* this browser shows none from a page */
    }
  }
  return shown;
}

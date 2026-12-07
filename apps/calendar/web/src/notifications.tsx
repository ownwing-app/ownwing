// This app's Notifications place (packages/contracts/notifications/README.md § An app's own Notifications
// place; the screens: .claude/skills/ownwing-design/references/notifications.md): the list by day, the
// unread count the sidebar shows, and the alerts (a browser notification for what's new while the app is
// open, only after the person said yes). The same file, the same words, in every web app with its own server.
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { api, type AppName } from "./api";
import { Bell, X } from "./icons";
import { t, tr } from "./i18n";
import { navigate } from "./router";
import { appName, Mark, PageHead } from "./shell";
import { ask } from "./ui";

export interface Notice {
  id: string;
  app: string;
  kind: string;
  title: string;
  body?: string;
  url?: string;
  time: number;
  read: boolean;
  actions?: { id: string; title: string; url: string }[];
}
export interface NoticeList {
  items: Notice[];
  unread: number;
  next: number | null;
}

// ---------- the unread count (the sidebar's, the tab bar's) ----------

let unread = 0;
const listeners = new Set<() => void>();
const setUnread = (n: number) => {
  if (n === unread) return;
  unread = n;
  listeners.forEach((l) => l());
};
export const useUnread = () =>
  useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => unread,
  );

const CHANGED = "ownwing:notifications";

// ---------- alerts ----------

const ASKED = "ownwing-alerts-asked";
const alertsOn = () => "Notification" in window && Notification.permission === "granted";
const asked = () => {
  try {
    return localStorage.getItem(ASKED) === "1";
  } catch {
    return false;
  }
};
const setAsked = () => {
  try {
    localStorage.setItem(ASKED, "1");
  } catch {
    /* storage blocked: asked again next time */
  }
};

/** Where a notification goes: this app's own page through its router, else the browser. */
export function open(url: string) {
  try {
    const u = new URL(url, location.origin);
    if (u.origin === location.origin) navigate(u.pathname + u.search + u.hash);
    else location.href = u.href;
  } catch {
    location.href = url;
  }
}

/** While the app is open: the badge and, with alerts on, a browser notification for each new unread one,
 *  every 60 s. Mounted once, by the app. */
export function useNotifier(app: AppName) {
  useEffect(() => {
    let seen = 0;
    let stopped = false;
    const name = appName(app);
    const tick = async (first = false) => {
      try {
        const head = await api.notifications({ limit: 0 });
        if (stopped) return;
        setUnread(head.unread);
        if (!alertsOn()) return;
        if (first || !seen) {
          // what is already there is not new: look from the newest
          seen = (await api.notifications({ limit: 1 })).items[0]?.time ?? Date.now();
          return;
        }
        const fresh = await api.notifications({ since: seen, limit: 50 });
        if (stopped || !fresh.items.length) return;
        seen = Math.max(seen, ...fresh.items.map((n) => n.time));
        dispatchEvent(new Event(CHANGED));
        for (const n of [...fresh.items].reverse()) {
          if (n.read) continue;
          const note = new Notification(`${name}: ${n.title}`, { body: n.body, tag: n.id, icon: `/${app}.svg` });
          note.onclick = () => {
            window.focus();
            note.close();
            if (n.url) open(n.url);
            void api.readNotifications([n.id]).then((r) => setUnread(r.unread));
          };
        }
      } catch {
        /* offline, or signed out: the next round tries again */
      }
    };
    void tick(true);
    const timer = setInterval(() => void tick(), 60000);
    const wake = () => document.visibilityState === "visible" && void tick();
    document.addEventListener("visibilitychange", wake);
    return () => {
      stopped = true;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", wake);
    };
  }, [app]);
}

// ---------- the page ----------

const dayKey = (ms: number) => {
  const d = new Date(ms);
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
};
const dayTitle = (ms: number) => {
  const d = new Date(ms);
  const now = new Date();
  if (dayKey(ms) === dayKey(now.getTime())) return t("calendar.notify.today", "Today");
  if (dayKey(ms) === dayKey(now.getTime() - 86400000)) return t("calendar.notify.yesterday", "Yesterday");
  const o: Intl.DateTimeFormatOptions = { weekday: "long", day: "numeric", month: "long" };
  if (d.getFullYear() !== now.getFullYear()) o.year = "numeric";
  return new Intl.DateTimeFormat(tr().lang, o).format(d);
};
const clock = (ms: number) => new Intl.DateTimeFormat(tr().lang, { hour: "numeric", minute: "2-digit" }).format(new Date(ms));

function Banner({ onDone }: { onDone: () => void }) {
  const done = () => {
    setAsked();
    onDone();
  };
  return (
    <div className="nt-banner panel" role="region">
      <Bell size={20} />
      <span className="nt-banner-text">{t("calendar.notify.alerts_ask", "Get alerts on this computer?")}</span>
      <button
        type="button"
        className="btn pill small primary"
        onClick={() => {
          done();
          void Notification.requestPermission();
        }}
      >
        {t("calendar.notify.turn_on", "Turn on")}
      </button>
      <button type="button" className="btn pill small" onClick={done}>
        {t("calendar.notify.not_now", "Not now")}
      </button>
    </div>
  );
}

export function NotificationsPage({ app }: { app: AppName }) {
  const [items, setItems] = useState<Notice[] | null>(null);
  const [next, setNext] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [offer, setOffer] = useState(() => "Notification" in window && Notification.permission === "default" && !asked());
  const more = useRef<HTMLDivElement>(null);
  const paging = useRef(false);

  const load = useCallback(() => {
    api.notifications({ limit: 50 }).then(
      (r) => {
        setItems(r.items);
        setNext(r.next);
        setUnread(r.unread);
        setError("");
      },
      (e: Error) => setError(e.message),
    );
  }, []);
  useEffect(() => {
    load();
    addEventListener(CHANGED, load);
    return () => removeEventListener(CHANGED, load);
  }, [load]);

  const page = useCallback(async () => {
    if (next === null || paging.current) return;
    paging.current = true;
    try {
      const r = await api.notifications({ before: next, limit: 50 });
      setItems((cur) => [...(cur ?? []), ...r.items]);
      setNext(r.next);
    } catch {
      /* the next scroll asks again */
    } finally {
      paging.current = false;
    }
  }, [next]);
  useEffect(() => {
    const el = more.current;
    if (!el || next === null) return;
    const io = new IntersectionObserver((e) => e[0]?.isIntersecting && void page(), { rootMargin: "300px" });
    io.observe(el);
    return () => io.disconnect();
  }, [page, next, items]);

  const read = (ids?: string[]) => {
    setItems((cur) => cur?.map((n) => (!ids || ids.includes(n.id) ? { ...n, read: true } : n)) ?? cur);
    api.readNotifications(ids).then((r) => setUnread(r.unread), load);
  };
  const clear = (ids?: string[]) => {
    setItems((cur) => (ids ? cur?.filter((n) => !ids.includes(n.id)) : []) ?? cur);
    api.clearNotifications(ids).then((r) => setUnread(r.unread), load);
  };
  const clearAll = async () => {
    const answer = await ask(t("calendar.notify.clear_title", "Clear all notifications?"), t("calendar.notify.clear_body", "They're removed for good."), [
      { value: "clear", label: t("calendar.notify.clear", "Clear"), danger: true },
    ]);
    if (answer) clear();
  };
  const go = (n: Notice, url?: string) => {
    if (!n.read) read([n.id]);
    if (url) open(url);
  };

  const days: { key: string; time: number; rows: Notice[] }[] = [];
  for (const n of items ?? []) {
    const k = dayKey(n.time);
    const last = days[days.length - 1];
    if (last?.key === k) last.rows.push(n);
    else days.push({ key: k, time: n.time, rows: [n] });
  }
  const anyUnread = !!items?.some((n) => !n.read);

  return (
    <div className="page nt-page">
      <PageHead
        title={t("calendar.notify.title", "Notifications")}
        tools={
          <>
            {anyUnread && (
              <button type="button" className="btn pill" onClick={() => read()}>
                {t("calendar.notify.mark_all", "Mark all as read")}
              </button>
            )}
            {!!items?.length && (
              <button type="button" className="btn pill" onClick={() => void clearAll()}>
                {t("calendar.notify.clear_all", "Clear all")}
              </button>
            )}
          </>
        }
      />
      {offer && <Banner onDone={() => setOffer(false)} />}
      {error && !items && <p className="muted pad">{error}</p>}
      {items && !items.length && (
        <div className="nt-empty">
          <Bell size={44} />
          <strong>{t("calendar.notify.empty", "No notifications")}</strong>
          <p>{t("calendar.notify.empty_body", "When your apps have something to tell you, it shows up here.")}</p>
        </div>
      )}
      {days.map((d) => (
        <section key={d.key} className="nt-day">
          <h2 className="nt-day-head">{dayTitle(d.time)}</h2>
          <ul className="nt-list panel">
            {d.rows.map((n) => (
              <li key={n.id} className="nt-row" data-read={n.read || undefined}>
                <div
                  className="nt-hit"
                  role={n.url ? "link" : "button"}
                  tabIndex={0}
                  onClick={() => go(n, n.url)}
                  onKeyDown={(e) => {
                    if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
                      e.preventDefault();
                      go(n, n.url);
                    }
                  }}
                >
                  <span className="nt-dot" aria-hidden />
                  <Mark app={app} size={32} />
                  <div className="nt-text">
                    <div className="nt-title">
                      <strong>{n.title}</strong>
                      <time className="nt-time figures">{clock(n.time)}</time>
                    </div>
                    {n.body && <p className="nt-body">{n.body}</p>}
                    {!!n.actions?.length && (
                      <div className="nt-actions">
                        {n.actions.map((a) => (
                          <button
                            key={a.id}
                            type="button"
                            className="btn pill small"
                            onClick={(e) => {
                              e.stopPropagation();
                              go(n, a.url);
                            }}
                          >
                            {a.title}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                </div>
                <button type="button" className="nt-clear" onClick={() => clear([n.id])} aria-label={t("calendar.notify.clear", "Clear")} title={t("calendar.notify.clear", "Clear")}>
                  <X size={14} weight="bold" />
                  <span>{t("calendar.notify.clear", "Clear")}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
      {next !== null && <div ref={more} className="nt-more" aria-hidden />}
    </div>
  );
}

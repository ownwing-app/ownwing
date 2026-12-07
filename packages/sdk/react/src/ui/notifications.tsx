// The Notifications place an extension gets from its frame when it posts notifications (`notifications` in
// /__ow/config: its manifest has them): a place in the sidebar under its own places, or a bell in the top bar at
// phone width and in an app without places, both with the unread count; the page is the inbox for this one app
// (ownwing-design references/notifications.md): Mark all as read and Clear all, sections by day, rows, the empty
// state, the alerts banner, 50 at a time; 60 s polling while the page is open shows browser notifications.
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { t, tr } from "../i18n/index.ts";
import type { Client } from "../runtime/client.ts";
import type { Host } from "../runtime/actions.ts";
import { Feed, POLL_MS, answerAsk, sectionsByDay, shouldAsk, showAlerts, unreadBadge, type NotificationItem } from "../runtime/notifications.ts";
import { Icon } from "./icons.tsx";

/** The feed of this app's notifications, polled every 60 s while the page is open (and on coming back to it). */
export function useFeed(client: Client, appName: string): Feed {
  const feed = useMemo(() => {
    const get = async (path: string) => {
      const a = await client.request(path);
      if (!a.ok) throw new Error(String(a.status));
      return a.body;
    };
    const post = async (path: string, body: Record<string, unknown>) => {
      const a = await client.request(path, { method: "POST", body: body as never });
      if (!a.ok) throw new Error(String(a.status));
      return a.body;
    };
    const f: Feed = new Feed(get, post, (fresh) => void showAlerts(fresh, appName, (it) => openItem(it, f)));
    return f;
  }, [client, appName]);
  useEffect(() => {
    void feed.poll();
    const every = setInterval(() => void feed.poll(), POLL_MS);
    const back = () => {
      if (document.visibilityState === "visible") void feed.poll();
    };
    document.addEventListener("visibilitychange", back);
    return () => {
      clearInterval(every);
      document.removeEventListener("visibilitychange", back);
    };
  }, [feed]);
  return feed;
}

export const useFeedState = (feed: Feed) => useSyncExternalStore(useCallback((f) => feed.subscribe(f), [feed]), () => feed.state);

/** Opens a notification where it points (this app's page, else a new tab) and marks it read. */
function openItem(it: NotificationItem, feed: Feed, url = it.url) {
  if (!it.read) void feed.markRead([it.id]);
  if (!url) return;
  try {
    const u = new URL(url, location.href);
    if (u.origin === location.origin) location.assign(u.href);
    else window.open(u.href, "_blank", "noopener,noreferrer");
  } catch {
    /* not an address */
  }
}

const label = (unread: number) => (unread > 0 ? t("ui.notifications.unread", "Notifications, {count} unread", { count: unread }) : t("ui.notifications", "Notifications"));

/** The sidebar's place, under the app's own places. */
export function NotificationsPlace({ feed, on, onOpen }: { feed: Feed; on: boolean; onOpen: () => void }) {
  const { unread } = useFeedState(feed);
  const badge = unreadBadge(unread);
  return (
    <div className="ow-side-list ow-side-extra">
      <button type="button" className={on ? "is-on" : undefined} aria-current={on ? "page" : undefined} aria-label={label(unread)} onClick={onOpen}>
        <Icon name="bell" size={20} />
        <span className="ow-place-label">{t("ui.notifications", "Notifications")}</span>
        {badge ? <span className="ow-count ow-unread">{badge}</span> : null}
      </button>
    </div>
  );
}

/** The top bar's bell (phone width, or an app without places). */
export function NotificationsBell({ feed, on, onOpen }: { feed: Feed; on: boolean; onOpen: () => void }) {
  const { unread } = useFeedState(feed);
  const badge = unreadBadge(unread);
  const name = label(unread);
  return (
    <button type="button" className={`ow-bell${on ? " is-on" : ""}`} aria-label={name} title={name} aria-pressed={on} onClick={onOpen}>
      <Icon name="bell" size={22} />
      {badge ? <span className="ow-bell-badge" aria-hidden>{badge}</span> : null}
    </button>
  );
}

/** The page: the inbox with this app only. */
export function NotificationsPage({ feed, app, confirm, onBack }: { feed: Feed; app: { name: string; icon?: string }; confirm: Host["confirm"]; onBack?: () => void }) {
  const st = useFeedState(feed);
  const [ask, setAsk] = useState(() => shouldAsk());
  useEffect(() => void feed.load(), [feed]);
  // the next page as the end comes into view
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = end.current;
    if (!el || st.next === null || typeof IntersectionObserver === "undefined") return;
    const io = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && void feed.more());
    io.observe(el);
    return () => io.disconnect();
  }, [feed, st.next, st.items.length]);
  const T = tr();
  const sections = sectionsByDay(st.items, st.at, {
    today: t("ui.notifications.today", "Today"),
    yesterday: t("ui.notifications.yesterday", "Yesterday"),
    date: (time, withYear) => T.date(time, { weekday: "long", day: "numeric", month: "long", ...(withYear ? { year: "numeric" } : {}) }),
  });
  const clearAll = async () => {
    const ok = await confirm({ title: t("ui.notifications.clearAll.title", "Clear all notifications?"), message: t("ui.notifications.clearAll.message", "They're removed for good."), confirm: t("ui.notifications.clear", "Clear"), cancel: t("ui.cancel", "Cancel"), role: "destructive" });
    if (ok) void feed.clear();
  };
  const unread = st.items.some((i) => !i.read) || st.unread > 0;
  return (
    <div className="ow-screen is-page ow-notes-page">
      <header className="ow-nav is-large">
        {onBack ? (
          <button type="button" className="ow-tool is-icon ow-back" aria-label={t("ui.back", "Back")} onClick={onBack}>
            <Icon name="chevronStart" size={24} />
          </button>
        ) : null}
        <div className="ow-nav-title">
          <h1>{t("ui.notifications", "Notifications")}</h1>
        </div>
        <div className="ow-toolbar">
          {unread ? (
            <button type="button" className="ow-tool" onClick={() => void feed.markRead()}>
              {t("ui.notifications.markAllRead", "Mark all as read")}
            </button>
          ) : null}
          {st.items.length ? (
            <button type="button" className="ow-tool" onClick={() => void clearAll()}>
              {t("ui.notifications.clearAll", "Clear all")}
            </button>
          ) : null}
        </div>
      </header>
      <main className="ow-body is-wrapped">
        <div className="ow-notes">
          {ask ? (
            <div className="ow-notes-ask" role="note">
              <Icon name="bell" size={20} />
              <span>{t("ui.notifications.alerts.ask", "Get alerts on this computer?")}</span>
              <button type="button" className="ow-btn is-plain" onClick={() => (setAsk(false), void answerAsk(false))}>{t("ui.notifications.alerts.notNow", "Not now")}</button>
              <button type="button" className="ow-btn is-primary" onClick={() => (setAsk(false), void answerAsk(true))}>{t("ui.notifications.alerts.turnOn", "Turn on")}</button>
            </div>
          ) : null}
          {!st.loaded ? (
            <div className="ow-center" role="status" aria-label={t("ui.loading", "Loading")}><span className="ow-spinner" /></div>
          ) : st.items.length === 0 ? (
            st.failed ? (
              <div className="ow-center">
                <Icon name="error" size={40} style={{ color: "var(--ink-3)" }} />
                <p className="ow-center-msg">{t("ui.error.generic", "Something went wrong")}</p>
                <button type="button" className="ow-btn is-secondary" onClick={() => void feed.load()}>{t("ui.retry", "Try again")}</button>
              </div>
            ) : (
              <div className="ow-center ow-notes-empty">
                <Icon name="bell" size={44} />
                <h2>{t("ui.notifications.empty", "No notifications")}</h2>
                <p>{t("ui.notifications.empty.body", "When your apps have something to tell you, it shows up here.")}</p>
              </div>
            )
          ) : (
            sections.map((s) => (
              <section key={s.key} className="ow-notes-day" aria-label={s.title}>
                <h2>{s.title}</h2>
                <ul className="ow-notes-list">
                  {s.items.map((it) => (
                    <Row key={it.id} it={it} feed={feed} icon={app.icon ?? "/icon.svg"} />
                  ))}
                </ul>
              </section>
            ))
          )}
          {st.next !== null ? <div ref={end} className="ow-notes-end" /> : null}
        </div>
      </main>
    </div>
  );
}

function Row({ it, feed, icon }: { it: NotificationItem; feed: Feed; icon: string }) {
  const time = tr().date(it.time, { hour: "numeric", minute: "2-digit" });
  return (
    <li className={`ow-note${it.read ? "" : " is-unread"}`}>
      <button type="button" className="ow-note-main" onClick={() => openItem(it, feed)}>
        <span className="ow-note-dot" aria-hidden />
        <img className="ow-note-mark" src={icon} alt="" width={32} height={32} />
        <span className="ow-note-text">
          <span className="ow-note-head">
            <span className="ow-note-title">{it.title}</span>
            <time className="ow-note-time" dateTime={new Date(it.time).toISOString()}>{time}</time>
          </span>
          {it.body ? <span className="ow-note-body">{it.body}</span> : null}
        </span>
      </button>
      {it.actions?.length ? (
        <span className="ow-note-actions">
          {it.actions.map((a) => (
            <button key={a.id} type="button" className="ow-note-action" onClick={() => openItem(it, feed, a.url)}>{a.title}</button>
          ))}
        </span>
      ) : null}
      <button type="button" className="ow-note-clear" onClick={() => void feed.clear([it.id])}>{t("ui.notifications.clear", "Clear")}</button>
    </li>
  );
}

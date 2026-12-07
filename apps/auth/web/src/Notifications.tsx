// Notifications on the web (.claude/skills/ownwing-design/references/notifications.md): Home's bell,
// the inbox at /notifications (every app's, by day, grouped by app within a day) and
// Settings › General › Notifications (this computer's alerts, each app's switch). One server answer,
// OwnWing's `/api/notifications` (packages/contracts/notifications/README.md); the phones draw the same.
import { useCallback, useEffect, useRef, useState, type MouseEvent } from "react";
import { call, type AppNotification, type NotificationApp, type NotificationList, type NotificationSettings } from "./api";
import { markRead, setUnread, turnAlertsOff, turnAlertsOn, notNow, useAlerts, useUnread } from "./alerts";
import { Bell } from "./icons";
import { AppMark, Glyph } from "./marks";
import { follow } from "./router";
import { Chip, Group, NavBar, Row, Spinner, Toggle, useApi, useConfirm } from "./ui";
import { t, tr } from "./i18n";

const PAGE = 50;

function useTitle(title: string) {
  useEffect(() => {
    document.title = t("ui.doc", "{page} · OwnWing", { page: title });
  }, [title]);
}

/** The badge's number: `99+` above 99. */
const badge = (n: number) => (n > 99 ? "99+" : tr().number(n));

// --- Home's bell ---------------------------------------------------------------------------------------

/** At the end of Home's top row: the bell, the unread count as a badge, opening the inbox. */
export function HomeBell() {
  const n = useUnread() ?? 0;
  const label = n > 0 ? t("notifications.bell_unread", "Notifications, {count} unread", { count: tr().number(n) }) : t("notifications.title", "Notifications");
  return (
    <a className="home-bell pressable" href="/notifications" onClick={follow} aria-label={label} title={t("notifications.title", "Notifications")}>
      <Bell size={22} />
      {n > 0 && <span className="home-bell-badge" aria-hidden>{badge(n)}</span>}
    </a>
  );
}

/** The sidebar's count beside the Notifications place. */
export function UnreadCount() {
  const n = useUnread() ?? 0;
  if (n === 0) return null;
  return <span className="side-count" aria-label={t("notifications.unread", "{count} unread", { count: tr().number(n) })}>{badge(n)}</span>;
}

// --- the inbox -------------------------------------------------------------------------------------------

/** A day's heading: Today, Yesterday, then the weekday, day and month (the year when it isn't this one). */
function dayTitle(time: number, now: number): string {
  const day = (ms: number) => {
    const d = new Date(ms);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  };
  const today = day(now);
  const that = day(time);
  if (that === today) return t("notifications.today", "Today");
  // a day before today's midnight, whatever the clock change
  if (that === day(today - 1)) return t("notifications.yesterday", "Yesterday");
  const year = new Date(time).getFullYear() !== new Date(now).getFullYear();
  return tr().date(time, year ? { weekday: "long", day: "numeric", month: "long", year: "numeric" } : { weekday: "long", day: "numeric", month: "long" });
}

type Day = { key: string; title: string; groups: { app: string; items: AppNotification[] }[] };

/** The rows by day, newest first; within a day by app, each group where its newest one is. */
function byDay(items: AppNotification[], now: number): Day[] {
  const days: Day[] = [];
  for (const n of items) {
    const d = new Date(n.time);
    const key = `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
    let day = days[days.length - 1];
    if (!day || day.key !== key) days.push((day = { key, title: dayTitle(n.time, now), groups: [] }));
    let group = day.groups.find((g) => g.app === n.app);
    if (!group) day.groups.push((group = { app: n.app, items: [] }));
    group.items.push(n);
  }
  return days;
}

type State = { items: AppNotification[]; apps: NotificationApp[]; unread: number; next: number | null };

/** The inbox: every app's notifications, by day, then by app. */
export function Inbox() {
  const title = t("notifications.title", "Notifications");
  useTitle(title);
  const [state, setState] = useState<State | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [more, setMore] = useState(false);
  const { confirm, dialog } = useConfirm();
  const [now] = useState(() => Date.now());

  const load = useCallback(async () => {
    const r = await call<NotificationList>("GET", `/api/notifications?limit=${PAGE}`);
    if (!r.ok) return setError(r.error);
    setError(null);
    setState(r.data);
    setUnread(r.data.unread);
  }, []);
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void load();
  }, [load]);

  // the poller saw a different count: something came or was read elsewhere, so the first page again
  const polled = useUnread();
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    if (state && polled !== null && polled !== state.unread) void load();
  }, [polled, state, load]);

  // the next page as the end comes into view
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = end.current;
    if (!el || !state?.next || more) return;
    const io = new IntersectionObserver(async ([e]) => {
      if (!e.isIntersecting || !state.next) return;
      io.disconnect();
      setMore(true);
      const r = await call<NotificationList>("GET", `/api/notifications?limit=${PAGE}&before=${state.next}`);
      setMore(false);
      if (!r.ok) return;
      setState((s) => s && { ...s, items: [...s.items, ...r.data.items.filter((n) => !s.items.some((m) => m.id === n.id))], apps: r.data.apps, unread: r.data.unread, next: r.data.next });
    }, { rootMargin: "400px" });
    io.observe(el);
    return () => io.disconnect();
  }, [state, more]);

  const counted = (unread: number) => {
    setUnread(unread);
    return unread;
  };
  // the count changes here first, so the poller's never looks like news
  const less = (n: AppNotification) => counted(Math.max(0, (state?.unread ?? 0) - (n.read ? 0 : 1)));
  function open(n: AppNotification) {
    if (n.read) return;
    const unread = less(n);
    markRead([n.id]);
    setState((s) => s && { ...s, unread, items: s.items.map((m) => (m.id === n.id ? { ...m, read: true } : m)) });
  }
  async function clear(n: AppNotification) {
    const unread = less(n);
    setState((s) => s && { ...s, unread, items: s.items.filter((m) => m.id !== n.id) });
    const r = await call<{ unread: number }>("POST", "/api/notifications/clear", { ids: [n.id] });
    if (r.ok) setState((s) => s && { ...s, unread: counted(r.data.unread) });
  }
  async function readAll() {
    const r = await call<{ unread: number }>("POST", "/api/notifications/read", {});
    if (r.ok) setState((s) => s && { ...s, unread: counted(r.data.unread), items: s.items.map((m) => ({ ...m, read: true })) });
  }
  async function clearAll() {
    const sure = await confirm({ title: t("notifications.clear_all.title", "Clear all notifications?"), message: t("notifications.clear_all.message", "They're removed for good."), confirm: t("notifications.clear", "Clear"), destructive: true });
    if (!sure) return;
    const r = await call<{ unread: number }>("POST", "/api/notifications/clear", {});
    if (r.ok) setState((s) => s && { ...s, unread: counted(r.data.unread), items: [], next: null });
  }

  const tools = state && (state.unread > 0 || state.items.length > 0) && (
    <span className="notif-tools">
      {state.unread > 0 && <button type="button" className="text-btn" onClick={() => void readAll()}>{t("notifications.read_all", "Mark all as read")}</button>}
      {state.items.length > 0 && <button type="button" className="text-btn" onClick={() => void clearAll()}>{t("notifications.clear_all", "Clear all")}</button>}
    </span>
  );
  const name = (app: string) => state?.apps.find((a) => a.app === app);
  return (
    <>
      <NavBar title={title} trailing={tools} />
      <AlertsBanner />
      {!state ? (
        error ? <p className="group-foot error" role="alert">{error}</p> : <div className="notif-wait"><Spinner /></div>
      ) : state.items.length === 0 ? (
        <Empty />
      ) : (
        <div className="notif-days">
          {byDay(state.items, now).map((d) => (
            <section key={d.key} className="notif-day" aria-label={d.title}>
              <h2 className="notif-day-title">{d.title}</h2>
              {d.groups.map((g) => {
                const a = name(g.app);
                return (
                  <Group key={g.app} className="notif-group" head={<><AppMark id={g.app} size={20} name={a?.name} color={a?.color} /><span>{a?.name ?? g.app}</span></>}>
                    {g.items.map((n) => <NotificationRow key={n.id} n={n} app={a} onOpen={() => open(n)} onClear={() => void clear(n)} />)}
                  </Group>
                );
              })}
            </section>
          ))}
          <div ref={end} className="notif-end">{more && <Spinner />}</div>
        </div>
      )}
      {dialog}
    </>
  );
}

/** A row: the unread dot, the app's mark, the title with its time, the body, the actions; `Clear` on hover. */
function NotificationRow({ n, app, onOpen, onClear }: { n: AppNotification; app?: NotificationApp; onOpen: () => void; onClear: () => void }) {
  const time = tr().date(n.time, { hour: "numeric", minute: "2-digit" });
  const clearLabel = t("notifications.clear", "Clear");
  const head = (
    <span className="notif-head">
      <span className="notif-title">{n.title}</span>
      <time className="notif-time" dateTime={new Date(n.time).toISOString()}>{time}</time>
    </span>
  );
  const click = (e: MouseEvent<HTMLAnchorElement>) => {
    onOpen();
    follow(e);
  };
  return (
    <li className="with-notif">
      <div className={`notif${n.read ? "" : " unread"}`}>
        <span className="notif-dot" aria-hidden />
        <AppMark id={n.app} size={32} name={app?.name} color={app?.color} />
        <div className="notif-text">
          {n.url ? (
            <a className="notif-open" href={n.url} onClick={click}>{head}</a>
          ) : (
            <button type="button" className="notif-open" onClick={onOpen}>{head}</button>
          )}
          {n.body && <p className="notif-body">{n.body}</p>}
          {n.actions && n.actions.length > 0 && (
            <div className="notif-actions">
              {n.actions.map((a) => (
                <a key={a.id} className="btn small notif-action" href={a.url} onClick={click}>{a.title}</a>
              ))}
            </div>
          )}
        </div>
        <button type="button" className="notif-clear" onClick={onClear} aria-label={`${clearLabel}: ${n.title}`} title={clearLabel}>
          <span className="notif-clear-word">{clearLabel}</span>
          <span className="notif-clear-x"><Glyph kind="x" size={14} weight={2.2} /></span>
        </button>
      </div>
    </li>
  );
}

function Empty() {
  return (
    <div className="notif-empty" role="status">
      <span className="notif-empty-bell"><Glyph kind="bell" size={34} weight={1.8} /></span>
      <h2>{t("notifications.empty", "No notifications")}</h2>
      <p>{t("notifications.empty.detail", "When your apps have something to tell you, it shows up here.")}</p>
    </div>
  );
}

/** The quiet banner at the top of the list: `Get alerts on this computer?`, never asked on load. */
function AlertsBanner() {
  const { banner } = useAlerts();
  if (!banner) return null;
  return (
    <div className="notif-banner panel" role="region" aria-label={t("notifications.ask", "Get alerts on this computer?")}>
      <Chip glyph="bell" color="red" />
      <p className="notif-banner-text">{t("notifications.ask", "Get alerts on this computer?")}</p>
      <div className="notif-banner-buttons">
        <button type="button" className="text-btn" onClick={notNow}>{t("notifications.not_now", "Not now")}</button>
        <button type="button" className="btn primary small" onClick={() => void turnAlertsOn()}>{t("notifications.turn_on", "Turn on")}</button>
      </div>
    </div>
  );
}

// --- Settings › General › Notifications ------------------------------------------------------------------

/** The row on General that opens it. */
export function NotificationsRow() {
  return (
    <Group>
      <Row icon={<Chip glyph="bell" color="red" />} title={t("notifications.title", "Notifications")} href="/general/notifications" />
    </Group>
  );
}

/** This computer's alerts, then every app that may notify the person with its switch. */
export function NotificationSettingsPage() {
  const title = t("notifications.title", "Notifications");
  useTitle(title);
  const { state } = useAlerts();
  const { data, error, reload } = useApi<NotificationSettings>("/api/notifications/settings");
  const [apps, setApps] = useState<NotificationSettings["apps"] | null>(null);
  const shown = apps ?? data?.apps ?? null;
  async function turn(app: string, on: boolean) {
    setApps((shown ?? []).map((a) => (a.app === app ? { ...a, on } : a)));
    const r = await call<NotificationSettings>("PUT", "/api/notifications/settings", { app, on });
    if (r.ok) setApps(r.data.apps);
    else {
      setApps(null);
      void reload();
    }
  }
  const denied = state === "denied";
  return (
    <>
      <NavBar back={{ href: "/general", label: t("general.title", "General") }} title={title} />
      <Group foot={denied ? t("notifications.alerts.denied", "Alerts are turned off in your browser's settings.") : t("notifications.alerts.foot", "OwnWing checks for new notifications while it's open, and on phones in the background.")}>
        <Row
          title={t("notifications.alerts", "Alerts on this computer")}
          trailing={<Toggle label={t("notifications.alerts", "Alerts on this computer")} checked={state === "on"} disabled={denied || state === "unsupported"} onChange={(on) => (on ? void turnAlertsOn() : turnAlertsOff())} />}
        />
      </Group>
      <Group head={t("notifications.apps", "Apps")} foot={t("notifications.apps.foot", "An app that's off sends you nothing. What it sent before stays until you clear it.")}>
        {!shown ? (
          <li><div className="row empty">{error ?? <Spinner size={16} />}</div></li>
        ) : (
          shown.map((a) => (
            <Row key={a.app} lead="mark" icon={<AppMark id={a.app} size={29} name={a.name} color={a.color} />} title={a.name} trailing={<Toggle label={a.name} checked={a.on} onChange={(on) => void turn(a.app, on)} />} />
          ))
        )}
      </Group>
    </>
  );
}

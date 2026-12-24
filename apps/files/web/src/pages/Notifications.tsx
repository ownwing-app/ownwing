// The Notifications place (decision 0019; .claude/skills/ownwing-design/references/notifications.md):
// this app's own list, by day (Today, Yesterday, the date), newest first. A row: the app's mark, an
// unread dot, the title, the body, the time and the notification's own action buttons; a tap opens it
// and marks it read, a hover `Clear` removes it. Mark all as read and Clear all end the title row.
// 50 at a time: the next page loads as the end comes into view.
import { useEffect, useRef, useState, type MouseEvent } from "react";
import { Bell } from "../icons";
import { clear, loadPage, loadSince, markRead, notNow, open, turnOnAlerts, useAskAlerts, useRevision, useUnread, type Note } from "../notifications";
import { Mark, PageHead } from "../shell";
import { dialog } from "../ui";
import { t, tr } from "../i18n";

const fmt = (ms: number, o: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(tr().lang, o).format(new Date(ms));
const dayKey = (ms: number) => {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
};

/** Today, Yesterday, then the date (weekday, day and month; the year only when it isn't this year). */
function dayLabel(day: number) {
  const today = dayKey(Date.now());
  if (day === today) return t("files.notifications.today", "Today");
  const y = new Date(today);
  y.setDate(y.getDate() - 1);
  if (day === y.getTime()) return t("files.notifications.yesterday", "Yesterday");
  const thisYear = new Date(day).getFullYear() === new Date().getFullYear();
  return fmt(day, { weekday: "long", day: "numeric", month: "long", ...(thisYear ? {} : { year: "numeric" }) });
}

const merge = (a: Note[], b: Note[]) => {
  const have = new Set(a.map((n) => n.id));
  return [...a, ...b.filter((n) => !have.has(n.id))].sort((x, y) => y.time - x.time);
};

export function Notifications() {
  const [items, setItems] = useState<Note[] | null>(null);
  const [next, setNext] = useState<number | null>(null);
  const unread = useUnread();
  const rev = useRevision();
  const offer = useAskAlerts();
  const loading = useRef(false);
  useEffect(() => void (document.title = t("files.title.page", "{page} · Files", { page: t("files.notifications.title", "Notifications") })), []);

  useEffect(() => {
    let live = true;
    loadPage()
      .then((l) => {
        if (!live) return;
        setItems(l.items);
        setNext(l.next);
      })
      .catch(() => live && setItems([]));
    return () => {
      live = false;
    };
  }, []);

  // the poll saw something new: ask for what is newer than the top of the page
  const top = items?.[0]?.time ?? 0;
  const loaded = items !== null;
  useEffect(() => {
    if (!rev || !loaded) return;
    let live = true;
    loadSince(top)
      .then((l) => live && l.items.length && setItems((cur) => merge(l.items, cur ?? [])))
      .catch(() => {});
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new revision asks again
  }, [rev]);

  // the end of the list comes into view: the next page
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = end.current;
    if (!el || next === null) return;
    const io = new IntersectionObserver(
      (e) => {
        if (!e[0]?.isIntersecting || loading.current) return;
        loading.current = true;
        loadPage(next)
          .then((l) => {
            setItems((cur) => merge(cur ?? [], l.items));
            setNext(l.next);
          })
          .catch(() => {})
          .finally(() => {
            loading.current = false;
          });
      },
      { rootMargin: "400px" },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [next, items?.length]);

  const tap = (e: MouseEvent, n: Note, url?: string) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.button === 1) return;
    e.preventDefault();
    if (!n.read) {
      setItems((cur) => cur?.map((x) => (x.id === n.id ? { ...x, read: true } : x)) ?? cur);
      void markRead([n.id]).catch(() => {});
    }
    if (url) open(url);
  };
  const wipe = () => {
    setItems([]);
    setNext(null);
    void clear().catch(() => {});
  };
  const remove = (n: Note) => {
    setItems((cur) => cur?.filter((x) => x.id !== n.id) ?? cur);
    void clear([n.id]).catch(() => {});
  };
  const readAll = () => {
    setItems((cur) => cur?.map((x) => ({ ...x, read: true })) ?? cur);
    void markRead().catch(() => {});
  };
  const clearAll = () => {
    dialog.set({
      kind: "confirm",
      title: t("files.notifications.clear_all_title", "Clear all notifications?"),
      body: t("files.notifications.clear_all_body", "They're removed for good."),
      action: t("files.notifications.clear", "Clear"),
      danger: true,
      run: wipe,
    });
  };

  const days: { day: number; rows: Note[] }[] = [];
  for (const n of items ?? []) {
    const d = dayKey(n.time);
    const last = days[days.length - 1];
    if (last?.day === d) last.rows.push(n);
    else days.push({ day: d, rows: [n] });
  }
  const tools = (
    <>
      {unread > 0 && (
        <button className="tool-pill pill" onClick={readAll}>
          {t("files.notifications.mark_all", "Mark all as read")}
        </button>
      )}
      {!!items?.length && (
        <button className="tool-pill pill" onClick={clearAll}>
          {t("files.notifications.clear_all", "Clear all")}
        </button>
      )}
    </>
  );
  const time = (ms: number) => fmt(ms, { hour: "numeric", minute: "2-digit" });

  return (
    <div className="page notif-page">
      <PageHead title={t("files.notifications.title", "Notifications")} tools={tools} />
      {offer && (
        <div className="notif-banner panel" role="region" aria-label={t("files.notifications.alerts", "Get alerts on this computer?")}>
          <Bell size={22} />
          <p>{t("files.notifications.alerts", "Get alerts on this computer?")}</p>
          <button className="notif-btn primary" onClick={() => void turnOnAlerts()}>
            {t("files.notifications.turn_on", "Turn on")}
          </button>
          <button className="notif-btn" onClick={notNow}>
            {t("files.notifications.not_now", "Not now")}
          </button>
        </div>
      )}
      {items === null ? (
        <div className="notif-wait" aria-busy />
      ) : !items.length ? (
        <div className="empty">
          <div className="empty-art" aria-hidden>
            <img src="/flock/quiet.svg" alt="" />
          </div>
          <strong>{t("files.notifications.empty", "No notifications")}</strong>
          <p>{t("files.notifications.empty_note", "When your apps have something to tell you, it shows up here.")}</p>
        </div>
      ) : (
        <>
          {days.map(({ day, rows }) => (
            <section key={day} className="notif-day">
              <h2 className="notif-day-title">{dayLabel(day)}</h2>
              <ul className="notif-list panel">
                {rows.map((n) => (
                  <li key={n.id} className="notif" data-unread={!n.read || undefined}>
                    <span className="notif-dot" aria-hidden />
                    <Mark size={32} />
                    <div className="notif-text">
                      <div className="notif-line">
                        {n.url ? (
                          <a className="notif-title" href={n.url} onClick={(e) => tap(e, n, n.url)} dir="auto">
                            {n.title}
                          </a>
                        ) : (
                          <button className="notif-title" onClick={(e) => tap(e, n)} dir="auto">
                            {n.title}
                          </button>
                        )}
                        <span className="notif-end">
                          <time className="notif-time" dateTime={new Date(n.time).toISOString()}>
                            {time(n.time)}
                          </time>
                          <button className="notif-clear" onClick={() => remove(n)}>
                            {t("files.notifications.clear", "Clear")}
                          </button>
                        </span>
                      </div>
                      {n.body && (
                        <p className="notif-body" dir="auto">
                          {n.body}
                        </p>
                      )}
                      {!!n.actions?.length && (
                        <div className="notif-actions">
                          {n.actions.map((a) => (
                            <a key={a.id} className="notif-action" href={a.url} onClick={(e) => tap(e, n, a.url)}>
                              {a.title}
                            </a>
                          ))}
                        </div>
                      )}
                    </div>
                  </li>
                ))}
              </ul>
            </section>
          ))}
          <div ref={end} className="notif-end-mark" aria-hidden />
        </>
      )}
    </div>
  );
}

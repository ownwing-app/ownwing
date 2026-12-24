// Calendar: day, week, month, year and list views (/<view>/<YYYY-MM-DD>), the event sheet, invitations,
// the calendars, settings and search, in the shared frame. Keys: d w m y l switch views, t goes to
// today, the arrows step, n makes a new event, / searches, ? lists the keys.
import { useEffect, useRef } from "react";
import { api, type CalEvent, type Me } from "../api";
import { useData } from "../data";
import { addDays, iso, monthLong, monthYear, parseYmd, startOfDay, toDate, yearNum, mediumDay, range, weekdayLong } from "../format";
import { Calendar as CalIcon, CalendarDate, CaretLeft, CaretRight, Inbox, ListBullets } from "../icons";
import { t } from "../i18n";
import { useLocation } from "../router";
import { toggleSidebar, usePhone } from "../look";
import { NotificationsPage, useNotifier } from "../notifications";
import { appName, PageHead, Shell, SideNav, type Place } from "../shell";
import { dialogOpen, setTitle } from "../ui";
import { SearchPage, SettingsPage } from "../pages";
import { EventSheet } from "./Editor";
import { editing, evStart, newEventOn, openEvent, useCalendars, useEvents, useInvitations } from "./events";
import { CalendarList, InvitationList, MiniMonth } from "./Sidebar";
import { goTo, ListView, MonthView, rangeOf, RemindersPanel, step, TimeGrid, useTodayReminders, VIEWS, YearView, type View } from "./views";

const VIEW_KEY = "calendar-view";
const storedView = (): View => {
  try {
    const v = localStorage.getItem(VIEW_KEY) as View | null;
    return v && VIEWS.includes(v) ? v : "week";
  } catch {
    return "week";
  }
};
const remember = (v: View) => {
  try {
    localStorage.setItem(VIEW_KEY, v);
  } catch {
    /* private mode */
  }
};

/** The view and the date a path names: /week/2026-12-03; "/" is the last view, today. */
function parse(path: string): { view: View; date: Date } | null {
  const [a, b] = path.split("?")[0].split("/").filter(Boolean);
  if (!a) return { view: storedView(), date: startOfDay(new Date()) };
  if (!VIEWS.includes(a as View)) return null;
  const date = b && /^\d{4}-\d{2}-\d{2}$/.test(b) ? parseYmd(b) : startOfDay(new Date());
  return { view: a as View, date };
}

const viewLabel = (v: View) =>
  ({
    day: t("calendar.view.day", "Day"),
    week: t("calendar.view.week", "Week"),
    month: t("calendar.view.month", "Month"),
    year: t("calendar.view.year", "Year"),
    list: t("calendar.view.list", "List"),
  })[v];

export function CalendarApp({ me }: { me: Me }) {
  const path = useLocation();
  const route = path.split("?")[0];
  const cur = parse(route);
  const { data: invitations = [] } = useInvitations();
  const { data: cals = [] } = useCalendars();
  const date = cur?.date ?? startOfDay(new Date());
  useKeys(cur);
  useAlerts();
  useNotifier("calendar");

  const places: Place[] = [
    { path: "/", label: t("calendar.place.calendar", "Calendar"), icon: CalIcon, match: (p) => parse(p) !== null },
    { path: "/invitations", label: t("calendar.place.invitations", "Invitations"), icon: Inbox, count: invitations.length },
  ];
  const tabs: Place[] = [places[0]!, { path: "/calendars", label: t("calendar.place.calendars", "Calendars"), icon: ListBullets }, places[1]!];

  let page: React.ReactNode;
  if (cur) page = <CalendarPage view={cur.view} date={cur.date} />;
  else if (route === "/invitations") page = <InvitationsPage invitations={invitations} />;
  else if (route === "/calendars") page = <CalendarsPage date={date} />;
  else if (route === "/notifications") page = <NotificationsPage app="calendar" />;
  else if (route === "/settings") page = <SettingsPage me={me} />;
  else if (route === "/search") page = <SearchPage />;
  else if (route.startsWith("/event/")) page = <EventLink id={decodeURIComponent(route.slice(7))} />;
  else page = <CalendarPage view={storedView()} date={date} />;

  useEffect(() => {
    if (route === "/settings") setTitle(t("calendar.title.settings", "Settings · {app}", { app: appName("calendar") }));
    else if (route === "/notifications") setTitle(t("calendar.title.notifications", "Notifications · {app}", { app: appName("calendar") }));
    else if (!cur) setTitle(appName("calendar"));
  }, [route, cur]);

  return (
    <Shell
      me={me}
      app="calendar"
      primary={{ label: t("calendar.new_event", "New event"), run: () => newEventOn(date) }}
      tabs={tabs}
      search={t("calendar.search.placeholder", "Search your events")}
      shortcuts={[
        [["D"], t("calendar.keys.day", "Day view")],
        [["W"], t("calendar.keys.week", "Week view")],
        [["M"], t("calendar.keys.month", "Month view")],
        [["Y"], t("calendar.keys.year", "Year view")],
        [["L"], t("calendar.keys.list", "List view")],
        [["T"], t("calendar.keys.today", "Go to today")],
        [["←", "→"], t("calendar.keys.step", "Previous or next")],
        [["N"], t("calendar.keys.new", "New event")],
        [["/"], t("calendar.keys.search", "Search")],
        [["⌘", "\\"], t("calendar.keys.sidebar", "Show or hide the sidebar")],
        [["?"], t("calendar.keys.help", "Keyboard shortcuts")],
      ]}
      side={(shown) => (
        <>
          <SideNav places={places} label={t("calendar.shell.places", "Places")} shown={shown} />
          <div className="side-extras" inert={!shown}>
            <MiniMonth selected={date} onPick={(d) => goTo(cur?.view === "month" || cur?.view === "year" ? "day" : (cur?.view ?? storedView()), d)} />
            <CalendarList cals={cals} />
            <InvitationList invitations={invitations} compact />
          </div>
        </>
      )}
    >
      {page}
      <EventSheet me={me} />
    </Shell>
  );
}

function CalendarPage({ view, date }: { view: View; date: Date }) {
  useEffect(() => remember(view), [view]);
  const { from, to, days } = rangeOf(view, date);
  const { events, colorOf } = useEvents(from, to);
  const reminders = useTodayReminders(view === "day");
  const phone = usePhone();
  // a phone's title is short: the year only when it isn't this one
  const month = (d: Date) => (phone && yearNum(d) === yearNum(new Date()) ? monthLong(d) : monthYear(d));
  const title =
    view === "day"
      ? phone
        ? mediumDay(date)
        : range(date, date, { day: "numeric", month: "long", year: yearNum(date) === yearNum(new Date()) ? undefined : "numeric" })
      : view === "week"
        ? phone
          ? month(days[0])
          : range(days[0], days[6], { month: "long", year: "numeric" })
        : view === "month"
          ? month(date)
          : view === "year"
            ? yearNum(date)
            : t("calendar.list.title", "Coming up");
  useEffect(() => {
    setTitle(t("calendar.title.page", "{what} · {app}", { what: title, app: appName("calendar") }));
  }, [title]);
  const stepBtn = (by: 1 | -1) => (
    <button type="button" className="icon-btn" onClick={() => goTo(view, step(view, date, by))} aria-label={by < 0 ? t("calendar.nav.prev", "Previous") : t("calendar.nav.next", "Next")}>
      {by < 0 ? <CaretLeft size={20} /> : <CaretRight size={20} />}
    </button>
  );
  const views = (
    <div className="seg views" role="tablist" aria-label={t("calendar.view.label", "View")}>
      {VIEWS.map((v) => (
        <button key={v} type="button" role="tab" aria-selected={v === view} className={v === view ? "on" : undefined} onClick={() => goTo(v, date)}>
          {viewLabel(v)}
        </button>
      ))}
    </div>
  );
  return (
    <div className="page cal-page" data-view={view}>
      <PageHead
        title={title}
        sub={view === "day" && !phone ? weekdayLong(date) : undefined}
        tools={
          <>
            {stepBtn(-1)}
            {phone && (
              <button type="button" className="icon-btn" onClick={() => goTo(view, new Date())} aria-label={t("calendar.nav.today", "Today")}>
                <CalendarDate size={20} />
              </button>
            )}
            {stepBtn(1)}
            {!phone && views}
            {!phone && (
              <button type="button" className="btn" onClick={() => goTo(view, new Date())}>
                {t("calendar.nav.today", "Today")}
              </button>
            )}
          </>
        }
      />
      {phone && views}
      {view === "day" || view === "week" ? (
        <div className={view === "day" && reminders.length ? "day-split" : undefined}>
          <TimeGrid days={days} events={events} colorOf={colorOf} reminders={view === "day" ? reminders : undefined} />
          {view === "day" && <RemindersPanel reminders={reminders} />}
        </div>
      ) : view === "month" ? (
        <MonthView date={date} events={events} colorOf={colorOf} phone={phone} />
      ) : view === "year" ? (
        <YearView date={date} events={events} />
      ) : (
        <ListView from={from} events={events} colorOf={colorOf} />
      )}
    </div>
  );
}

function InvitationsPage({ invitations }: { invitations: CalEvent[] }) {
  return (
    <div className="page">
      <PageHead title={t("calendar.place.invitations", "Invitations")} />
      <InvitationList invitations={invitations} />
    </div>
  );
}

/** The phone's place for the calendars (the sidebar's on wide screens). */
function CalendarsPage({ date }: { date: Date }) {
  const { data: cals = [] } = useCalendars();
  return (
    <div className="page">
      <PageHead title={t("calendar.place.calendars", "Calendars")} />
      <MiniMonth selected={date} onPick={(d) => goTo("day", d)} />
      <CalendarList cals={cals} />
    </div>
  );
}

/** /event/<owner>/<slug>/<name> (search results): its day, with the event open. */
function EventLink({ id }: { id: string }) {
  const { data, error } = useData<CalEvent>(`event:${id}`, () => api.event(id));
  useEffect(() => {
    if (!data) return;
    goTo("day", evStart(data));
    openEvent(data);
  }, [data]);
  return <div className="page">{error && <p className="muted">{error.message}</p>}</div>;
}

function useKeys(cur: { view: View; date: Date } | null) {
  const ref = useRef(cur);
  useEffect(() => {
    ref.current = cur;
  });
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (el && (el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName))) return;
      if (dialogOpen() || editing.get() || document.querySelector("[data-overlay-open]")) return;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key === "\\" && matchMedia("(min-width: 768px)").matches) {
        e.preventDefault();
        toggleSidebar();
        return;
      }
      if (mod || e.altKey) return;
      const c = ref.current ?? { view: storedView(), date: startOfDay(new Date()) };
      const views: Record<string, View> = { d: "day", w: "week", m: "month", y: "year", l: "list" };
      const k = e.key.toLowerCase();
      if (views[k]) return goTo(views[k], c.date);
      const rtlDir = document.documentElement.dir === "rtl" ? -1 : 1;
      switch (e.key) {
        case "t":
          return goTo(c.view, new Date());
        case "ArrowLeft":
          e.preventDefault();
          return goTo(c.view, step(c.view, c.date, -rtlDir));
        case "ArrowRight":
          e.preventDefault();
          return goTo(c.view, step(c.view, c.date, rtlDir));
        case "n":
          e.preventDefault();
          return newEventOn(c.date);
        case "/":
          e.preventDefault();
          dispatchEvent(new Event("cal:search"));
          return;
        case "?":
          dispatchEvent(new Event("cal:shortcuts"));
          return;
      }
    };
    addEventListener("keydown", on);
    return () => removeEventListener("keydown", on);
  }, []);
}

/** Browser alerts while the tab is open: the next 24 hours' events with an alert, asked again every 10 minutes. */
function useAlerts() {
  useEffect(() => {
    if (!("Notification" in window)) return;
    const fired = new Set<string>();
    let timers: number[] = [];
    const plan = async () => {
      timers.forEach(clearTimeout);
      timers = [];
      if (Notification.permission !== "granted") return;
      const now = new Date();
      let events: CalEvent[];
      try {
        events = await api.events(iso(addDays(now, -1)), iso(addDays(now, 2)));
      } catch {
        return;
      }
      for (const e of events) {
        if (e.myStatus === "declined") continue;
        for (const a of e.alerts) {
          const start = toDate(e.start);
          const at = start.getTime() - a.before * 1000;
          const wait = at - Date.now();
          const key = `${e.id}|${e.occurrence}|${a.before}`;
          if (wait < -60000 || wait > 86400000 || fired.has(key)) continue;
          timers.push(
            window.setTimeout(
              () => {
                fired.add(key);
                const body = e.allDay ? mediumDay(start) : range(start, toDate(e.end), { hour: "numeric", minute: "2-digit" });
                new Notification(e.title || t("calendar.event.untitled", "New event"), { body: e.location ? t("calendar.alert.body", "{when} · {where}", { when: body, where: e.location }) : body, tag: key, icon: "/calendar.svg" });
              },
              Math.max(0, wait),
            ),
          );
        }
      }
    };
    void plan();
    const id = setInterval(() => void plan(), 600000);
    return () => {
      clearInterval(id);
      timers.forEach(clearTimeout);
    };
  }, []);
}


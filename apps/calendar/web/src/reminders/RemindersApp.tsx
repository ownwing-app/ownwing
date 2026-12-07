// Reminders: the smart lists (Today, Scheduled, Flagged, Completed, All) as tiles, your lists, the
// family's and those shared with you; a list as rows with a round completion button, the title edited
// in place, a new one added at the bottom (Enter adds the next); the details beside it (a sheet on
// phones). Paths: /today … /all, /list/<owner>/<slug>, /lists (the phone's home), /settings, /search.
import { useEffect, useRef, useState, type CSSProperties } from "react";
import { DateField, Select, TimeField } from "../controls";
import { api, type Calendar, type Me, type Person, type Reminder, type Smart } from "../api";
import { useData } from "../data";
import { CalendarMenuItems, groupsOf } from "../calendar/Sidebar";
import { useCalendars } from "../calendar/events";
import { mediumDay, number, startOfDay, toDate, ymd } from "../format";
import { ArchiveCheck, Bell, Calendar as CalIcon, CaretRight, Checklist, Flag, Info, Inbox, Link, Plus, Repeat, Star, Sun, Trash, Users, X } from "../icons";
import { t } from "../i18n";
import { toggleSidebar } from "../look";
import { canEdit, listIcon, newCalendar } from "../manage";
import { fromRepeat, RepeatEditor, toRrule } from "../repeat";
import { link, navigate, useLocation } from "../router";
import { NotificationsPage, useNotifier, useUnread } from "../notifications";
import { appName, initials, MoreButton, PageHead, Shell, SideNav, type Place } from "../shell";
import { dialogOpen, setTitle } from "../ui";
import { SearchPage, SettingsPage } from "../pages";
import { create, dueLabel, dueValue, ordered, overdue, priorityMarks, remove, reorder, selected, setCompleted, todayYmd, update, useCounts, useReminders, type Source } from "./data";

const SMART: Smart[] = ["today", "scheduled", "flagged", "completed", "all"];
const smartInfo = (s: Smart) =>
  ({
    today: { label: t("reminders.smart.today", "Today"), icon: Sun, color: "#0a84ff" },
    scheduled: { label: t("reminders.smart.scheduled", "Scheduled"), icon: CalIcon, color: "#ff3b30" },
    flagged: { label: t("reminders.smart.flagged", "Flagged"), icon: Flag, color: "#ff9500" },
    completed: { label: t("reminders.smart.completed", "Completed"), icon: ArchiveCheck, color: "#8e8e93" },
    all: { label: t("reminders.smart.all", "All"), icon: Inbox, color: "#3a3a3c" },
  })[s];

const wide = () => matchMedia("(min-width: 768px)").matches;

export function RemindersApp({ me }: { me: Me }) {
  const path = useLocation();
  const route = path.split("?")[0];
  const { data: cals = [] } = useCalendars();
  const { data: counts } = useCounts();
  const lists = cals.filter((c) => c.kind === "reminders");
  const defaultList = lists.find((c) => c.role === "owner" && !c.family) ?? lists.find(canEdit);
  useKeys();

  const smartPlaces: Place[] = SMART.map((s) => ({ path: `/${s}`, label: smartInfo(s).label, icon: smartInfo(s).icon, count: s === "completed" ? undefined : counts?.[s], match: s === "today" ? (p) => p === "/today" || (p === "/" && wide()) : undefined }));
  useNotifier("reminders");
  const unread = useUnread();
  const notifPlace: Place = { path: "/notifications", label: t("calendar.notify.title", "Notifications"), icon: Bell, count: unread };
  const tabs: Place[] = [{ path: "/lists", label: t("reminders.place.lists", "Lists"), icon: Checklist, match: (p) => p === "/lists" || p.startsWith("/list/") || (p === "/" && !wide()) }, ...smartPlaces.slice(0, 3), smartPlaces[4]!];

  let page: React.ReactNode;
  const smart = SMART.find((s) => route === `/${s}`);
  if (smart) page = <ListPage key={smart} source={{ smart }} lists={lists} defaultList={defaultList} />;
  else if (route.startsWith("/list/")) {
    const id = decodeURIComponent(route.slice(6));
    page = <ListPage key={id} source={{ list: id }} lists={lists} defaultList={defaultList} />;
  } else if (route.startsWith("/reminder/")) page = <ReminderLink id={decodeURIComponent(route.slice(10))} />;
  else if (route === "/lists" || (route === "/" && !wide())) page = <ListsHome cals={cals} />;
  else if (route === "/notifications") page = <NotificationsPage app="reminders" />;
  else if (route === "/settings") page = <SettingsPage me={me} />;
  else if (route === "/search") page = <SearchPage />;
  else page = <ListPage key="today" source={{ smart: "today" }} lists={lists} defaultList={defaultList} />;

  useEffect(() => {
    if (route === "/settings") setTitle(t("calendar.title.settings", "Settings · {app}", { app: appName("reminders") }));
    else if (route === "/notifications") setTitle(t("calendar.title.notifications", "Notifications · {app}", { app: appName("reminders") }));
    else if (route === "/lists" || route === "/search") setTitle(appName("reminders"));
  }, [route]);

  return (
    <Shell
      me={me}
      app="reminders"
      primary={{ label: t("reminders.new", "New reminder"), run: () => dispatchEvent(new Event("rem:add")) }}
      tabs={tabs}
      search={t("reminders.search.placeholder", "Search your reminders")}
      shortcuts={[
        [["N"], t("reminders.keys.new", "New reminder")],
        [["G", "T"], t("reminders.keys.today", "Today")],
        [["G", "S"], t("reminders.keys.scheduled", "Scheduled")],
        [["G", "F"], t("reminders.keys.flagged", "Flagged")],
        [["G", "A"], t("reminders.keys.all", "All")],
        [["/"], t("calendar.keys.search", "Search")],
        [["⌘", "\\"], t("calendar.keys.sidebar", "Show or hide the sidebar")],
        [["?"], t("calendar.keys.help", "Keyboard shortcuts")],
      ]}
      side={(shown) =>
        shown ? (
          <div className="side-extras">
            <SmartTiles />
            <SideNav places={[notifPlace]} label={t("calendar.shell.places", "Places")} shown />
            <ListGroups cals={cals} />
          </div>
        ) : (
          <SideNav places={[...smartPlaces, notifPlace]} label={t("reminders.smart.label", "Smart lists")} shown={false} />
        )
      }
    >
      {page}
      <DetailsPane lists={lists} me={me} />
    </Shell>
  );
}

function SmartTiles() {
  const { data: counts } = useCounts();
  const path = useLocation().split("?")[0];
  return (
    <nav className="smart-tiles" aria-label={t("reminders.smart.label", "Smart lists")}>
      {SMART.map((s) => {
        const info = smartInfo(s);
        const on = path === `/${s}` || (s === "today" && path === "/" && wide());
        return (
          <a key={s} href={`/${s}`} className="smart-tile panel" data-active={on || undefined} onClick={(e) => link(e, `/${s}`)} style={{ "--c": info.color } as CSSProperties} aria-current={on ? "page" : undefined}>
            <span className="smart-icon">
              <info.icon size={17} weight="fill" />
            </span>
            <span className="smart-count figures">{s === "completed" ? "" : number(counts?.[s] ?? 0)}</span>
            <span className="smart-label">{info.label}</span>
          </a>
        );
      })}
    </nav>
  );
}

function ListGroups({ cals }: { cals: Calendar[] }) {
  const { data: counts } = useCounts();
  const path = useLocation().split("?")[0];
  return (
    <div className="rem-groups">
      {groupsOf(cals, "reminders").map((g) =>
        g.list.length === 0 && g.id !== "mine" ? null : (
          <section key={g.id} className="cal-group">
            <div className="cal-group-head">
              <h3>{g.title}</h3>
            </div>
            <ul className="list-rows panel">
              {g.list.map((c) => {
                const I = listIcon(c.icon);
                const href = `/list/${c.id}`;
                return (
                  <li key={c.id}>
                    <a href={href} className="list-row" data-active={path === href || undefined} onClick={(e) => link(e, href)}>
                      <span className="list-icon" style={{ background: c.color }}>
                        <I size={15} />
                      </span>
                      <span className="list-name">{c.name}</span>
                      <span className="list-count figures">{number(counts?.lists[c.id] ?? c.count)}</span>
                    </a>
                  </li>
                );
              })}
            </ul>
          </section>
        ),
      )}
      <button type="button" className="add-list" onClick={() => newCalendar("reminders")}>
        <Plus size={16} /> {t("reminders.manage.new", "New list")}
      </button>
    </div>
  );
}

/** The phone's home: the tiles and the lists. */
function ListsHome({ cals }: { cals: Calendar[] }) {
  return (
    <div className="page lists-home">
      <SmartTiles />
      <ListGroups cals={cals} />
    </div>
  );
}

/** /reminder/<owner>/<slug>/<name> (search results): its list, with its details open. */
function ReminderLink({ id }: { id: string }) {
  const list = id.split("/").slice(0, -1).join("/");
  const { data } = useReminders({ list });
  useEffect(() => {
    const r = data?.find((x) => x.id === id);
    if (!data) return;
    navigate(`/list/${list}`, { replace: true });
    if (r) selected.set(r);
  }, [data, id, list]);
  return <div className="page" />;
}

// ---------- a list, or a smart list ----------

function ListPage({ source, lists, defaultList }: { source: Source; lists: Calendar[]; defaultList?: Calendar }) {
  const { data, error } = useReminders(source);
  const [showDone, setShowDone] = useState("smart" in source && source.smart === "completed");
  const [linger, setLinger] = useState<Set<string>>(new Set());
  const list = "list" in source ? lists.find((c) => c.id === source.list) : undefined;
  const smart = "smart" in source ? source.smart : null;
  const info = smart ? smartInfo(smart) : null;
  const title = list?.name ?? info?.label ?? "";
  const color = list?.color ?? info?.color;
  useEffect(() => setTitle(t("calendar.title.page", "{what} · {app}", { what: title, app: appName("reminders") })), [title]);

  const all = data ?? [];
  const visible = all.filter((r) => showDone || !r.completed || linger.has(r.id));
  const doneCount = all.filter((r) => r.completed).length;
  const writable = list ? canEdit(list) : true;
  // where a reminder added here goes, and what it starts with
  const target = list && canEdit(list) ? list : defaultList;
  const defaults = smart === "today" ? { due: todayYmd(), allDay: true } : smart === "flagged" ? { flagged: true } : smart === "scheduled" ? { due: todayYmd(), allDay: true } : {};
  const canAdd = !!target && smart !== "completed" && writable;

  const toggle = (r: Reminder) => {
    if (!r.completed) {
      setLinger((s) => new Set(s).add(r.id));
      setTimeout(
        () =>
          setLinger((s) => {
            const n = new Set(s);
            n.delete(r.id);
            return n;
          }),
        1600,
      );
    }
    void setCompleted(r, !r.completed);
  };

  // drag to reorder: the whole reminder with its subtasks moves; Alt+arrows on the handle do the same
  const reorderable = !!list && writable && !smart;
  const [drag, setDrag] = useState<{ id: string; over: string; after: boolean } | null>(null);
  const blocksOf = (items: Reminder[]) => {
    const out: Reminder[][] = [];
    for (const { r, depth } of ordered(items)) {
      if (depth === 0) out.push([r]);
      else out[out.length - 1].push(r);
    }
    return out;
  };
  const moveBlock = (items: Reminder[], id: string, to: number | { id: string; after: boolean }) => {
    const blocks = blocksOf(items);
    const from = blocks.findIndex((b) => b[0].id === id);
    if (from < 0) return;
    const [b] = blocks.splice(from, 1);
    const at = typeof to === "number" ? to : blocks.findIndex((x) => x[0].id === to.id) + (to.after ? 1 : 0);
    if (at < 0 || at > blocks.length) return;
    blocks.splice(at, 0, b);
    if (at !== from) void reorder(blocks.flat().map((r) => r.id));
  };
  const step = (items: Reminder[], id: string, dir: -1 | 1) => {
    const i = blocksOf(items).findIndex((b) => b[0].id === id);
    if (i < 0 || i + dir < 0 || i + dir >= blocksOf(items).length) return;
    moveBlock(items, id, i + dir);
    requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-grip="${CSS.escape(id)}"]`)?.focus());
  };

  // smart lists are grouped: by list, or (Scheduled) by day
  const groups: { key: string; title: string; color?: string; items: Reminder[] }[] = [];
  if (!smart) groups.push({ key: "all", title: "", items: visible });
  else if (smart === "scheduled") {
    const byDay = new Map<string, Reminder[]>();
    for (const r of [...visible].sort((a, b) => (a.due ?? "").localeCompare(b.due ?? ""))) {
      const k = r.due ? ymd(startOfDay(toDate(r.due))) : "";
      byDay.set(k, [...(byDay.get(k) ?? []), r]);
    }
    for (const [k, items] of byDay) groups.push({ key: k, title: k ? mediumDay(toDate(k)) : "", items });
  } else {
    for (const l of lists) {
      const items = visible.filter((r) => r.list === l.id);
      if (items.length) groups.push({ key: l.id, title: l.name, color: l.color, items });
    }
    const known = new Set(lists.map((l) => l.id));
    const rest = visible.filter((r) => !known.has(r.list));
    if (rest.length) groups.push({ key: "rest", title: "", items: rest });
  }

  return (
    <div className="page rem-page" style={{ "--c": color } as CSSProperties}>
      <PageHead
        title={title}
        sub={t("reminders.list.open_count", "{n, plural, =0 {Nothing to do} one {# reminder} other {# reminders}}", { n: all.filter((r) => !r.completed).length })}
        tools={
          <>
            {smart !== "completed" && doneCount > 0 && (
              <button type="button" className="tool-pill pill panel" onClick={() => setShowDone(!showDone)} aria-pressed={showDone}>
                {showDone ? t("reminders.list.hide_completed", "Hide completed") : t("reminders.list.show_completed", "Show completed ({n})", { n: doneCount })}
              </button>
            )}
            {list && (
              <MoreButton>
                <CalendarMenuItems c={list} />
              </MoreButton>
            )}
          </>
        }
      />
      {error && <p className="muted">{error.message}</p>}
      {!data && !error && <div className="skeleton-list">{[0, 1, 2].map((i) => <div key={i} className="sk-row"><div className="sk-glyph" style={{ borderRadius: "50%", width: 22, height: 22 }} /><div className="sk-line" style={{ width: `${40 + i * 12}%` }} /></div>)}</div>}
      {data && (
        <div className="rem-groups-page">
          {groups.map((g) => (
            <section key={g.key} className="rem-section">
              {g.title && (
                <h2 className="rem-section-title" style={g.color ? { color: g.color } : undefined}>
                  {g.title}
                </h2>
              )}
              <ul className="rem-list">
                {ordered(g.items).map(({ r, depth }) => (
                  <Row
                    key={r.id}
                    r={r}
                    depth={depth}
                    grip={
                      reorderable && depth === 0
                        ? {
                            mark: drag?.over === r.id && drag.id !== r.id ? (drag.after ? "after" : "before") : undefined,
                            dragging: drag?.id === r.id,
                            start: () => setDrag({ id: r.id, over: r.id, after: false }),
                            end: () => setDrag(null),
                            over: (after) => setDrag((d) => (d && (d.over !== r.id || d.after !== after) ? { ...d, over: r.id, after } : d)),
                            drop: () => {
                              if (drag && drag.id !== r.id) moveBlock(g.items, drag.id, { id: r.id, after: drag.after });
                              setDrag(null);
                            },
                            key: (dir) => step(g.items, r.id, dir),
                          }
                        : undefined
                    }
                    color={lists.find((l) => l.id === r.list)?.color ?? color ?? "#0a84ff"} onToggle={() => toggle(r)} readonly={!canEdit(lists.find((l) => l.id === r.list) ?? ({ readonly: false, role: "owner" } as Calendar))} />
                ))}
              </ul>
            </section>
          ))}
          {visible.length === 0 && !canAdd && (
            <div className="empty">
              <strong>{smart === "completed" ? t("reminders.empty.completed", "Nothing completed yet") : t("reminders.empty.title", "All done")}</strong>
            </div>
          )}
          {canAdd && target && <AddRow list={target} defaults={defaults} color={color ?? target.color} />}
        </div>
      )}
    </div>
  );
}

/** What a list's row needs to be dragged (or moved with the arrow keys) and dropped on. */
type Grip = { mark?: "before" | "after"; dragging: boolean; start: () => void; end: () => void; over: (after: boolean) => void; drop: () => void; key: (dir: -1 | 1) => void };

function Row({ r, depth, color, onToggle, readonly, grip }: { r: Reminder; depth: number; color: string; onToggle: () => void; readonly: boolean; grip?: Grip }) {
  const [title, setTitleText] = useState(r.title);
  const [seen, setSeen] = useState(r.title);
  if (seen !== r.title) {
    setSeen(r.title);
    setTitleText(r.title);
  }
  const sel = selected.use();
  const commit = () => {
    const v = title.trim();
    if (!v) return setTitleText(r.title);
    if (v !== r.title) void update(r, { title: v });
  };
  return (
    <li
      className="rem"
      data-done={r.completed || undefined}
      data-depth={depth || undefined}
      data-selected={sel?.id === r.id || undefined}
      data-drop={grip?.mark}
      data-dragging={grip?.dragging || undefined}
      style={{ "--c": color } as CSSProperties}
      onDragOver={
        grip
          ? (e) => {
              e.preventDefault();
              const b = e.currentTarget.getBoundingClientRect();
              grip.over(e.clientY > b.top + b.height / 2);
            }
          : undefined
      }
      onDrop={grip ? (e) => (e.preventDefault(), grip.drop()) : undefined}
    >
      {grip && (
        <button
          type="button"
          className="rem-grip"
          data-grip={r.id}
          draggable
          aria-label={t("reminders.row.reorder", "Move “{title}”: drag it, or press Alt and the up or down arrow", { title: r.title })}
          onDragStart={(e) => {
            const li = e.currentTarget.closest("li");
            if (li) e.dataTransfer.setDragImage(li, 16, 16);
            e.dataTransfer.effectAllowed = "move";
            e.dataTransfer.setData("text/plain", r.title);
            grip.start();
          }}
          onDragEnd={grip.end}
          onKeyDown={(e) => {
            if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
              e.preventDefault();
              grip.key(e.key === "ArrowUp" ? -1 : 1);
            }
          }}
        />
      )}
      <button type="button" className="rem-check" aria-pressed={r.completed} onClick={onToggle} disabled={readonly} aria-label={r.completed ? t("reminders.row.uncomplete", "Mark “{title}” as not done", { title: r.title }) : t("reminders.row.complete", "Complete “{title}”", { title: r.title })} />
      <div className="rem-main">
        <input
          className="rem-title"
          value={title}
          readOnly={readonly}
          onChange={(e) => setTitleText(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") (e.target as HTMLInputElement).blur();
            if (e.key === "Escape") {
              setTitleText(r.title);
              (e.target as HTMLInputElement).blur();
            }
          }}
          aria-label={t("reminders.row.title", "Title")}
        />
        {(r.notes || r.due || r.rrule || r.url) && (
          <div className="rem-meta">
            {r.due && (
              <span className="rem-due figures" data-overdue={overdue(r) || undefined}>
                {dueLabel(r)}
              </span>
            )}
            {r.rrule && <Repeat size={13} aria-label={t("reminders.row.repeats", "Repeats")} />}
            {r.notes && <span className="rem-notes">{r.notes}</span>}
          </div>
        )}
      </div>
      {r.priority > 0 && <span className="rem-priority" aria-label={t("reminders.priority.label", "Priority")}>{priorityMarks(r.priority)}</span>}
      {r.flagged && <Flag size={15} weight="fill" className="rem-flag" aria-label={t("reminders.smart.flagged", "Flagged")} />}
      {r.assignee && (
        <span className="avatar tiny" title={r.assignee.name}>
          {initials(r.assignee)}
        </span>
      )}
      <button type="button" className="icon-btn small rem-info" onClick={() => selected.set(r)} aria-label={t("reminders.row.details", "Details of “{title}”", { title: r.title })}>
        <Info size={18} />
      </button>
    </li>
  );
}

function AddRow({ list, defaults, color }: { list: Calendar; defaults: Partial<Reminder>; color: string }) {
  const [title, setTitleText] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const f = () => {
      input.current?.scrollIntoView({ block: "center", behavior: "smooth" });
      input.current?.focus();
    };
    addEventListener("rem:add", f);
    return () => removeEventListener("rem:add", f);
  }, []);
  const add = async () => {
    const v = title.trim();
    if (!v) return;
    setTitleText("");
    await create({ list: list.id, title: v, ...(defaults as object) });
    input.current?.focus();
  };
  return (
    <div className="rem add" style={{ "--c": color } as CSSProperties}>
      <span className="rem-check ghost" aria-hidden>
        <Plus size={14} />
      </span>
      <input
        ref={input}
        className="rem-title"
        value={title}
        onChange={(e) => setTitleText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            void add();
          }
          if (e.key === "Escape") input.current?.blur();
        }}
        onBlur={() => void add()}
        placeholder={t("reminders.new", "New reminder")}
        aria-label={t("reminders.new", "New reminder")}
      />
    </div>
  );
}

// ---------- the details ----------

function DetailsPane({ lists, me }: { lists: Calendar[]; me: Me }) {
  const r = selected.use();
  useEffect(() => {
    const esc = (e: KeyboardEvent) => e.key === "Escape" && !dialogOpen() && !document.querySelector("[data-overlay-open]") && selected.set(null);
    addEventListener("keydown", esc);
    return () => removeEventListener("keydown", esc);
  }, []);
  if (!r) return null;
  return (
    <>
      <div className="details-scrim" onClick={() => selected.set(null)} />
      <aside className="details panel rem-details" aria-label={t("reminders.details.title", "Details")}>
        <div className="details-head">
          <strong>{t("reminders.details.title", "Details")}</strong>
          <button type="button" className="icon-btn" onClick={() => selected.set(null)} aria-label={t("calendar.shell.close", "Close")}>
            <X size={18} />
          </button>
        </div>
        <Details key={r.id} r={r} lists={lists} me={me} />
      </aside>
    </>
  );
}

function Details({ r, lists, me }: { r: Reminder; lists: Calendar[]; me: Me }) {
  const { data: people = [] } = useData<Person[]>("people", api.people);
  const [title, setTitleText] = useState(r.title);
  const [notes, setNotes] = useState(r.notes);
  const [url, setUrl] = useState(r.url);
  const [sub, setSub] = useState("");
  const list = lists.find((l) => l.id === r.list);
  const readonly = list ? !canEdit(list) : false;
  const due = r.due ? toDate(r.due) : null;
  const dueDay = due ? ymd(due) : "";
  const hasTime = !!r.due && r.due.length > 10 && !r.allDay;
  const dueTime = hasTime && due ? `${String(due.getHours()).padStart(2, "0")}:${String(due.getMinutes()).padStart(2, "0")}` : "";
  const writableLists = lists.filter(canEdit);
  return (
    <div className="details-body">
      <fieldset className="form-group" disabled={readonly}>
        <div className="form-row">
          <input className="row-input strong" value={title} onChange={(e) => setTitleText(e.target.value)} onBlur={() => title.trim() && title.trim() !== r.title && void update(r, { title: title.trim() })} aria-label={t("reminders.row.title", "Title")} />
        </div>
        <label className="form-row block">
          <textarea className="row-input notes" rows={2} value={notes} onChange={(e) => setNotes(e.target.value)} onBlur={() => notes !== r.notes && void update(r, { notes })} placeholder={t("reminders.details.notes", "Notes")} aria-label={t("reminders.details.notes", "Notes")} />
        </label>
        <label className="form-row">
          <span className="form-label">
            <Link size={18} /> {t("reminders.details.url", "Link")}
          </span>
          <input className="row-input" dir="ltr" type="url" value={url} onChange={(e) => setUrl(e.target.value)} onBlur={() => url !== r.url && void update(r, { url })} placeholder="https://" aria-label={t("reminders.details.url", "Link")} />
        </label>
      </fieldset>

      <fieldset className="form-group" disabled={readonly}>
        <label className="form-row">
          <span className="form-label">
            <CalIcon size={18} /> {t("reminders.details.date", "Date")}
          </span>
          <input type="checkbox" className="switch" checked={!!r.due} onChange={(e) => void update(r, { due: e.target.checked ? todayYmd() : null, allDay: true })} />
        </label>
        {r.due && (
          <div className="form-row">
            <span className="form-label indent">{t("reminders.details.due", "Due")}</span>
            <div className="form-inline">
              <DateField value={dueDay} label={t("reminders.details.date", "Date")} onChange={(v) => void update(r, { due: dueValue(v, hasTime ? dueTime : null), allDay: !hasTime })} />
              {hasTime && <TimeField value={dueTime} label={t("reminders.details.time", "Time")} onChange={(v) => void update(r, { due: dueValue(dueDay, v), allDay: false })} />}
            </div>
          </div>
        )}
        {r.due && (
          <label className="form-row">
            <span className="form-label indent">{t("reminders.details.time", "Time")}</span>
            <input type="checkbox" className="switch" checked={hasTime} onChange={(e) => void update(r, { due: dueValue(dueDay, e.target.checked ? "09:00" : null), allDay: !e.target.checked })} />
          </label>
        )}
        {r.due && <RepeatEditor icon={<Repeat size={18} />} value={fromRepeat(r.repeat, due ?? new Date())} start={due ?? new Date()} onChange={(s) => void update(r, { rrule: toRrule(s) }, { rrule: toRrule(s) })} />}
      </fieldset>

      <fieldset className="form-group" disabled={readonly}>
        <label className="form-row">
          <span className="form-label">
            <Flag size={18} /> {t("reminders.details.flag", "Flag")}
          </span>
          <input type="checkbox" className="switch" checked={r.flagged} onChange={(e) => void update(r, { flagged: e.target.checked })} />
        </label>
        <div className="form-row">
          <span className="form-label">
            <Star size={18} /> {t("reminders.priority.label", "Priority")}
          </span>
          <Select
            value={r.priority}
            label={t("reminders.priority.label", "Priority")}
            onChange={(priority) => void update(r, { priority })}
            options={[
              { value: 0, label: t("reminders.priority.none", "None") },
              { value: 9, label: t("reminders.priority.low", "Low") },
              { value: 5, label: t("reminders.priority.medium", "Medium") },
              { value: 1, label: t("reminders.priority.high", "High") },
            ]}
          />
        </div>
        <div className="form-row">
          <span className="form-label">
            <Users size={18} /> {t("reminders.details.assignee", "Assigned to")}
          </span>
          <Select
            value={r.assignee?.sub ?? ""}
            label={t("reminders.details.assignee", "Assigned to")}
            onChange={(sub) => {
              const p = people.find((x) => x.sub === sub);
              void update(r, { assignee: p?.sub ?? null }, { assignee: p ? { sub: p.sub, name: p.name } : null });
            }}
            options={[{ value: "", label: t("reminders.details.nobody", "Nobody") }, ...people.map((p) => ({ value: p.sub, label: p.sub === me.person.sub ? t("reminders.details.me", "Me ({name})", { name: p.name }) : p.name }))]}
          />
        </div>
        <div className="form-row">
          <span className="form-label">
            <Checklist size={18} /> {t("reminders.details.list", "List")}
          </span>
          <Select value={r.list} label={t("reminders.details.list", "List")} onChange={(list) => void update(r, { list }).then(() => selected.set(null))} options={writableLists.map((l) => ({ value: l.id, label: l.name }))} />
        </div>
      </fieldset>

      {!r.parent && !readonly && (
        <fieldset className="form-group">
          <div className="form-row">
            <span className="form-label">
              <Plus size={18} />
            </span>
            <input
              className="row-input start"
              value={sub}
              onChange={(e) => setSub(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && sub.trim()) {
                  e.preventDefault();
                  void create({ list: r.list, title: sub.trim(), parent: r.uid });
                  setSub("");
                }
              }}
              placeholder={t("reminders.details.add_subtask", "Add a subtask")}
              aria-label={t("reminders.details.add_subtask", "Add a subtask")}
            />
          </div>
        </fieldset>
      )}

      {!readonly && (
        <button type="button" className="btn pill danger-soft wide" onClick={() => void remove(r)}>
          <Trash size={16} /> {t("reminders.details.delete", "Delete reminder")}
        </button>
      )}
      <p className="details-foot muted">
        <CaretRight size={12} className="flip" /> {list?.name}
      </p>
    </div>
  );
}

function useKeys() {
  useEffect(() => {
    let g = 0;
    const on = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (el && (el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName))) return;
      if (dialogOpen() || document.querySelector("[data-overlay-open]")) return;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key === "\\" && wide()) {
        e.preventDefault();
        toggleSidebar();
        return;
      }
      if (mod || e.altKey) return;
      if (Date.now() - g < 900) {
        g = 0;
        const to = { t: "/today", s: "/scheduled", f: "/flagged", a: "/all", c: "/completed" }[e.key.toLowerCase()];
        if (to) {
          e.preventDefault();
          navigate(to);
        }
        return;
      }
      switch (e.key) {
        case "g":
          g = Date.now();
          return;
        case "n":
          e.preventDefault();
          dispatchEvent(new Event("rem:add"));
          return;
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

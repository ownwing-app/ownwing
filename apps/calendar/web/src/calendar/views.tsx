// Calendar's views: the time grid (a day or a week: drag on empty space to create, drag an event to
// move it, drag its bottom edge to change its end), the month (drag a chip to another day), the year,
// the list of what's coming, and the small month in the sidebar.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type PointerEvent as RPointerEvent } from "react";
import type { CalEvent, Reminder } from "../api";
import { api } from "../api";
import { useData } from "../data";
import {
  addDays,
  addMonths,
  dayNum,
  hourLabel,
  hm,
  isToday,
  iso,
  longDay,
  minutesOf,
  monthLong,
  sameDay,
  startOfDay,
  startOfMonth,
  startOfWeek,
  time,
  timeRange,
  toDate,
  weekdayNarrow,
  weekdayShort,
  ymd,
} from "../format";
import { rtl, t } from "../i18n";
import { Empty } from "../ui";
import { navigate } from "../router";
import { editing, evEnd, evStart, keyOf, layoutDay, newEvent, newEventOn, onDay, openEvent, reschedule, same } from "./events";

export type View = "day" | "week" | "month" | "year" | "list";
export const VIEWS: View[] = ["day", "week", "month", "year", "list"];
export const goTo = (view: View, d: Date) => navigate(`/${view}/${ymd(d)}`);

const HOUR = 58;
const SNAP = 15;
const snap = (min: number) => Math.round(min / SNAP) * SNAP;
const clamp = (n: number, a: number, b: number) => Math.max(a, Math.min(b, n));

function useNow(every = 60000) {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = setInterval(() => setNow(new Date()), every);
    return () => clearInterval(id);
  }, [every]);
  return now;
}

const styleFor = (color: string) => ({ "--c": color }) as CSSProperties;

// ---------- an event dragged between days (month, all-day row) ----------

const DRAG_TYPE = "application/x-ownwing-event";
function dragProps(e: CalEvent) {
  if (e.readonly) return {};
  return {
    draggable: true,
    onDragStart: (ev: React.DragEvent) => {
      ev.dataTransfer.setData(DRAG_TYPE, keyOf(e));
      ev.dataTransfer.effectAllowed = "move";
    },
  };
}
function dropProps(day: Date, events: CalEvent[], setOver: (k: string | null) => void) {
  const k = ymd(day);
  return {
    onDragOver: (ev: React.DragEvent) => {
      if (!ev.dataTransfer.types.includes(DRAG_TYPE)) return;
      ev.preventDefault();
      setOver(k);
    },
    onDragLeave: () => setOver(null),
    onDrop: (ev: React.DragEvent) => {
      setOver(null);
      const key = ev.dataTransfer.getData(DRAG_TYPE);
      const e = events.find((x) => keyOf(x) === key);
      if (!e) return;
      ev.preventDefault();
      const s = evStart(e);
      const days = Math.round((startOfDay(day).getTime() - startOfDay(s).getTime()) / 86400000);
      if (!days) return;
      if (e.allDay) void reschedule(e, ymd(addDays(evStart(e), days)), ymd(addDays(evEnd(e), days)));
      else void reschedule(e, iso(addDays(evStart(e), days)), iso(addDays(evEnd(e), days)));
    },
  };
}

function Chip({ e, color, showTime = true }: { e: CalEvent; color: string; showTime?: boolean }) {
  return (
    <button
      type="button"
      className="chip-ev"
      style={styleFor(color)}
      onClick={(ev) => {
        ev.stopPropagation();
        openEvent(e);
      }}
      onDoubleClick={(ev) => ev.stopPropagation()}
      {...dragProps(e)}
      data-declined={e.myStatus === "declined" || undefined}
    >
      {!e.allDay && showTime && <span className="chip-time figures">{time(evStart(e))}</span>}
      <span className="chip-title">{e.title || t("calendar.event.untitled", "New event")}</span>
    </button>
  );
}

// ---------- the time grid: a day or a week ----------

type Drag =
  | { kind: "create"; day: number; a: number; b: number; moved: boolean }
  | { kind: "move" | "resize"; e: CalEvent; day0: number; min0: number; dDays: number; dMin: number; moved: boolean };

export function TimeGrid({ days, events, colorOf, reminders }: { days: Date[]; events: CalEvent[]; colorOf: (e: CalEvent) => string; reminders?: Reminder[] }) {
  const now = useNow();
  const open = editing.use();
  const opened = open && "event" in open ? keyOf(open.event) : null;
  const scroll = useRef<HTMLDivElement>(null);
  const cols = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [over, setOver] = useState<string | null>(null);
  // open at a quarter to eight (or an hour before now, when today shows)
  useLayoutEffect(() => {
    const el = scroll.current;
    if (!el) return;
    const at = days.some(isToday) ? Math.max(0, minutesOf(new Date()) - 90) : 7.5 * 60;
    el.scrollTop = (at / 60) * HOUR;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ymd(days[0]), days.length]);

  const point = (ev: { clientX: number; clientY: number }) => {
    const r = cols.current!.getBoundingClientRect();
    const w = r.width / days.length;
    let i = Math.floor((ev.clientX - r.left) / w);
    if (rtl()) i = days.length - 1 - i;
    return { day: clamp(i, 0, days.length - 1), min: clamp(((ev.clientY - r.top) / HOUR) * 60, 0, 24 * 60) };
  };

  const down = (ev: RPointerEvent<HTMLDivElement>) => {
    if (ev.button !== 0) return;
    const target = ev.target as HTMLElement;
    const block = target.closest<HTMLElement>("[data-key]");
    const p = point(ev);
    if (block) {
      const e = events.find((x) => keyOf(x) === block.dataset.key);
      if (!e) return;
      const resize = !!target.closest("[data-resize]");
      setDrag({ kind: resize ? "resize" : "move", e, day0: p.day, min0: p.min, dDays: 0, dMin: 0, moved: false });
    } else {
      const m = Math.floor(p.min / SNAP) * SNAP;
      setDrag({ kind: "create", day: p.day, a: m, b: m + SNAP, moved: false });
    }
    cols.current!.setPointerCapture(ev.pointerId);
    ev.preventDefault();
  };
  const move = (ev: RPointerEvent<HTMLDivElement>) => {
    if (!drag) return;
    const p = point(ev);
    if (drag.kind === "create") {
      const m = snap(p.min);
      const b = m <= drag.a ? drag.a + SNAP : m;
      if (b !== drag.b) setDrag({ ...drag, b, moved: true });
      return;
    }
    const dMin = snap(p.min - drag.min0);
    const dDays = drag.kind === "move" ? p.day - drag.day0 : 0;
    if (dMin !== drag.dMin || dDays !== drag.dDays) setDrag({ ...drag, dMin, dDays, moved: true });
  };
  const up = () => {
    const d = drag;
    setDrag(null);
    if (!d) return;
    if (d.kind === "create") {
      const day = days[d.day];
      const at = (m: number) => new Date(day.getFullYear(), day.getMonth(), day.getDate(), 0, m);
      if (d.moved) newEvent(at(Math.min(d.a, d.b)), at(Math.max(d.a, d.b)));
      else newEvent(at(d.a), at(d.a + 60));
      return;
    }
    if (!d.moved) {
      openEvent(d.e);
      return;
    }
    const { start, end } = moved(d);
    if (start.getTime() === evStart(d.e).getTime() && end.getTime() === evEnd(d.e).getTime()) return;
    void reschedule(d.e, iso(start), iso(end));
  };

  /** Where a dragged event is now. */
  const moved = (d: Extract<Drag, { e: CalEvent }>) => {
    const s = evStart(d.e);
    const e = evEnd(d.e);
    if (d.kind === "move") {
      const start = new Date(addDays(s, d.dDays).getTime() + d.dMin * 60000);
      return { start, end: new Date(start.getTime() + (e.getTime() - s.getTime())) };
    }
    const end = new Date(Math.max(s.getTime() + SNAP * 60000, e.getTime() + d.dMin * 60000));
    return { start: s, end };
  };

  const shown = events.map((x) => {
    if (drag && drag.kind !== "create" && drag.moved && same(x, drag.e)) {
      const m = moved(drag);
      return { ...x, start: iso(m.start), end: iso(m.end), _dragging: true };
    }
    return x;
  });
  const timed = shown.filter((e) => !e.allDay);
  const allDay = shown.filter((e) => e.allDay);
  const hours = Array.from({ length: 24 }, (_, h) => h);

  return (
    <div className="tg" style={{ "--days": days.length } as CSSProperties}>
      <div className="tg-head">
        <div />
        {days.map((d) => (
          <button key={ymd(d)} type="button" className="tg-day" data-today={isToday(d) || undefined} onClick={() => goTo("day", d)}>
            <span>{weekdayShort(d)}</span>
            <span className="tg-dn figures">{dayNum(d)}</span>
          </button>
        ))}
      </div>
      <div className="tg-allday">
        <div className="tg-ad-label">{t("calendar.grid.all_day", "all-day")}</div>
        {days.map((d) => (
          <div
            key={ymd(d)}
            className="tg-ad-cell"
            data-over={over === ymd(d) || undefined}
            onClick={() => newEvent(startOfDay(d), addDays(startOfDay(d), 1), true)}
            {...dropProps(d, events, setOver)}
          >
            {allDay
              .filter((e) => onDay(e, d))
              .map((e) => (
                <Chip key={keyOf(e)} e={e} color={colorOf(e)} />
              ))}
            {reminders && isToday(d) && reminders.length > 0 && (
              <a
                className="tg-reminders"
                href="#reminders"
                onClick={(ev) => {
                  ev.stopPropagation();
                }}
              >
                {t("calendar.grid.reminders_today", "{n, plural, one {# reminder today} other {# reminders today}}", { n: reminders.length })}
              </a>
            )}
          </div>
        ))}
      </div>
      <div className="tg-scroll" ref={scroll}>
        <div className="tg-body" style={{ height: 24 * HOUR }}>
          <div className="tg-hours" aria-hidden>
            {hours.map((h) => (
              <span key={h} className="tg-hour figures" style={{ top: h * HOUR }}>
                {h > 0 ? hourLabel(new Date(2000, 0, 1, h)) : ""}
              </span>
            ))}
          </div>
          <div className="tg-cols" ref={cols} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={() => setDrag(null)}>
            {days.map((d, i) => {
              const dayStart = startOfDay(d).getTime();
              const placed = layoutDay(timed.filter((e) => onDay(e, d)));
              return (
                <div key={ymd(d)} className="tg-col" data-today={isToday(d) || undefined}>
                  {placed.map(({ e, col, cols: n }) => {
                    const s = Math.max(evStart(e).getTime(), dayStart);
                    const end = Math.min(evEnd(e).getTime(), dayStart + 86400000);
                    const top = ((s - dayStart) / 3600000) * HOUR;
                    const h = Math.max(((end - s) / 3600000) * HOUR, 18);
                    const short = h < 40;
                    return (
                      <div
                        key={keyOf(e)}
                        data-key={keyOf(e)}
                        className="ev"
                        role="button"
                        tabIndex={0}
                        aria-label={t("calendar.grid.event_label", "{title}, {time}", { title: e.title || t("calendar.event.untitled", "New event"), time: timeRange(evStart(e), evEnd(e)) })}
                        onKeyDown={(k) => k.key === "Enter" && openEvent(e)}
                        data-dragging={(e as { _dragging?: boolean })._dragging || undefined}
                        data-readonly={e.readonly || undefined}
                        data-declined={e.myStatus === "declined" || undefined}
                        data-short={short || undefined}
                        data-now={(!e.allDay && evStart(e) <= now && now < evEnd(e)) || keyOf(e) === opened || undefined}
                        style={{ ...styleFor(colorOf(e)), top, height: h - 2, insetInlineStart: `calc(${(col / n) * 100}% + 1px)`, width: `calc(${100 / n}% - 3px)` }}
                      >
                        <span className="ev-title">{e.title || t("calendar.event.untitled", "New event")}</span>
                        <span className="ev-time figures">{short ? time(evStart(e)) : timeRange(evStart(e), evEnd(e))}</span>
                        {!short && e.location && <span className="ev-loc">{e.location}</span>}
                        {!e.readonly && <span className="ev-resize" data-resize aria-hidden />}
                      </div>
                    );
                  })}
                  {drag?.kind === "create" && drag.day === i && (
                    <div className="ev draft" style={{ top: (Math.min(drag.a, drag.b) / 60) * HOUR, height: (Math.abs(drag.b - drag.a) / 60) * HOUR - 2, insetInlineStart: 1, width: "calc(100% - 3px)" }}>
                      <span className="ev-title">{t("calendar.event.untitled", "New event")}</span>
                      <span className="ev-time figures">{timeRange(new Date(dayStart + Math.min(drag.a, drag.b) * 60000), new Date(dayStart + Math.max(drag.a, drag.b) * 60000))}</span>
                    </div>
                  )}
                  {isToday(d) && <div className="now-line" style={{ top: (minutesOf(now) / 60) * HOUR }} aria-hidden />}
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}

/** Today's reminders beside the day view (GET /api/reminders?smart=today). */
export function useTodayReminders(on: boolean) {
  return useData<Reminder[]>(on ? "reminders:smart:today" : null, () => api.reminders({ smart: "today" })).data ?? [];
}

export function RemindersPanel({ reminders }: { reminders: Reminder[] }) {
  if (!reminders.length) return null;
  return (
    <aside className="day-reminders panel" id="reminders">
      <h2>{t("calendar.day.reminders", "Today's reminders")}</h2>
      <ul>
        {reminders.map((r) => (
          <li key={r.id}>
            <span className="rem-ring" aria-hidden />
            <span className="rem-title">{r.title}</span>
            {r.due && !r.allDay && <span className="muted figures">{time(toDate(r.due))}</span>}
          </li>
        ))}
      </ul>
    </aside>
  );
}

// ---------- the month ----------

export function MonthView({ date, events, colorOf, phone }: { date: Date; events: CalEvent[]; colorOf: (e: CalEvent) => string; phone: boolean }) {
  const first = startOfWeek(startOfMonth(date));
  const days = Array.from({ length: 42 }, (_, i) => addDays(first, i));
  const [over, setOver] = useState<string | null>(null);
  const sorted = [...events].sort((a, b) => Number(b.allDay) - Number(a.allDay) || evStart(a).getTime() - evStart(b).getTime());
  // phones show dots and, under the grid, the chosen day's events; a day picks it, the day view is one tab away
  const pick = (d: Date) => goTo(phone ? "month" : "day", d);
  const chosen = sorted.filter((e) => onDay(e, date));
  return (
    <>
      <div className="month">
        <div className="month-head">
          {days.slice(0, 7).map((d) => (
            <span key={d.getDay()}>{phone ? weekdayNarrow(d) : weekdayShort(d)}</span>
          ))}
        </div>
        <div className="month-grid">
          {days.map((d) => {
            const list = sorted.filter((e) => onDay(e, d));
            const extra = list.length - 3;
            return (
              <div
                key={ymd(d)}
                className="month-cell"
                data-out={d.getMonth() !== date.getMonth() || undefined}
                data-today={isToday(d) || undefined}
                data-selected={(phone && sameDay(d, date)) || undefined}
                data-over={over === ymd(d) || undefined}
                onDoubleClick={() => newEventOn(d)}
                {...dropProps(d, events, setOver)}
              >
                <button type="button" className="month-dn figures" onClick={() => pick(d)} aria-label={longDay(d)}>
                  {dayNum(d)}
                </button>
                {phone ? (
                  list.length > 0 && <span className="month-dot" aria-hidden />
                ) : (
                  <>
                    {list.slice(0, extra > 0 ? 2 : 3).map((e) => (
                      <Chip key={keyOf(e)} e={e} color={colorOf(e)} />
                    ))}
                    {extra > 0 && (
                      <button type="button" className="month-more" onClick={() => goTo("day", d)}>
                        {t("calendar.month.more", "{n} more", { n: extra + 1 })}
                      </button>
                    )}
                  </>
                )}
              </div>
            );
          })}
        </div>
      </div>
      {phone && chosen.length > 0 && <AgendaDay day={date} list={chosen} colorOf={colorOf} />}
    </>
  );
}

// ---------- the year ----------

export function YearView({ date, events }: { date: Date; events: CalEvent[] }) {
  const busy = new Set<string>();
  for (const e of events) {
    let d = startOfDay(evStart(e));
    const end = evEnd(e);
    for (let i = 0; i < 366 && d < end; i++, d = addDays(d, 1)) busy.add(ymd(d));
    if (!e.allDay && evStart(e).getTime() === end.getTime()) busy.add(ymd(evStart(e)));
  }
  return (
    <div className="year">
      {Array.from({ length: 12 }, (_, m) => new Date(date.getFullYear(), m, 1)).map((m) => (
        <section key={m.getMonth()} className="year-month">
          <button type="button" className="year-title" onClick={() => goTo("month", m)} data-now={sameDay(startOfMonth(new Date()), m) || undefined}>
            {monthLong(m)}
          </button>
          <MiniGrid month={m} onPick={(d) => goTo("day", d)} marks={busy} />
        </section>
      ))}
    </div>
  );
}

/** A month as a small grid of day numbers (the sidebar's month, the year). */
export function MiniGrid({ month, selected, onPick, marks }: { month: Date; selected?: Date; onPick: (d: Date) => void; marks?: Set<string> }) {
  const first = startOfWeek(startOfMonth(month));
  const days = Array.from({ length: 42 }, (_, i) => addDays(first, i));
  return (
    <div className="mini-grid">
      {days.slice(0, 7).map((d) => (
        <span key={`h${d.getDay()}`} className="mini-wd" aria-hidden>
          {weekdayNarrow(d)}
        </span>
      ))}
      {days.map((d) => (
        <button
          type="button"
          key={ymd(d)}
          className="mini-day figures"
          data-out={d.getMonth() !== month.getMonth() || undefined}
          data-today={isToday(d) || undefined}
          data-selected={(selected && sameDay(d, selected)) || undefined}
          data-mark={marks?.has(ymd(d)) || undefined}
          onClick={() => onPick(d)}
          aria-label={longDay(d)}
        >
          {dayNum(d)}
        </button>
      ))}
    </div>
  );
}

// ---------- the list of what's coming ----------

export function ListView({ from, events, colorOf }: { from: Date; events: CalEvent[]; colorOf: (e: CalEvent) => string }) {
  const days: { day: Date; list: CalEvent[] }[] = [];
  for (let i = 0; i < 60; i++) {
    const day = addDays(from, i);
    const list = events.filter((e) => onDay(e, day)).sort((a, b) => Number(b.allDay) - Number(a.allDay) || evStart(a).getTime() - evStart(b).getTime());
    if (list.length) days.push({ day, list });
  }
  if (!days.length) return <Empty bird="free-day" title={t("calendar.list.empty", "Nothing coming up")} text={t("calendar.list.empty_text", "No events in the next 60 days.")} />;
  return (
    <div className="agenda">
      {days.map(({ day, list }) => (
        <AgendaDay key={ymd(day)} day={day} list={list} colorOf={colorOf} />
      ))}
    </div>
  );
}

/** A day of events: the time, then the event as a soft block of its calendar's colour. */
function AgendaDay({ day, list, colorOf }: { day: Date; list: CalEvent[]; colorOf: (e: CalEvent) => string }) {
  const now = useNow();
  return (
    <section className="agenda-day">
      <h2 className="agenda-date">{longDay(day)}</h2>
      <ul>
        {list.map((e) => (
          <li key={keyOf(e)}>
            <button type="button" className="agenda-row" data-now={(!e.allDay && evStart(e) <= now && now < evEnd(e)) || undefined} onClick={() => openEvent(e)} style={styleFor(colorOf(e))}>
              <span className="agenda-time figures">{e.allDay ? t("calendar.grid.all_day", "all-day") : time(evStart(e))}</span>
              <span className="agenda-block">
                <span className="strong">{e.title || t("calendar.event.untitled", "New event")}</span>
                <span className="sub">{[!e.allDay && hm(evStart(e)) !== hm(evEnd(e)) ? timeRange(evStart(e), evEnd(e)) : null, e.location].filter(Boolean).join(", ")}</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The range a view asks the server for. */
export function rangeOf(view: View, d: Date): { from: Date; to: Date; days: Date[] } {
  switch (view) {
    case "day":
      return { from: startOfDay(d), to: addDays(startOfDay(d), 1), days: [startOfDay(d)] };
    case "week": {
      const s = startOfWeek(d);
      return { from: s, to: addDays(s, 7), days: Array.from({ length: 7 }, (_, i) => addDays(s, i)) };
    }
    case "month": {
      const s = startOfWeek(startOfMonth(d));
      return { from: s, to: addDays(s, 42), days: [] };
    }
    case "year":
      return { from: new Date(d.getFullYear(), 0, 1), to: new Date(d.getFullYear() + 1, 0, 1), days: [] };
    case "list":
      return { from: startOfDay(d), to: addDays(startOfDay(d), 60), days: [] };
  }
}

/** The previous or next stretch of a view. */
export function step(view: View, d: Date, by: number): Date {
  switch (view) {
    case "day":
      return addDays(d, by);
    case "week":
      return addDays(d, 7 * by);
    case "month":
      return addMonths(d, by);
    case "year":
      return new Date(d.getFullYear() + by, 0, 1);
    case "list":
      return addDays(d, 30 * by);
  }
}

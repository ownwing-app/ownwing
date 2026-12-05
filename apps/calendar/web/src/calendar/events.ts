// Calendar's data: the calendars, the events of a range (cached by range), what's visible, the
// layout of overlapping events in a day, and every change to an event (optimistic, with Undo, asking
// "This event / All events" for a repeating one).
import { api, type CalEvent, type Calendar, type EventPatch } from "../api";
import { mutate, useData } from "../data";
import { addDays, daysBetween, iso, startOfDay, toDate, ymd } from "../format";
import { t } from "../i18n";
import { store, askScope } from "../ui";
import { change, fail } from "../undo";

export const useCalendars = () => useData<Calendar[]>("calendars", api.calendars);

export const rangeKey = (from: Date, to: Date) => `events:${iso(from)}:${iso(to)}`;

/** The events overlapping [from, to), without those of hidden calendars. */
export function useEvents(from: Date, to: Date) {
  const { data: cals } = useCalendars();
  const { data, error } = useData<CalEvent[]>(rangeKey(from, to), () => api.events(iso(from), iso(to)));
  const hidden = new Set((cals ?? []).filter((c) => c.hidden).map((c) => c.id));
  const colors = new Map((cals ?? []).map((c) => [c.id, c.color]));
  return { events: (data ?? []).filter((e) => !hidden.has(e.calendar)), loading: !data && !error, colorOf: (e: CalEvent) => colors.get(e.calendar) ?? "#8e8e93" };
}

export const evStart = (e: CalEvent) => toDate(e.start);
export const evEnd = (e: CalEvent) => toDate(e.end);
/** The same occurrence (a repeating event's occurrences share one id). */
export const same = (a: CalEvent, b: CalEvent) => a.id === b.id && a.occurrence === b.occurrence;
/** A stable React key for one occurrence. */
export const keyOf = (e: CalEvent) => `${e.id}|${e.occurrence ?? ""}`;

/** Does the event touch this local day? */
export function onDay(e: CalEvent, day: Date) {
  const s = evStart(e);
  const end = evEnd(e);
  const d0 = startOfDay(day);
  const d1 = addDays(d0, 1);
  if (e.allDay) return s < d1 && end > d0;
  return s < d1 && (end > d0 || (end.getTime() === s.getTime() && s >= d0));
}

export interface Placed {
  e: CalEvent;
  col: number;
  cols: number;
}

/** Side by side when they overlap, Apple Calendar's way: each cluster of overlapping events shares the width. */
export function layoutDay(events: CalEvent[]): Placed[] {
  const sorted = [...events].sort((a, b) => evStart(a).getTime() - evStart(b).getTime() || evEnd(b).getTime() - evEnd(a).getTime());
  const out: Placed[] = [];
  let cluster: Placed[] = [];
  let colsEnd: number[] = [];
  let clusterEnd = -Infinity;
  const flush = () => {
    const n = colsEnd.length;
    cluster.forEach((p) => (p.cols = n));
    out.push(...cluster);
    cluster = [];
    colsEnd = [];
  };
  for (const e of sorted) {
    const s = evStart(e).getTime();
    const end = Math.max(evEnd(e).getTime(), s + 15 * 60000);
    if (s >= clusterEnd) {
      flush();
      clusterEnd = -Infinity;
    }
    let col = colsEnd.findIndex((x) => x <= s);
    if (col < 0) {
      col = colsEnd.length;
      colsEnd.push(end);
    } else colsEnd[col] = end;
    cluster.push({ e, col, cols: 0 });
    clusterEnd = Math.max(clusterEnd, end);
  }
  flush();
  return out;
}

// ---------- the editor: which event (or new one) is open ----------

export type Editing = { event: CalEvent } | { draft: { start: Date; end: Date; allDay: boolean; calendar?: string } } | null;
export const editing = store<Editing>(null);
export const openEvent = (event: CalEvent) => editing.set({ event });
export const newEvent = (start: Date, end: Date, allDay = false) => editing.set({ draft: { start, end, allDay } });

/** A new event at the next half hour today (or 9:00 on another day), an hour long. */
export function newEventOn(day: Date) {
  const now = new Date();
  let start: Date;
  if (ymd(day) === ymd(now)) {
    start = new Date(now);
    start.setMinutes(now.getMinutes() < 30 ? 30 : 60, 0, 0);
  } else start = new Date(day.getFullYear(), day.getMonth(), day.getDate(), 9);
  newEvent(start, new Date(start.getTime() + 3600000));
}

// ---------- changes ----------

const KEYS = ["events:", "invitations", "calendars"];

const localPatch = (e: CalEvent, p: Partial<CalEvent>) => mutate<CalEvent[]>("events:", (list) => list.map((x) => (same(x, e) ? { ...x, ...p } : x)));

/** The series' own start and end, shifted as this occurrence was. */
async function shiftSeries(e: CalEvent, start: string, end: string): Promise<{ start: string; end: string; etag: string }> {
  const series = await api.event(e.id);
  if (e.allDay) {
    const ds = daysBetween(evStart(e), toDate(start));
    const de = daysBetween(evEnd(e), toDate(end));
    return { start: ymd(addDays(toDate(series.start), ds)), end: ymd(addDays(toDate(series.end), de)), etag: series.etag };
  }
  const ds = toDate(start).getTime() - evStart(e).getTime();
  const de = toDate(end).getTime() - evEnd(e).getTime();
  return { start: iso(new Date(toDate(series.start).getTime() + ds)), end: iso(new Date(toDate(series.end).getTime() + de)), etag: series.etag };
}

/** Move or resize an event (dragging on the grid or the month): start and end in the server's format. */
export async function reschedule(e: CalEvent, start: string, end: string) {
  if (e.readonly) {
    fail(new Error(t("calendar.event.readonly", "This event can't be changed here.")));
    return;
  }
  let scope: "this" | "all" | null = null;
  if (e.occurrence) {
    scope = await askScope(t("calendar.scope.move_title", "Change a repeating event"));
    if (!scope) return;
  }
  const old = { start: e.start, end: e.end };
  await change({
    local: () => localPatch(e, { start, end }),
    run: async () => {
      if (scope === "all") {
        const s = await shiftSeries(e, start, end);
        return api.updateEvent(e.id, { start: s.start, end: s.end, etag: s.etag, scope: "all" });
      }
      return api.updateEvent(e.id, { start, end, etag: e.etag, ...(scope ? { occurrence: e.occurrence, scope } : {}) });
    },
    message: t("calendar.toast.moved", "Moved “{title}”", { title: e.title || t("calendar.event.untitled", "New event") }),
    undo:
      scope === "all"
        ? async () => {
            const s = await shiftSeries({ ...e, start, end }, old.start, old.end);
            return api.updateEvent(e.id, { start: s.start, end: s.end, scope: "all" });
          }
        : () => api.updateEvent(e.id, { ...old, ...(scope ? { occurrence: e.occurrence, scope } : {}) }),
    keys: KEYS,
  });
}

/** Save edited fields: asks for the scope of a repeating event; times move the whole series by the same amount. */
export async function saveEvent(e: CalEvent, p: EventPatch): Promise<boolean> {
  let scope: "this" | "all" | null = null;
  if (e.occurrence) {
    scope = await askScope(t("calendar.scope.save_title", "Save a repeating event"));
    if (!scope) return false;
  }
  return change({
    local: () => localPatch(e, { ...p, alerts: p.alerts ?? e.alerts } as Partial<CalEvent>),
    run: async () => {
      if (scope === "all") {
        const body: EventPatch = { ...p, scope: "all" };
        if (p.start !== undefined || p.end !== undefined) {
          const s = await shiftSeries(e, p.start ?? e.start, p.end ?? e.end);
          Object.assign(body, { start: s.start, end: s.end, etag: s.etag });
        }
        return api.updateEvent(e.id, body);
      }
      return api.updateEvent(e.id, { ...p, etag: e.etag, ...(scope ? { occurrence: e.occurrence, scope } : {}) });
    },
    keys: KEYS,
  });
}

export async function createEvent(input: Parameters<typeof api.createEvent>[0]) {
  return change({ run: () => api.createEvent(input), keys: KEYS });
}

export async function deleteEvent(e: CalEvent) {
  let scope: "this" | "all" | null = null;
  if (e.occurrence) {
    scope = await askScope(t("calendar.scope.delete_title", "Delete a repeating event"));
    if (!scope) return false;
  }
  const title = e.title || t("calendar.event.untitled", "New event");
  return change({
    local: () => mutate<CalEvent[]>("events:", (list) => list.filter((x) => (scope === "all" ? x.id !== e.id : !same(x, e)))),
    run: () => api.deleteEvent(e.id, scope ? e.occurrence : undefined, scope ?? undefined),
    message: t("calendar.toast.deleted", "Deleted “{title}”", { title }),
    // a single event comes back as a copy; a repeating one can't be put back from here
    undo: scope
      ? undefined
      : () =>
          api.createEvent({
            calendar: e.calendar,
            title: e.title,
            start: e.start,
            end: e.end,
            allDay: e.allDay,
            timeZone: e.timeZone,
            location: e.location,
            notes: e.notes,
            url: e.url,
            alerts: e.alerts,
            attendees: e.attendees.map((a) => a.sub),
            busy: e.busy,
          }),
    keys: KEYS,
  });
}

export async function answer(e: CalEvent, status: "accepted" | "declined" | "tentative") {
  return change({
    local: () => mutate<CalEvent[]>("invitations", (list) => list.filter((x) => x.id !== e.id)),
    run: () => api.answer(e.id, status),
    message:
      status === "accepted"
        ? t("calendar.invite.accepted", "Accepted “{title}”", { title: e.title })
        : status === "declined"
          ? t("calendar.invite.declined", "Declined “{title}”", { title: e.title })
          : t("calendar.invite.maybe", "Answered maybe to “{title}”", { title: e.title }),
    keys: KEYS,
  });
}

export const useInvitations = () => useData<CalEvent[]>("invitations", api.invitations);

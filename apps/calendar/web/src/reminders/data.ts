// Reminders' data and changes: the lists, the counts, a list's or a smart list's reminders, and every
// change done on screen at once with an Undo where one makes sense.
import { api, type Counts, type Reminder, type ReminderInput, type ReminderPatch, type Smart } from "../api";
import { mutate, useData } from "../data";
import { iso, relativeDays, shortDate, startOfDay, time, toDate } from "../format";
import { t, tr } from "../i18n";
import { store } from "../ui";
import { change } from "../undo";

export const KEYS = ["reminders:", "counts", "calendars"];
export const useCounts = () => useData<Counts>("counts", api.counts);

export type Source = { list: string } | { smart: Smart };
export const sourceKey = (s: Source) => ("list" in s ? `reminders:list:${s.list}` : `reminders:smart:${s.smart}`);
export const useReminders = (s: Source) => useData<Reminder[]>(sourceKey(s), () => api.reminders(s));

/** The reminder whose details are open. */
export const selected = store<Reminder | null>(null);

const patchLocal = (id: string, p: Partial<Reminder>) => {
  mutate<Reminder[]>("reminders:", (list) => list.map((r) => (r.id === id ? { ...r, ...p } : r)));
  const s = selected.get();
  if (s?.id === id) selected.set({ ...s, ...p });
};

export function update(r: Reminder, p: ReminderPatch, local: Partial<Reminder> = p as Partial<Reminder>) {
  return change({ local: () => patchLocal(r.id, local), run: () => api.updateReminder(r.id, p), keys: KEYS });
}

export function setCompleted(r: Reminder, completed: boolean) {
  return change({
    local: () => patchLocal(r.id, { completed, completedAt: completed ? Date.now() : null }),
    run: () => api.updateReminder(r.id, { completed }),
    message: completed ? t("reminders.toast.completed", "Completed “{title}”", { title: r.title }) : undefined,
    undo: completed && !r.rrule ? () => api.updateReminder(r.id, { completed: false }) : undefined,
    keys: KEYS,
  });
}

/** Puts a list's reminders in the order of `ids` (the same list's): on screen at once, then saved. */
export function reorder(ids: string[]) {
  const place = new Map(ids.map((id, i) => [id, i + 1]));
  return change({
    local: () =>
      mutate<Reminder[]>("reminders:", (list) =>
        list
          .map((r) => (place.has(r.id) ? { ...r, order: place.get(r.id)! } : r))
          // the server's order: open before done, the placed ones in their order, then the rest as they were
          .sort((a, b) => Number(a.completed) - Number(b.completed) || (a.order ?? Infinity) - (b.order ?? Infinity)),
      ),
    run: () => api.reorderReminders(ids),
    keys: KEYS,
  });
}

export function create(input: ReminderInput) {
  return change({ run: () => api.createReminder(input), keys: KEYS });
}

export function remove(r: Reminder) {
  if (selected.get()?.id === r.id) selected.set(null);
  return change({
    local: () => mutate<Reminder[]>("reminders:", (list) => list.filter((x) => x.id !== r.id && x.parent !== r.uid)),
    run: () => api.deleteReminder(r.id),
    message: t("reminders.toast.deleted", "Deleted “{title}”", { title: r.title }),
    undo: () =>
      api.createReminder({
        list: r.list,
        title: r.title,
        notes: r.notes,
        due: r.due,
        allDay: r.allDay,
        priority: r.priority,
        flagged: r.flagged,
        parent: r.parent,
        assignee: r.assignee?.sub ?? null,
        rrule: r.rrule,
        url: r.url,
      }),
    keys: KEYS,
  });
}

/** Subtasks right under their parent; the rest in the server's order. */
export function ordered(list: Reminder[]): { r: Reminder; depth: number }[] {
  const uids = new Set(list.map((r) => r.uid));
  const kids = new Map<string, Reminder[]>();
  for (const r of list) if (r.parent && uids.has(r.parent)) kids.set(r.parent, [...(kids.get(r.parent) ?? []), r]);
  const out: { r: Reminder; depth: number }[] = [];
  for (const r of list) {
    if (r.parent && uids.has(r.parent)) continue;
    out.push({ r, depth: 0 });
    for (const k of kids.get(r.uid) ?? []) out.push({ r: k, depth: 1 });
  }
  return out;
}

export const dueDate = (r: Reminder) => (r.due ? toDate(r.due) : null);
export const overdue = (r: Reminder) => {
  const d = dueDate(r);
  if (!d || r.completed) return false;
  return r.allDay || r.due!.length <= 10 ? startOfDay(d) < startOfDay(new Date()) : d < new Date();
};

/** "Today", "Tomorrow", "12 Dec", with the time when there is one. */
export function dueLabel(r: Reminder): string {
  const d = dueDate(r);
  if (!d) return "";
  const today = startOfDay(new Date());
  const days = Math.round((startOfDay(d).getTime() - today.getTime()) / 86400000);
  // "tomorrow" starts the line: its first letter as a capital, in the page's language
  const rel = relativeDays(days);
  const day = Math.abs(days) <= 1 ? rel.charAt(0).toLocaleUpperCase(tr().lang) + rel.slice(1) : shortDate(d);
  if (r.allDay || r.due!.length <= 10) return day;
  return t("reminders.due.day_time", "{day}, {time}", { day, time: time(d) });
}

/** A due date as the server writes it: a date, or a moment when it has a time. */
export const dueValue = (date: string, hhmm: string | null) => (hhmm ? iso(new Date(`${date}T${hhmm}`)) : date);

export const todayYmd = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

export const priorityMarks = (p: number) => (p === 1 ? "!!!" : p === 5 ? "!!" : p === 9 ? "!" : "");


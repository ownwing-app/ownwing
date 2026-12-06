import type { Data, Task } from "./storage.js";
import type { Session } from "./timer.js";

/**
 * What the history says, in the person's time zone (pure: the data, the zone, `now`). A day is a
 * calendar day there ("2026-12-06"); a week starts on Monday and is named by that Monday. A
 * pomodoro is a focus round that ran to its end; focus minutes count every focus round, finished
 * or not, by the time it really ran.
 */

/** The zone if the platform knows it, else UTC. */
export function zoneOf(tz: string | null | undefined): string {
  if (!tz || tz.length > 64) return "UTC";
  try {
    return new Intl.DateTimeFormat("en-US", { timeZone: tz }).resolvedOptions().timeZone;
  } catch {
    return "UTC";
  }
}

/** A function from an instant to its calendar day in `tz`. */
export function dayFormatter(tz: string): (ms: number) => string {
  const f = new Intl.DateTimeFormat("en-CA", { timeZone: tz, year: "numeric", month: "2-digit", day: "2-digit" });
  return (ms) => {
    const p = Object.fromEntries(f.formatToParts(ms).map((x) => [x.type, x.value]));
    return `${p.year}-${p.month}-${p.day}`;
  };
}

/** `day` moved by `n` calendar days. */
export function addDays(day: string, n: number): string {
  const [y, m, d] = day.split("-").map(Number) as [number, number, number];
  return new Date(Date.UTC(y, m - 1, d + n)).toISOString().slice(0, 10);
}

/** The Monday of `day`'s week. */
export function weekOf(day: string): string {
  const [y, m, d] = day.split("-").map(Number) as [number, number, number];
  const weekday = (new Date(Date.UTC(y, m - 1, d)).getUTCDay() + 6) % 7; // Monday 0
  return addDays(day, -weekday);
}

const minutes = (ms: number) => Math.round(ms / 60_000);

type Tally = { pomodoros: number; focusMs: number };

/** Pomodoros and focus time per day. */
function perDay(sessions: Session[], dayOf: (ms: number) => string): Map<string, Tally> {
  const days = new Map<string, Tally>();
  for (const s of sessions) {
    if (s.phase !== "focus") continue;
    const day = dayOf(s.endedAt);
    const t = days.get(day) ?? { pomodoros: 0, focusMs: 0 };
    if (s.completed) t.pomodoros += 1;
    t.focusMs += s.focusMs;
    days.set(day, t);
  }
  return days;
}

export type Today = { pomodoros: number; focusMinutes: number; goal: number };
export type Streak = { current: number; best: number };

/** Today against the goal, and the streak: consecutive days that reached the goal (today counts once it does; until then the streak runs to yesterday). */
export function todayAndStreak(data: Data, tz: string, now: number): { today: Today; streak: Streak } {
  const dayOf = dayFormatter(tz);
  const days = perDay(data.sessions, dayOf);
  const goal = data.settings.dailyGoal;
  const today = dayOf(now);
  const t = days.get(today) ?? { pomodoros: 0, focusMs: 0 };
  const met = (day: string) => (days.get(day)?.pomodoros ?? 0) >= goal;
  let current = 0;
  for (let day = met(today) ? today : addDays(today, -1); met(day); day = addDays(day, -1)) current++;
  let best = 0;
  for (const day of [...days.keys()].filter(met).sort()) {
    if (met(addDays(day, -1))) continue; // not the start of a run
    let run = 0;
    for (let d = day; met(d); d = addDays(d, 1)) run++;
    best = Math.max(best, run);
  }
  return { today: { pomodoros: t.pomodoros, focusMinutes: minutes(t.focusMs), goal }, streak: { current, best: Math.max(best, current) } };
}

export type Stats = {
  zone: string;
  today: Today;
  streak: Streak;
  /** the last 14 days, oldest first, today last */
  days: { day: string; pomodoros: number; focusMinutes: number }[];
  /** the last 12 weeks, oldest first, this week last */
  weeks: { week: string; pomodoros: number; focusMinutes: number }[];
  /** focus time per task, most first (the 10 tasks with most) */
  tasks: { id: string; title: string; pomodoros: number; focusMinutes: number }[];
  totals: { pomodoros: number; focusMinutes: number; days: number; tasksCompleted: number };
};

export function stats(data: Data, tz: string, now: number): Stats {
  const dayOf = dayFormatter(tz);
  const days = perDay(data.sessions, dayOf);
  const today = dayOf(now);
  const daily = Array.from({ length: 14 }, (_, i) => {
    const day = addDays(today, i - 13);
    const t = days.get(day) ?? { pomodoros: 0, focusMs: 0 };
    return { day, pomodoros: t.pomodoros, focusMinutes: minutes(t.focusMs) };
  });
  const weeks = new Map<string, Tally>();
  for (const [day, t] of days) {
    const w = weekOf(day);
    const sum = weeks.get(w) ?? { pomodoros: 0, focusMs: 0 };
    sum.pomodoros += t.pomodoros;
    sum.focusMs += t.focusMs;
    weeks.set(w, sum);
  }
  const thisWeek = weekOf(today);
  const weekly = Array.from({ length: 12 }, (_, i) => {
    const week = addDays(thisWeek, (i - 11) * 7);
    const t = weeks.get(week) ?? { pomodoros: 0, focusMs: 0 };
    return { week, pomodoros: t.pomodoros, focusMinutes: minutes(t.focusMs) };
  });
  const byTask = new Map<string, Tally>();
  for (const s of data.sessions) {
    if (s.phase !== "focus" || !s.taskId) continue;
    const t = byTask.get(s.taskId) ?? { pomodoros: 0, focusMs: 0 };
    if (s.completed) t.pomodoros += 1;
    t.focusMs += s.focusMs;
    byTask.set(s.taskId, t);
  }
  const titles = new Map(data.tasks.map((t: Task) => [t.id, t.title]));
  const tasks = [...byTask]
    .filter(([id]) => titles.has(id))
    .map(([id, t]) => ({ id, title: titles.get(id)!, pomodoros: t.pomodoros, focusMinutes: minutes(t.focusMs) }))
    .filter((t) => t.focusMinutes > 0)
    .sort((a, b) => b.focusMinutes - a.focusMinutes || a.title.localeCompare(b.title))
    .slice(0, 10);
  let pomodoros = 0;
  let focusMs = 0;
  for (const t of days.values()) {
    pomodoros += t.pomodoros;
    focusMs += t.focusMs;
  }
  return {
    zone: tz,
    ...todayAndStreak(data, tz, now),
    days: daily,
    weeks: weekly,
    tasks,
    totals: { pomodoros, focusMinutes: minutes(focusMs), days: [...days.values()].filter((t) => t.pomodoros > 0).length, tasksCompleted: data.tasks.filter((t) => t.completed).length },
  };
}

export type HistoryDay = {
  day: string;
  pomodoros: number;
  focusMinutes: number;
  /** newest first; `ended` is `endedAt` as an ISO instant (what the screens' date helpers read) */
  sessions: (Session & { taskTitle: string | null; ended: string })[];
};

/** The sessions of the last 30 days, grouped by day, newest first (days with none are left out). */
export function history(data: Data, tz: string, now: number): { zone: string; days: HistoryDay[] } {
  const dayOf = dayFormatter(tz);
  const first = addDays(dayOf(now), -29);
  const titles = new Map(data.tasks.map((t) => [t.id, t.title]));
  const days = new Map<string, HistoryDay>();
  for (let i = data.sessions.length - 1; i >= 0; i--) {
    const s = data.sessions[i]!;
    const day = dayOf(s.endedAt);
    if (day < first) continue;
    const d = days.get(day) ?? { day, pomodoros: 0, focusMinutes: 0, sessions: [] };
    d.sessions.push({ ...s, taskTitle: s.taskId ? (titles.get(s.taskId) ?? null) : null, ended: new Date(s.endedAt).toISOString() });
    days.set(day, d);
  }
  for (const d of days.values()) {
    d.sessions.sort((a, b) => b.endedAt - a.endedAt);
    const focus = d.sessions.filter((s) => s.phase === "focus");
    d.pomodoros = focus.filter((s) => s.completed).length;
    d.focusMinutes = minutes(focus.reduce((n, s) => n + s.focusMs, 0));
  }
  return { zone: tz, days: [...days.values()].sort((a, b) => (a.day < b.day ? 1 : -1)) };
}

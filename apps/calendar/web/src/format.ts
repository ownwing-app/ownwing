// Dates and times in the person's language (Intl for every date and number: never text), the week's
// first day (settings.weekStart, else the language's), and the date arithmetic the views share.
// Everything on screen is in the browser's time zone; the server speaks UTC moments and all-day dates.
import { tr } from "./i18n";

const cache = new Map<string, unknown>();
function memo<T>(key: string, make: (lang: string) => T): T {
  const lang = tr().lang;
  const k = `${lang}|${key}`;
  let v = cache.get(k) as T | undefined;
  if (v === undefined) {
    v = make(lang);
    cache.set(k, v);
  }
  return v;
}
const fmt = (key: string, o: Intl.DateTimeFormatOptions) => memo(key, (l) => new Intl.DateTimeFormat(l, o));

export const time = (d: Date) => fmt("time", { hour: "numeric", minute: "2-digit" }).format(d);
export const hourLabel = (d: Date) => fmt("hour", { hour: "numeric" }).format(d);
export const weekdayShort = (d: Date) => fmt("wds", { weekday: "short" }).format(d);
export const weekdayNarrow = (d: Date) => fmt("wdn", { weekday: "narrow" }).format(d);
export const weekdayLong = (d: Date) => fmt("wdl", { weekday: "long" }).format(d);
export const dayNum = (d: Date) => fmt("dnum", { day: "numeric" }).format(d);
export const monthLong = (d: Date) => fmt("ml", { month: "long" }).format(d);
export const monthShort = (d: Date) => fmt("ms", { month: "short" }).format(d);
export const monthYear = (d: Date) => fmt("my", { month: "long", year: "numeric" }).format(d);
export const yearNum = (d: Date) => fmt("y", { year: "numeric" }).format(d);
export const longDay = (d: Date) => fmt("ld", { weekday: "long", day: "numeric", month: "long", year: "numeric" }).format(d);
export const mediumDay = (d: Date) => fmt("md", { weekday: "short", day: "numeric", month: "short" }).format(d);
export const shortDate = (d: Date) => fmt("sd", { day: "numeric", month: "short" }).format(d);
export const dayMonthYear = (d: Date) => fmt("dmy", { day: "numeric", month: "short", year: "numeric" }).format(d);
export const range = (a: Date, b: Date, o: Intl.DateTimeFormatOptions) => memo(`r${JSON.stringify(o)}`, (l) => new Intl.DateTimeFormat(l, o)).formatRange(a, b);
export const timeRange = (a: Date, b: Date) => range(a, b, { hour: "numeric", minute: "2-digit" });
export const number = (n: number) => tr().number(n);
export const relativeDays = (n: number) => memo("rel", (l) => new Intl.RelativeTimeFormat(l, { numeric: "auto" })).format(n, "day");

/** The language's first day of the week (0 = Sunday … 6 = Saturday). */
function localeWeekStart(): number {
  try {
    const loc = new Intl.Locale(tr().lang) as Intl.Locale & { getWeekInfo?: () => { firstDay: number }; weekInfo?: { firstDay: number } };
    const info = loc.getWeekInfo?.() ?? loc.weekInfo;
    if (info) return info.firstDay % 7;
  } catch {
    /* an old browser */
  }
  return 0;
}

let chosenWeekStart: number | null = null;
/** settings.weekStart, set by the app when /api/me or the settings answer. */
export const setWeekStart = (n: number | null) => {
  chosenWeekStart = n;
};
export const weekStart = () => chosenWeekStart ?? localeWeekStart();

// ---------- date arithmetic (local time) ----------

export const DAY = 86_400_000;
export const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
export const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n, d.getHours(), d.getMinutes());
export const addMonths = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth() + n, 1);
export const startOfWeek = (d: Date) => {
  const s = startOfDay(d);
  return addDays(s, -((s.getDay() - weekStart() + 7) % 7));
};
export const startOfMonth = (d: Date) => new Date(d.getFullYear(), d.getMonth(), 1);
export const sameDay = (a: Date, b: Date) => a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
export const isToday = (d: Date) => sameDay(d, new Date());
export const minutesOf = (d: Date) => d.getHours() * 60 + d.getMinutes();
/** Whole days between two local midnights (daylight saving safe). */
export const daysBetween = (a: Date, b: Date) => Math.round((startOfDay(b).getTime() - startOfDay(a).getTime()) / DAY);

const pad = (n: number) => String(n).padStart(2, "0");
/** A local date as YYYY-MM-DD. */
export const ymd = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
/** YYYY-MM-DD as a local midnight. */
export const parseYmd = (s: string) => {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, (m || 1) - 1, d || 1);
};
/** HH:MM of a local date. */
export const hm = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;
/** A moment as the server writes it: RFC 3339 in UTC, no milliseconds. */
export const iso = (d: Date) => d.toISOString().replace(/\.\d{3}Z$/, "Z");
/** A server time (a moment, or an all-day date) as a local Date. */
export const toDate = (s: string) => (s.length <= 10 ? parseYmd(s) : new Date(s));

// ---------- time zones ----------

/** The browser's IANA zone. */
export const browserZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;

/** Every zone the browser knows (the browser's own first when the list is missing). */
export function zones(): string[] {
  const i = Intl as typeof Intl & { supportedValuesOf?: (k: string) => string[] };
  try {
    const list = i.supportedValuesOf?.("timeZone") ?? [];
    return list.length ? list : [browserZone(), "UTC"];
  } catch {
    return [browserZone(), "UTC"];
  }
}

/** How far `zone` is ahead of UTC at this moment, in minutes. */
function offset(zone: string, at: Date): number {
  const parts = memo(`tz${zone}`, () => new Intl.DateTimeFormat("en-US", { timeZone: zone, hourCycle: "h23", year: "numeric", month: "numeric", day: "numeric", hour: "numeric", minute: "numeric", second: "numeric" })).formatToParts(at);
  const v = (k: string) => Number(parts.find((p) => p.type === k)?.value);
  const asUtc = Date.UTC(v("year"), v("month") - 1, v("day"), v("hour") % 24, v("minute"), v("second"));
  return Math.round((asUtc - at.getTime()) / 60000);
}

/** A wall-clock date and time ("2026-12-04", "10:30") in `zone` as the moment it names. */
export function zonedToDate(date: string, hhmm: string, zone: string): Date {
  const [y, m, d] = date.split("-").map(Number);
  const [h, min] = hhmm.split(":").map(Number);
  const guess = Date.UTC(y, m - 1, d, h, min);
  let at = new Date(guess - offset(zone, new Date(guess)) * 60000);
  at = new Date(guess - offset(zone, at) * 60000);
  return at;
}

/** A moment as the wall-clock date and time in `zone`. */
export function dateInZone(at: Date, zone: string): { date: string; time: string } {
  const shifted = new Date(at.getTime() + offset(zone, at) * 60000);
  return { date: `${shifted.getUTCFullYear()}-${pad(shifted.getUTCMonth() + 1)}-${pad(shifted.getUTCDate())}`, time: `${pad(shifted.getUTCHours())}:${pad(shifted.getUTCMinutes())}` };
}

import { t, tr } from "./i18n";

// One Intl.DateTimeFormat per language and shape, built when first asked for.
const cache = new Map<string, Intl.DateTimeFormat>();
function fmt(opts: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const key = tr().lang + JSON.stringify(opts);
  let f = cache.get(key);
  if (!f) cache.set(key, (f = new Intl.DateTimeFormat(tr().lang, { ...opts, timeZone: "UTC" })));
  return f;
}
const DAY: Intl.DateTimeFormatOptions = { weekday: "long", day: "numeric", month: "long" };
const DAY_YEAR: Intl.DateTimeFormatOptions = { ...DAY, year: "numeric" };
const DAY_SHORT: Intl.DateTimeFormatOptions = { weekday: "short", day: "numeric", month: "short" };
const DAY_SHORT_YEAR: Intl.DateTimeFormatOptions = { day: "numeric", month: "short", year: "numeric" };
const MONTH_YEAR: Intl.DateTimeFormatOptions = { month: "long", year: "numeric" };
const TIME: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit" };

/** Numbers in the page's language (grouping, digits). */
export const num = { format: (n: number) => tr().number(n) };

const thisYear = new Date().getUTCFullYear();

export function dateline(t: number): string {
  const d = new Date(t * 1000);
  return fmt(d.getUTCFullYear() === thisYear ? DAY : DAY_YEAR).format(d);
}
export function datelineShort(t: number): string {
  const d = new Date(t * 1000);
  return fmt(d.getUTCFullYear() === thisYear ? DAY_SHORT : DAY_SHORT_YEAR).format(d);
}
export function monthLine(t: number): string {
  return fmt(MONTH_YEAR).format(new Date(t * 1000));
}
export function clock(t: number): string {
  return fmt(TIME).format(new Date(t * 1000));
}
export function shortDate(t: number): string {
  return fmt(DAY_SHORT_YEAR).format(new Date(t * 1000));
}
/** "Monday 3 March 2025, 14:05 (UTC+01:00)": the taken time is the photographer's wall clock. */
export function fullCaptionDate(ts: number, tz: number | null): string {
  const d = new Date(ts * 1000);
  const date = fmt(DAY_YEAR).format(d);
  const time = fmt(TIME).format(d);
  if (tz == null) return t("photos.format.caption_date", "{date}, {time}", { date, time });
  const sign = tz >= 0 ? "+" : "\u2212";
  const offset = `UTC${sign}${String(Math.floor(Math.abs(tz) / 60)).padStart(2, "0")}:${String(Math.abs(tz) % 60).padStart(2, "0")}`;
  return t("photos.format.caption_date_zone", "{date}, {time} ({offset})", { date, time, offset });
}

export function bytes(n: number): string {
  // units stay as written (B, KB, MB): the same symbols in every language
  if (n < 1024) return `${tr().number(n)} B`;
  const u = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${tr().number(v, { minimumFractionDigits: v < 10 ? 1 : 0, maximumFractionDigits: v < 10 ? 1 : 0 })} ${u[i]}`;
}

export function duration(s: number): string {
  const m = Math.floor(s / 60);
  const r = Math.floor(s % 60);
  return `${tr().number(m)}:${String(r).padStart(2, "0")}`;
}

export function exposure(e: number | null): string | null {
  if (!e) return null;
  return e >= 1 ? `${e.toFixed(1)} s` : `1/${Math.round(1 / e)} s`;
}

// Month names in the languages the household types (and the page's own, added in parseGoto), for the scrubber's "go to" field.
const MONTHS: Record<string, number> = {};
[
  ["january", "jan", "janvier", "janv", "يناير", "جانفي", "كانون الثاني"],
  ["february", "feb", "février", "fevrier", "févr", "fev", "فبراير", "فيفري", "شباط"],
  ["march", "mar", "mars", "مارس", "آذار"],
  ["april", "apr", "avril", "avr", "أبريل", "ابريل", "نيسان"],
  ["may", "mai", "ماي", "مايو", "أيار"],
  ["june", "jun", "juin", "يونيو", "يونيه", "جوان", "حزيران"],
  ["july", "jul", "juillet", "juil", "يوليو", "يوليوز", "جويلية", "تموز"],
  ["august", "aug", "août", "aout", "أغسطس", "غشت", "أوت", "آب"],
  ["september", "sep", "sept", "septembre", "سبتمبر", "شتنبر", "أيلول"],
  ["october", "oct", "octobre", "أكتوبر", "اكتوبر", "تشرين الأول"],
  ["november", "nov", "novembre", "نوفمبر", "نونبر", "تشرين الثاني"],
  ["december", "dec", "décembre", "decembre", "déc", "ديسمبر", "دجنبر", "كانون الأول"],
].forEach((names, m) => names.forEach((n) => (MONTHS[n] = m)));

/** "août 2023", "2021", "july 2019", "مارس 2024" -> { year, month? } */
export function parseGoto(q: string): { year: number; month?: number } | null {
  const s = q.trim().toLowerCase().replace(/[٠-٩]/g, (d) => String("٠١٢٣٤٥٦٧٨٩".indexOf(d)));
  const y = s.match(/(19|20)\d{2}/);
  let month: number | undefined;
  // the page's own month names (long and short) join the English, French and Arabic ones
  const own: Record<string, number> = {};
  for (let m = 0; m < 12; m++) {
    for (const style of ["long", "short"] as const) {
      own[new Intl.DateTimeFormat(tr().lang, { month: style, timeZone: "UTC" }).format(new Date(Date.UTC(2024, m, 15))).toLowerCase().replace(/\.$/, "")] = m;
    }
  }
  for (const [name, m] of Object.entries({ ...MONTHS, ...own })) {
    if (s.includes(name) && (month === undefined || name.length > 3)) month = m;
  }
  if (!y && month === undefined) return null;
  return { year: y ? Number(y[0]) : thisYear, month };
}

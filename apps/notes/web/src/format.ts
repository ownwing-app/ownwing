// Sizes, dates and counts, in the person's language (Intl for every number and date: never text).
import { t, tr } from "./i18n";

const cache = new Map<string, unknown>();
function memo<T>(key: string, make: (lang: string) => T): T {
  const k = `${tr().lang}|${key}`;
  let v = cache.get(k) as T | undefined;
  if (v === undefined) {
    v = make(tr().lang);
    cache.set(k, v);
  }
  return v;
}

export const collate = (a: string, b: string) => memo("collator", (l) => new Intl.Collator(l, { numeric: true, sensitivity: "base" })).compare(a, b);

const UNITS = ["kilobyte", "megabyte", "gigabyte", "terabyte", "petabyte"] as const;

/** "999 byte", "1.5 kB", "12 MB" (decimal units), written by Intl. */
export function bytes(n: number): string {
  let unit: string = "byte";
  let v = n;
  if (n >= 1000) {
    let i = -1;
    do {
      v /= 1000;
      i++;
    } while (v >= 1000 && i < UNITS.length - 1);
    unit = UNITS[i];
  }
  const digits = unit === "byte" || v >= 100 ? 0 : 1;
  return memo(`${unit}|${digits}`, (l) => new Intl.NumberFormat(l, { style: "unit", unit, unitDisplay: "short", maximumFractionDigits: digits })).format(v);
}

const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();
const fmt = (key: string, o: Intl.DateTimeFormatOptions) => memo(key, (l) => new Intl.DateTimeFormat(l, o));

/** "14:05", "Yesterday", "12 Nov", "3 Jan 2024". */
export function when(ms: number): string {
  if (!ms) return "";
  const d = new Date(ms);
  const now = new Date();
  if (sameDay(d, now)) return fmt("time", { hour: "numeric", minute: "2-digit" }).format(d);
  const y = new Date(now);
  y.setDate(now.getDate() - 1);
  if (sameDay(d, y)) return t("notes.when.yesterday", "Yesterday");
  if (d.getFullYear() === now.getFullYear()) return fmt("daymonth", { day: "numeric", month: "short" }).format(d);
  return fmt("full", { day: "numeric", month: "short", year: "numeric" }).format(d);
}

export const longDate = (ms: number) =>
  ms ? fmt("long", { weekday: "long", day: "numeric", month: "long", year: "numeric", hour: "numeric", minute: "2-digit" }).format(new Date(ms)) : "";

export const noteCount = (count: number) => t("notes.count.notes", "{count, plural, one {# note} other {# notes}}", { count });
export const wordCount = (count: number) => t("notes.count.words", "{count, plural, one {# word} other {# words}}", { count });

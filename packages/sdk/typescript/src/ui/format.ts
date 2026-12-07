// Dates and numbers in the person's language (packages/contracts/ui/README.md § Formatting): the platform's
// CLDR data (Intl here, Foundation's formatters on Apple platforms, ICU on Android) driven by the
// same skeletons and options, so the three agree up to the platform's CLDR version.
import type { Fields } from "./dates.js";
import { fieldsToUtc } from "./dates.js";

export interface DurationEnv {
  locale: string;
}

interface FormatEnv {
  locale: string;
  hour12?: boolean | null;
}

/** Each date style: its ICU skeleton (Apple's `setLocalizedDateFormatFromTemplate`, Android's
 * `DateFormat.getBestDateTimePattern`) and the Intl options that mean the same. */
export const DATE_STYLES: Record<string, { skeleton: string; intl: Intl.DateTimeFormatOptions }> = {
  date: { skeleton: "yMMMd", intl: { year: "numeric", month: "short", day: "numeric" } },
  dateLong: { skeleton: "yMMMMEEEEd", intl: { weekday: "long", year: "numeric", month: "long", day: "numeric" } },
  dateShort: { skeleton: "yMd", intl: { year: "numeric", month: "numeric", day: "numeric" } },
  dayMonth: { skeleton: "MMMd", intl: { month: "short", day: "numeric" } },
  weekdayDay: { skeleton: "EEEd", intl: { weekday: "short", day: "numeric" } },
  monthYear: { skeleton: "yMMMM", intl: { year: "numeric", month: "long" } },
  month: { skeleton: "LLLL", intl: { month: "long" } },
  monthShort: { skeleton: "LLL", intl: { month: "short" } },
  weekday: { skeleton: "EEEE", intl: { weekday: "long" } },
  weekdayShort: { skeleton: "EEE", intl: { weekday: "short" } },
  weekdayNarrow: { skeleton: "EEEEE", intl: { weekday: "narrow" } },
  time: { skeleton: "jmm", intl: { hour: "numeric", minute: "2-digit" } },
  hour: { skeleton: "j", intl: { hour: "numeric" } },
  datetime: { skeleton: "yMMMdjmm", intl: { year: "numeric", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" } },
};

/** A wall clock in a style; null for an unknown style. */
export function formatDateStyle(f: Fields, style: string, env: FormatEnv): string | null {
  const s = DATE_STYLES[style];
  if (!s) return null;
  const opts: Intl.DateTimeFormatOptions = { ...s.intl, timeZone: "UTC" };
  if (typeof env.hour12 === "boolean" && "hour" in s.intl) opts.hour12 = env.hour12;
  return new Intl.DateTimeFormat(env.locale, opts).format(new Date(fieldsToUtc(f)));
}

export const NUMBER_OPTIONS = ["style", "decimals", "minDecimals", "maxDecimals", "grouping", "currency", "sign"];

/** A number with formatNumber's options, or why the options are wrong. */
export function formatNumberOpts(x: number, o: Record<string, unknown>, env: FormatEnv): string | { error: string } {
  for (const k of Object.keys(o)) if (!NUMBER_OPTIONS.includes(k)) return { error: `formatNumber has no option ${k}` };
  const style = o.style ?? "decimal";
  if (style !== "decimal" && style !== "percent" && style !== "currency" && style !== "compact") return { error: `no number style ${String(style)}` };
  const int = (k: string) => {
    const v = o[k];
    if (v === undefined || v === null) return undefined;
    if (typeof v !== "number" || !Number.isInteger(v) || v < 0 || v > 10) return NaN;
    return v;
  };
  let min = int("minDecimals");
  let max = int("maxDecimals");
  const dec = int("decimals");
  if (dec !== undefined) min = max = dec;
  if (Number.isNaN(min) || Number.isNaN(max)) return { error: "decimals are whole numbers from 0 to 10" };
  if (min !== undefined && max !== undefined && min > max) return { error: "minDecimals is above maxDecimals" };
  const opts: Intl.NumberFormatOptions = { roundingMode: "halfExpand" } as Intl.NumberFormatOptions;
  if (style === "percent") opts.style = "percent";
  if (style === "compact") opts.notation = "compact";
  if (style === "currency") {
    if (typeof o.currency !== "string" || !/^[A-Z]{3}$/.test(o.currency)) return { error: "a currency is its ISO 4217 code, like EUR" };
    opts.style = "currency";
    opts.currency = o.currency;
  } else if (o.currency !== undefined) return { error: "currency goes with style currency" };
  if (o.grouping !== undefined) {
    if (typeof o.grouping !== "boolean") return { error: "grouping is true or false" };
    opts.useGrouping = o.grouping;
  }
  if (o.sign !== undefined) {
    if (o.sign !== "auto" && o.sign !== "always") return { error: 'sign is "auto" or "always"' };
    opts.signDisplay = o.sign === "always" ? "exceptZero" : "auto";
  }
  if (style === "decimal") {
    opts.minimumFractionDigits = min ?? 0;
    opts.maximumFractionDigits = max ?? Math.max(3, min ?? 0);
  } else {
    // the style's own defaults (percent 0, a currency its minor unit), raised or lowered by what is given
    if (min !== undefined) opts.minimumFractionDigits = min;
    if (max !== undefined) opts.maximumFractionDigits = max;
  }
  let out: string;
  try {
    out = new Intl.NumberFormat(env.locale, opts).format(x);
  } catch {
    return { error: "these decimals don't fit this style" };
  }
  return out;
}

/** "in 3 days", "yesterday", "now": `seconds` from now and the calendar `days` between today and
 * the date, both in the person's time zone (the unit rules are the spec's). */
export function formatRelativeTo(seconds: number, days: number, env: FormatEnv): string {
  const rtf = new Intl.RelativeTimeFormat(env.locale, { numeric: "auto" });
  const a = Math.abs(seconds);
  const round = (v: number) => Math.sign(v) * Math.floor(Math.abs(v) + 0.5);
  if (a < 45) return rtf.format(0, "second");
  if (a < 45 * 60) return rtf.format(round(seconds / 60), "minute");
  if (a < 22 * 3600) return rtf.format(round(seconds / 3600), "hour");
  const d = Math.abs(days);
  if (d < 7) return rtf.format(days, "day");
  if (d < 31) return rtf.format(Math.trunc(days / 7), "week");
  if (d < 365) return rtf.format(Math.trunc(days / 30), "month");
  return rtf.format(Math.trunc(days / 365), "year");
}

export const DURATION_FORMATS = ["auto", "hms", "hm", "ms", "compact"];
/** The largest duration formatted: the span of a JavaScript Date, in milliseconds. */
export const MAX_DURATION_MS = 8.64e15;

const separators = new Map<string, string>();
/** The locale's time separator: the text between the hour and the minute of a 24-hour time (":" when there is none). */
function timeSeparator(locale: string): string {
  let s = separators.get(locale);
  if (s === undefined) {
    s = ":";
    try {
      const parts = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", hourCycle: "h23", timeZone: "UTC" }).formatToParts(new Date(0));
      const h = parts.findIndex((p) => p.type === "hour");
      const m = parts.findIndex((p) => p.type === "minute");
      if (h >= 0 && m > h + 1) s = parts.slice(h + 1, m).map((p) => p.value).join("") || ":";
    } catch {
      // an unknown locale: the colon
    }
    separators.set(locale, s);
  }
  return s;
}

/** A duration in milliseconds as text, in the person's language (README § 8.4, Durations); null for an
 * unknown format or a duration beyond `MAX_DURATION_MS`. Negative is 0; the rest rounds down. */
export function formatDurationMs(ms: number, format: string, env: FormatEnv): string | null {
  if (!DURATION_FORMATS.includes(format) || ms > MAX_DURATION_MS) return null;
  const total = ms > 0 ? ms : 0;
  const secs = Math.floor(total / 1000);
  const digits = (n: number, min: number) => new Intl.NumberFormat(env.locale, { useGrouping: false, minimumIntegerDigits: min, maximumFractionDigits: 0 }).format(n);
  const sep = timeSeparator(env.locale);
  if (format === "compact") {
    const unit = (n: number, u: string) => new Intl.NumberFormat(env.locale, { style: "unit", unit: u, unitDisplay: "narrow", useGrouping: false, maximumFractionDigits: 0 }).format(n);
    const [h, m, s] = [Math.floor(secs / 3600), Math.floor(secs / 60) % 60, secs % 60];
    if (secs < 60) return unit(s, "second");
    if (secs < 3600) return m > 0 && s > 0 ? `${unit(m, "minute")} ${unit(s, "second")}` : unit(m, "minute");
    return m > 0 ? `${unit(h, "hour")} ${unit(m, "minute")}` : unit(h, "hour");
  }
  if (format === "hm") {
    const mins = Math.floor(total / 60000);
    return digits(Math.floor(mins / 60), 1) + sep + digits(mins % 60, 2);
  }
  if (format === "ms" || (format === "auto" && secs < 3600)) return digits(Math.floor(secs / 60), 1) + sep + digits(secs % 60, 2);
  return digits(Math.floor(secs / 3600), 1) + sep + digits(Math.floor(secs / 60) % 60, 2) + sep + digits(secs % 60, 2);
}

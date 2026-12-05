// Dates for the adaptive UI's expressions (packages/contracts/ui/README.md § Expressions, Dates). Values are
// ISO 8601 strings, never a date type: a local date "2026-03-08", a local date-time
// "2026-03-08T10:00:00" (a wall clock in the person's time zone) or an instant "2026-03-08T15:00:00Z"
// (any offset in, always UTC "Z" out). Time zones are IANA names; the rules for a wall clock that
// a DST change skips or repeats are java.time's: a skipped one moves later by the gap, a repeated
// one takes the earlier instant.

export interface Fields {
  y: number;
  mo: number; // 1–12
  d: number;
  h: number;
  mi: number;
  s: number;
  ms: number;
}

export type Parsed =
  | { kind: "date"; f: Fields }
  | { kind: "local"; f: Fields }
  | { kind: "instant"; ms: number };

const DATE = /^(\d{4})-(\d{2})-(\d{2})$/;
const DATETIME = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2})(?:\.(\d{1,9}))?)?(Z|[+-]\d{2}:\d{2})?$/;

export const MIN_YEAR = 1;
export const MAX_YEAR = 9999;

export function isLeap(y: number): boolean {
  return (y % 4 === 0 && y % 100 !== 0) || y % 400 === 0;
}

export function monthLength(y: number, mo: number): number {
  return [31, isLeap(y) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][mo - 1]!;
}

/** Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's days_from_civil). */
export function daysFromCivil(y: number, m: number, d: number): number {
  y -= m <= 2 ? 1 : 0;
  const era = Math.floor(y / 400);
  const yoe = y - era * 400;
  const doy = Math.floor((153 * (m + (m > 2 ? -3 : 9)) + 2) / 5) + d - 1;
  const doe = yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy;
  return era * 146097 + doe - 719468;
}

export function civilFromDays(z: number): { y: number; mo: number; d: number } {
  z += 719468;
  const era = Math.floor(z / 146097);
  const doe = z - era * 146097;
  const yoe = Math.floor((doe - Math.floor(doe / 1460) + Math.floor(doe / 36524) - Math.floor(doe / 146096)) / 365);
  const doy = doe - (365 * yoe + Math.floor(yoe / 4) - Math.floor(yoe / 100));
  const mp = Math.floor((5 * doy + 2) / 153);
  const d = doy - Math.floor((153 * mp + 2) / 5) + 1;
  const mo = mp + (mp < 10 ? 3 : -9);
  return { y: yoe + era * 400 + (mo <= 2 ? 1 : 0), mo, d };
}

/** The fields as if they were UTC, in milliseconds since the epoch. */
export function fieldsToUtc(f: Fields): number {
  return daysFromCivil(f.y, f.mo, f.d) * 86400000 + f.h * 3600000 + f.mi * 60000 + f.s * 1000 + f.ms;
}

export function utcToFields(ms: number): Fields {
  const days = Math.floor(ms / 86400000);
  let rest = ms - days * 86400000;
  const { y, mo, d } = civilFromDays(days);
  const h = Math.floor(rest / 3600000);
  rest -= h * 3600000;
  const mi = Math.floor(rest / 60000);
  rest -= mi * 60000;
  const s = Math.floor(rest / 1000);
  return { y, mo, d, h, mi, s, ms: rest - s * 1000 };
}

/** One of the three forms, or null. */
export function parseDate(v: unknown): Parsed | null {
  if (typeof v !== "string") return null;
  let m = DATE.exec(v);
  if (m) {
    const f = { y: +m[1]!, mo: +m[2]!, d: +m[3]!, h: 0, mi: 0, s: 0, ms: 0 };
    return valid(f) ? { kind: "date", f } : null;
  }
  m = DATETIME.exec(v);
  if (!m) return null;
  const frac = m[7] ? Math.floor(Number(("0." + m[7]).slice(0, 5)) * 1000 + 1e-9) : 0;
  const f = { y: +m[1]!, mo: +m[2]!, d: +m[3]!, h: +m[4]!, mi: +m[5]!, s: m[6] ? +m[6] : 0, ms: frac };
  if (!valid(f)) return null;
  const zone = m[8];
  if (!zone) return { kind: "local", f };
  let ms = fieldsToUtc(f);
  if (zone !== "Z") {
    const sign = zone[0] === "-" ? -1 : 1;
    const oh = +zone.slice(1, 3);
    const om = +zone.slice(4, 6);
    if (oh > 23 || om > 59) return null;
    ms -= sign * (oh * 3600000 + om * 60000);
  }
  return { kind: "instant", ms };
}

function valid(f: Fields): boolean {
  return f.y >= MIN_YEAR && f.y <= MAX_YEAR && f.mo >= 1 && f.mo <= 12 && f.d >= 1 && f.d <= monthLength(f.y, f.mo) && f.h <= 23 && f.mi <= 59 && f.s <= 59;
}

function pad(n: number, w = 2): string {
  return String(n).padStart(w, "0");
}

export function formatLocalDate(f: { y: number; mo: number; d: number }): string {
  return `${pad(f.y, 4)}-${pad(f.mo)}-${pad(f.d)}`;
}

export function formatLocal(f: Fields): string {
  return `${formatLocalDate(f)}T${pad(f.h)}:${pad(f.mi)}:${pad(f.s)}${f.ms ? "." + pad(f.ms, 3) : ""}`;
}

export function formatInstant(ms: number): string | null {
  const f = utcToFields(ms);
  if (f.y < MIN_YEAR || f.y > MAX_YEAR) return null;
  return formatLocal(f) + "Z";
}

// --- time zones -------------------------------------------------------------------------------

const zoneFormatters = new Map<string, Intl.DateTimeFormat>();

/** Whether the platform knows this IANA zone. */
export function validZone(tz: string): boolean {
  try {
    formatter(tz);
    return true;
  } catch {
    return false;
  }
}

function formatter(tz: string): Intl.DateTimeFormat {
  let f = zoneFormatters.get(tz);
  if (!f) {
    f = new Intl.DateTimeFormat("en-US", { timeZone: tz, hourCycle: "h23", year: "numeric", month: "numeric", day: "numeric", hour: "numeric", minute: "numeric", second: "numeric", era: "short" });
    zoneFormatters.set(tz, f);
  }
  return f;
}

/** The zone's offset from UTC at this instant, in milliseconds. */
export function offsetAt(ms: number, tz: string): number {
  if (tz === "UTC" || tz === "Etc/UTC") return 0;
  const sec = Math.floor(ms / 1000) * 1000;
  const parts = formatter(tz).formatToParts(new Date(sec));
  const get = (t: string) => Number(parts.find((p) => p.type === t)?.value ?? "0");
  let y = get("year");
  if (parts.find((p) => p.type === "era")?.value === "BC") y = 1 - y;
  const local = fieldsToUtc({ y, mo: get("month"), d: get("day"), h: get("hour") % 24, mi: get("minute"), s: get("second"), ms: 0 });
  return local - sec;
}

/** The wall clock of an instant in a zone. */
export function toZone(ms: number, tz: string): Fields {
  return utcToFields(ms + offsetAt(ms, tz));
}

/** The instant of a wall clock in a zone: a skipped time moves later by the gap, a repeated one
 * takes the earlier instant (java.time's ZonedDateTime.ofLocal). */
export function fromZone(f: Fields, tz: string): number {
  const t = fieldsToUtc(f);
  const before = offsetAt(t - 86400000, tz);
  const after = offsetAt(t + 86400000, tz);
  const candidates = [...new Set([before, offsetAt(t, tz), after])].map((o) => t - o).filter((ms) => t - offsetAt(ms, tz) === ms);
  if (candidates.length) return Math.min(...candidates);
  return t - before; // in a gap: the offset before it, which lands after the gap
}

// The repeat editor shared by events and reminders: never, every day, every weekday, every week (on
// chosen days), every month, every year, or a custom interval; ending never, on a date or after a
// number of times. It reads the server's `repeat` and writes an RRULE; a rule it can't show (from
// another app) is kept as it is unless someone changes it here.
import type { ReactNode } from "react";
import { DateField, Select } from "./controls";
import type { Freq, Repeat } from "./api";
import { addDays, weekdayShort, ymd } from "./format";
import { t } from "./i18n";

export type RepeatKind = "none" | "daily" | "weekdays" | "weekly" | "monthly" | "yearly" | "custom";
export interface RepeatState {
  kind: RepeatKind;
  freq: Freq;
  interval: number;
  byDay: string[];
  end: "never" | "on" | "after";
  until: string;
  count: number;
}

export const DAYS = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];
const WEEKDAYS = ["MO", "TU", "WE", "TH", "FR"];

export function fromRepeat(r: Repeat | null, start: Date): RepeatState {
  const base: RepeatState = { kind: "none", freq: "weekly", interval: 1, byDay: [DAYS[start.getDay()]], end: "never", until: "", count: 10 };
  if (!r) return base;
  const s: RepeatState = {
    ...base,
    freq: r.freq,
    interval: r.interval || 1,
    byDay: r.byDay?.length ? r.byDay : base.byDay,
    end: r.until ? "on" : r.count ? "after" : "never",
    until: r.until ? r.until.slice(0, 10) : "",
    count: r.count ?? 10,
  };
  const plainDays = (r.byDay ?? []).every((d) => DAYS.includes(d));
  if (r.interval > 1 || !plainDays || (r.freq !== "weekly" && r.byDay?.length) || r.byMonthDay?.length || r.byMonth?.length) s.kind = "custom";
  else if (r.freq === "weekly" && r.byDay?.length === 5 && WEEKDAYS.every((d) => r.byDay.includes(d))) s.kind = "weekdays";
  else s.kind = r.freq;
  return s;
}

export function toRrule(s: RepeatState): string | null {
  if (s.kind === "none") return null;
  const parts: string[] = [];
  switch (s.kind) {
    case "daily":
      parts.push("FREQ=DAILY");
      break;
    case "weekdays":
      parts.push("FREQ=WEEKLY", `BYDAY=${WEEKDAYS.join(",")}`);
      break;
    case "weekly":
      parts.push("FREQ=WEEKLY");
      if (s.byDay.length) parts.push(`BYDAY=${s.byDay.join(",")}`);
      break;
    case "monthly":
      parts.push("FREQ=MONTHLY");
      break;
    case "yearly":
      parts.push("FREQ=YEARLY");
      break;
    case "custom":
      parts.push(`FREQ=${s.freq.toUpperCase()}`);
      if (s.interval > 1) parts.push(`INTERVAL=${s.interval}`);
      if (s.freq === "weekly" && s.byDay.length) parts.push(`BYDAY=${s.byDay.join(",")}`);
      break;
  }
  if (s.end === "on" && s.until) parts.push(`UNTIL=${s.until.replaceAll("-", "")}T235959Z`);
  if (s.end === "after" && s.count > 0) parts.push(`COUNT=${s.count}`);
  return parts.join(";");
}

/** The days of the week from the week's first day, for the day chips. */
function weekDays(first: Date) {
  return Array.from({ length: 7 }, (_, i) => addDays(first, i));
}

export function RepeatEditor({ value, onChange, start, icon }: { value: RepeatState; onChange: (s: RepeatState) => void; start: Date; icon?: ReactNode }) {
  const set = (p: Partial<RepeatState>) => onChange({ ...value, ...p });
  const showDays = value.kind === "weekly" || (value.kind === "custom" && value.freq === "weekly");
  // the seven days, starting on a Sunday so the codes line up
  const sunday = addDays(start, -start.getDay());
  const unit = (key: Freq, n: number) =>
    ({
      daily: t("calendar.repeat.unit_days", "{n, plural, one {day} other {days}}", { n }),
      weekly: t("calendar.repeat.unit_weeks", "{n, plural, one {week} other {weeks}}", { n }),
      monthly: t("calendar.repeat.unit_months", "{n, plural, one {month} other {months}}", { n }),
      yearly: t("calendar.repeat.unit_years", "{n, plural, one {year} other {years}}", { n }),
    })[key];
  return (
    <>
      <div className="form-row">
        <span className="form-label">
          {icon} {t("calendar.repeat.label", "Repeat")}
        </span>
        <Select
          value={value.kind}
          label={t("calendar.repeat.label", "Repeat")}
          onChange={(kind) => set({ kind })}
          options={[
            { value: "none", label: t("calendar.repeat.none", "Never") },
            { value: "daily", label: t("calendar.repeat.daily", "Every day") },
            { value: "weekdays", label: t("calendar.repeat.weekdays", "Every weekday") },
            { value: "weekly", label: t("calendar.repeat.weekly", "Every week") },
            { value: "monthly", label: t("calendar.repeat.monthly", "Every month") },
            { value: "yearly", label: t("calendar.repeat.yearly", "Every year") },
            { value: "custom", label: t("calendar.repeat.custom", "Custom") },
          ]}
        />
      </div>
      {value.kind === "custom" && (
        <div className="form-row">
          <span className="form-label indent">{t("calendar.repeat.every", "Every")}</span>
          <div className="form-inline">
            <input className="num-input" type="number" min={1} max={999} dir="ltr" value={value.interval} aria-label={t("calendar.repeat.every", "Every")} onChange={(e) => set({ interval: Math.max(1, Number(e.target.value) || 1) })} />
            <Select
              value={value.freq}
              label={t("calendar.repeat.unit", "Unit")}
              onChange={(freq) => set({ freq })}
              options={(["daily", "weekly", "monthly", "yearly"] as Freq[]).map((k) => ({ value: k, label: unit(k, value.interval) }))}
            />
          </div>
        </div>
      )}
      {showDays && (
        <div className="form-row block">
          <div className="day-chips" role="group" aria-label={t("calendar.repeat.on_days", "On these days")}>
            {weekDays(sunday).map((d, i) => {
              const code = DAYS[i];
              const on = value.byDay.includes(code);
              return (
                <button
                  type="button"
                  key={code}
                  className="day-chip"
                  aria-pressed={on}
                  onClick={() => set({ byDay: on ? value.byDay.filter((x) => x !== code) : DAYS.filter((x) => x === code || value.byDay.includes(x)) })}
                >
                  {weekdayShort(d)}
                </button>
              );
            })}
          </div>
        </div>
      )}
      {value.kind !== "none" && (
        <div className="form-row">
          <span className="form-label indent">{t("calendar.repeat.end", "End repeat")}</span>
          <div className="form-inline">
            <Select
              value={value.end}
              label={t("calendar.repeat.end", "End repeat")}
              onChange={(end) => set({ end, ...(end === "on" && !value.until ? { until: ymd(start) } : {}) })}
              options={[
                { value: "never", label: t("calendar.repeat.end_never", "Never") },
                { value: "on", label: t("calendar.repeat.end_on", "On a date") },
                { value: "after", label: t("calendar.repeat.end_after", "After a number of times") },
              ]}
            />
            {value.end === "on" && <DateField value={value.until || ymd(start)} label={t("calendar.repeat.end_on", "On a date")} onChange={(until) => set({ until })} />}
            {value.end === "after" && (
              <input className="num-input" type="number" min={1} max={999} dir="ltr" value={value.count} aria-label={t("calendar.repeat.times", "Times")} onChange={(e) => set({ count: Math.max(1, Number(e.target.value) || 1) })} />
            )}
          </div>
        </div>
      )}
    </>
  );
}

/** A short description of a repeat, for rows and chips. */
export function repeatLabel(r: Repeat | null): string {
  if (!r) return "";
  const s = fromRepeat(r, new Date());
  switch (s.kind) {
    case "daily":
      return t("calendar.repeat.daily", "Every day");
    case "weekdays":
      return t("calendar.repeat.weekdays", "Every weekday");
    case "weekly":
      return t("calendar.repeat.weekly", "Every week");
    case "monthly":
      return t("calendar.repeat.monthly", "Every month");
    case "yearly":
      return t("calendar.repeat.yearly", "Every year");
    default:
      return t("calendar.repeat.custom", "Custom");
  }
}

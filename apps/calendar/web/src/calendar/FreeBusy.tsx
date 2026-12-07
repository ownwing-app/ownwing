// Who is free when: under the invitees of the event sheet, one row for you and one for each person
// invited, over the day of the event, busy stretches filled in, the event's own time outlined. Reads
// `GET /api/freebusy` (titles never leave the server: only when each person is busy).
import { api, type Person } from "../api";
import { useData } from "../data";
import { addDays, parseYmd, ymd } from "../format";
import { t } from "../i18n";
import { initials } from "../shell";

const FROM = 7;
const TO = 22;
const SPAN = (TO - FROM) * 3600000;

interface Props {
  /** the day shown, YYYY-MM-DD (local to the browser) */
  day: string;
  /** the event's own time, when it has one */
  at: { start: Date; end: Date } | null;
  people: Person[];
}

export function FreeBusy({ day, at, people }: Props) {
  const from = parseYmd(day);
  const to = addDays(from, 1);
  const subs = people.map((p) => p.sub);
  const { data } = useData(subs.length ? `freebusy:${day}:${subs.join(",")}` : null, () => api.freeBusy(from.toISOString(), to.toISOString(), subs));
  const dayStart = from.getTime() + FROM * 3600000;
  const pos = (d: Date | string) => Math.min(100, Math.max(0, ((new Date(d).getTime() - dayStart) / SPAN) * 100));
  const hours = [FROM, 12, 18, TO];
  const rows = people.map((p) => ({ p, busy: data?.find((x) => x.sub === p.sub)?.busy ?? [] }));
  const clash = (busy: { start: string; end: string }[]) => !!at && busy.some((b) => new Date(b.start) < at.end && new Date(b.end) > at.start);
  return (
    <div className="freebusy" role="group" aria-label={t("calendar.freebusy.title", "When everyone is free")}>
      <div className="freebusy-hours" aria-hidden="true">
        {hours.map((h) => (
          <span key={h} style={{ insetInlineStart: `${((h - FROM) / (TO - FROM)) * 100}%` }}>
            {String(h).padStart(2, "0")}:00
          </span>
        ))}
      </div>
      {rows.map(({ p, busy }) => (
        <div className="freebusy-row" key={p.sub}>
          <span className="avatar tiny" title={p.name}>
            {initials(p)}
          </span>
          <div className="freebusy-track" data-ymd={ymd(from)}>
            {busy.map((b, i) => {
              const l = pos(b.start);
              const w = Math.max(1.5, pos(b.end) - l);
              return <span key={i} className="freebusy-busy" style={{ insetInlineStart: `${l}%`, width: `${w}%` }} />;
            })}
            {at && <span className="freebusy-event" style={{ insetInlineStart: `${pos(at.start)}%`, width: `${Math.max(1.5, pos(at.end) - pos(at.start))}%` }} />}
          </div>
          <span className={clash(busy) ? "freebusy-note busy" : "freebusy-note"}>{clash(busy) ? t("calendar.freebusy.busy", "Busy then") : t("calendar.freebusy.free", "Free")}</span>
        </div>
      ))}
    </div>
  );
}

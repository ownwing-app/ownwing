// The event sheet: what an event is and, when it's yours to change, its editor in place: title,
// all-day, start and end, time zone, repeat, alert, location, notes, link, invitees, calendar. A
// repeating event asks "This event / All events" on save and delete. An invitation shows Accept,
// Maybe and Decline.
import { useMemo, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { api, type CalEvent, type EventPatch, type Me, type Person } from "../api";
import { useData } from "../data";
import { addDays, browserZone, dateInZone, iso, parseYmd, toDate, ymd, zonedToDate, zones } from "../format";
import { Bell, Calendar as CalIcon, Check, Clock, Globe, Link, MapPin, Notes, Repeat, Trash, Users, X } from "../icons";
import { t } from "../i18n";
import { DateField, Select, TimeField } from "../controls";
import { fromRepeat, RepeatEditor, toRrule, type RepeatState } from "../repeat";
import { initials } from "../shell";
import { FreeBusy } from "./FreeBusy";
import { answer, createEvent, deleteEvent, editing, evEnd, evStart, saveEvent, useCalendars } from "./events";

const ALERTS = [-1, 0, 300, 900, 1800, 3600, 86400];
function alertLabel(s: number) {
  switch (s) {
    case -1:
      return t("calendar.alert.none", "None");
    case 0:
      return t("calendar.alert.at_time", "At the time of the event");
    case 86400:
      return t("calendar.alert.day", "1 day before");
    default:
      return s % 3600 === 0
        ? t("calendar.alert.hours", "{n, plural, one {# hour before} other {# hours before}}", { n: s / 3600 })
        : t("calendar.alert.minutes", "{n, plural, one {# minute before} other {# minutes before}}", { n: Math.round(s / 60) });
  }
}

interface Form {
  calendar: string;
  title: string;
  allDay: boolean;
  startDate: string;
  startTime: string;
  endDate: string;
  endTime: string;
  zone: string;
  repeat: RepeatState;
  alert: number;
  location: string;
  notes: string;
  url: string;
  attendees: string[];
}

function initial(e: CalEvent | null, draft: { start: Date; end: Date; allDay: boolean; calendar?: string } | null, defaultCal: string): Form {
  const zone = e?.timeZone ?? browserZone();
  const start = e ? evStart(e) : draft!.start;
  const end = e ? evEnd(e) : draft!.end;
  const allDay = e ? e.allDay : draft!.allDay;
  const s = allDay ? { date: ymd(start), time: "09:00" } : dateInZone(start, zone);
  // an all-day event's end is exclusive; the form shows its last day
  const en = allDay ? { date: ymd(addDays(end, -1)), time: "10:00" } : dateInZone(end, zone);
  return {
    calendar: e?.calendar ?? draft?.calendar ?? defaultCal,
    title: e?.title ?? "",
    allDay,
    startDate: s.date,
    startTime: s.time,
    endDate: en.date < s.date ? s.date : en.date,
    endTime: en.time,
    zone,
    repeat: fromRepeat(e?.repeat ?? null, start),
    alert: e?.alerts[0]?.before ?? -1,
    location: e?.location ?? "",
    notes: e?.notes ?? "",
    url: e?.url ?? "",
    attendees: e?.attendees.map((a) => a.sub) ?? [],
  };
}

/** The start and end as the server writes them. */
function times(f: Form): { start: string; end: string } {
  if (f.allDay) {
    const end = f.endDate < f.startDate ? f.startDate : f.endDate;
    return { start: f.startDate, end: ymd(addDays(parseYmd(end), 1)) };
  }
  const start = zonedToDate(f.startDate, f.startTime, f.zone);
  let end = zonedToDate(f.endDate, f.endTime, f.zone);
  if (end <= start) end = new Date(start.getTime() + 3600000);
  return { start: iso(start), end: iso(end) };
}

export function EventSheet({ me }: { me: Me }) {
  const ed = editing.use();
  const { data: cals = [] } = useCalendars();
  const writable = cals.filter((c) => c.kind === "events" && !c.readonly && c.role !== "viewer");
  const defaultCal = writable.find((c) => c.role === "owner" && !c.hidden)?.id ?? writable[0]?.id ?? "";
  const e = ed && "event" in ed ? ed.event : null;
  const draft = ed && "draft" in ed ? ed.draft : null;
  const key = e ? `${e.id}|${e.occurrence}` : draft ? `new|${draft.start.getTime()}` : "none";
  return (
    <Dialog.Root open={!!ed} onOpenChange={(o) => !o && editing.set(null)}>
      <Dialog.Portal>
        <Dialog.Overlay className="scrim" />
        <Dialog.Content className="sheet panel wide" aria-describedby={undefined} data-overlay-open>
          {ed && <EventForm key={key} me={me} e={e} draft={draft} defaultCal={defaultCal} />}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function EventForm({ me, e, draft, defaultCal }: { me: Me; e: CalEvent | null; draft: { start: Date; end: Date; allDay: boolean; calendar?: string } | null; defaultCal: string }) {
  const { data: cals = [] } = useCalendars();
  const { data: people = [] } = useData<Person[]>("people", api.people);
  const [f, setF] = useState<Form>(() => initial(e, draft, defaultCal));
  const [repeatTouched, setRepeatTouched] = useState(false);
  const [busy, setBusy] = useState(false);
  const allZones = useMemo(() => zones(), []);
  const set = (p: Partial<Form>) => setF((old) => ({ ...old, ...p }));
  const cal = cals.find((c) => c.id === f.calendar);
  const readonly = !!e?.readonly || (!!cal && (cal.readonly || cal.role === "viewer"));
  const writable = cals.filter((c) => c.kind === "events" && !c.readonly && c.role !== "viewer");
  const others = people.filter((p) => p.sub !== me.person.sub);
  const close = () => editing.set(null);

  const save = async () => {
    setBusy(true);
    const { start, end } = times(f);
    const alerts = f.alert >= 0 ? [{ before: f.alert }] : [];
    const title = f.title.trim();
    let ok: boolean;
    if (!e) {
      ok = await createEvent({
        calendar: f.calendar,
        title,
        start,
        end,
        allDay: f.allDay,
        timeZone: f.allDay ? null : f.zone,
        location: f.location,
        notes: f.notes,
        url: f.url,
        rrule: toRrule(f.repeat),
        alerts,
        attendees: f.attendees,
      });
    } else {
      // only what changed
      const was = initial(e, null, defaultCal);
      const p: EventPatch = {};
      if (title !== e.title) p.title = title;
      if (f.allDay !== was.allDay) p.allDay = f.allDay;
      const wasTimes = times(was);
      if (start !== wasTimes.start || f.allDay !== was.allDay) p.start = start;
      if (end !== wasTimes.end || f.allDay !== was.allDay) p.end = end;
      if (f.zone !== was.zone && !f.allDay) p.timeZone = f.zone;
      if (repeatTouched) p.rrule = toRrule(f.repeat);
      if (f.alert !== was.alert) p.alerts = alerts;
      if (f.location !== e.location) p.location = f.location;
      if (f.notes !== e.notes) p.notes = f.notes;
      if (f.url !== e.url) p.url = f.url;
      if (f.attendees.join() !== was.attendees.join()) p.attendees = f.attendees;
      if (f.calendar !== e.calendar) p.calendar = f.calendar;
      ok = Object.keys(p).length === 0 ? true : await saveEvent(e, p);
    }
    setBusy(false);
    if (ok) close();
  };

  const remove = async () => {
    if (!e) return;
    if (await deleteEvent(e)) close();
  };

  const startDay = toDate(f.startDate);
  return (
    <form
      className="event-form"
      onSubmit={(ev) => {
        ev.preventDefault();
        if (!readonly) void save();
      }}
    >
      <div className="event-top">
        <span className="event-swatch" style={{ background: cal?.color ?? "var(--accent)" }} aria-hidden />
        <Dialog.Title asChild>
          {readonly ? (
            <h2 className="event-title-text">{f.title || t("calendar.event.untitled", "New event")}</h2>
          ) : (
            <input className="event-title" autoFocus={!e} value={f.title} onChange={(ev) => set({ title: ev.target.value })} placeholder={t("calendar.event.untitled", "New event")} aria-label={t("calendar.event.title", "Title")} />
          )}
        </Dialog.Title>
        <Dialog.Close className="icon-btn" aria-label={t("calendar.shell.close", "Close")}>
          <X size={18} />
        </Dialog.Close>
      </div>

      {e?.myStatus && e.myStatus !== "accepted" && (
        <div className="rsvp">
          <span>{t("calendar.invite.from", "{name} invited you", { name: e.organizer?.name ?? "" })}</span>
          <div className="rsvp-btns">
            <button type="button" className="btn pill small" onClick={() => void answer(e, "accepted").then(close)}>
              {t("calendar.invite.accept", "Accept")}
            </button>
            <button type="button" className="btn pill small" onClick={() => void answer(e, "tentative").then(close)}>
              {t("calendar.invite.maybe_btn", "Maybe")}
            </button>
            <button type="button" className="btn pill small danger-soft" onClick={() => void answer(e, "declined").then(close)}>
              {t("calendar.invite.decline", "Decline")}
            </button>
          </div>
        </div>
      )}

      <fieldset className="form-group" disabled={readonly}>
        <label className="form-row">
          <span className="form-label">{t("calendar.event.all_day", "All day")}</span>
          <input type="checkbox" className="switch" checked={f.allDay} onChange={(ev) => set({ allDay: ev.target.checked })} />
        </label>
        <div className="form-row">
          <span className="form-label">
            <Clock size={18} /> {t("calendar.event.starts", "Starts")}
          </span>
          <div className="form-inline">
            <DateField
              value={f.startDate}
              label={t("calendar.event.start_date", "Start date")}
              onChange={(v) => {
                // the end keeps its distance from the start
                const shift = Math.round((parseYmd(v).getTime() - parseYmd(f.startDate).getTime()) / 86400000);
                set({ startDate: v, endDate: ymd(addDays(parseYmd(f.endDate), shift)) });
              }}
            />
            {!f.allDay && <TimeField value={f.startTime} label={t("calendar.event.start_time", "Start time")} onChange={(v) => set({ startTime: v, ...(f.endDate === f.startDate && v >= f.endTime ? { endTime: addHour(v) } : {}) })} />}
          </div>
        </div>
        <div className="form-row">
          <span className="form-label">
            <Clock size={18} /> {t("calendar.event.ends", "Ends")}
          </span>
          <div className="form-inline">
            <DateField value={f.endDate} min={f.startDate} label={t("calendar.event.end_date", "End date")} onChange={(v) => set({ endDate: v })} />
            {!f.allDay && <TimeField value={f.endTime} label={t("calendar.event.end_time", "End time")} onChange={(v) => set({ endTime: v })} />}
          </div>
        </div>
        {!f.allDay && (
          <div className="form-row">
            <span className="form-label">
              <Globe size={18} /> {t("calendar.event.time_zone", "Time zone")}
            </span>
            <Select
              className="zone"
              value={f.zone}
              label={t("calendar.event.time_zone", "Time zone")}
              onChange={(z) => set({ zone: z })}
              options={(allZones.includes(f.zone) ? allZones : [f.zone, ...allZones]).map((z) => ({ value: z, label: z.replaceAll("_", " ") }))}
            />
          </div>
        )}
      </fieldset>

      <fieldset className="form-group" disabled={readonly}>
        <RepeatEditor
          icon={<Repeat size={18} />}
          value={f.repeat}
          start={startDay}
          onChange={(r) => {
            setRepeatTouched(true);
            set({ repeat: r });
          }}
        />
        <div className="form-row">
          <span className="form-label">
            <Bell size={18} /> {t("calendar.event.alert", "Alert")}
          </span>
          <Select value={f.alert} label={t("calendar.event.alert", "Alert")} onChange={(v) => set({ alert: v })} options={(ALERTS.includes(f.alert) ? ALERTS : [...ALERTS, f.alert]).map((s) => ({ value: s, label: alertLabel(s) }))} />
        </div>
      </fieldset>

      <fieldset className="form-group" disabled={readonly}>
        <label className="form-row">
          <span className="form-label">
            <MapPin size={18} /> {t("calendar.event.location", "Location")}
          </span>
          <input className="row-input" value={f.location} onChange={(ev) => set({ location: ev.target.value })} placeholder={t("calendar.event.location_hint", "Add a place")} />
        </label>
        <label className="form-row">
          <span className="form-label">
            <Link size={18} /> {t("calendar.event.url", "Link")}
          </span>
          <input className="row-input" dir="ltr" type="url" inputMode="url" value={f.url} onChange={(ev) => set({ url: ev.target.value })} placeholder="https://" />
        </label>
        <label className="form-row block">
          <span className="form-label">
            <Notes size={18} /> {t("calendar.event.notes", "Notes")}
          </span>
          <textarea className="row-input notes" rows={2} value={f.notes} onChange={(ev) => set({ notes: ev.target.value })} />
        </label>
      </fieldset>

      {(others.length > 0 || (e?.attendees.length ?? 0) > 0) && (
        <fieldset className="form-group" disabled={readonly}>
          <div className="form-row block">
            <span className="form-label">
              <Users size={18} /> {t("calendar.event.invitees", "Invitees")}
            </span>
            <div className="people-chips">
              {others.map((p) => {
                const on = f.attendees.includes(p.sub);
                const status = e?.attendees.find((a) => a.sub === p.sub)?.status;
                return (
                  <button
                    type="button"
                    key={p.sub}
                    className="person-chip"
                    aria-pressed={on}
                    onClick={() => set({ attendees: on ? f.attendees.filter((x) => x !== p.sub) : [...f.attendees, p.sub] })}
                    title={status ? statusLabel(status) : undefined}
                  >
                    <span className="avatar tiny">{initials(p)}</span>
                    {p.name}
                    {on && <Check size={14} weight="bold" />}
                    {status && status !== "needs-action" && <span className={`status-dot ${status}`} aria-label={statusLabel(status)} />}
                  </button>
                );
              })}
            </div>
          </div>
          {!f.allDay && f.attendees.length > 0 && (
            <div className="form-row block">
              <span className="form-label">
                <Clock size={18} /> {t("calendar.freebusy.title", "When everyone is free")}
              </span>
              <FreeBusy
                day={f.startDate}
                at={{ start: zonedToDate(f.startDate, f.startTime, f.zone), end: zonedToDate(f.endDate, f.endTime, f.zone) }}
                people={[me.person, ...others.filter((p) => f.attendees.includes(p.sub))]}
              />
            </div>
          )}
        </fieldset>
      )}

      <fieldset className="form-group" disabled={readonly && !!e}>
        <div className="form-row">
          <span className="form-label">
            <CalIcon size={18} /> {t("calendar.event.calendar", "Calendar")}
          </span>
          {readonly ? (
            <span className="value">{cal?.name}</span>
          ) : (
            <Select value={f.calendar} label={t("calendar.event.calendar", "Calendar")} onChange={(v) => set({ calendar: v })} options={writable.map((c) => ({ value: c.id, label: c.name }))} />
          )}
        </div>
      </fieldset>

      <div className="sheet-actions">
        {e && !readonly && (
          <button type="button" className="btn pill danger-soft start" onClick={remove}>
            <Trash size={16} /> {t("calendar.event.delete", "Delete event")}
          </button>
        )}
        <button type="button" className="btn pill" onClick={close}>
          {readonly ? t("calendar.shell.close", "Close") : t("calendar.shell.cancel", "Cancel")}
        </button>
        {!readonly && (
          <button type="submit" className="btn pill primary" disabled={busy || !f.calendar}>
            {e ? t("calendar.shell.save", "Save") : t("calendar.event.add", "Add")}
          </button>
        )}
      </div>
    </form>
  );
}

const addHour = (hhmm: string) => {
  const [h, m] = hhmm.split(":").map(Number);
  return `${String(Math.min(23, h + 1)).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
};

function statusLabel(s: string) {
  switch (s) {
    case "accepted":
      return t("calendar.invite.status_accepted", "Going");
    case "declined":
      return t("calendar.invite.status_declined", "Not going");
    case "tentative":
      return t("calendar.invite.status_tentative", "Maybe");
    default:
      return t("calendar.invite.status_waiting", "Hasn't answered");
  }
}

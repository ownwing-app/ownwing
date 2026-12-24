// Calendar's left column: the small month, invitations waiting for an answer, and the calendars in
// their groups (My calendars, Family, Shared with me, Subscriptions, Other), each with its colour, a
// show/hide box and a menu (info, share, export, import, refresh, delete or leave).
import { useState } from "react";
import type { Calendar, CalEvent } from "../api";
import { addMonths, mediumDay, monthYear, startOfMonth, timeRange } from "../format";
import { CaretLeft, CaretRight, Check, Download, Info, Plus, Refresh, Rss, Share, Trash, Upload } from "../icons";
import { t } from "../i18n";
import { deleteCalendar, editCalendar, exportCalendar, importInto, isOwner, newCalendar, refreshSubscription, setHidden, shareCalendar, subscribe, canEdit } from "../manage";
import { navigate } from "../router";
import { Dropdown, MoreButton } from "../shell";
import { answer, evEnd, evStart, openEvent } from "./events";
import { MiniGrid } from "./views";

export function MiniMonth({ selected, onPick }: { selected: Date; onPick: (d: Date) => void }) {
  const [month, setMonth] = useState(() => startOfMonth(selected));
  const [seen, setSeen] = useState(selected.getTime());
  if (seen !== selected.getTime()) {
    setSeen(selected.getTime());
    setMonth(startOfMonth(selected));
  }
  return (
    <section className="mini-month" aria-label={monthYear(month)}>
      <div className="mini-head">
        <strong>{monthYear(month)}</strong>
        <button type="button" className="icon-btn small" onClick={() => setMonth(addMonths(month, -1))} aria-label={t("calendar.nav.prev_month", "Previous month")}>
          <CaretLeft size={16} />
        </button>
        <button type="button" className="icon-btn small" onClick={() => setMonth(addMonths(month, 1))} aria-label={t("calendar.nav.next_month", "Next month")}>
          <CaretRight size={16} />
        </button>
      </div>
      <MiniGrid month={month} selected={selected} onPick={onPick} />
    </section>
  );
}

type Group = { id: string; title: string; list: Calendar[]; add?: () => void; addLabel?: string };

export function groupsOf(cals: Calendar[], kind: "events" | "reminders"): Group[] {
  const mine = cals.filter((c) => c.kind === kind);
  const g: Group[] = [
    { id: "mine", title: kind === "events" ? t("calendar.side.mine", "My calendars") : t("reminders.side.mine", "My lists"), list: mine.filter((c) => c.source === "local" && c.role === "owner" && !c.family) },
    { id: "family", title: t("calendar.side.family", "Family"), list: mine.filter((c) => c.family || c.source === "family") },
    { id: "shared", title: t("calendar.side.shared", "Shared with me"), list: mine.filter((c) => c.source === "local" && c.role !== "owner" && !c.family) },
  ];
  if (kind === "events") {
    g.push({ id: "subs", title: t("calendar.side.subscriptions", "Subscriptions"), list: mine.filter((c) => c.source === "subscription") });
    g.push({ id: "other", title: t("calendar.side.other", "Other"), list: mine.filter((c) => c.source === "holidays" || c.source === "birthdays") });
  }
  return g;
}

export function CalendarMenuItems({ c }: { c: Calendar }) {
  const local = c.source === "local" || c.source === "family";
  return (
    <>
      {(isOwner(c) || (c.family && canEdit(c))) && (
        <Dropdown.Item className="menu-item" onSelect={() => editCalendar(c)}>
          <Info size={17} /> {t("calendar.manage.info", "Info")}
        </Dropdown.Item>
      )}
      {c.role === "owner" && c.source === "local" && (
        <Dropdown.Item className="menu-item" onSelect={() => shareCalendar(c)}>
          <Share size={17} /> {t("calendar.manage.share", "Share")}
        </Dropdown.Item>
      )}
      {(local || c.source === "subscription") && (
        <Dropdown.Item className="menu-item" onSelect={() => exportCalendar(c)}>
          <Download size={17} /> {t("calendar.manage.export", "Export (.ics)")}
        </Dropdown.Item>
      )}
      {local && canEdit(c) && c.kind === "events" && (
        <Dropdown.Item className="menu-item" onSelect={() => importInto(c)}>
          <Upload size={17} /> {t("calendar.manage.import", "Import a file…")}
        </Dropdown.Item>
      )}
      {c.source === "subscription" && (
        <Dropdown.Item className="menu-item" onSelect={() => void refreshSubscription(c)}>
          <Refresh size={17} /> {t("calendar.manage.refresh", "Refresh now")}
        </Dropdown.Item>
      )}
      {c.source === "holidays" || c.source === "birthdays" ? (
        <Dropdown.Item className="menu-item" onSelect={() => navigate("/settings")}>
          <Info size={17} /> {t("calendar.manage.in_settings", "Change in Settings")}
        </Dropdown.Item>
      ) : (
        <>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item danger" onSelect={() => void deleteCalendar(c)}>
            <Trash size={17} />{" "}
            {c.source === "subscription" ? t("calendar.manage.unsubscribe", "Unsubscribe") : c.role === "owner" || c.family ? t("calendar.manage.delete", "Delete") : t("calendar.manage.leave", "Leave")}
          </Dropdown.Item>
        </>
      )}
    </>
  );
}

export function CalendarList({ cals }: { cals: Calendar[] }) {
  const groups = groupsOf(cals, "events");
  return (
    <div className="cal-groups">
      {groups.map((g) =>
        g.list.length === 0 && g.id !== "mine" ? null : (
          <section key={g.id}>
            <div className="cal-group-head">
              <h3 className="side-title">{g.title}</h3>
              {g.id === "mine" && (
                <MoreButton className="icon-btn small" label={t("calendar.side.add", "Add a calendar")}>
                  <Dropdown.Item className="menu-item" onSelect={() => newCalendar("events")}>
                    <Plus size={17} /> {t("calendar.manage.new", "New calendar")}
                  </Dropdown.Item>
                  <Dropdown.Item className="menu-item" onSelect={subscribe}>
                    <Rss size={17} /> {t("calendar.subscribe.title", "New subscription")}
                  </Dropdown.Item>
                </MoreButton>
              )}
            </div>
            <ul className="cal-list">
              {g.list.map((c) => (
                <li key={c.id} className="cal-row" style={{ "--c": c.color } as React.CSSProperties}>
                  <label className="cal-check">
                    <input type="checkbox" checked={!c.hidden} onChange={(e) => void setHidden(c, !e.target.checked)} />
                    <span className="cal-box" aria-hidden>
                      <Check size={13} weight="bold" />
                    </span>
                    <span className="cal-name">{c.name}</span>
                  </label>
                  {c.grants.length > 0 && <Share size={14} className="cal-shared" aria-label={t("calendar.side.is_shared", "Shared")} />}
                  <MoreButton className="icon-btn small cal-more" label={t("calendar.side.options", "Options for {name}", { name: c.name })}>
                    <CalendarMenuItems c={c} />
                  </MoreButton>
                </li>
              ))}
            </ul>
          </section>
        ),
      )}
    </div>
  );
}

/** Invitations waiting for an answer, each with Accept / Maybe / Decline. */
export function InvitationList({ invitations, compact = false }: { invitations: CalEvent[]; compact?: boolean }) {
  if (!invitations.length) return compact ? null : <p className="muted pad">{t("calendar.invite.none", "No invitations waiting.")}</p>;
  return (
    <ul className={compact ? "invites compact" : "invites"}>
      {invitations.map((e) => (
        <li key={`${e.id}|${e.occurrence}`} className="invite panel">
          <button type="button" className="invite-text" onClick={() => openEvent(e)}>
            <strong>{e.title}</strong>
            <span className="muted figures">{e.allDay ? mediumDay(evStart(e)) : t("calendar.invite.when", "{day} · {time}", { day: mediumDay(evStart(e)), time: timeRange(evStart(e), evEnd(e)) })}</span>
            {e.organizer && <span className="muted">{t("calendar.invite.from", "{name} invited you", { name: e.organizer.name })}</span>}
          </button>
          <div className="invite-btns">
            <button type="button" className="chip-btn" onClick={() => void answer(e, "accepted")}>
              {t("calendar.invite.accept", "Accept")}
            </button>
            <button type="button" className="chip-btn" onClick={() => void answer(e, "tentative")}>
              {t("calendar.invite.maybe_btn", "Maybe")}
            </button>
            <button type="button" className="chip-btn danger" onClick={() => void answer(e, "declined")}>
              {t("calendar.invite.decline", "Decline")}
            </button>
          </div>
        </li>
      ))}
    </ul>
  );
}

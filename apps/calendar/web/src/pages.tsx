// The pages both apps share: Settings (the Apple Settings structure: You · the app's groups · Other
// devices · General · Sign out) and the search results.
import { Select } from "./controls";
import { useState, type ReactNode } from "react";
import { toast } from "sonner";
import { api, signOut, type Me, type SearchItem, type Settings } from "./api";
import { invalidate, useData } from "./data";
import { addDays, mediumDay, setWeekStart, startOfWeek, time, toDate, weekdayLong } from "./format";
import { Bell, Calendar as CalIcon, CaretRight, Checklist, Gift, Globe, Palette, SignOut, UserCircle } from "./icons";
import { t } from "./i18n";
import { navigate } from "./router";
import { initials, openAccount, PageHead } from "./shell";
import { fail } from "./undo";

function Group({ title, foot, children }: { title?: string; foot?: ReactNode; children: ReactNode }) {
  return (
    <section className="group">
      {title && <h2 className="group-head">{title}</h2>}
      <ul className="cells">{children}</ul>
      {foot && <p className="group-foot">{foot}</p>}
    </section>
  );
}

export function SettingsPage({ me }: { me: Me }) {
  const calendar = me.app === "calendar";
  const { data: settings } = useData<Settings>("settings", api.settings);
  const { data: countries = [] } = useData("countries", api.countries);
  const [perm, setPerm] = useState(() => ("Notification" in window ? Notification.permission : "denied"));
  const s = settings ?? me.settings;
  const save = async (p: Partial<Settings>) => {
    try {
      const next = await api.saveSettings(p);
      setWeekStart(next.weekStart);
      invalidate("settings", "calendars", "events:");
    } catch (e) {
      fail(e);
    }
  };
  const week = startOfWeek(new Date());
  const sunday = addDays(week, -week.getDay());
  return (
    <div className="page settings">
      <PageHead title={t("calendar.shell.settings", "Settings")} />
      <Group>
        <li>
          <button type="button" className="row tall" onClick={openAccount}>
            <span className="avatar big">{initials(me.person)}</span>
            <span className="text">
              <span className="strong">{me.person.name}</span>
              <span className="sub">{t("calendar.settings.you_sub", "OwnWing account, devices and sign-in")}</span>
            </span>
            <CaretRight className="chev flip" size={16} />
          </button>
        </li>
      </Group>
      {calendar && (
        <Group title={t("calendar.settings.calendar", "Calendar")} foot={t("calendar.settings.calendar_foot", "Holidays and birthdays show as read-only calendars. These settings are yours, on every device.")}>
          <li className="with-chip">
            <div className="row">
              <span className="icon-chip red">
                <CalIcon size={17} />
              </span>
              <span className="text">{t("calendar.settings.holidays", "Holidays")}</span>
              <Select
                look="value"
                value={s.holidays ?? ""}
                onChange={(v) => void save({ holidays: v || null })}
                label={t("calendar.settings.holidays", "Holidays")}
                options={[{ value: "", label: t("calendar.settings.holidays_none", "None") }, ...countries.map((c) => ({ value: c.code, label: c.name }))]}
              />
            </div>
          </li>
          <li className="with-chip">
            <label className="row">
              <span className="icon-chip">
                <Gift size={17} />
              </span>
              <span className="text">{t("calendar.settings.birthdays", "Birthdays")}</span>
              <input type="checkbox" className="switch" checked={s.birthdays} onChange={(e) => void save({ birthdays: e.target.checked })} />
            </label>
          </li>
          <li className="with-chip">
            <div className="row">
              <span className="icon-chip blue">
                <CalIcon size={17} />
              </span>
              <span className="text">{t("calendar.settings.week_start", "Week starts on")}</span>
              <Select
                look="value"
                value={s.weekStart === null ? "" : String(s.weekStart)}
                onChange={(v) => void save({ weekStart: v === "" ? null : Number(v) })}
                label={t("calendar.settings.week_start", "Week starts on")}
                options={[{ value: "", label: t("calendar.settings.week_auto", "Automatic") }, ...Array.from({ length: 7 }, (_, i) => ({ value: String(i), label: weekdayLong(addDays(sunday, i)) }))]}
              />
            </div>
          </li>
        </Group>
      )}
      {calendar && (
        <Group title={t("calendar.settings.alerts", "Alerts")} foot={t("calendar.settings.alerts_foot", "While Calendar is open in this browser, it shows an alert before events that have one. This setting is this browser's.")}>
          <li className="with-chip">
            <div className="row">
              <span className="icon-chip red">
                <Bell size={17} />
              </span>
              <span className="text">{t("calendar.settings.browser_alerts", "Alerts in this browser")}</span>
              {perm === "granted" ? (
                <span className="value">{t("calendar.settings.alerts_on", "On")}</span>
              ) : perm === "denied" ? (
                <span className="value">{t("calendar.settings.alerts_blocked", "Blocked by the browser")}</span>
              ) : (
                <button
                  type="button"
                  className="btn pill small"
                  onClick={() =>
                    void Notification.requestPermission().then((p) => {
                      setPerm(p);
                      if (p === "granted") toast(t("calendar.settings.alerts_ready", "Alerts are on in this browser"));
                    })
                  }
                >
                  {t("calendar.settings.alerts_turn_on", "Turn on")}
                </button>
              )}
            </div>
          </li>
        </Group>
      )}
      <Group
        title={t("calendar.settings.devices", "Other devices")}
        foot={t("calendar.settings.devices_foot", "Add this account to your phone's or computer's own calendar app (CalDAV) with this address, your username and an app password from your OwnWing account.")}
      >
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip green">{calendar ? <CalIcon size={17} /> : <Checklist size={17} />}</span>
            <span className="text">{t("calendar.settings.dav_address", "Server address")}</span>
            <bdi className="value" dir="ltr">
              {me.dav.url}
            </bdi>
          </div>
        </li>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip">
              <UserCircle size={17} />
            </span>
            <span className="text">{t("calendar.settings.dav_username", "Username")}</span>
            <bdi className="value" dir="ltr">
              {me.dav.username}
            </bdi>
          </div>
        </li>
      </Group>
      <Group title={t("calendar.settings.general", "General")} foot={t("calendar.settings.general_foot", "Light or dark and your language are set once in your OwnWing account, for every app.")}>
        <li className="with-chip">
          <button type="button" className="row" onClick={openAccount}>
            <span className="icon-chip indigo">
              <Palette size={17} />
            </span>
            <span className="text">{t("calendar.settings.appearance", "Light or dark")}</span>
            <CaretRight className="chev flip" size={16} />
          </button>
        </li>
        <li className="with-chip">
          <button type="button" className="row" onClick={openAccount}>
            <span className="icon-chip cyan">
              <Globe size={17} />
            </span>
            <span className="text">{t("calendar.settings.language", "Language")}</span>
            <CaretRight className="chev flip" size={16} />
          </button>
        </li>
      </Group>
      <Group>
        <li>
          <button type="button" className="row danger center" onClick={signOut}>
            <SignOut size={17} /> {t("calendar.shell.sign_out", "Sign out")}
          </button>
        </li>
      </Group>
    </div>
  );
}

export function SearchPage() {
  const q = new URLSearchParams(location.search).get("q") ?? "";
  const { data, error } = useData<SearchItem[]>(q ? `search:${q}` : null, () => api.search(q));
  return (
    <div className="page">
      <PageHead title={q ? t("calendar.search.title", "Results for “{q}”", { q }) : t("calendar.shell.search", "Search")} />
      {!q ? null : error ? (
        <p className="muted">{error.message}</p>
      ) : !data ? (
        <div className="skeleton-list">
          <div className="sk-row">
            <div className="sk-line" style={{ width: "40%" }} />
          </div>
        </div>
      ) : data.length === 0 ? (
        <div className="empty">
          <strong>{t("calendar.search.none", "Nothing found")}</strong>
          <p>{t("calendar.search.none_text", "Try other words.")}</p>
        </div>
      ) : (
        <ul className="cells">
          {data.map((it) => (
            <li key={it.id}>
              <button type="button" className="row" onClick={() => navigate(it.url)}>
                <span className="text">
                  <span className="strong">{it.title}</span>
                  {it.subtitle && <span className="sub">{it.subtitle}</span>}
                </span>
                {it.date && <span className="value figures">{it.date.length <= 10 ? mediumDay(toDate(it.date)) : t("calendar.search.date_time", "{day}, {time}", { day: mediumDay(toDate(it.date)), time: time(toDate(it.date)) })}</span>}
                <CaretRight className="chev flip" size={16} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

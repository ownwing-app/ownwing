// Calendars and lists, the same in both apps: new, rename / colour / icon, share (a person or the
// whole family, viewer or editor), export (.ics), import (a file), subscribe (a URL), refresh, delete
// or leave. Every dialog goes through ui.tsx's host.
import { useRef, useState } from "react";
import { Select } from "./controls";
import { toast } from "sonner";
import { api, type Calendar, type Grant, type Person } from "./api";
import { invalidate, useData } from "./data";
import { Bag, Book, Bookmark, Box, Calendar as CalendarIcon, Cart, Case, Check, Cup, Dumbbell, Flag, Gift, Heart, House, ListBullets, Star, Tag, X, type Icon } from "./icons";
import { t } from "./i18n";
import { ask, openDialog } from "./ui";
import { fail } from "./undo";

/** The brand's nine: coral, orange, gold, lime, green, teal, blue, violet, pink, steel. */
export const COLORS = ["#ff6152", "#ff9a3d", "#ffc83d", "#a3d43b", "#2dbe8d", "#17b8c4", "#36a9ff", "#9a7bff", "#ff7fa8", "#8fa9cc"];

/** A list's symbol, by the name the server keeps (`icon`). */
export const LIST_ICONS: Record<string, Icon> = {
  list: ListBullets,
  cart: Cart,
  house: House,
  work: Case,
  book: Book,
  heart: Heart,
  gift: Gift,
  bag: Bag,
  sport: Dumbbell,
  cup: Cup,
  box: Box,
  bookmark: Bookmark,
  tag: Tag,
  star: Star,
  flag: Flag,
  calendar: CalendarIcon,
};
export const listIcon = (name: string | null) => LIST_ICONS[name ?? "list"] ?? ListBullets;

const KEYS = ["calendars", "events:", "reminders", "counts"];
export const refreshAll = () => invalidate(...KEYS);

export const canEdit = (c: Calendar) => !c.readonly && c.role !== "viewer";
export const isOwner = (c: Calendar) => c.role === "owner" && (c.source === "local" || c.source === "subscription");

function Swatches({ value, onChange }: { value: string; onChange: (c: string) => void }) {
  return (
    <div className="swatches" role="radiogroup" aria-label={t("calendar.manage.color", "Colour")}>
      {COLORS.map((c) => (
        <button type="button" key={c} role="radio" aria-checked={value === c} className={value === c ? "swatch on" : "swatch"} style={{ background: c }} onClick={() => onChange(c)} aria-label={c}>
          {value === c && <Check size={16} weight="bold" />}
        </button>
      ))}
    </div>
  );
}

function CalendarForm({ cal, kind, close }: { cal?: Calendar; kind: "events" | "reminders"; close: () => void }) {
  const [name, setName] = useState(cal?.name ?? "");
  const [color, setColor] = useState(cal?.color ?? (kind === "reminders" ? "#2dbe8d" : "#ff6152"));
  const [icon, setIcon] = useState(cal?.icon ?? "list");
  const [family, setFamily] = useState(false);
  const [busy, setBusy] = useState(false);
  const save = async () => {
    if (!name.trim()) return;
    setBusy(true);
    try {
      if (cal) await api.updateCalendar(cal.id, { name: name.trim(), color, icon: kind === "reminders" ? icon : undefined });
      else await api.createCalendar({ name: name.trim(), color, kind, icon: kind === "reminders" ? icon : null, family });
      refreshAll();
      close();
    } catch (e) {
      fail(e);
      setBusy(false);
    }
  };
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <input className="field" autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder={t("calendar.manage.name", "Name")} aria-label={t("calendar.manage.name", "Name")} />
      <p className="form-caption">{t("calendar.manage.color", "Colour")}</p>
      <Swatches value={color} onChange={setColor} />
      {kind === "reminders" && (
        <>
          <p className="form-caption">{t("reminders.manage.icon", "Symbol")}</p>
          <div className="icon-grid" role="radiogroup" aria-label={t("reminders.manage.icon", "Symbol")}>
            {Object.entries(LIST_ICONS).map(([k, I]) => (
              <button type="button" key={k} role="radio" aria-checked={icon === k} className={icon === k ? "icon-choice on" : "icon-choice"} style={icon === k ? { background: color } : undefined} onClick={() => setIcon(k)} aria-label={k}>
                <I size={18} />
              </button>
            ))}
          </div>
        </>
      )}
      {!cal && (
        <label className="check-row">
          <input type="checkbox" checked={family} onChange={(e) => setFamily(e.target.checked)} />
          {kind === "reminders" ? t("reminders.manage.family", "A family list: everyone in the household can see and change it") : t("calendar.manage.family", "A family calendar: everyone in the household can see and change it")}
        </label>
      )}
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("calendar.shell.cancel", "Cancel")}
        </button>
        <button type="submit" className="btn pill primary" disabled={busy || !name.trim()}>
          {cal ? t("calendar.shell.save", "Save") : t("calendar.manage.create", "Create")}
        </button>
      </div>
    </form>
  );
}

export const newCalendar = (kind: "events" | "reminders") =>
  openDialog(kind === "reminders" ? t("reminders.manage.new", "New list") : t("calendar.manage.new", "New calendar"), (close) => <CalendarForm kind={kind} close={close} />);

export const editCalendar = (cal: Calendar) =>
  openDialog(cal.kind === "reminders" ? t("reminders.manage.edit", "List info") : t("calendar.manage.edit", "Calendar info"), (close) => <CalendarForm cal={cal} kind={cal.kind} close={close} />);

const roles = (): { value: Grant["role"]; label: string }[] => [
  { value: "viewer", label: t("calendar.share.viewer", "Can view") },
  { value: "editor", label: t("calendar.share.editor", "Can edit") },
];

function ShareForm({ cal, close }: { cal: Calendar; close: () => void }) {
  const { data: people = [] } = useData<Person[]>("people", api.people);
  const [grants, setGrants] = useState<Grant[]>(cal.grants);
  const [who, setWho] = useState("");
  const [role, setRole] = useState<Grant["role"]>("viewer");
  const [busy, setBusy] = useState(false);
  const others = people.filter((p) => p.sub !== cal.owner.sub);
  const nameOf = (g: Grant) => (g.grantee.kind === "family" ? t("calendar.share.family", "Everyone in the family") : (people.find((p) => p.sub === g.grantee.sub)?.name ?? g.grantee.sub));
  const taken = (sub: string) => grants.some((g) => (sub === "_family" ? g.grantee.kind === "family" : g.grantee.sub === sub && g.grantee.kind === "person"));
  const add = () => {
    if (!who || taken(who)) return;
    setGrants([...grants, { grantee: who === "_family" ? { kind: "family", sub: "" } : { kind: "person", sub: who }, role }]);
    setWho("");
  };
  const save = async () => {
    setBusy(true);
    try {
      await api.setGrants(cal.id, grants);
      refreshAll();
      toast(t("calendar.share.saved", "Sharing saved"));
      close();
    } catch (e) {
      fail(e);
      setBusy(false);
    }
  };
  return (
    <>
      <ul className="share-list">
        {grants.length === 0 && <li className="muted share-empty">{t("calendar.share.none", "Only you can see it.")}</li>}
        {grants.map((g, i) => (
          <li key={`${g.grantee.kind}${g.grantee.sub}`}>
            <span className="share-name">{nameOf(g)}</span>
            <Select value={g.role} label={t("calendar.share.role", "What they can do")} onChange={(role) => setGrants(grants.map((x, j) => (j === i ? { ...x, role } : x)))} options={roles()} />
            <button type="button" className="icon-btn small" onClick={() => setGrants(grants.filter((_, j) => j !== i))} aria-label={t("calendar.share.remove", "Stop sharing with {name}", { name: nameOf(g) })}>
              <X size={16} />
            </button>
          </li>
        ))}
      </ul>
      <div className="share-add">
        <Select
          value={who}
          label={t("calendar.share.with", "Share with")}
          onChange={setWho}
          options={[
            { value: "", label: t("calendar.share.pick", "Add a person…") },
            ...(taken("_family") ? [] : [{ value: "_family", label: t("calendar.share.family", "Everyone in the family") }]),
            ...others.filter((p) => !taken(p.sub)).map((p) => ({ value: p.sub, label: p.name })),
          ]}
        />
        <Select value={role} label={t("calendar.share.role", "What they can do")} onChange={setRole} options={roles()} />
        <button type="button" className="btn pill" onClick={add} disabled={!who}>
          {t("calendar.share.add", "Add")}
        </button>
      </div>
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("calendar.shell.cancel", "Cancel")}
        </button>
        <button type="button" className="btn pill primary" onClick={save} disabled={busy}>
          {t("calendar.shell.save", "Save")}
        </button>
      </div>
    </>
  );
}

export const shareCalendar = (cal: Calendar) => openDialog(t("calendar.share.title", "Share “{name}”", { name: cal.name }), (close) => <ShareForm cal={cal} close={close} />, { wide: true });

export async function deleteCalendar(cal: Calendar) {
  const mine = cal.role === "owner" || cal.family;
  const sub = cal.source === "subscription";
  const title = sub
    ? t("calendar.manage.unsubscribe_title", "Unsubscribe from “{name}”?", { name: cal.name })
    : mine
      ? cal.kind === "reminders"
        ? t("reminders.manage.delete_title", "Delete “{name}”?", { name: cal.name })
        : t("calendar.manage.delete_title", "Delete “{name}”?", { name: cal.name })
      : t("calendar.manage.leave_title", "Leave “{name}”?", { name: cal.name });
  const body = sub
    ? t("calendar.manage.unsubscribe_body", "Its events leave your calendar. You can subscribe again with its address.")
    : mine
      ? cal.kind === "reminders"
        ? t("reminders.manage.delete_body", "Every reminder in it is deleted, for everyone it's shared with.")
        : t("calendar.manage.delete_body", "Every event in it is deleted, for everyone it's shared with.")
      : t("calendar.manage.leave_body", "It stops showing here. Its owner can share it with you again.");
  const action = sub ? t("calendar.manage.unsubscribe", "Unsubscribe") : mine ? t("calendar.manage.delete", "Delete") : t("calendar.manage.leave", "Leave");
  const ok = await ask(title, body, [{ value: "yes", label: action, danger: true }]);
  if (!ok) return;
  try {
    await api.deleteCalendar(cal.id);
    refreshAll();
  } catch (e) {
    fail(e);
  }
}

export async function setHidden(cal: Calendar, hidden: boolean) {
  try {
    await api.updateCalendar(cal.id, { hidden });
  } catch (e) {
    fail(e);
  }
  refreshAll();
}

/** Download a calendar as one .ics file. */
export function exportCalendar(cal: Calendar) {
  const a = document.createElement("a");
  a.href = api.exportUrl(cal.id);
  a.download = `${cal.name}.ics`;
  a.rel = "noopener";
  document.body.appendChild(a);
  a.click();
  a.remove();
}

/** Pick an .ics file and add its events to the calendar. */
export function importInto(cal: Calendar) {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = ".ics,text/calendar";
  input.onchange = async () => {
    const file = input.files?.[0];
    if (!file) return;
    try {
      const r = await api.importIcs(cal.id, await file.text());
      toast(t("calendar.manage.imported", "{imported, plural, one {# event imported} other {# events imported}}{skipped, plural, =0 {} one {, # skipped} other {, # skipped}}", r));
      refreshAll();
    } catch (e) {
      fail(e);
    }
  };
  input.click();
}

function SubscribeForm({ close }: { close: () => void }) {
  const [url, setUrl] = useState("");
  const [name, setName] = useState("");
  const [color, setColor] = useState(COLORS[4]);
  const [busy, setBusy] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const save = async () => {
    if (!url.trim()) return;
    setBusy(true);
    try {
      await api.subscribe({ url: url.trim(), name: name.trim() || undefined, color });
      refreshAll();
      close();
    } catch (e) {
      fail(e);
      setBusy(false);
    }
  };
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <p className="sheet-body">{t("calendar.subscribe.body", "A calendar someone publishes on the web (an .ics or webcal:// address). It stays read-only and refreshes by itself.")}</p>
      <input ref={field} className="field" autoFocus dir="ltr" type="url" inputMode="url" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="webcal://example.com/calendar.ics" aria-label={t("calendar.subscribe.url", "Address")} />
      <input className="field gap" value={name} onChange={(e) => setName(e.target.value)} placeholder={t("calendar.subscribe.name", "Name (optional)")} aria-label={t("calendar.subscribe.name", "Name (optional)")} />
      <p className="form-caption">{t("calendar.manage.color", "Colour")}</p>
      <Swatches value={color} onChange={setColor} />
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("calendar.shell.cancel", "Cancel")}
        </button>
        <button type="submit" className="btn pill primary" disabled={busy || !url.trim()}>
          {t("calendar.subscribe.go", "Subscribe")}
        </button>
      </div>
    </form>
  );
}

export const subscribe = () => openDialog(t("calendar.subscribe.title", "New subscription"), (close) => <SubscribeForm close={close} />);

export async function refreshSubscription(cal: Calendar) {
  try {
    await api.refresh(cal.id);
    refreshAll();
    toast(t("calendar.subscribe.refreshed", "“{name}” is up to date", { name: cal.name }));
  } catch (e) {
    fail(e);
  }
}


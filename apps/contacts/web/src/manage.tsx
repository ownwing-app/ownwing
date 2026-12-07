// Address books and groups: new, rename / colour, share (a person or the whole family, viewer or
// editor), export, import (a file), delete or leave; groups (labels on contacts): new, rename,
// delete, who is in them. Every dialog goes through ui.tsx's host.
import { useMemo, useState } from "react";
import { toast } from "sonner";
import { api, download, type Book, type Contact, type Format, type Grant, type Person } from "./api";
import { matches } from "./contacts";
import { Avatar } from "./card";
import { invalidate, useData } from "./data";
import { Check, X } from "./icons";
import { t } from "./i18n";
import { ask, openDialog } from "./ui";
import { fail } from "./undo";
import { Select } from "./select";

export const COLORS = ["#34c759", "#0a84ff", "#ff9500", "#ff3b30", "#ffcc00", "#64d2ff", "#5e5ce6", "#bf5af2", "#ff2d55", "#a2845e"];

const KEYS = ["books", "contacts", "duplicates", "photos"];
export const refreshAll = () => invalidate(...KEYS);

export const canEdit = (b: Book) => !b.readonly && b.role !== "viewer";
export const isOwner = (b: Book) => b.role === "owner" && !b.family;

function Swatches({ value, onChange }: { value: string; onChange: (c: string) => void }) {
  return (
    <div className="swatches" role="radiogroup" aria-label={t("contacts.manage.color", "Colour")}>
      {COLORS.map((c) => (
        <button type="button" key={c} role="radio" aria-checked={value === c} className={value === c ? "swatch on" : "swatch"} style={{ background: c }} onClick={() => onChange(c)} aria-label={c}>
          {value === c && <Check size={16} weight="bold" />}
        </button>
      ))}
    </div>
  );
}

function BookForm({ book, close }: { book?: Book; close: () => void }) {
  const [name, setName] = useState(book?.name ?? "");
  const [color, setColor] = useState(book?.color ?? COLORS[0]);
  const [family, setFamily] = useState(false);
  const [busy, setBusy] = useState(false);
  const save = async () => {
    if (!name.trim()) return;
    setBusy(true);
    try {
      if (book) await api.updateBook(book.id, { name: name.trim(), color });
      else await api.createBook({ name: name.trim(), color, family });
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
      <input className="field" autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder={t("contacts.manage.name", "Name")} aria-label={t("contacts.manage.name", "Name")} />
      <p className="form-caption">{t("contacts.manage.color", "Colour")}</p>
      <Swatches value={color} onChange={setColor} />
      {!book && (
        <label className="check-row">
          <input type="checkbox" checked={family} onChange={(e) => setFamily(e.target.checked)} />
          {t("contacts.manage.family", "A family address book: everyone in the household can see and change it")}
        </label>
      )}
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("contacts.shell.cancel", "Cancel")}
        </button>
        <button type="submit" className="btn pill primary" disabled={busy || !name.trim()}>
          {book ? t("contacts.shell.save", "Save") : t("contacts.manage.create", "Create")}
        </button>
      </div>
    </form>
  );
}

export const newBook = () => openDialog(t("contacts.manage.new", "New address book"), (close) => <BookForm close={close} />);
export const editBook = (b: Book) => openDialog(t("contacts.manage.edit", "Address book info"), (close) => <BookForm book={b} close={close} />);

function ShareForm({ book, close }: { book: Book; close: () => void }) {
  const { data: people = [] } = useData<Person[]>("people", api.people);
  const [grants, setGrants] = useState<Grant[]>(book.grants);
  const [who, setWho] = useState("");
  const [role, setRole] = useState<Grant["role"]>("viewer");
  const [busy, setBusy] = useState(false);
  const others = people.filter((p) => p.sub !== book.owner.sub);
  const nameOf = (g: Grant) => (g.grantee.kind === "family" ? t("contacts.share.family", "Everyone in the family") : (people.find((p) => p.sub === g.grantee.sub)?.name ?? g.grantee.sub));
  const taken = (sub: string) => grants.some((g) => (sub === "_family" ? g.grantee.kind === "family" : g.grantee.sub === sub && g.grantee.kind === "person"));
  const add = () => {
    if (!who || taken(who)) return;
    setGrants([...grants, { grantee: who === "_family" ? { kind: "family", sub: "" } : { kind: "person", sub: who }, role }]);
    setWho("");
  };
  const save = async () => {
    setBusy(true);
    try {
      await api.setGrants(book.id, grants);
      refreshAll();
      toast(t("contacts.share.saved", "Sharing saved"));
      close();
    } catch (e) {
      fail(e);
      setBusy(false);
    }
  };
  const roleOptions = [
    { value: "viewer", label: t("contacts.share.viewer", "Can view") },
    { value: "editor", label: t("contacts.share.editor", "Can edit") },
  ];
  return (
    <>
      <ul className="share-list">
        {grants.length === 0 && <li className="muted share-empty">{t("contacts.share.none", "Only you can see it.")}</li>}
        {grants.map((g, i) => (
          <li key={`${g.grantee.kind}${g.grantee.sub}`}>
            <span className="share-avatar" aria-hidden="true">{nameOf(g).slice(0, 1).toUpperCase()}</span>
            <span className="share-name">{nameOf(g)}</span>
            <Select className="share-role" value={g.role} onChange={(v) => setGrants(grants.map((x, k) => (k === i ? { ...x, role: v as Grant["role"] } : x)))} label={t("contacts.share.role", "What they can do")} options={roleOptions} />
            <button type="button" className="icon-btn small" onClick={() => setGrants(grants.filter((_, j) => j !== i))} aria-label={t("contacts.share.remove", "Stop sharing with {name}", { name: nameOf(g) })}>
              <X size={16} />
            </button>
          </li>
        ))}
      </ul>
      <div className="share-add">
        <Select className="share-who" value={who} onChange={setWho} label={t("contacts.share.with", "Share with")} options={[
          { value: "", label: t("contacts.share.pick", "Add a person…") },
          ...(taken("_family") ? [] : [{ value: "_family", label: t("contacts.share.family", "Everyone in the family") }]),
          ...others.filter((p) => !taken(p.sub)).map((p) => ({ value: p.sub, label: p.name })),
        ]} />
        <Select className="share-role" value={role} onChange={(v) => setRole(v as Grant["role"])} label={t("contacts.share.role", "What they can do")} options={roleOptions} />
        <button type="button" className="btn pill" onClick={add} disabled={!who}>
          {t("contacts.share.add", "Add")}
        </button>
      </div>
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("contacts.shell.cancel", "Cancel")}
        </button>
        <button type="button" className="btn pill primary" onClick={save} disabled={busy}>
          {t("contacts.shell.save", "Save")}
        </button>
      </div>
    </>
  );
}

export const shareBook = (b: Book) => openDialog(t("contacts.share.title", "Share “{name}”", { name: b.name }), (close) => <ShareForm book={b} close={close} />, { wide: true });

export async function deleteBook(b: Book) {
  const mine = b.role === "owner" || b.family;
  const title = mine ? t("contacts.manage.delete_title", "Delete “{name}”?", { name: b.name }) : t("contacts.manage.leave_title", "Leave “{name}”?", { name: b.name });
  const body = mine ? t("contacts.manage.delete_body", "Every contact in it is deleted, for everyone it's shared with.") : t("contacts.manage.leave_body", "It stops showing here. Its owner can share it with you again.");
  const ok = await ask(title, body, [{ value: "yes", label: mine ? t("contacts.manage.delete", "Delete") : t("contacts.manage.leave", "Leave"), danger: true }]);
  if (!ok) return;
  try {
    await api.deleteBook(b.id);
    refreshAll();
  } catch (e) {
    fail(e);
  }
}

const EXT: Record<Format, string> = { vcard: "vcf", csv: "csv" };
export const exportBook = (b: Book, format: Format) => download(api.bookExportUrl(b.id, format), `${b.name}.${EXT[format]}`);
export const exportAll = (format: Format, book?: Book) => download(api.exportAllUrl(format, book?.id), `${book?.name ?? "Contacts"}.${EXT[format]}`);
export const exportContact = (c: Contact, format: Format) => download(api.contactExportUrl(c.id, format), `${c.displayName || "contact"}.${EXT[format]}`);

/** Pick a file and add its contacts to the book (vCard, Google CSV or Outlook CSV: the server tells which). */
export function importInto(b: Book) {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = ".vcf,.vcard,.csv,text/vcard,text/csv";
  input.onchange = async () => {
    const file = input.files?.[0];
    if (!file) return;
    try {
      const r = await api.importFile(b.id, file);
      toast(t("contacts.manage.imported", "{imported, plural, one {# contact imported} other {# contacts imported}}{skipped, plural, =0 {} one {, # skipped} other {, # skipped}}", r));
      refreshAll();
    } catch (e) {
      fail(e);
    }
  };
  input.click();
}

// ---------- groups ----------

function NameForm({ initial, label, action, onSave, close }: { initial: string; label: string; action: string; onSave: (name: string) => Promise<void>; close: () => void }) {
  const [name, setName] = useState(initial);
  const [busy, setBusy] = useState(false);
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (!name.trim()) return;
        setBusy(true);
        onSave(name.trim()).then(close, (err) => {
          fail(err);
          setBusy(false);
        });
      }}
    >
      <input className="field" autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder={label} aria-label={label} />
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("contacts.shell.cancel", "Cancel")}
        </button>
        <button type="submit" className="btn pill primary" disabled={busy || !name.trim()}>
          {action}
        </button>
      </div>
    </form>
  );
}

export const renameGroup = (name: string, then: (to: string) => void) =>
  openDialog(t("contacts.group.rename", "Rename the group"), (close) => (
    <NameForm
      initial={name}
      label={t("contacts.group.name", "Group name")}
      action={t("contacts.shell.save", "Save")}
      close={close}
      onSave={async (to) => {
        if (to === name) return;
        await api.renameGroup(name, to);
        refreshAll();
        then(to);
      }}
    />
  ));

export async function deleteGroup(name: string, then: () => void) {
  const ok = await ask(t("contacts.group.delete_title", "Delete the group “{name}”?", { name }), t("contacts.group.delete_body", "The label leaves its contacts. The contacts stay."), [
    { value: "yes", label: t("contacts.manage.delete", "Delete"), danger: true },
  ]);
  if (!ok) return;
  try {
    await api.deleteGroup(name);
    refreshAll();
    then();
  } catch (e) {
    fail(e);
  }
}

/** Who is in a group: tick the people, Save adds and removes the difference. */
function MembersForm({ name, fixed, all, close, then }: { name: string; fixed: boolean; all: Contact[]; close: () => void; then: (n: string) => void }) {
  const [title, setTitle] = useState(name);
  const current = useMemo(() => new Set(all.filter((c) => c.groups.includes(name)).map((c) => c.id)), [all, name]);
  const [on, setOn] = useState<Set<string>>(() => new Set(current));
  const [q, setQ] = useState("");
  const [busy, setBusy] = useState(false);
  const shown = all.filter((c) => !c.readonly && matches(c, q));
  const save = async () => {
    const group = title.trim();
    if (!group) return;
    setBusy(true);
    try {
      const add = [...on].filter((id) => !current.has(id));
      const remove = [...current].filter((id) => !on.has(id));
      if (add.length || remove.length) await api.groupMembers(group, add, remove);
      refreshAll();
      then(group);
      close();
    } catch (e) {
      fail(e);
      setBusy(false);
    }
  };
  return (
    <>
      {!fixed && <input className="field" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} placeholder={t("contacts.group.name", "Group name")} aria-label={t("contacts.group.name", "Group name")} />}
      <input className="field gap" type="search" value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("contacts.group.find", "Find someone")} aria-label={t("contacts.group.find", "Find someone")} />
      <ul className="pick-list">
        {shown.map((c) => (
          <li key={c.id}>
            <label className="pick-row">
              <input
                type="checkbox"
                checked={on.has(c.id)}
                onChange={(e) => {
                  const next = new Set(on);
                  if (e.target.checked) next.add(c.id);
                  else next.delete(c.id);
                  setOn(next);
                }}
              />
              <Avatar c={c} size={30} />
              <span className="pick-name">{c.displayName}</span>
            </label>
          </li>
        ))}
        {shown.length === 0 && <li className="muted share-empty">{t("contacts.search.none", "Nothing found")}</li>}
      </ul>
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("contacts.shell.cancel", "Cancel")}
        </button>
        <button type="button" className="btn pill primary" onClick={save} disabled={busy || !title.trim()}>
          {t("contacts.shell.save", "Save")}
        </button>
      </div>
    </>
  );
}

/** Add or remove people of an existing group, or (name empty) make a new one. */
export const editMembers = (name: string, all: Contact[], then: (n: string) => void) =>
  openDialog(name ? t("contacts.group.members", "People in “{name}”", { name }) : t("contacts.group.new", "New group"), (close) => <MembersForm name={name} fixed={!!name} all={all} close={close} then={then} />, { wide: true });

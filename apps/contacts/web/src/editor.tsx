// The card's form: name parts, photo, work, phones, emails, addresses, links, birthday and dates,
// relations, notes, groups, favourite, the address book, the Photos link. One draft in state; Save
// sends the whole of it (lists replace the lists), with the `etag` it started from.
import { useRef, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { api, type Address, type Book, type Contact, type ContactInput, type Labeled, type PhotosPerson } from "./api";
import { Avatar } from "./card";
import { blank, joinDate, labelName, LABELS, parseDate, pad, type LabelKind } from "./contacts";
import { invalidate, useData } from "./data";
import { Camera, CaretDown, Eye, Plus, Star, X } from "./icons";
import { t } from "./i18n";
import { canEdit, refreshAll } from "./manage";
import { Select } from "./select";
import { openDialog } from "./ui";
import { fail } from "./undo";

type Draft = Required<ContactInput> & { book: string };

const empty = (book: string, group?: string): Draft => ({
  book,
  kind: "person",
  name: blank(),
  company: "",
  department: "",
  title: "",
  phones: [],
  emails: [],
  addresses: [],
  urls: [],
  social: [],
  birthday: null,
  dates: [],
  relations: [],
  notes: "",
  groups: group ? [group] : [],
  favorite: false,
});

const fromContact = (c: Contact): Draft => ({
  book: c.book,
  kind: c.kind,
  name: { ...c.name },
  company: c.company,
  department: c.department,
  title: c.title,
  phones: c.phones.map((x) => ({ ...x })),
  emails: c.emails.map((x) => ({ ...x })),
  addresses: c.addresses.map((x) => ({ ...x })),
  urls: c.urls.map((x) => ({ ...x })),
  social: c.social.map((x) => ({ ...x })),
  birthday: c.birthday,
  dates: c.dates.map((x) => ({ ...x })),
  relations: c.relations.map((x) => ({ ...x })),
  notes: c.notes,
  groups: [...c.groups],
  favorite: c.favorite,
});

/** A standard label, "no label", or the person's own text. */
function LabelPicker({ kind, value, onChange }: { kind: LabelKind; value: string; onChange: (v: string) => void }) {
  const std = LABELS[kind];
  const [custom, setCustom] = useState(() => !!value && !std.includes(value));
  const aria = t("contacts.edit.label", "Label");
  if (custom || kind === "social")
    return (
      <span className="ct-label-edit">
        <input className="field" value={value} onChange={(e) => onChange(e.target.value)} placeholder={kind === "social" ? t("contacts.edit.service", "Service") : t("contacts.edit.custom_label", "Label")} aria-label={aria} autoFocus={custom && !value} />
        {kind !== "social" && (
          <button type="button" className="icon-btn small" onClick={() => (setCustom(false), onChange(std[0] ?? ""))} aria-label={t("contacts.edit.standard_label", "Pick a standard label")}>
            <CaretDown size={14} />
          </button>
        )}
      </span>
    );
  return (
    <Select
      className="ct-label-select"
      value={value}
      label={aria}
      onChange={(v) => {
        if (v === "\u0000custom") {
          setCustom(true);
          onChange("");
        } else onChange(v);
      }}
      options={[
        { value: "", label: t("contacts.edit.no_label", "No label") },
        ...std.map((l) => ({ value: l, label: labelName(l) })),
        { value: "\u0000custom", label: t("contacts.edit.custom", "Custom…") },
      ]}
    />
  );
}

function Section({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="ct-edit-group">
      {title && <h2 className="group-head">{title}</h2>}
      {children}
    </section>
  );
}

function AddButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button type="button" className="ct-add" onClick={onClick}>
      <Plus size={16} weight="bold" /> {label}
    </button>
  );
}

function Remove({ onClick, what }: { onClick: () => void; what: string }) {
  return (
    <button type="button" className="icon-btn small ct-rm" onClick={onClick} aria-label={t("contacts.edit.remove", "Remove {what}", { what })}>
      <X size={16} />
    </button>
  );
}

function ListEditor({ kind, title, add, items, onChange, type, placeholder, label, firstLabel }: { kind: LabelKind; title: string; add: string; items: Labeled[]; onChange: (v: Labeled[]) => void; type: string; placeholder: string; label: string; firstLabel: string }) {
  return (
    <Section title={title}>
      {items.map((it, i) => (
        <div className="ct-edit-row" key={i}>
          <LabelPicker kind={kind} value={it.label} onChange={(v) => onChange(items.map((x, j) => (j === i ? { ...x, label: v } : x)))} />
          <input className="field grow" dir="ltr" type={type} inputMode={type === "tel" ? "tel" : type === "email" ? "email" : undefined} value={it.value} onChange={(e) => onChange(items.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)))} placeholder={placeholder} aria-label={label} />
          <Remove what={label} onClick={() => onChange(items.filter((_, j) => j !== i))} />
        </div>
      ))}
      <AddButton label={add} onClick={() => onChange([...items, { label: firstLabel, value: "" }])} />
    </Section>
  );
}

/** A month, a day and, when known, a year; `--MM-DD` without it. */
function DateField({ value, onChange, label }: { value: string | null; onChange: (v: string | null) => void; label: string }) {
  const p = parseDate(value);
  const months = Array.from({ length: 12 }, (_, i) => new Date(2000, i, 1).toLocaleDateString(undefined, { month: "long" }));
  const set = (m: number, d: number, y: number | null) => onChange(m && d ? joinDate(y, m, d) : m || d || y ? joinDate(y, m || 1, d || 1) : null);
  return (
    <span className="ct-date" role="group" aria-label={label}>
      <Select
        className="ct-month"
        value={String(p?.m ?? 0)}
        onChange={(v) => set(Number(v), p?.d ?? 1, p?.y ?? null)}
        label={t("contacts.edit.month", "Month")}
        options={[{ value: "0", label: t("contacts.edit.month", "Month") }, ...months.map((m, i) => ({ value: String(i + 1), label: m }))]}
      />
      <input className="field num" type="number" min={1} max={31} inputMode="numeric" value={p ? pad(p.d) : ""} placeholder={t("contacts.edit.day", "Day")} aria-label={t("contacts.edit.day", "Day")} onChange={(e) => set(p?.m ?? 1, Number(e.target.value), p?.y ?? null)} />
      <input className="field num year" type="number" min={1} max={9999} inputMode="numeric" value={p?.y ?? ""} placeholder={t("contacts.edit.year", "Year")} aria-label={t("contacts.edit.year", "Year")} onChange={(e) => set(p?.m ?? 1, p?.d ?? 1, e.target.value ? Number(e.target.value) : null)} disabled={!p} />
      {value && (
        <button type="button" className="icon-btn small" onClick={() => onChange(null)} aria-label={t("contacts.edit.clear", "Clear")}>
          <X size={14} />
        </button>
      )}
    </span>
  );
}

function PhotosPicker({ current, close, onPick }: { current: number | null; close: () => void; onPick: (p: PhotosPerson | null) => void }) {
  const { data, error } = useData("photos-people", api.photosPeople);
  const people = data?.people ?? [];
  return (
    <>
      {error && <p className="muted">{error.message}</p>}
      {!data && !error && <p className="muted">{t("contacts.shell.loading", "Loading…")}</p>}
      {data && people.length === 0 && <p className="muted">{t("contacts.photos.none", "Photos hasn't found anyone yet.")}</p>}
      <ul className="ct-faces">
        {people.map((p) => (
          <li key={p.id}>
            <button
              type="button"
              className="ct-face"
              aria-pressed={p.id === current}
              onClick={() => {
                onPick(p);
                close();
              }}
            >
              <img src={api.faceUrl(p.face)} alt="" loading="lazy" />
              <span>{p.name || t("contacts.photos.unnamed", "someone")}</span>
              <span className="muted figures">{p.count}</span>
            </button>
          </li>
        ))}
      </ul>
      <div className="sheet-actions">
        {current !== null && (
          <button
            type="button"
            className="btn pill start"
            onClick={() => {
              onPick(null);
              close();
            }}
          >
            {t("contacts.photos.unlink", "Unlink")}
          </button>
        )}
        <button type="button" className="btn pill" onClick={close}>
          {t("contacts.shell.cancel", "Cancel")}
        </button>
      </div>
    </>
  );
}

export function ContactEditor({ contact, books, groups, defaultBook, defaultGroup, onDone, onCancel }: { contact?: Contact; books: Book[]; groups: string[]; defaultBook: string; defaultGroup?: string; onDone: (c: Contact) => void; onCancel: () => void }) {
  const writable = books.filter(canEdit);
  const [d, setD] = useState<Draft>(() => (contact ? fromContact(contact) : empty(defaultBook, defaultGroup)));
  const [busy, setBusy] = useState(false);
  const [photo, setPhoto] = useState<File | null>(null);
  const [photoGone, setPhotoGone] = useState(false);
  const [link, setLink] = useState<{ id: number; name: string } | null | undefined>(undefined); // undefined: unchanged
  const [phonetic, setPhonetic] = useState(() => !!(contact?.name.phoneticGiven || contact?.name.phoneticFamily));
  const [newGroup, setNewGroup] = useState("");
  const file = useRef<HTMLInputElement>(null);
  const set = <K extends keyof Draft>(k: K, v: Draft[K]) => setD((x) => ({ ...x, [k]: v }));
  const name = (k: keyof Draft["name"], v: string) => setD((x) => ({ ...x, name: { ...x.name, [k]: v } }));
  const person = d.kind === "person";
  const { data: photos } = useData("photos-people", api.photosPeople);
  const shownLink = link === undefined ? (contact?.photosPerson ?? null) : link;
  const preview = photo ? URL.createObjectURL(photo) : null;
  const empties = !d.name.given && !d.name.family && !d.company && !d.name.nickname && !d.emails.some((e) => e.value) && !d.phones.some((p) => p.value);

  const save = async () => {
    if (empties) {
      toast(t("contacts.edit.need_something", "Add a name, a company, an email or a phone number."));
      return;
    }
    setBusy(true);
    const clean = <T extends Labeled>(l: T[]) => l.filter((x) => x.value.trim()).map((x) => ({ ...x, value: x.value.trim() }));
    const body: ContactInput = {
      ...d,
      phones: clean(d.phones),
      emails: clean(d.emails),
      urls: clean(d.urls),
      social: clean(d.social),
      dates: d.dates.filter((x) => x.value),
      relations: d.relations.filter((x) => x.name.trim()),
      addresses: d.addresses.filter((a) => [a.street, a.city, a.region, a.postalCode, a.country].some((v) => v.trim())),
    };
    try {
      let saved: Contact;
      if (contact) {
        const { book, ...rest } = body as ContactInput & { book: string };
        saved = await api.updateContact(contact.id, { ...rest, etag: contact.etag, ...(book !== contact.book ? { book } : {}) });
      } else saved = await api.createContact({ ...body, book: d.book });
      if (photoGone && !photo && contact?.hasPhoto) saved = await api.removePhoto(saved.id);
      if (photo) saved = await api.setPhoto(saved.id, photo);
      if (link !== undefined) saved = await api.linkPhotos(saved.id, link?.id ?? null, link !== null && !photo);
      refreshAll();
      invalidate("photos");
      onDone(saved);
    } catch (e) {
      fail(e);
      setBusy(false);
    }
  };

  const toggleGroup = (g: string) => set("groups", d.groups.includes(g) ? d.groups.filter((x) => x !== g) : [...d.groups, g]);
  const allGroups = [...new Set([...groups, ...d.groups])].sort((a, b) => a.localeCompare(b));
  const addGroup = () => {
    const g = newGroup.trim();
    if (g && !d.groups.includes(g)) set("groups", [...d.groups, g]);
    setNewGroup("");
  };
  const avatar = { id: contact?.id ?? "new", name: d.name, displayName: [d.name.given, d.name.family].filter(Boolean).join(" ") || d.company, company: d.company, kind: d.kind, hasPhoto: !!contact?.hasPhoto && !photoGone, photoTag: contact?.photoTag ?? "" };

  return (
    <form
      className="ct-card panel page ct-edit"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      aria-label={contact ? t("contacts.edit.title", "Edit {name}", { name: contact.displayName }) : t("contacts.edit.new", "New contact")}
    >
      <div className="ct-card-bar">
        <button type="button" className="btn pill" onClick={onCancel}>
          {t("contacts.shell.cancel", "Cancel")}
        </button>
        <span className="grow" />
        <button type="button" className="icon-btn" aria-pressed={d.favorite} onClick={() => set("favorite", !d.favorite)} aria-label={d.favorite ? t("contacts.card.unfavorite", "Remove from favourites") : t("contacts.card.favorite", "Add to favourites")}>
          <Star size={20} weight={d.favorite ? "fill" : "regular"} className={d.favorite ? "star-on" : undefined} />
        </button>
        <button type="submit" className="btn pill primary" disabled={busy}>
          {t("contacts.shell.save", "Save")}
        </button>
      </div>

      <div className="ct-photo">
        <button type="button" className="ct-photo-btn" onClick={() => file.current?.click()} aria-label={t("contacts.edit.photo", "Change the photo")}>
          {preview ? <img src={preview} alt="" /> : <Avatar c={avatar} size={96} />}
          <span className="ct-photo-badge">
            <Camera size={16} />
          </span>
        </button>
        <input
          ref={file}
          type="file"
          accept="image/*"
          hidden
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f && f.size > 8 << 20) toast.error(t("contacts.edit.photo_big", "That photo is too big (8 MB at most)."));
            else if (f) {
              setPhoto(f);
              setPhotoGone(false);
            }
            e.target.value = "";
          }}
        />
        {(photo || (contact?.hasPhoto && !photoGone)) && (
          <button type="button" className="ow-text-btn" onClick={() => (setPhoto(null), setPhotoGone(true))}>
            {t("contacts.edit.photo_remove", "Remove the photo")}
          </button>
        )}
      </div>

      <div className="seg ct-kind" role="radiogroup" aria-label={t("contacts.edit.kind", "Kind")}>
        <button type="button" role="radio" aria-checked={person} className={person ? "on" : undefined} onClick={() => set("kind", "person")}>
          {t("contacts.edit.person", "Person")}
        </button>
        <button type="button" role="radio" aria-checked={!person} className={!person ? "on" : undefined} onClick={() => set("kind", "company")}>
          {t("contacts.edit.company_kind", "Company")}
        </button>
      </div>

      <Section>
        {person && (
          <div className="ct-grid">
            <input className="field" value={d.name.prefix} onChange={(e) => name("prefix", e.target.value)} placeholder={t("contacts.edit.prefix", "Prefix")} aria-label={t("contacts.edit.prefix", "Prefix")} autoComplete="honorific-prefix" />
            <input className="field" value={d.name.given} onChange={(e) => name("given", e.target.value)} placeholder={t("contacts.edit.given", "First name")} aria-label={t("contacts.edit.given", "First name")} autoFocus={!contact} autoComplete="off" />
            <input className="field" value={d.name.middle} onChange={(e) => name("middle", e.target.value)} placeholder={t("contacts.edit.middle", "Middle name")} aria-label={t("contacts.edit.middle", "Middle name")} />
            <input className="field" value={d.name.family} onChange={(e) => name("family", e.target.value)} placeholder={t("contacts.edit.family", "Last name")} aria-label={t("contacts.edit.family", "Last name")} autoComplete="off" />
            <input className="field" value={d.name.suffix} onChange={(e) => name("suffix", e.target.value)} placeholder={t("contacts.edit.suffix", "Suffix")} aria-label={t("contacts.edit.suffix", "Suffix")} />
            <input className="field" value={d.name.nickname} onChange={(e) => name("nickname", e.target.value)} placeholder={t("contacts.edit.nickname", "Nickname")} aria-label={t("contacts.edit.nickname", "Nickname")} />
          </div>
        )}
        {person && !phonetic && (
          <button type="button" className="ow-text-btn ct-more" onClick={() => setPhonetic(true)}>
            {t("contacts.edit.phonetic_add", "Add phonetic names")}
          </button>
        )}
        {person && phonetic && (
          <div className="ct-grid two">
            <input className="field" value={d.name.phoneticGiven} onChange={(e) => name("phoneticGiven", e.target.value)} placeholder={t("contacts.edit.phonetic_given", "Phonetic first name")} aria-label={t("contacts.edit.phonetic_given", "Phonetic first name")} />
            <input className="field" value={d.name.phoneticFamily} onChange={(e) => name("phoneticFamily", e.target.value)} placeholder={t("contacts.edit.phonetic_family", "Phonetic last name")} aria-label={t("contacts.edit.phonetic_family", "Phonetic last name")} />
          </div>
        )}
        <div className={person ? "ct-grid three" : "ct-grid"}>
          <input className="field" value={d.company} onChange={(e) => set("company", e.target.value)} placeholder={t("contacts.edit.company", "Company")} aria-label={t("contacts.edit.company", "Company")} autoFocus={!contact && !person} autoComplete="organization" />
          <input className="field" value={d.department} onChange={(e) => set("department", e.target.value)} placeholder={t("contacts.edit.department", "Department")} aria-label={t("contacts.edit.department", "Department")} />
          {person && <input className="field" value={d.title} onChange={(e) => set("title", e.target.value)} placeholder={t("contacts.edit.job_title", "Job title")} aria-label={t("contacts.edit.job_title", "Job title")} autoComplete="organization-title" />}
        </div>
      </Section>

      <ListEditor kind="phones" title={t("contacts.edit.phones", "Phone")} add={t("contacts.edit.add_phone", "Add a phone number")} items={d.phones} onChange={(v) => set("phones", v)} type="tel" placeholder={t("contacts.edit.phone_ph", "Phone number")} label={t("contacts.edit.phone_one", "phone number")} firstLabel="mobile" />
      <ListEditor kind="emails" title={t("contacts.edit.emails", "Email")} add={t("contacts.edit.add_email", "Add an email")} items={d.emails} onChange={(v) => set("emails", v)} type="email" placeholder={t("contacts.edit.email_ph", "Email address")} label={t("contacts.edit.email_one", "email")} firstLabel="home" />

      <Section title={t("contacts.edit.addresses", "Address")}>
        {d.addresses.map((a, i) => {
          const up = (k: keyof Address, v: string) => set("addresses", d.addresses.map((x, j) => (j === i ? { ...x, [k]: v } : x)));
          return (
            <div className="ct-address" key={i}>
              <div className="ct-edit-row">
                <LabelPicker kind="addresses" value={a.label} onChange={(v) => up("label", v)} />
                <span className="grow" />
                <Remove what={t("contacts.edit.address_one", "address")} onClick={() => set("addresses", d.addresses.filter((_, j) => j !== i))} />
              </div>
              <input className="field" value={a.street} onChange={(e) => up("street", e.target.value)} placeholder={t("contacts.edit.street", "Street")} aria-label={t("contacts.edit.street", "Street")} autoComplete="street-address" />
              <div className="ct-grid two">
                <input className="field" value={a.city} onChange={(e) => up("city", e.target.value)} placeholder={t("contacts.edit.city", "City")} aria-label={t("contacts.edit.city", "City")} />
                <input className="field" value={a.region} onChange={(e) => up("region", e.target.value)} placeholder={t("contacts.edit.region", "State or region")} aria-label={t("contacts.edit.region", "State or region")} />
                <input className="field" value={a.postalCode} onChange={(e) => up("postalCode", e.target.value)} placeholder={t("contacts.edit.postal", "Postal code")} aria-label={t("contacts.edit.postal", "Postal code")} />
                <input className="field" value={a.country} onChange={(e) => up("country", e.target.value)} placeholder={t("contacts.edit.country", "Country")} aria-label={t("contacts.edit.country", "Country")} />
              </div>
            </div>
          );
        })}
        <AddButton label={t("contacts.edit.add_address", "Add an address")} onClick={() => set("addresses", [...d.addresses, { label: "home", street: "", city: "", region: "", postalCode: "", country: "" }])} />
      </Section>

      <ListEditor kind="urls" title={t("contacts.edit.urls", "Websites")} add={t("contacts.edit.add_url", "Add a website")} items={d.urls} onChange={(v) => set("urls", v)} type="url" placeholder={t("contacts.edit.url_ph", "Address")} label={t("contacts.edit.url_one", "website")} firstLabel="homepage" />
      <ListEditor kind="social" title={t("contacts.edit.social", "Social and chat")} add={t("contacts.edit.add_social", "Add a profile")} items={d.social} onChange={(v) => set("social", v)} type="text" placeholder={t("contacts.edit.social_ph", "Username or address")} label={t("contacts.edit.social_one", "profile")} firstLabel="" />

      <Section title={t("contacts.edit.dates", "Dates")}>
        <div className="ct-edit-row">
          <span className="ct-fixed">{t("contacts.card.birthday", "birthday")}</span>
          <DateField value={d.birthday} onChange={(v) => set("birthday", v)} label={t("contacts.card.birthday", "birthday")} />
        </div>
        {d.dates.map((x, i) => (
          <div className="ct-edit-row" key={i}>
            <LabelPicker kind="dates" value={x.label} onChange={(v) => set("dates", d.dates.map((y, j) => (j === i ? { ...y, label: v } : y)))} />
            <DateField value={x.value || null} onChange={(v) => set("dates", d.dates.map((y, j) => (j === i ? { ...y, value: v ?? "" } : y)))} label={t("contacts.edit.date_one", "date")} />
            <Remove what={t("contacts.edit.date_one", "date")} onClick={() => set("dates", d.dates.filter((_, j) => j !== i))} />
          </div>
        ))}
        <AddButton label={t("contacts.edit.add_date", "Add a date")} onClick={() => set("dates", [...d.dates, { label: "anniversary", value: joinDate(null, 1, 1) }])} />
      </Section>

      <Section title={t("contacts.edit.relations", "Related people")}>
        {d.relations.map((r, i) => (
          <div className="ct-edit-row" key={i}>
            <LabelPicker kind="relations" value={r.label} onChange={(v) => set("relations", d.relations.map((y, j) => (j === i ? { ...y, label: v } : y)))} />
            <input className="field grow" value={r.name} onChange={(e) => set("relations", d.relations.map((y, j) => (j === i ? { ...y, name: e.target.value } : y)))} placeholder={t("contacts.edit.relation_ph", "Name")} aria-label={t("contacts.edit.relation_one", "related person")} />
            <Remove what={t("contacts.edit.relation_one", "related person")} onClick={() => set("relations", d.relations.filter((_, j) => j !== i))} />
          </div>
        ))}
        <AddButton label={t("contacts.edit.add_relation", "Add a related person")} onClick={() => set("relations", [...d.relations, { label: "spouse", name: "" }])} />
      </Section>

      <Section title={t("contacts.edit.notes", "Notes")}>
        <textarea className="field notes" rows={4} value={d.notes} onChange={(e) => set("notes", e.target.value)} aria-label={t("contacts.edit.notes", "Notes")} />
      </Section>

      <Section title={t("contacts.edit.groups", "Groups")}>
        <div className="chips ct-chips">
          {allGroups.map((g) => (
            <button type="button" key={g} className={d.groups.includes(g) ? "chip on" : "chip"} aria-pressed={d.groups.includes(g)} onClick={() => toggleGroup(g)}>
              {g}
            </button>
          ))}
        </div>
        <div className="ct-edit-row">
          <input
            className="field grow"
            value={newGroup}
            onChange={(e) => setNewGroup(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                addGroup();
              }
            }}
            placeholder={t("contacts.edit.new_group", "New group")}
            aria-label={t("contacts.edit.new_group", "New group")}
          />
          <button type="button" className="btn pill" onClick={addGroup} disabled={!newGroup.trim()}>
            {t("contacts.share.add", "Add")}
          </button>
        </div>
      </Section>

      <Section title={t("contacts.edit.book", "Address book")}>
        <Select
          className="ct-book"
          value={d.book}
          onChange={(v) => set("book", v)}
          label={t("contacts.edit.book", "Address book")}
          options={(writable.some((b) => b.id === d.book) ? writable : [...writable, ...books.filter((b) => b.id === d.book)]).map((b) => ({ value: b.id, label: b.family ? `${b.name} (${t("contacts.side.family", "Family")})` : b.name }))}
        />
      </Section>

      {photos?.available && (
        <Section title={t("contacts.edit.photos", "Photos")}>
          <div className="ct-edit-row">
            <Eye size={18} />
            <span className="grow">{shownLink ? t("contacts.edit.photos_linked", "Linked to {name}", { name: shownLink.name || t("contacts.photos.unnamed", "someone") }) : t("contacts.edit.photos_none", "Not linked to anyone in Photos")}</span>
            <button
              type="button"
              className="btn pill"
              onClick={() =>
                openDialog(
                  t("contacts.photos.pick", "Who is this in Photos?"),
                  (close) => <PhotosPicker current={shownLink?.id ?? null} close={close} onPick={(p) => setLink(p ? { id: p.id, name: p.name ?? d.name.given ?? "" } : null)} />,
                  { wide: true },
                )
              }
            >
              {shownLink ? t("contacts.photos.change", "Change") : t("contacts.photos.choose", "Choose…")}
            </button>
          </div>
          <p className="muted ct-hint">{t("contacts.photos.hint", "Their face becomes the photo here, and Photos shows this name.")}</p>
        </Section>
      )}

      <div className="sheet-actions ct-edit-foot">
        <button type="button" className="btn pill" onClick={onCancel}>
          {t("contacts.shell.cancel", "Cancel")}
        </button>
        <button type="submit" className="btn pill primary" disabled={busy}>
          {t("contacts.shell.save", "Save")}
        </button>
      </div>
    </form>
  );
}

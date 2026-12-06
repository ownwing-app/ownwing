// A contact as a card: the avatar (the photo, else initials on a soft colour), and the read view with
// the quick actions (call, message, mail), every field, its groups and its Photos link.
import { useState, type CSSProperties } from "react";
import { api, type Book, type Contact } from "./api";
import { addressLines, formatDate, hueOf, initialsOf, labelName, mapsUrl, turning } from "./contacts";
import { change } from "./undo";
import { mutate, useData } from "./data";
import { CaretLeft, Case, Copy, Download, Eye, Letter, MapPin, Pencil, Phone, Star, Trash, UserIcon, UsersGroup } from "./icons";
import { t } from "./i18n";
import { exportContact } from "./manage";
import { link, navigate } from "./router";
import { Dropdown, MoreButton } from "./shell";
import { ask } from "./ui";
import { fail } from "./undo";
import { groupPath } from "./contacts";

export function Avatar({ c, size = 40 }: { c: Pick<Contact, "id" | "name" | "displayName" | "company" | "hasPhoto" | "photoTag" | "kind">; size?: number }) {
  const [broken, setBroken] = useState(false);
  const style = { width: size, height: size, fontSize: Math.round(size * 0.4), "--h": hueOf(c.id || c.displayName) } as CSSProperties;
  return (
    <span className={c.kind === "company" ? "ct-avatar company" : "ct-avatar"} style={style} aria-hidden>
      {c.hasPhoto && !broken ? <img src={api.photoUrl(c)} alt="" loading="lazy" onError={() => setBroken(true)} /> : c.kind === "company" && !c.name.given && !c.name.family ? <Case size={size * 0.5} /> : initialsOf(c)}
    </span>
  );
}

export async function toggleFavorite(c: Contact) {
  await change({
    local: () => mutate<Contact[]>("contacts", (all) => all.map((x) => (x.id === c.id ? { ...x, favorite: !c.favorite } : x))),
    run: () => api.updateContact(c.id, { favorite: !c.favorite }),
    keys: ["contacts"],
  });
}

export async function deleteContact(c: Contact, then: () => void) {
  const ok = await ask(t("contacts.card.delete_title", "Delete {name}?", { name: c.displayName }), t("contacts.card.delete_body", "The card is deleted, on your phone too."), [{ value: "yes", label: t("contacts.manage.delete", "Delete"), danger: true }]);
  if (!ok) return;
  try {
    await api.deleteContact(c.id);
    mutate<Contact[]>("contacts", (all) => all.filter((x) => x.id !== c.id));
    then();
  } catch (e) {
    fail(e);
  }
}

function Quick({ icon: I, label, href }: { icon: typeof Phone; label: string; href?: string }) {
  const off = !href;
  return (
    <a className="ct-quick" href={href} aria-disabled={off || undefined} tabIndex={off ? -1 : undefined} onClick={off ? (e) => e.preventDefault() : undefined}>
      <span className="ct-quick-icon">
        <I size={20} />
      </span>
      <span>{label}</span>
    </a>
  );
}

function Field({ label, children }: { label?: string; children: React.ReactNode }) {
  return (
    <li className="ct-field">
      {label ? <span className="ct-label">{labelName(label)}</span> : null}
      <span className="ct-value">{children}</span>
    </li>
  );
}

const telHref = (v: string) => `tel:${v.replace(/[^\d+*#]/g, "")}`;
const safeUrl = (v: string) => (/^[a-z][a-z0-9+.-]*:/i.test(v) ? (/^(https?|ftp):/i.test(v) ? v : undefined) : `https://${v}`);

export function CardView({ c, books, onEdit, onBack }: { c: Contact; books: Book[]; onEdit: () => void; onBack: () => void }) {
  const book = books.find((b) => b.id === c.book);
  const age = turning(c.birthday);
  const sub = [c.title, c.department, c.company].filter(Boolean);
  const copy = (v: string) => navigator.clipboard?.writeText(v).then(() => undefined, () => undefined);
  const { data: photos } = useData(c.photosPerson ? "photos-people" : null, api.photosPeople);
  const first = { phone: c.phones[0]?.value, mail: c.emails[0]?.value };
  return (
    <article className="ct-card panel page" aria-label={c.displayName}>
      <div className="ct-card-bar">
        <button type="button" className="icon-btn ct-back flip" onClick={onBack} aria-label={t("contacts.card.back", "Back to the list")}>
          <CaretLeft size={20} />
        </button>
        <span className="grow" />
        <button type="button" className="icon-btn" aria-pressed={c.favorite} onClick={() => void toggleFavorite(c)} aria-label={c.favorite ? t("contacts.card.unfavorite", "Remove from favourites") : t("contacts.card.favorite", "Add to favourites")} disabled={c.readonly}>
          <Star size={20} weight={c.favorite ? "fill" : "regular"} className={c.favorite ? "star-on" : undefined} />
        </button>
        {!c.readonly && (
          <button type="button" className="btn pill" onClick={onEdit}>
            <Pencil size={16} /> {t("contacts.card.edit", "Edit")}
          </button>
        )}
        <MoreButton className="icon-btn" label={t("contacts.shell.more", "More")}>
          <Dropdown.Item className="menu-item" onSelect={() => exportContact(c, "vcard")}>
            <Download size={17} /> {t("contacts.card.export_vcard", "Export as vCard")}
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={() => exportContact(c, "csv")}>
            <Download size={17} /> {t("contacts.card.export_csv", "Export as CSV")}
          </Dropdown.Item>
          {!c.readonly && (
            <>
              <Dropdown.Separator className="menu-sep" />
              <Dropdown.Item className="menu-item danger" onSelect={() => void deleteContact(c, onBack)}>
                <Trash size={17} /> {t("contacts.manage.delete", "Delete")}
              </Dropdown.Item>
            </>
          )}
        </MoreButton>
      </div>
      <header className="ct-head">
        <Avatar c={c} size={104} />
        <h1 className="ct-name">{c.displayName}</h1>
        {c.name.nickname && c.kind === "person" && <p className="ct-nick">“{c.name.nickname}”</p>}
        {sub.length > 0 && <p className="ct-sub">{sub.join(" · ")}</p>}
      </header>
      <div className="ct-quicks">
        <Quick icon={Phone} label={t("contacts.card.call", "Call")} href={first.phone ? telHref(first.phone) : undefined} />
        <Quick icon={Letter} label={t("contacts.card.message", "Message")} href={first.phone ? `sms:${telHref(first.phone).slice(4)}` : undefined} />
        <Quick icon={Letter} label={t("contacts.card.mail", "Mail")} href={first.mail ? `mailto:${first.mail}` : undefined} />
      </div>
      {c.phones.length > 0 && (
        <ul className="ct-group">
          {c.phones.map((p, i) => (
            <Field key={i} label={p.label}>
              <a href={telHref(p.value)} dir="ltr">
                {p.value}
              </a>
              <button type="button" className="icon-btn small ct-copy" onClick={() => copy(p.value)} aria-label={t("contacts.card.copy", "Copy")}>
                <Copy size={15} />
              </button>
            </Field>
          ))}
        </ul>
      )}
      {c.emails.length > 0 && (
        <ul className="ct-group">
          {c.emails.map((p, i) => (
            <Field key={i} label={p.label}>
              <a href={`mailto:${p.value}`} dir="ltr">
                {p.value}
              </a>
              <button type="button" className="icon-btn small ct-copy" onClick={() => copy(p.value)} aria-label={t("contacts.card.copy", "Copy")}>
                <Copy size={15} />
              </button>
            </Field>
          ))}
        </ul>
      )}
      {c.addresses.length > 0 && (
        <ul className="ct-group">
          {c.addresses.map((a, i) => (
            <Field key={i} label={a.label}>
              <span className="ct-lines">
                {addressLines(a).map((l, j) => (
                  <span key={j}>{l}</span>
                ))}
              </span>
              <a className="icon-btn small ct-copy" href={mapsUrl(a)} target="_blank" rel="noopener noreferrer" aria-label={t("contacts.card.map", "Show on a map")}>
                <MapPin size={15} />
              </a>
            </Field>
          ))}
        </ul>
      )}
      {(c.urls.length > 0 || c.social.length > 0) && (
        <ul className="ct-group">
          {c.urls.map((p, i) => {
            const href = safeUrl(p.value);
            return (
              <Field key={`u${i}`} label={p.label}>
                {href ? (
                  <a href={href} target="_blank" rel="noopener noreferrer" dir="ltr">
                    {p.value}
                  </a>
                ) : (
                  <span dir="ltr">{p.value}</span>
                )}
              </Field>
            );
          })}
          {c.social.map((p, i) => (
            <Field key={`s${i}`} label={p.label}>
              <span dir="ltr">{p.value}</span>
            </Field>
          ))}
        </ul>
      )}
      {(c.birthday || c.dates.length > 0 || c.relations.length > 0) && (
        <ul className="ct-group">
          {c.birthday && (
            <Field label={t("contacts.card.birthday", "birthday")}>
              <span>
                {formatDate(c.birthday)}
                {age ? <span className="muted"> · {t("contacts.card.turning", "turns {age}", { age })}</span> : null}
              </span>
            </Field>
          )}
          {c.dates.map((d, i) => (
            <Field key={`d${i}`} label={d.label}>
              {formatDate(d.value)}
            </Field>
          ))}
          {c.relations.map((r, i) => (
            <Field key={`r${i}`} label={r.label}>
              {r.name}
            </Field>
          ))}
        </ul>
      )}
      {c.notes && (
        <section className="ct-group ct-notes">
          <span className="ct-label">{t("contacts.card.notes", "notes")}</span>
          <p>{c.notes}</p>
        </section>
      )}
      {c.groups.length > 0 && (
        <div className="ct-groups">
          <UsersGroup size={16} />
          {c.groups.map((g) => (
            <a key={g} className="chip" href={groupPath(g)} onClick={(e) => link(e, groupPath(g))}>
              {g}
            </a>
          ))}
        </div>
      )}
      {c.photosPerson && (
        <p className="ct-foot">
          <Eye size={15} /> {t("contacts.card.photos_person", "Linked to {name} in Photos", { name: c.photosPerson.name || t("contacts.photos.unnamed", "someone") })}
          {photos?.available && photos.url && (
            <a href={`${photos.url}/people/${c.photosPerson.id}`}>{t("contacts.card.photos_open", "See their photos")}</a>
          )}
        </p>
      )}
      <p className="ct-foot">
        <UserIcon size={15} />{" "}
        {book ? (
          <a href={`/book/${book.id}`} onClick={(e) => link(e, `/book/${book.id}`)}>
            {book.name}
          </a>
        ) : (
          <button type="button" className="ow-text-btn" onClick={() => navigate("/")}>
            {c.book}
          </button>
        )}
        {c.readonly && <span className="muted"> · {t("contacts.card.readonly", "You can only view this card")}</span>}
      </p>
    </article>
  );
}

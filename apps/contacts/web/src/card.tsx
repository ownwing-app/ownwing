// A contact as a card: the avatar (the photo, else initials on a soft colour), and the read view with
// the quick actions (call, message, mail), every field, its groups and its Photos link.
import { useState, type CSSProperties } from "react";
import { api, type Book, type Contact } from "./api";
import { addressLines, formatDate, initialsOf, labelName, mapsUrl, turning } from "./contacts";
import { change } from "./undo";
import { mutate, useData } from "./data";
import { ArrowUpRight, Book as BookIcon, Cake, CaretLeft, CaretRight, Case, ChatRound, Copy, Download, Eye, Globe, Letter, Link as LinkIcon, MapPin, Notes, Pencil, Phone, Star, Trash, Users, UsersGroup, type Icon } from "./icons";
import { t } from "./i18n";
import { exportContact } from "./manage";
import { link } from "./router";
import { Dropdown, MoreButton } from "./shell";
import { ask } from "./ui";
import { fail } from "./undo";
import { groupPath } from "./contacts";

export function Avatar({ c, size = 40 }: { c: Pick<Contact, "id" | "name" | "displayName" | "company" | "hasPhoto" | "photoTag" | "kind">; size?: number }) {
  const [broken, setBroken] = useState(false);
  const style: CSSProperties = { width: size, height: size, fontSize: Math.round(size * 0.37) };
  return (
    <span className="ct-avatar" style={style} aria-hidden>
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

function Quick({ icon: I, label, href, main }: { icon: Icon; label: string; href?: string; main?: boolean }) {
  const off = !href;
  return (
    <a className={main ? "ct-quick main" : "ct-quick"} href={href} aria-disabled={off || undefined} tabIndex={off ? -1 : undefined} onClick={off ? (e) => e.preventDefault() : undefined}>
      <I size={18} />
      <span>{label}</span>
    </a>
  );
}

/** One row of the card: its icon, the value, what it is underneath, and a button or a chevron at the end. */
function Field({ icon: I, label, end, children }: { icon: Icon; label?: string; end?: React.ReactNode; children: React.ReactNode }) {
  return (
    <li className="ct-field">
      <I size={20} className="ct-icon" />
      <span className="ct-text">
        <span className="ct-value">{children}</span>
        {label ? <span className="ct-label">{labelName(label)}</span> : null}
      </span>
      {end}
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
    <article className="ct-card" aria-label={c.displayName}>
      <div className="ct-card-bar">
        <button type="button" className="icon-btn ct-back" onClick={onBack} aria-label={t("contacts.card.back", "Back to the list")}>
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
        <Quick icon={Phone} label={t("contacts.card.call", "Call")} href={first.phone ? telHref(first.phone) : undefined} main />
        <Quick icon={ChatRound} label={t("contacts.card.message", "Message")} href={first.phone ? `sms:${telHref(first.phone).slice(4)}` : undefined} />
        <Quick icon={Letter} label={t("contacts.card.mail", "Mail")} href={first.mail ? `mailto:${first.mail}` : undefined} />
      </div>
      <ul className="ct-fields">
        {c.phones.map((p, i) => (
          <Field
            key={`p${i}`}
            icon={Phone}
            label={p.label}
            end={
              <button type="button" className="icon-btn small ct-copy" onClick={() => copy(p.value)} aria-label={t("contacts.card.copy", "Copy")}>
                <Copy size={16} />
              </button>
            }
          >
            <a href={telHref(p.value)} dir="ltr">
              {p.value}
            </a>
          </Field>
        ))}
        {c.emails.map((p, i) => (
          <Field
            key={`e${i}`}
            icon={Letter}
            label={p.label}
            end={
              <button type="button" className="icon-btn small ct-copy" onClick={() => copy(p.value)} aria-label={t("contacts.card.copy", "Copy")}>
                <Copy size={16} />
              </button>
            }
          >
            <a href={`mailto:${p.value}`} dir="ltr">
              {p.value}
            </a>
          </Field>
        ))}
        {c.addresses.map((a, i) => (
          <Field
            key={`a${i}`}
            icon={MapPin}
            label={a.label}
            end={
              <a className="icon-btn small ct-copy" href={mapsUrl(a)} target="_blank" rel="noopener noreferrer" aria-label={t("contacts.card.map", "Show on a map")}>
                <ArrowUpRight size={16} />
              </a>
            }
          >
            <span className="ct-lines">
              {addressLines(a).map((l, j) => (
                <span key={j}>{l}</span>
              ))}
            </span>
          </Field>
        ))}
        {c.urls.map((p, i) => {
          const href = safeUrl(p.value);
          return (
            <Field key={`u${i}`} icon={LinkIcon} label={p.label}>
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
          <Field key={`s${i}`} icon={Globe} label={p.label}>
            <span dir="ltr">{p.value}</span>
          </Field>
        ))}
        {c.birthday && (
          <Field icon={Cake} label={t("contacts.card.birthday", "birthday")}>
            {formatDate(c.birthday)}
            {age ? <span className="muted"> · {t("contacts.card.turning", "turns {age}", { age })}</span> : null}
          </Field>
        )}
        {c.dates.map((d, i) => (
          <Field key={`d${i}`} icon={Cake} label={d.label}>
            {formatDate(d.value)}
          </Field>
        ))}
        {c.relations.map((r, i) => (
          <Field key={`r${i}`} icon={Users} label={r.label}>
            {r.name}
          </Field>
        ))}
        {c.notes && (
          <Field icon={Notes} label={t("contacts.card.notes", "notes")}>
            <span className="ct-note">{c.notes}</span>
          </Field>
        )}
        {c.photosPerson && (
          <Field icon={Eye} label={t("contacts.card.photos_person", "Linked to {name} in Photos", { name: c.photosPerson.name || t("contacts.photos.unnamed", "someone") })} end={photos?.available && photos.url ? <CaretRight className="chev" size={16} /> : undefined}>
            {photos?.available && photos.url ? (
              <a className="ct-stretch" href={`${photos.url}/people/${c.photosPerson.id}`}>
                {t("contacts.card.photos_open", "See their photos")}
              </a>
            ) : (
              c.photosPerson.name || t("contacts.photos.unnamed", "someone")
            )}
          </Field>
        )}
        <Field icon={BookIcon} label={c.readonly ? t("contacts.card.readonly", "You can only view this card") : undefined}>
          {book ? (
            <a href={`/book/${book.id}`} onClick={(e) => link(e, `/book/${book.id}`)}>
              {book.name}
            </a>
          ) : (
            c.book
          )}
        </Field>
      </ul>
      {c.groups.length > 0 && (
        <div className="ct-groups">
          <UsersGroup size={18} />
          {c.groups.map((g) => (
            <a key={g} className="chip" href={groupPath(g)} onClick={(e) => link(e, groupPath(g))}>
              {g}
            </a>
          ))}
        </div>
      )}
    </article>
  );
}

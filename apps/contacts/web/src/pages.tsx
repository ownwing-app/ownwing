// The pages beside the list: Settings (the Apple Settings structure: You · the app's groups · Phone sync ·
// General · Sign out), Duplicates, and Import & export.
import { useRef, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { api, signOut, type Book, type Contact, type DuplicateSet, type Format, type ImportFormat, type ImportResult, type Me, type Settings } from "./api";
import { Avatar } from "./card";
import { formatDate } from "./contacts";
import { invalidate, useData } from "./data";
import { CaretRight, Download, Globe, Merge, Palette, Phone, SignOut, Upload, UserCircle } from "./icons";
import { t } from "./i18n";
import { canEdit, exportAll, refreshAll } from "./manage";
import { navigate } from "./router";
import { initials, openAccount, PageHead } from "./shell";
import { fail } from "./undo";
import { Select } from "./select";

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
  const { data: settings } = useData<Settings>("settings", api.settings);
  const s = settings ?? me.settings;
  const save = async (p: Partial<Settings>) => {
    try {
      await api.saveSettings(p);
      invalidate("settings", "contacts");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <div className="page settings">
      <PageHead title={t("contacts.shell.settings", "Settings")} />
      <Group>
        <li>
          <button type="button" className="row tall" onClick={openAccount}>
            <span className="avatar big">{initials(me.person)}</span>
            <span className="text">
              <span className="strong">{me.person.name}</span>
              <span className="sub">{t("contacts.settings.you_sub", "OwnWing account, devices and sign-in")}</span>
            </span>
            <CaretRight className="chev flip" size={16} />
          </button>
        </li>
      </Group>
      <Group title={t("contacts.settings.contacts", "Contacts")} foot={t("contacts.settings.contacts_foot", "These settings are yours, on every device.")}>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip">
              <UserCircle size={17} />
            </span>
            <span className="text">{t("contacts.settings.sort", "Sort by")}</span>
            <Select variant="row" value={s.sortBy} onChange={(v) => void save({ sortBy: v as Settings["sortBy"] })} label={t("contacts.settings.sort", "Sort by")} options={[{ value: "given", label: t("contacts.settings.first_name", "First name") }, { value: "family", label: t("contacts.settings.last_name", "Last name") }]} />
          </div>
        </li>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip blue">
              <UserCircle size={17} />
            </span>
            <span className="text">{t("contacts.settings.display", "Show names as")}</span>
            <Select variant="row" value={s.displayOrder} onChange={(v) => void save({ displayOrder: v as Settings["displayOrder"] })} label={t("contacts.settings.display", "Show names as")} options={[{ value: "given", label: t("contacts.settings.display_given", "First Last") }, { value: "family", label: t("contacts.settings.display_family", "Last, First") }]} />
          </div>
        </li>
      </Group>
      <Group
        title={t("contacts.settings.sync", "Your phone and computer")}
        foot={t("contacts.settings.sync_foot", "Add a CardDAV account in the Contacts or Accounts settings of your phone or computer, with this address and your username. For the password, make an app password in OwnWing (Sign-in & security, App passwords) for Contacts.")}
      >
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip green">
              <Phone size={17} />
            </span>
            <span className="text">{t("contacts.settings.dav_url", "CardDAV address")}</span>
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
            <span className="text">{t("contacts.settings.dav_username", "Username")}</span>
            <bdi className="value" dir="ltr">
              {me.dav.username}
            </bdi>
          </div>
        </li>
        <li className="with-chip">
          <button type="button" className="row" onClick={openAccount}>
            <span className="icon-chip indigo">
              <Merge size={17} />
            </span>
            <span className="text">{t("contacts.settings.app_passwords", "Make an app password")}</span>
            <CaretRight className="chev flip" size={16} />
          </button>
        </li>
      </Group>
      <Group title={t("contacts.settings.general", "General")} foot={t("contacts.settings.general_foot", "Light or dark and your language are set once in your OwnWing account, for every app.")}>
        <li className="with-chip">
          <button type="button" className="row" onClick={openAccount}>
            <span className="icon-chip indigo">
              <Palette size={17} />
            </span>
            <span className="text">{t("contacts.settings.appearance", "Light or dark")}</span>
            <CaretRight className="chev flip" size={16} />
          </button>
        </li>
        <li className="with-chip">
          <button type="button" className="row" onClick={openAccount}>
            <span className="icon-chip cyan">
              <Globe size={17} />
            </span>
            <span className="text">{t("contacts.settings.language", "Language")}</span>
            <CaretRight className="chev flip" size={16} />
          </button>
        </li>
      </Group>
      <Group>
        <li>
          <button type="button" className="row danger center" onClick={signOut}>
            <SignOut size={17} /> {t("contacts.shell.sign_out", "Sign out")}
          </button>
        </li>
      </Group>
    </div>
  );
}

// ---------- duplicates ----------

const REASONS = (r: DuplicateSet["reason"]) =>
  r === "email" ? t("contacts.dup.email", "Same email address") : r === "phone" ? t("contacts.dup.phone", "Same phone number") : t("contacts.dup.name", "Same name");

function DuplicateCard({ set }: { set: DuplicateSet }) {
  const editable = set.contacts.filter((c) => !c.readonly);
  const [keep, setKeep] = useState(editable[0]?.id ?? set.contacts[0].id);
  const [busy, setBusy] = useState(false);
  const merge = async () => {
    setBusy(true);
    try {
      const out = await api.merge(set.contacts.map((c) => c.id), keep);
      refreshAll();
      toast(t("contacts.dup.merged", "Merged into {name}", { name: out.displayName }));
    } catch (e) {
      fail(e);
      setBusy(false);
    }
  };
  const line = (c: Contact) => [c.phones[0]?.value, c.emails[0]?.value, c.birthday ? formatDate(c.birthday) : ""].filter(Boolean).join(" · ");
  return (
    <section className="ct-dup panel">
      <h2 className="group-head">{REASONS(set.reason)}</h2>
      <ul>
        {set.contacts.map((c) => (
          <li key={c.id}>
            <label className="pick-row">
              <input type="radio" name={set.contacts[0].id} checked={keep === c.id} onChange={() => setKeep(c.id)} disabled={c.readonly} />
              <Avatar c={c} size={36} />
              <span className="pick-name">
                <strong>{c.displayName}</strong>
                <span className="muted">{line(c) || c.company}</span>
              </span>
              <a
                className="ow-text-btn"
                href={`/?c=${encodeURIComponent(c.id)}`}
                onClick={(e) => {
                  e.preventDefault();
                  navigate(`/?c=${encodeURIComponent(c.id)}`);
                }}
              >
                {t("contacts.dup.open", "Open")}
              </a>
            </label>
          </li>
        ))}
      </ul>
      <div className="sheet-actions">
        <span className="muted start">{t("contacts.dup.hint", "The one you pick keeps its place. The others add what is missing to it, then go.")}</span>
        <button type="button" className="btn pill primary" onClick={merge} disabled={busy || editable.length < 2}>
          <Merge size={16} /> {t("contacts.dup.merge", "Merge")}
        </button>
      </div>
    </section>
  );
}

export function DuplicatesPage() {
  const { data, error } = useData<DuplicateSet[]>("duplicates", api.duplicates);
  return (
    <div className="page">
      <PageHead title={t("contacts.dup.title", "Duplicates")} sub={t("contacts.dup.sub", "Cards that look like the same person.")} />
      {error ? (
        <p className="muted">{error.message}</p>
      ) : !data ? (
        <div className="skeleton-list">
          <div className="sk-row">
            <div className="sk-line" style={{ width: "40%" }} />
          </div>
        </div>
      ) : data.length === 0 ? (
        <div className="empty">
          <strong>{t("contacts.dup.none", "No duplicates")}</strong>
          <p>{t("contacts.dup.none_text", "Every card is its own person.")}</p>
        </div>
      ) : (
        <div className="ct-dups">
          {data.map((s) => (
            <DuplicateCard key={s.contacts.map((c) => c.id).join("|")} set={s} />
          ))}
        </div>
      )}
    </div>
  );
}

// ---------- import and export ----------

export function TransferPage({ books }: { books: Book[] }) {
  const writable = books.filter(canEdit);
  const [book, setBook] = useState(writable[0]?.id ?? "");
  const [format, setFormat] = useState<ImportFormat>("auto");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<ImportResult | null>(null);
  const [scope, setScope] = useState("");
  const [out, setOut] = useState<Format>("vcard");
  const file = useRef<HTMLInputElement>(null);
  const go = async (f: File) => {
    setBusy(true);
    setResult(null);
    try {
      const r = await api.importFile(book || writable[0].id, f, format);
      setResult(r);
      refreshAll();
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };
  return (
    <div className="page settings">
      <PageHead title={t("contacts.transfer.title", "Import & export")} />
      <Group title={t("contacts.transfer.import", "Import")} foot={t("contacts.transfer.import_foot", "A .vcf file from any contacts app, or a .csv from Google Contacts or Outlook. People already in the book are merged, not doubled.")}>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip green">
              <Upload size={17} />
            </span>
            <span className="text">{t("contacts.transfer.into", "Into")}</span>
            <Select variant="row" value={book} onChange={setBook} label={t("contacts.transfer.into", "Into")} options={writable.map((b) => ({ value: b.id, label: b.name }))} />
          </div>
        </li>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip blue">
              <Merge size={17} />
            </span>
            <span className="text">{t("contacts.transfer.format", "File type")}</span>
            <Select variant="row" value={format} onChange={(v) => setFormat(v as ImportFormat)} label={t("contacts.transfer.format", "File type")} options={[{ value: "auto", label: t("contacts.transfer.auto", "Detect it") }, { value: "vcard", label: t("contacts.transfer.vcard", "vCard (.vcf)") }, { value: "google", label: t("contacts.transfer.google", "Google Contacts (.csv)") }, { value: "outlook", label: t("contacts.transfer.outlook", "Outlook (.csv)") }]} />
          </div>
        </li>
        <li>
          <button type="button" className="row center" onClick={() => file.current?.click()} disabled={busy || !writable.length}>
            <Upload size={17} /> {busy ? t("contacts.transfer.importing", "Importing…") : t("contacts.transfer.choose", "Choose a file…")}
          </button>
          <input
            ref={file}
            type="file"
            hidden
            accept=".vcf,.vcard,.csv,text/vcard,text/csv"
            onChange={(e) => {
              const f = e.target.files?.[0];
              e.target.value = "";
              if (f) void go(f);
            }}
          />
        </li>
      </Group>
      {result && (
        <p className="ct-result" role="status">
          {t("contacts.transfer.result", "{imported, plural, one {# contact imported} other {# contacts imported}}, {merged, plural, =0 {none merged} one {# merged} other {# merged}}, {skipped, plural, =0 {none skipped} one {# skipped} other {# skipped}}.", result)}
        </p>
      )}
      <Group title={t("contacts.transfer.export", "Export")} foot={t("contacts.transfer.export_foot", "vCard keeps everything, photos too. CSV uses Google Contacts' columns. One card: its page's menu.")}>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip green">
              <Download size={17} />
            </span>
            <span className="text">{t("contacts.transfer.what", "What")}</span>
            <Select variant="row" value={scope} onChange={setScope} label={t("contacts.transfer.what", "What")} options={[{ value: "", label: t("contacts.transfer.all", "All contacts") }, ...books.map((b) => ({ value: b.id, label: b.name }))]} />
          </div>
        </li>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip blue">
              <Merge size={17} />
            </span>
            <span className="text">{t("contacts.transfer.format", "File type")}</span>
            <Select variant="row" value={out} onChange={(v) => setOut(v as Format)} label={t("contacts.transfer.format", "File type")} options={[{ value: "vcard", label: t("contacts.transfer.vcard", "vCard (.vcf)") }, { value: "csv", label: t("contacts.transfer.csv", "CSV (.csv)") }]} />
          </div>
        </li>
        <li>
          <button type="button" className="row center" onClick={() => exportAll(out, books.find((b) => b.id === scope))}>
            <Download size={17} /> {t("contacts.transfer.download", "Download")}
          </button>
        </li>
      </Group>
    </div>
  );
}

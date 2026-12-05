// Settings (the avatar menu's), in the Apple Settings structure every OwnWing app and the iPhone
// share (the ownwing-design skill): You · Storage · Trash · Browsing · Import · Locked notes ·
// Appearance · About · Sign out, as OwnWing ID's grouped lists.
import { useEffect, type ReactNode } from "react";
import { OWNWING_ID_ACCOUNT, signOut, type Me } from "../api";
import * as act from "../actions";
import { bytes } from "../format";
import { Choose } from "../Choose";
import { ArrowUpRight, CaretRight, Globe, GridFour, Import, Lock, Palette, Sun, Trash } from "../icons";
import { useLook, type View } from "../look";
import { link } from "../router";
import { initials, Mark, PageHead } from "../shell";
import { dialog, setTitle } from "../store";
import { t } from "../i18n";

export function Settings({ me }: { me: Me }) {
  const { view, setView } = useLook();
  useEffect(() => setTitle(`${t("notes.menu.settings", "Settings")} · Notes`), []);
  const s = me.storage ?? { used: 0, notes: 0, attachments: 0, versions: 0 };
  const total = Math.max(1, s.used);
  const part = (n: number) => `${Math.max(n > 0 ? 0.8 : 0, (n / total) * 100)}%`;
  const days = me.trashDays ?? 30;
  return (
    <div className="page settings">
      <PageHead title={t("notes.menu.settings", "Settings")} />

      <Group label={t("notes.settings.you", "You")}>
        <li className="with-avatar">
          <a className="row tall" href={OWNWING_ID_ACCOUNT} target="_blank" rel="noopener">
            <span className="avatar big" aria-hidden>
              {initials(me.person)}
            </span>
            <span className="text">
              <span className="title strong">
                <bdi>{me.person.name}</bdi>
              </span>
              <span className="sub">{t("notes.settings.you_sub", "OwnWing ID, devices and sign-in")}</span>
            </span>
            <ArrowUpRight className="chev" size={17} role="img" aria-label={t("notes.new_tab", "Opens in a new tab")} />
          </a>
        </li>
      </Group>

      <Group label={t("notes.settings.storage", "Storage")} foot={t("notes.settings.storage_note", "Your notes live in a database on your server, with their pictures and files beside it. They're in the server's backup.")}>
        <li>
          <div className="row block storage-row">
            <div className="big-figure figures">
              {bytes(s.used)} <span className="muted">{t("notes.settings.used", "used by your notes")}</span>
            </div>
            <div className="meter" role="img" aria-label={t("notes.settings.meter", "{notes} in notes, {attachments} in pictures and files, {versions} in versions", { notes: bytes(s.notes), attachments: bytes(s.attachments), versions: bytes(s.versions) })}>
              <span className="m-files" style={{ width: part(s.notes) }} />
              <span className="m-attach" style={{ width: part(s.attachments) }} />
              <span className="m-trash" style={{ width: part(s.versions) }} />
            </div>
            <ul className="legend">
              <li>
                <span className="dot files" /> {t("notes.settings.notes", "Notes")} <strong className="figures">{bytes(s.notes)}</strong>
              </li>
              <li>
                <span className="dot attach" /> {t("notes.settings.attachments", "Pictures and files")} <strong className="figures">{bytes(s.attachments)}</strong>
              </li>
              <li>
                <span className="dot trash" /> {t("notes.settings.versions", "Versions")} <strong className="figures">{bytes(s.versions)}</strong>
              </li>
            </ul>
          </div>
        </li>
      </Group>

      <Group label={t("notes.place.trash", "Trash")} foot={t("notes.settings.trash_note", "{days, plural, one {Notes in the trash are deleted for good # day after. Until then you can put them back.} other {Notes in the trash are deleted for good # days after. Until then you can put them back.}}", { days })}>
        <li className="with-chip">
          <a className="row" href="/trash" onClick={(e) => link(e, "/trash")}>
            <Chip tone="gray">
              <Trash size={17} />
            </Chip>
            <span className="text">{t("notes.settings.open_trash", "Open the trash")}</span>
            <CaretRight className="chev" size={16} />
          </a>
        </li>
        <li>
          <button className="row danger" onClick={act.emptyTrash}>
            <span className="text">{t("notes.empty_trash.action", "Empty the trash")}</span>
          </button>
        </li>
      </Group>

      <Group label={t("notes.settings.browsing", "Browsing")} foot={t("notes.settings.browsing_note", "Kept in this browser. The buttons above each list change it too.")}>
        <li className="with-chip">
          <div className="row">
            <Chip tone="indigo">
              <GridFour size={17} />
            </Chip>
            <span className="text">{t("notes.settings.show_as", "Notes show as")}</span>
            <Choose
              value={view}
              label={t("notes.settings.show_as", "Notes show as")}
              options={[
                { value: "list", label: t("notes.view.list", "List") },
                { value: "grid", label: t("notes.view.gallery", "Gallery") },
              ]}
              onChange={(v) => setView(v as View)}
            />
          </div>
        </li>
      </Group>

      <Group label={t("notes.settings.import", "Import")} foot={t("notes.settings.import_note", "From Google Keep (Takeout), Evernote (.enex) or Markdown files. Each note can be exported as Markdown or PDF from its menu.")}>
        <li className="with-chip">
          <button className="row" onClick={() => dialog.set({ kind: "import" })}>
            <Chip tone="blue">
              <Import size={17} />
            </Chip>
            <span className="text">{t("notes.action.import", "Import notes…")}</span>
            <CaretRight className="chev" size={16} />
          </button>
        </li>
      </Group>

      <Group label={t("notes.settings.locked", "Locked notes")} foot={t("notes.settings.locked_note", "Opening a locked note asks OwnWing ID to check it's you again (a passkey here, quick sign-in on the iPhone). It isn't encryption: whoever runs the server can still read it.")}>
        <li className="with-chip">
          <a className="row" href="/locked" onClick={(e) => link(e, "/locked")}>
            <Chip tone="red">
              <Lock size={17} />
            </Chip>
            <span className="text">{t("notes.settings.open_locked", "Locked notes")}</span>
            <CaretRight className="chev" size={16} />
          </a>
        </li>
      </Group>

      <Group label={t("notes.settings.appearance", "Appearance")} foot={t("notes.settings.appearance_note", "Light or dark is set once for every app, in your OwnWing account. Notes' accent is orange, on the iPhone too.")}>
        <li className="with-chip">
          <a className="row" href={OWNWING_ID_ACCOUNT} target="_blank" rel="noopener">
            <Chip tone="blue">
              <Sun size={17} />
            </Chip>
            <span className="text">{t("notes.settings.light_dark", "Light or dark")}</span>
            <span className="value">{t("notes.menu.account", "Your OwnWing account")}</span>
            <ArrowUpRight className="chev" size={16} role="img" aria-label={t("notes.new_tab", "Opens in a new tab")} />
          </a>
        </li>
      </Group>

      <Group label={t("notes.settings.about", "About")}>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip mark-chip" aria-hidden>
              <Mark size={29} />
            </span>
            <span className="text">{t("notes.settings.about.notes", "Notes")}</span>
            <span className="value">{t("notes.settings.about.tagline", "Your notes on your own server")}</span>
          </div>
        </li>
        <li className="with-chip">
          <div className="row">
            <Chip tone="green">
              <Globe size={17} />
            </Chip>
            <span className="text">{t("notes.settings.server", "Server")}</span>
            <bdi className="value" dir="ltr">
              {location.host}
            </bdi>
          </div>
        </li>
        <li className="with-chip">
          <div className="row">
            <Chip tone="gray">
              <Palette size={17} />
            </Chip>
            <span className="text">{t("notes.settings.about.icons", "Icons")}</span>
            <span className="value">Solar by 480 Design, CC BY 4.0</span>
          </div>
        </li>
      </Group>

      <Group>
        <li>
          <button className="row danger center" onClick={signOut}>
            <span className="text">{t("notes.menu.sign_out", "Sign out")}</span>
          </button>
        </li>
      </Group>
    </div>
  );
}

function Group({ label, foot, children }: { label?: string; foot?: ReactNode; children: ReactNode }) {
  return (
    <section className="group" aria-label={label}>
      {label && <h2 className="group-head">{label}</h2>}
      <ul className="cells">{children}</ul>
      {foot && <p className="group-foot">{foot}</p>}
    </section>
  );
}

function Chip({ tone, children }: { tone: "gray" | "blue" | "indigo" | "cyan" | "green" | "red"; children: ReactNode }) {
  return (
    <span className={`icon-chip ${tone}`} aria-hidden>
      {children}
    </span>
  );
}

// Settings, as every OwnWing settings screen (ownwing-design § A settings screen): one column of
// grouped rows, each with its icon chip, the consequences in a footer under each group. You first,
// then how Photos behaves on this device and how it looks after the library on the server (sorter,
// trash, nightly upkeep), sharing, the accent, what is running, and Sign out. The same groups, rows,
// words and values, in the same order, as the iPhone's Photos › Settings. Account matters (passcode,
// devices, light or dark) live in OwnWing ID.
import { useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import {
  Archive, ArrowUp, ArrowUpRight, ArrowsClockwise, CaretDown, CaretRight, Clock, Copy, FilmStrip, FolderSimple, Globe, House, Images, ImagesSquare,
  Info, MapPin, Moon, Palette, ShareNetwork, Sparkle, SquaresFour, Trash, Tray, UserCircle, UsersThree, Warning, X, type Icon,
} from "../icons";
import { api, type FamilyRules, type Person } from "../api";
import { useTogether } from "./Together";
import { ask } from "../confirm";
import { bytes, num, shortDate } from "../format";
import { t, tr } from "../i18n";
import { ago } from "./ago";
import { link } from "../router";
import { setPrefs, setTrashDays, usePrefs } from "../prefs";
import { AccentSwatches, Avatar, Mark, OWNWING_ID_ACCOUNT, PageHead, accountName, useLook, type Account } from "../shell";
import { useEnter } from "../motion";

interface Settings {
  trash_days: number;
  nightly_hour: number;
  library: { path: string; photos: number; videos: number; trashed: number; missing: number; people: number; albums: number; shares: number; last_scan: number | null };
  storage: { catalog: number; thumbnails: number; videos: number };
  ml: boolean;
  version: string;
  started: number;
}
interface Share { id: number; token: string; title: string; count: number | null; album_id: number | null; password: boolean; allow_download: boolean; expires_at: number | null; created_at: number }

/** How long the trash keeps files: the same five choices as on the iPhone. */
const TRASH_DAY_CHOICES = [7, 14, 30, 60, 90];

/** The chips' colours, the iPhone's IconChip tones. */
type Tone = "blue" | "green" | "red" | "gray" | "indigo" | "purple" | "pink" | "teal";

/** A group: its title above, its rows on a card, its footer (one or more sentences) under it. */
function Group({ title, foot, children }: { title?: string; foot?: ReactNode | ReactNode[]; children: ReactNode }) {
  const feet = (Array.isArray(foot) ? foot : [foot]).filter(Boolean);
  return (
    <section data-enter className="set-group" aria-label={title}>
      {title && <h2 className="set-head">{title}</h2>}
      <ul className="set-cells">{children}</ul>
      {feet.length > 0 && <div className="set-foot">{feet.map((f, i) => <p key={i}>{f}</p>)}</div>}
    </section>
  );
}

/** A row: its icon chip, the label (and a line under it), then a value, a control or a chevron. As a
 *  link (`href`, a new tab when `external`) or a button (`onClick`) the whole row is the target. */
function Cell({ icon: I, tone = "gray", chip, label, sub, value, children, href, external, onClick, wrap, className = "" }: {
  icon?: Icon; tone?: Tone; chip?: ReactNode; label: ReactNode; sub?: ReactNode; value?: ReactNode; children?: ReactNode;
  href?: string; external?: boolean; onClick?(): void; wrap?: boolean; className?: string;
}) {
  const lead = chip ?? (I && <span className={`set-chip ${tone}`} aria-hidden><I size={18} weight="fill" /></span>);
  const body = (
    <>
      {lead}
      <span className="set-text">
        <span className="set-title">{label}</span>
        {sub && <span className="set-sub">{sub}</span>}
      </span>
      {value !== undefined && <span className="set-cell-value figures">{value}</span>}
      {children && <span className="set-control">{children}</span>}
      {href && (external ? <ArrowUpRight size={17} className="set-chev rtl-flip" aria-hidden /> : <CaretRight size={17} className="set-chev rtl-flip" aria-hidden />)}
    </>
  );
  const cls = `set-cell${wrap ? " wrap" : ""} ${className}`.trim();
  return (
    <li className={lead ? "with-chip" : undefined}>
      {href ? (
        <a className={cls} href={href} {...(external ? { target: "_blank", rel: "noreferrer" } : { onClick: (e: React.MouseEvent) => link(e, href) })}>{body}</a>
      ) : onClick ? (
        <button type="button" className={cls} onClick={onClick}>{body}</button>
      ) : (
        <div className={cls}>{body}</div>
      )}
    </li>
  );
}

function Seg<T extends string | number>({ value, options, onChange, label }: { value: T; options: [T, string][]; onChange(v: T): void; label: string }) {
  return (
    <span className="seg set-seg" role="radiogroup" aria-label={label}>
      {options.map(([v, l]) => (
        <button key={String(v)} type="button" role="radio" aria-checked={value === v} onClick={() => onChange(v)}>{l}</button>
      ))}
    </span>
  );
}

/** A menu of choices at a row's end, as on the iPhone (a Picker): the value in grey with a caret. */
function Picker<T extends number>({ value, options, onChange, label }: { value: T; options: [T, string][]; onChange(v: T): void; label: string }) {
  return (
    <span className="set-picker">
      <select value={value} aria-label={label} onChange={(e) => onChange(Number(e.target.value) as T)}>
        {options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
      </select>
      <CaretDown size={14} aria-hidden />
    </span>
  );
}

/** An hour of the day ("03:00" or "3:00 AM"), in the reader's language. */
const hour = (h: number) => tr().date(new Date(Date.UTC(2000, 0, 1, h)), { hour: "numeric", minute: "2-digit", timeZone: "UTC" });

export function SettingsPage({ account, onSignOut }: { account: Account | null; onSignOut(): void }) {
  const [st, setSt] = useState<Settings | null>(null);
  const [sorter, setSorter] = useState<string | null>(null);
  const [shares, setShares] = useState<Share[] | null>(null);
  const prefs = usePrefs();
  const look = useLook();
  const together = useTogether();
  const [view, setView] = useState(() => {
    try {
      return (localStorage.getItem("photos-view") ?? "stories").split("-")[0];
    } catch {
      return "stories";
    }
  });
  const ref = useEnter<HTMLDivElement>([st ? 1 : 0]);

  const load = () => {
    api.get<Settings>("/api/settings").then((s) => { setSt(s); setTrashDays(s.trash_days); }).catch(() => {});
    api.get<{ mode: string }>("/api/sorter").then((s) => setSorter(s.mode)).catch(() => {});
    api.get<Share[]>("/api/shares").then(setShares).catch(() => {});
  };
  useEffect(load, []);

  const save = async (patch: Partial<Pick<Settings, "trash_days" | "nightly_hour">>, what: string) => {
    setSt((s) => (s ? { ...s, ...patch } : s));
    if (patch.trash_days) setTrashDays(patch.trash_days);
    try {
      await api.post("/api/settings", patch);
      toast(what);
    } catch (e) {
      toast.error((e as Error).message);
      load();
    }
  };
  const setSorterMode = async (mode: string) => {
    setSorter(mode);
    await api.post("/api/sorter", { mode }).catch((e) => toast.error((e as Error).message));
    toast(mode === "active" ? t("photos.desk.sorter_active", "The sorter now files new uploads") : mode === "shadow" ? t("photos.desk.sorter_shadow", "Shadow mode: deciding, not moving") : t("photos.desk.sorter_paused", "Sorter paused"));
  };
  const chooseView = (v: string) => {
    setView(v);
    try {
      localStorage.setItem("photos-view", v === "grid" || v === "squares" ? `${v}-m` : v);
    } catch {
      /* private mode */
    }
  };
  const rescan = async () => {
    await api.post("/api/settings/rescan");
    toast(t("photos.settings.rescanning", "Rescanning your library. Changes show up as they are found."));
  };
  const copyLink = (s: Share) => {
    navigator.clipboard?.writeText(`${location.origin}/s/${s.token}`);
    toast(t("photos.settings.link_copied", "Link copied"));
  };
  const revokeShare = async (s: Share) => {
    if (!(await ask({ title: t("photos.settings.stop_title", "Stop sharing “{title}”?", { title: s.title }), body: <p>{t("photos.settings.stop_body", "The link stops working at once for everyone who has it. The photos themselves are not touched.")}</p>, action: t("photos.settings.stop", "Stop sharing"), danger: true }))) return;
    await api.del(`/api/shares/${s.id}`);
    setShares((l) => l?.filter((x) => x.id !== s.id) ?? null);
    toast(t("photos.settings.link_off", "Link turned off"));
  };
  const L = st?.library;
  const count = (v: number | undefined) => (v === undefined ? "…" : num.format(v));
  // a value set elsewhere (the API takes 1 to 365) shows as one more choice rather than none
  const trashChoices = st && !TRASH_DAY_CHOICES.includes(st.trash_days) ? [...TRASH_DAY_CHOICES, st.trash_days].sort((a, b) => a - b) : TRASH_DAY_CHOICES;
  const shareNote = (s: Share) =>
    [
      s.album_id ? t("photos.settings.share_album", "Album") : t("photos.settings.share_photos", "{count, plural, one {# photo} other {# photos}}", { count: s.count ?? 0 }),
      t("photos.settings.share_made", "made {date}", { date: shortDate(s.created_at) }),
      s.password ? t("photos.settings.share_password", "password") : null,
      s.expires_at ? t("photos.settings.share_until", "until {date}", { date: shortDate(s.expires_at) }) : null,
      s.allow_download ? t("photos.settings.share_downloads", "downloads on") : null,
    ].filter(Boolean).join(" · ");
  // light or dark and the language are OwnWing ID's, for every app: the link sits inside the sentence
  const [lineA, lineB = ""] = t("photos.settings.account_line", "Light or dark and your language are set for every app in your {account}.", { account: "\u0001" }).split("\u0001");

  return (
    <div ref={ref} className="settings-page">
      <PageHead title={t("photos.settings.title", "Settings")} note={t("photos.settings.intro", "How Photos behaves on this device, and how it looks after your library on your server.")} />
      <div className="set-groups">
        <Group>
          <Cell className="tall" chip={<Avatar account={account} size={58} />} href={OWNWING_ID_ACCOUNT} external
            label={<span className="set-name" dir="auto">{accountName(account)}</span>} sub={t("photos.settings.you_sub", "OwnWing ID, devices and sign-in")} />
        </Group>

        <Group title={t("photos.settings.s_browsing", "Browsing")} foot={t("photos.settings.on_device", "On this device.")}>
          <Cell icon={House} tone="blue" label={t("photos.settings.open_on", "Open on")} sub={t("photos.settings.open_on_note", "The page Photos shows when you open it.")} wrap>
            <Seg label={t("photos.settings.open_on", "Open on")} value={prefs.start} options={[["home", t("photos.settings.open_home", "Home")], ["library", t("photos.settings.open_library", "Library")]]} onChange={(v) => setPrefs({ start: v })} />
          </Cell>
          <Cell icon={SquaresFour} tone="indigo" label={t("photos.settings.lists", "Photo lists")} sub={t("photos.settings.lists_note", "How the library, folders and albums show their photos at first. Each list can still switch.")} wrap>
            <Seg label={t("photos.settings.default_view", "Default view")} value={view} options={[["stories", t("photos.settings.view_stories", "Stories")], ["grid", t("photos.settings.view_grid", "Grid")], ["squares", t("photos.settings.view_squares", "Squares")], ["list", t("photos.settings.view_list", "List")]]} onChange={chooseView} />
          </Cell>
        </Group>

        <Group title={t("photos.settings.s_library", "Library")} foot={[t("photos.settings.library_note", "The real files on your server."), t("photos.settings.folder_note", "Changes made here, in Files, over a network share or in the terminal all land in the same files."), t("photos.settings.space_note", "Thumbnails and video copies can be rebuilt; the catalogue holds favourites, albums, people and the history.")]}>
          <Cell icon={ImagesSquare} tone="blue" label={t("photos.settings.stat_photos", "Photos")} value={count(L?.photos)} />
          <Cell icon={FilmStrip} tone="purple" label={t("photos.settings.stat_videos", "Videos")} value={count(L?.videos)} />
          <Cell icon={UserCircle} tone="teal" label={t("photos.settings.stat_people", "People")} value={count(L?.people)} />
          <Cell icon={Images} tone="pink" label={t("photos.settings.stat_albums", "Albums")} value={count(L?.albums)} />
          <Cell icon={Trash} tone="gray" label={t("photos.settings.stat_trash", "In the trash")} value={count(L?.trashed)} />
          {L && L.missing > 0 && <Cell icon={Warning} tone="red" label={t("photos.settings.stat_missing", "Missing")} value={num.format(L.missing)} />}
          <Cell icon={FolderSimple} tone="blue" label={t("photos.settings.folder", "Folder")} value={<code className="set-code" dir="ltr">{L?.path ?? t("photos.settings.folder_default", "Your library folder")}</code>} />
          <Cell icon={Clock} tone="gray" label={t("photos.settings.scan", "Last full scan")} sub={t("photos.settings.scan_note", "New and changed files are picked up by themselves; a full scan double-checks everything.")}
            value={L ? (L.last_scan ? ago(L.last_scan) : t("photos.settings.never", "Never")) : "…"} />
          <Cell icon={ArrowsClockwise} tone="green" label={t("photos.settings.rescan", "Rescan now")} onClick={rescan} className="action" />
          <Cell icon={Archive} tone="gray" label={t("photos.settings.space", "Space used by Photos")}
            sub={st ? t("photos.settings.space_value", "{thumbnails} thumbnails · {videos} videos · {catalog} catalogue", { thumbnails: bytes(st.storage.thumbnails), videos: bytes(st.storage.videos), catalog: bytes(st.storage.catalog) }) : undefined}
            value={st ? bytes(st.storage.thumbnails + st.storage.videos + st.storage.catalog) : "…"} />
        </Group>

        {together.family && <FamilyGroup />}

        <Group title={t("photos.settings.s_backup", "Phone backup")} foot={[t("photos.settings.backup_note", "Phones that back up their camera roll here."), t("photos.settings.backup_row_note", "The OwnWing app on the iPhone (Photos › Backup) keeps its photos and videos here. Pause, rename or forget a phone on the Backup page.")]}>
          <Cell icon={ArrowUp} tone="green" label={t("photos.settings.backup", "Backup")} href="/backup" />
        </Group>

        <Group title={t("photos.settings.s_sorter", "Sorter")} foot={t("photos.settings.sorter_note", "Phone backups and other uploads arrive in Camera Uploads; the sorter files them.")}>
          <Cell icon={Tray} tone="indigo" label={t("photos.settings.what", "What it does")} wrap
            sub={sorter === "shadow" ? t("photos.settings.shadow_note", "Shadow: it decides for every upload but moves nothing, so you can compare it with the old inbox service.") : sorter === "active" ? t("photos.settings.active_note", "It files every new upload into its folder by date; unsure ones wait in To review on the Desk.") : sorter ? t("photos.desk.off_note", "Paused: uploads stay in Camera Uploads.") : undefined}>
            {sorter && <Seg label={t("photos.settings.sorter", "Sorter")} value={sorter} options={[["active", t("photos.desk.mode_active", "Files uploads")], ["shadow", t("photos.desk.mode_shadow", "Shadow")], ["off", t("photos.desk.mode_off", "Paused")]]} onChange={setSorterMode} />}
          </Cell>
        </Group>

        <Group title={t("photos.settings.s_maintenance", "Trash and upkeep")} foot={t("photos.settings.maintenance_note", "Kept on the server for everyone using this library.")}>
          <Cell icon={Trash} tone="gray" label={t("photos.settings.keep", "Keep deleted photos")} sub={t("photos.settings.keep_note", "Files in the trash are deleted for good after this long. The trash itself is emptied on its page.")}>
            {st && <Picker label={t("photos.settings.keep", "Keep deleted photos")} value={st.trash_days} options={trashChoices.map((d) => [d, t("photos.settings.days", "{count, plural, one {# day} other {# days}}", { count: d })] as [number, string])}
              onChange={(d) => save({ trash_days: d }, t("photos.settings.kept_days", "{count, plural, one {Deleted photos are kept # day} other {Deleted photos are kept # days}}", { count: d }))} />}
          </Cell>
          <Cell icon={Moon} tone="indigo" label={t("photos.settings.nightly", "Nightly upkeep")} sub={t("photos.settings.nightly_note", "Backs up the catalogue, rescans, empties old trash and prunes backups once a day.")}>
            {st && <Picker label={t("photos.settings.nightly_hour", "Nightly upkeep hour")} value={st.nightly_hour} options={Array.from({ length: 24 }, (_, h) => [h, hour(h)] as [number, string])}
              onChange={(h) => save({ nightly_hour: h }, t("photos.settings.nightly_at", "Nightly upkeep at {time}", { time: hour(h) }))} />}
          </Cell>
        </Group>

        <Group title={t("photos.settings.s_sharing", "Sharing")} foot={t("photos.settings.sharing_note", "Links work for anyone who can reach your server.")}>
          {shares && shares.length === 0 && <li><p className="set-cell set-none">{t("photos.settings.no_links", "No links shared. Select photos or open an album and choose Share.")}</p></li>}
          {!shares && <li><p className="set-cell set-none">…</p></li>}
          {shares?.map((s) => (
            <Cell key={s.id} icon={ShareNetwork} tone="blue" label={<span dir="auto">{s.title}</span>} sub={shareNote(s)}>
              <button type="button" className="set-round" onClick={() => copyLink(s)} aria-label={t("photos.settings.copy_link", "Copy link")} title={t("photos.settings.copy_link", "Copy link")}><Copy size={18} /></button>
              <button type="button" className="set-round danger" onClick={() => revokeShare(s)} aria-label={t("photos.settings.stop_named", "Stop sharing {title}", { title: s.title })} title={t("photos.settings.stop", "Stop sharing")}><X size={18} /></button>
            </Cell>
          ))}
        </Group>

        <Group title={t("photos.settings.s_appearance", "Appearance")} foot={<>{lineA}<a href={OWNWING_ID_ACCOUNT} target="_blank" rel="noreferrer">{t("photos.settings.account_link", "OwnWing account")}</a>{lineB}</>}>
          <Cell icon={Palette} tone="pink" label={t("photos.settings.accent", "Accent colour")} sub={t("photos.settings.accent_note", "Used for the highlights and selection.")} wrap className="swatch-cell">
            <AccentSwatches value={look.accent} onChange={look.setAccent} size={30} />
          </Cell>
          <Cell icon={Moon} tone="indigo" label={t("photos.settings.light_dark", "Light or dark")} href={OWNWING_ID_ACCOUNT} external />
        </Group>

        <Group title={t("photos.settings.s_about", "About")} foot={[t("photos.settings.about_note", "Your photo library on your own server, working on the plain files."), t("photos.settings.ml_note", "SigLIP2 and InsightFace, run on your server: nothing leaves it.")]}>
          <Cell chip={<Mark size={29} />} label={t("photos.settings.about_photos", "Photos")} value={t("photos.settings.version", "Version {version}", { version: st?.version ?? "…" })} />
          <Cell icon={Sparkle} tone="purple" label={t("photos.settings.ml", "Search and faces")}
            value={st ? <span className={`set-pill${st.ml ? " ok" : ""}`}>{st.ml ? t("photos.settings.running", "Running") : t("photos.settings.unreachable", "Not reachable")}</span> : "…"} />
          <Cell icon={Clock} tone="green" label={t("photos.settings.since", "Running since")} value={st ? ago(st.started) : "…"} />
          <Cell icon={Globe} tone="blue" label={t("photos.settings.server", "Server")} value={<bdi dir="ltr">{location.host}</bdi>} />
          <Cell icon={Info} tone="gray" label={t("photos.settings.icons", "Icons")} sub={t("photos.settings.icons_note", "Solar by 480 Design, under the Creative Commons Attribution 4.0 licence.")} value="CC BY 4.0" href="https://creativecommons.org/licenses/by/4.0/" external />
        </Group>

        <Group>
          <li><button type="button" className="set-cell set-signout" onClick={onSignOut}>{t("photos.nav.sign_out", "Sign out")}</button></li>
        </Group>
      </div>
    </div>
  );
}

export default SettingsPage;

/** Family library: what the phone's backup sends there by itself (family.rs). The same rows as the
 *  iPhone's Photos › Settings › Family library. */
function FamilyGroup() {
  const [rules, setRules] = useState<FamilyRules | null>(null);
  const [people, setPeople] = useState<Person[]>([]);
  useEffect(() => {
    api.get<FamilyRules>("/api/family/auto").then(setRules).catch(() => {});
    api.get<Person[]>("/api/people").then((p) => setPeople(p.filter((x) => x.name && !x.hidden))).catch(() => {});
  }, []);
  const save = async (next: FamilyRules) => {
    setRules(next);
    try {
      setRules(await api.post<FamilyRules>("/api/family/auto", next));
    } catch (e) {
      toast.error((e as Error).message);
    }
  };
  const here = () => navigator.geolocation?.getCurrentPosition(
    (pos) => rules && save({ ...rules, home: { lat: pos.coords.latitude, lon: pos.coords.longitude, radius_m: rules.home?.radius_m ?? 200 } }),
    () => toast.error(t("photos.family.no_location", "This browser didn't give a location.")),
  );
  const radii: [number, string][] = [100, 200, 500, 1000].map((m) => [m, t("photos.family.metres", "{count} m", { count: m })]);
  return (
    <Group title={t("photos.family.s_family", "Family library")} foot={[
      t("photos.family.rules_note", "Photos your phone backs up go to the family library by themselves when they match a rule; everything else stays yours."),
      t("photos.family.faces_note", "The people rule waits until Photos has read the faces in a new photo."),
    ]}>
      <Cell icon={UsersThree} tone="teal" label={t("photos.family.auto", "Add from my phone's backup")}>
        {rules && <Seg label={t("photos.family.auto", "Add from my phone's backup")} value={rules.on ? "on" : "off"} options={[["on", t("photos.family.on", "On")], ["off", t("photos.family.off", "Off")]]} onChange={(v) => save({ ...rules, on: v === "on" })} />}
      </Cell>
      {rules?.on && (
        <>
          <Cell icon={MapPin} tone="green" label={t("photos.family.at_home", "Taken at home")} wrap
            sub={rules.home ? t("photos.family.home_at", "Within {radius} m of {lat}, {lon}", { radius: rules.home.radius_m, lat: rules.home.lat.toFixed(4), lon: rules.home.lon.toFixed(4) }) : t("photos.family.no_home", "Not set")}>
            <button type="button" className="btn ghost" onClick={here}>{t("photos.family.use_here", "Here")}</button>
            {rules.home && <Picker label={t("photos.family.radius", "Distance")} value={rules.home.radius_m} options={radii} onChange={(m) => save({ ...rules, home: { ...rules.home!, radius_m: m } })} />}
            {rules.home && <button type="button" className="set-round" aria-label={t("photos.family.clear_home", "Forget home")} onClick={() => save({ ...rules, home: null })}><X size={16} /></button>}
          </Cell>
          <Cell icon={UserCircle} tone="blue" label={t("photos.family.with_people", "With these people")} wrap
            sub={people.length === 0 ? t("photos.family.no_people", "Name people in People first.") : undefined}>
            <span className="chips">
              {people.map((p) => {
                const on = rules.people.includes(p.id);
                return <button key={p.id} type="button" className={`chip${on ? " on" : ""}`} aria-pressed={on}
                  onClick={() => save({ ...rules, people: on ? rules.people.filter((x) => x !== p.id) : [...rules.people, p.id] })}>{p.name}</button>;
              })}
            </span>
          </Cell>
        </>
      )}
    </Group>
  );
}

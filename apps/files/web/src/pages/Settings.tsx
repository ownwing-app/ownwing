// Settings (the avatar menu's), in the Apple Settings structure every OwnWing app and the iPhone
// share (the ownwing-design skill): You · Storage · Trash · Browsing · Keyboard · Appearance ·
// About · Sign out, as OwnWing's grouped lists. Files' accent is fixed, so Appearance has no
// accent row; light or dark, passkeys, devices and sessions are the OwnWing account's.
import { useEffect, type ReactNode } from "react";
import { OWNWING_ID_ACCOUNT, signOut, type Me } from "../api";
import * as act from "../actions";
import { bytes, type SortKey } from "../format";
import { ArrowUpRight, CaretDown, CaretRight, GridFour, Keyboard, Palette, Globe, Refresh, SortVertical, Sparkle, Sun, Trash, ChatRound, Broom } from "../icons";
import { ai as aiApi } from "../api";
import { useAiStatus } from "../ai";
import { toast } from "sonner";
import { useLook, type View } from "../look";
import { link } from "../router";
import { initials, Mark, PageHead } from "../shell";
import { dialog } from "../ui";
import { useList } from "../store";
import { t } from "../i18n";
import { SLOT, slot } from "../i18n/slot";
import { useSort } from "./sort";

const sortKeys = (): [SortKey, string][] => [
  ["name", t("files.col.name", "Name")],
  ["mtime", t("files.col.modified", "Modified")],
  ["size", t("files.col.size", "Size")],
  ["kind", t("files.details.kind", "Kind")],
];
/** Each key's two orders, said in its own words: [ascending, descending]. */
const orders = (k: SortKey): [string, string] =>
  k === "mtime"
    ? [t("files.settings.order.oldest", "Oldest first"), t("files.settings.order.newest", "Newest first")]
    : k === "size"
      ? [t("files.settings.order.smallest", "Smallest first"), t("files.settings.order.largest", "Largest first")]
      : [t("files.settings.order.a_z", "A to Z"), t("files.settings.order.z_a", "Z to A")];

export function Settings({ me }: { me: Me }) {
  const trash = useList("/api/trash");
  const { view, setView } = useLook();
  const { sort, desc, setSort } = useSort();
  useEffect(() => void (document.title = t("files.title.page", "{page} · Files", { page: t("files.menu.settings", "Settings") })), []);
  const s = me.storage!;
  const used = s.used + s.trash;
  const cap = s.quota ?? used + s.diskFree;
  const part = (n: number) => `${Math.max(n > 0 ? 0.8 : 0, (n / Math.max(1, cap)) * 100)}%`;
  const days = me.trashDays ?? 30;
  const [asc, dsc] = orders(sort);
  return (
    <div className="page settings">
      <PageHead title={t("files.menu.settings", "Settings")} />

      <Group label={t("files.settings.you", "You")}>
        <li className="with-avatar">
          <a className="row tall" href={OWNWING_ID_ACCOUNT} target="_blank" rel="noopener">
            <span className="avatar big" aria-hidden>
              {initials(me.person)}
            </span>
            <span className="text">
              <span className="title strong">
                <bdi>{me.person.name}</bdi>
              </span>
              <span className="sub">{t("files.settings.you_sub", "OwnWing account, devices and sign-in")}</span>
            </span>
            <ArrowUpRight className="chev" size={17} role="img" aria-label={t("files.new_tab", "Opens in a new tab")} />
          </a>
        </li>
      </Group>

      <Group
        label={t("files.storage", "Storage")}
        foot={slot(t("files.settings.plain_files_apps", "Your files are plain files on your server in {location}. Your apps' folders, like the Photos library, sit beside them in the same folder.", { location: SLOT }), <code>{me.location}</code>)}
      >
        <li>
          <div className="row block storage-row">
            <div className="big-figure figures">
              {bytes(used)}{" "}
              <span className="muted">
                {s.quota ? t("files.settings.of_quota", "of {quota}", { quota: bytes(s.quota) }) : t("files.settings.used_free", "used · {free} free on the server", { free: bytes(s.diskFree) })}
              </span>
            </div>
            <div className="meter" role="img" aria-label={t("files.settings.meter", "{files} in files, {trash} in the trash", { files: bytes(s.used), trash: bytes(s.trash) })}>
              <span className="m-files" style={{ width: part(s.used) }} />
              <span className="m-trash" style={{ width: part(s.trash) }} />
            </div>
            <ul className="legend">
              <li>
                <span className="dot files" /> {t("files.settings.files", "Files")} <strong className="figures">{bytes(s.used)}</strong>
              </li>
              <li>
                <span className="dot trash" /> {t("files.place.trash", "Trash")} <strong className="figures">{bytes(s.trash)}</strong>
              </li>
              <li>
                <span className="dot free" /> {s.quota ? t("files.settings.left", "Left in your drive") : t("files.settings.free", "Free on the server")} <strong className="figures">{bytes(s.quota ? Math.max(0, s.quota - used) : s.diskFree)}</strong>
              </li>
            </ul>
          </div>
        </li>
      </Group>

      <Group
        label={t("files.place.trash", "Trash")}
        foot={t("files.settings.trash_note", "{days, plural, one {Trashed items are deleted for good # day after they were trashed. Until then you can put them back.} other {Trashed items are deleted for good # days after they were trashed. Until then you can put them back.}}", { days })}
      >
        <li className="with-chip">
          <a className="row" href="/trash" onClick={(e) => link(e, "/trash")}>
            <Chip tone="gray">
              <Trash size={17} />
            </Chip>
            <span className="text">{t("files.settings.open_trash", "Open the trash")}</span>
            <CaretRight className="chev" size={16} />
          </a>
        </li>
        {trash.items && trash.items.length > 0 && (
          <li>
            <button className="row danger" onClick={() => act.emptyTrash(trash.items!.length)}>
              <span className="text">{t("files.settings.empty_trash", "Empty trash · {size}", { size: bytes(s.trash) })}</span>
            </button>
          </li>
        )}
      </Group>

      <SearchAi />

      <Group label={t("files.settings.browsing", "Browsing")} foot={t("files.settings.browsing_note", "Kept in this browser. The buttons above each folder change them too.")}>
        <li className="with-chip">
          <label className="row">
            <Chip tone="indigo">
              <GridFour size={17} />
            </Chip>
            <span className="text">{t("files.settings.folders_show", "Folders show")}</span>
            <Picker value={view} onChange={(v) => setView(v as View)}>
              <option value="list">{t("files.view.list", "List")}</option>
              <option value="grid">{t("files.view.grid", "Grid")}</option>
            </Picker>
          </label>
        </li>
        <li className="with-chip">
          <label className="row">
            <Chip tone="blue">
              <SortVertical size={17} />
            </Chip>
            <span className="text">{t("files.sort_by", "Sort by")}</span>
            <Picker value={sort} onChange={(k) => setSort(k as SortKey, k === "mtime" || k === "size")}>
              {sortKeys().map(([k, label]) => (
                <option key={k} value={k}>
                  {label}
                </option>
              ))}
            </Picker>
          </label>
        </li>
        <li className="with-chip">
          <label className="row">
            <Chip tone="cyan">
              <SortVertical size={17} />
            </Chip>
            <span className="text">{t("files.settings.order", "Order")}</span>
            <Picker value={desc ? "desc" : "asc"} onChange={(v) => setSort(sort, v === "desc")}>
              <option value="asc">{asc}</option>
              <option value="desc">{dsc}</option>
            </Picker>
          </label>
        </li>
      </Group>

      <Group label={t("files.settings.keyboard", "Keyboard")} foot={t("files.settings.keyboard_note", "Files works with the keyboard like Finder and Google Drive.")}>
        <li className="with-chip">
          <button className="row" onClick={() => dialog.set({ kind: "shortcuts" })}>
            <Chip tone="gray">
              <Keyboard size={17} />
            </Chip>
            <span className="text">{t("files.settings.show_shortcuts", "Show the shortcuts")}</span>
            <CaretRight className="chev" size={16} />
          </button>
        </li>
      </Group>

      <Group label={t("files.settings.appearance", "Appearance")} foot={t("files.settings.appearance_note", "Light or dark is set once for every app, in your OwnWing account. Files' accent is iris, on the iPhone too.")}>
        <li className="with-chip">
          <a className="row" href={OWNWING_ID_ACCOUNT} target="_blank" rel="noopener">
            <Chip tone="blue">
              <Sun size={17} />
            </Chip>
            <span className="text">{t("files.settings.light_dark", "Light or dark")}</span>
            <span className="value">{t("files.menu.account", "Your OwnWing account")}</span>
            <ArrowUpRight className="chev" size={16} role="img" aria-label={t("files.new_tab", "Opens in a new tab")} />
          </a>
        </li>
      </Group>

      <Group label={t("files.settings.about", "About")}>
        <li className="with-chip">
          <div className="row">
            <span className="icon-chip mark-chip" aria-hidden>
              <Mark size={29} />
            </span>
            <span className="text">{t("files.settings.about.files", "Files")}</span>
            <span className="value">{t("files.settings.about.tagline", "Your files on your own server")}</span>
          </div>
        </li>
        <li className="with-chip">
          <div className="row">
            <Chip tone="green">
              <Globe size={17} />
            </Chip>
            <span className="text">{t("files.settings.server", "Server")}</span>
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
            <span className="text">{t("files.settings.about.icons", "Icons")}</span>
            <span className="value">Solar by 480 Design, CC BY 4.0</span>
          </div>
        </li>
      </Group>

      <Group>
        <li>
          <button className="row danger center" onClick={signOut}>
            <span className="text">{t("files.menu.sign_out", "Sign out")}</span>
          </button>
        </li>
      </Group>
    </div>
  );
}

/** Search & AI (P4): on or off for this person, how far the server has read their files, whether
 *  its models and a GPU are there, and Rebuild. */
function SearchAi() {
  const [st, set] = useAiStatus();
  if (!st) return null;
  const pct = st.total ? Math.round((st.indexed / st.total) * 100) : 100;
  const toggle = () =>
    aiApi.setOn(!st.on).then(
      (r) => set(r),
      (e) => toast.error((e as Error).message),
    );
  const rebuild = () =>
    aiApi.rebuild().then(
      (r) => {
        set(r);
        toast(t("files.settings.ai.rebuilding", "Reading your files again. Search works meanwhile."));
      },
      (e) => toast.error((e as Error).message),
    );
  return (
    <Group
      label={t("files.settings.ai", "Search & AI")}
      foot={t("files.settings.ai_note", "Search by meaning, text in scans, document types, copies and tidy-up tips run on your server, on your own files only. The Vault is never read, and nothing leaves the server.")}
    >
      <li className="with-chip">
        <label className="row">
          <Chip tone="indigo">
            <Sparkle size={17} />
          </Chip>
          <span className="text">{t("files.settings.ai.on", "Search & AI")}</span>
          <input type="checkbox" className="switch" role="switch" checked={st.on} onChange={toggle} aria-checked={st.on} />
        </label>
      </li>
      {st.on && (
        <>
          <li>
            <div className="row block">
              <span className="text">
                <span className="title">
                  {st.indexed >= st.total
                    ? t("files.settings.ai.done", "{count, plural, one {# file read} other {All # files read}}", { count: st.total })
                    : t("files.settings.ai.progress", "{done} of {total} files read", { done: st.indexed, total: st.total })}
                </span>
                <span className="sub">
                  {st.ml ? t("files.settings.ai.models_on", "The server's models are there: search by meaning and text in scans are on.") : t("files.settings.ai.models_off", "The server's models aren't reachable: types, copies and tips still work; meaning and OCR follow when they're back.")}
                </span>
              </span>
              {st.indexed < st.total && (
                <div className="meter ai-meter" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
                  <span className="m-files" style={{ width: `${pct}%` }} />
                </div>
              )}
            </div>
          </li>
          <li className="with-chip">
            <div className="row">
              <Chip tone={st.gpu ? "green" : "gray"}>
                <ChatRound size={17} />
              </Chip>
              <span className="text">{t("files.settings.ai.ask", "Ask and summaries")}</span>
              <span className="value">{st.gpu ? t("files.settings.ai.gpu_on", "On, with the server's GPU") : t("files.settings.ai.gpu_off", "Needs a GPU")}</span>
            </div>
          </li>
          <li className="with-chip phone-only">
            <a className="row" href="/ask" onClick={(e) => link(e, "/ask")}>
              <Chip tone="indigo">
                <ChatRound size={17} />
              </Chip>
              <span className="text">{t("files.place.ask", "Ask")}</span>
              <CaretRight className="chev" size={16} />
            </a>
          </li>
          <li className="with-chip phone-only">
            <a className="row" href="/tidy" onClick={(e) => link(e, "/tidy")}>
              <Chip tone="cyan">
                <Broom size={17} />
              </Chip>
              <span className="text">{t("files.place.tidy", "Tidy up")}</span>
              <CaretRight className="chev" size={16} />
            </a>
          </li>
          <li className="with-chip">
            <button className="row" onClick={rebuild} disabled={st.running}>
              <Chip tone="blue">
                <Refresh size={17} />
              </Chip>
              <span className="text">{st.running ? t("files.settings.ai.running", "Reading your files…") : t("files.settings.ai.rebuild", "Read everything again")}</span>
            </button>
          </li>
        </>
      )}
    </Group>
  );
}

/** A group of the grouped list: a title, a card of rows, a footer under it. */
function Group({ label, foot, children }: { label?: string; foot?: ReactNode; children: ReactNode }) {
  return (
    <section className="group" aria-label={label}>
      {label && <h2 className="group-head">{label}</h2>}
      <ul className="cells">{children}</ul>
      {foot && <p className="group-foot">{foot}</p>}
    </section>
  );
}

/** A 29px icon chip: a white glyph on a coloured rounded square. */
function Chip({ tone, children }: { tone: "gray" | "blue" | "indigo" | "cyan" | "green" | "red"; children: ReactNode }) {
  return (
    <span className={`icon-chip ${tone}`} aria-hidden>
      {children}
    </span>
  );
}

/** A value picked from a short list, drawn as the row's value (a native select). */
function Picker({ value, onChange, children }: { value: string; onChange: (v: string) => void; children: ReactNode }) {
  return (
    <span className="picker">
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        {children}
      </select>
      <CaretDown size={14} />
    </span>
  );
}

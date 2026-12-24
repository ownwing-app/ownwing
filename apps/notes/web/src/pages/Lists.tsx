// The lists of notes: All notes, a folder, Pinned, Recent, Shared with me, Locked, Trash, a tag,
// search; as a list or a gallery (look.ts, per browser). Pinned notes come first everywhere.
import { useCallback, useEffect, useState, type ReactNode } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { attachmentUrl, type Folder, type NoteSummary, type View } from "../api";
import * as act from "../actions";
import { DotsThree, Folder as FolderIcon, GridFour, ListBullets, Lock, Notes, Pin, Plus, Trash, Users } from "../icons";
import { useLook } from "../look";
import { link, useLocation } from "../router";
import { FolderMenu, FolderTree, PageHead, TagList } from "../shell";
import { here, setTitle, useFolders, useResource } from "../store";
import { collate, noteCount, when } from "../format";
import { dir, t } from "../i18n";

function ViewToggle() {
  const { view, setView } = useLook();
  return (
    <div className="seg" role="radiogroup" aria-label={t("notes.view.label", "Show as")}>
      <button role="radio" aria-checked={view === "grid"} className={view === "grid" ? "on" : ""} onClick={() => setView("grid")} aria-label={t("notes.view.cards", "Cards")}>
        <GridFour size={18} className="seg-icon" /> <span className="tool-label">{t("notes.view.cards", "Cards")}</span>
      </button>
      <button role="radio" aria-checked={view === "list"} className={view === "list" ? "on" : ""} onClick={() => setView("list")} aria-label={t("notes.view.list", "List")}>
        <ListBullets size={18} className="seg-icon" /> <span className="tool-label">{t("notes.view.list", "List")}</span>
      </button>
    </div>
  );
}

function NoteMenu({ note }: { note: NoteSummary }) {
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        <button className="more-btn" aria-label={t("notes.more_for", "More for {title}", { title: note.title || t("notes.untitled", "New note") })} onClick={(e) => (e.preventDefault(), e.stopPropagation())}>
          <DotsThree size={18} weight="bold" />
        </button>
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu" align="end" sideOffset={6} collisionPadding={12}>
          <act.NoteItems note={note} />
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

function Badges({ n }: { n: NoteSummary }) {
  return (
    <>
      {n.pinned && <Pin size={14} weight="fill" className="badge pin" aria-label={t("notes.badge.pinned", "Pinned")} />}
      {n.locked && <Lock size={14} className="badge" aria-label={t("notes.badge.locked", "Locked")} />}
      {(n.shared || n.owner) && <Users size={14} className="badge" aria-label={t("notes.badge.shared", "Shared")} />}
    </>
  );
}

function Snippet({ n }: { n: NoteSummary }) {
  if (n.locked) return <span className="note-snippet muted">{t("notes.locked.snippet", "Locked")}</span>;
  return <span className="note-snippet">{n.snippet || t("notes.no_text", "No more text")}</span>;
}

const href = (n: NoteSummary) => `/note/${n.id}`;

function NoteRow({ n, folders }: { n: NoteSummary; folders?: Map<string, string> }) {
  const where = n.owner ? t("notes.shared_by", "From {name}", { name: n.owner.name }) : n.folder && folders?.get(n.folder);
  return (
    <a href={href(n)} className="note-row" onClick={(e) => link(e, href(n))}>
      <span className="note-row-text">
        <span className="note-title">
          {n.title || t("notes.untitled", "New note")}
          <Badges n={n} />
        </span>
        <span className="note-line">
          <span className="note-date figures">{when(n.trashedAt ?? n.updatedAt)}</span>
          <Snippet n={n} />
        </span>
        {(where || n.tags.length > 0) && (
          <span className="note-meta">
            {where && (
              <span className="note-loc">
                <FolderIcon size={13} /> {where}
              </span>
            )}
            {n.tags.slice(0, 4).map((tag) => (
              <span key={tag} className="note-tag">
                #{tag}
              </span>
            ))}
          </span>
        )}
      </span>
      {n.thumb && !n.locked && <img className="note-thumb" src={attachmentUrl(n.thumb)} alt="" loading="lazy" />}
      <span className="c-more" onClick={(e) => e.preventDefault()}>
        <NoteMenu note={n} />
      </span>
    </a>
  );
}

function NoteCard({ n }: { n: NoteSummary }) {
  const date = when(n.trashedAt ?? n.updatedAt);
  // the tags at the end of the first lines are the pills under them
  const text = n.snippet.replace(/(\s*#[\p{L}\p{N}_-]+)+$/u, "");
  return (
    <a href={href(n)} className="note-card" onClick={(e) => link(e, href(n))}>
      {n.thumb && !n.locked && <img src={attachmentUrl(n.thumb)} alt="" loading="lazy" />}
      <span className="note-title">
        <span className="note-name">{n.title || t("notes.untitled", "New note")}</span>
        <Badges n={n} />
      </span>
      {n.locked ? <span className="note-card-text">{t("notes.locked.snippet", "Locked")}</span> : text && <span className="note-card-text">{text}</span>}
      {n.tags.length > 0 && !n.locked && (
        <span className="note-tags">
          {n.tags.slice(0, 3).map((tag) => (
            <span key={tag} className="note-tag">
              #{tag}
            </span>
          ))}
        </span>
      )}
      <span className="note-card-foot">
        <span className="note-date figures">{n.owner ? `${date} · ${t("notes.shared_by", "From {name}", { name: n.owner.name })}` : date}</span>
        <span className="note-card-more" onClick={(e) => e.preventDefault()}>
          <NoteMenu note={n} />
        </span>
      </span>
    </a>
  );
}

/** How many columns of cards the list is wide: two on a phone, then one per 230 px. */
function useColumns() {
  const [n, setN] = useState(4);
  const ref = useCallback((el: HTMLDivElement | null) => {
    if (!el) return;
    const measure = () => {
      const w = el.clientWidth;
      setN(w < 300 ? 1 : w < 560 ? 2 : Math.min(5, Math.floor((w + 12) / 242)));
    };
    measure();
    const seen = new ResizeObserver(measure);
    seen.observe(el);
    return () => seen.disconnect();
  }, []);
  return [ref, n] as const;
}

/** Cards dealt across the columns, so the first row reads in order. */
function NoteCards({ list }: { list: NoteSummary[] }) {
  const [ref, n] = useColumns();
  return (
    <div className="note-cards" ref={ref} style={{ gridTemplateColumns: `repeat(${n}, minmax(0, 1fr))` }}>
      {Array.from({ length: n }, (_, c) => (
        <div key={c} className="note-column">
          {list
            .filter((_, i) => i % n === c)
            .map((note) => (
              <NoteCard key={note.id} n={note} />
            ))}
        </div>
      ))}
    </div>
  );
}

/** Pinned first, then the newest. */
const order = (a: NoteSummary, b: NoteSummary) => Number(b.pinned) - Number(a.pinned) || b.updatedAt - a.updatedAt;

export function NoteGrid({ notes, empty, keepOrder = false }: { notes: NoteSummary[] | null; empty: ReactNode; keepOrder?: boolean }) {
  const { view } = useLook();
  const folders = useFolders();
  const names = new Map((folders ?? []).map((f) => [f.id, f.name]));
  if (!notes)
    return (
      <div className="skeleton-list" aria-hidden>
        {[0, 1, 2, 3].map((i) => (
          <div key={i} className="sk-row">
            <div className="sk-line" style={{ width: `${60 - i * 8}%` }} />
          </div>
        ))}
      </div>
    );
  if (!notes.length) return <>{empty}</>;
  const list = keepOrder ? notes : [...notes].sort(order);
  return view === "grid" ? (
    <NoteCards list={list} />
  ) : (
    <div className="note-list">
      {list.map((n) => (
        <NoteRow key={n.id} n={n} folders={names} />
      ))}
    </div>
  );
}

/** Nothing here: a bird, a line, a way on. */
export function Empty({ bird, title, text, action }: { bird: string; title: string; text: string; action?: ReactNode }) {
  return (
    <div className="empty">
      <div className="empty-art" aria-hidden>
        <img src={`/flock/${bird}.svg`} alt="" />
      </div>
      <strong>{title}</strong>
      <p>{text}</p>
      {action && <div className="empty-actions">{action}</div>}
    </div>
  );
}

const NewButton = ({ folder }: { folder?: string | null }) => (
  <button className="btn pill primary" onClick={() => void act.newNote(folder ?? null)}>
    <Plus size={18} /> {t("notes.action.new_note", "New note")}
  </button>
);

const titles = (): Record<View, string> => ({
  all: t("notes.place.all", "All notes"),
  pinned: t("notes.place.pinned", "Pinned"),
  recent: t("notes.place.recent", "Recent"),
  shared: t("notes.place.shared", "Shared with me"),
  locked: t("notes.place.locked", "Locked"),
  trash: t("notes.place.trash", "Trash"),
});

/** One of the places: All notes, Pinned, Recent, Shared with me, Locked, Trash. */
export function Place({ view, trashDays }: { view: View; trashDays: number }) {
  const notes = useResource<{ notes: NoteSummary[] }>(`/api/notes?view=${view}`).data?.notes ?? null;
  const title = titles()[view];
  useEffect(() => {
    setTitle(`${title} · Notes`);
    here.set(null);
  }, [title]);
  const empties: Record<View, ReactNode> = {
    all: <Empty bird="first-note" title={t("notes.empty.all.title", "No notes yet")} text={t("notes.empty.all.text", "Write one, or bring yours from Google Keep, Evernote or Markdown files (New › Import).")} action={<NewButton />} />,
    pinned: <Empty bird="nothing-pinned" title={t("notes.empty.pinned.title", "Nothing pinned")} text={t("notes.empty.pinned.text", "Pin the notes you open often: they stay at the top of every list.")} />,
    recent: <Empty bird="nothing-recent" title={t("notes.empty.recent.title", "Nothing recent")} text={t("notes.empty.recent.text", "The notes you change show here.")} />,
    shared: <Empty bird="nothing-shared" title={t("notes.empty.shared.title", "Nothing shared with you")} text={t("notes.empty.shared.text", "When someone in your home shares a note or a folder with you, it shows here.")} />,
    locked: <Empty bird="locked" title={t("notes.empty.locked.title", "No locked notes")} text={t("notes.empty.locked.text", "Lock a note from its menu: opening it then needs a fresh check with OwnWing. It isn't encryption: whoever runs the server can still read it.")} />,
    trash: <Empty bird="trash-empty" title={t("notes.empty.trash.title", "The trash is empty")} text={t("notes.empty.trash.text", "Notes you delete stay here for {days} days, then go for good.", { days: trashDays })} />,
  };
  return (
    <div className="page">
      <PageHead
        title={title}
        sub={view === "trash" && notes?.length ? t("notes.trash.sub", "Notes here are deleted for good after {days} days.", { days: trashDays }) : notes ? noteCount(notes.length) : undefined}
        tools={
          <>
            {view === "trash" && !!notes?.length && (
              <button className="tool-pill pill" onClick={act.emptyTrash}>
                <Trash size={18} /> <span className="tool-label">{t("notes.empty_trash.action", "Empty the trash")}</span>
              </button>
            )}
            <ViewToggle />
          </>
        }
      />
      {view === "all" && <Shortcuts />}
      <NoteGrid notes={notes} empty={empties[view]} keepOrder={view === "recent" || view === "trash"} />
    </div>
  );
}

/** Phones: All, Pinned and the folders, one tap from the list (wide screens have them in the sidebar). */
function Shortcuts() {
  const top = (useFolders() ?? []).filter((f) => !f.parent).sort((a, b) => collate(a.name, b.name));
  const links = [{ path: "/", label: t("notes.chip.all", "All") }, { path: "/pinned", label: t("notes.place.pinned", "Pinned") }, ...top.map((f) => ({ path: `/folder/${f.id}`, label: f.name }))];
  return (
    <nav className="chips shortcuts" aria-label={t("notes.places", "Places")}>
      {links.map((l) => (
        <a key={l.path} className={`chip${l.path === "/" ? " on" : ""}`} href={l.path} onClick={(e) => link(e, l.path)}>
          {l.label}
        </a>
      ))}
    </nav>
  );
}

/** A folder: its own folders as chips, then its notes. */
export function FolderPage({ id }: { id: string }) {
  const folders = useFolders();
  const folder = folders?.find((f) => f.id === id) ?? null;
  const notes = useResource<{ notes: NoteSummary[] }>(`/api/notes?folder=${encodeURIComponent(id)}`).data?.notes ?? null;
  const kids = (folders ?? []).filter((f) => f.parent === id).sort((a, b) => collate(a.name, b.name));
  const path: Folder[] = [];
  for (let f = folder; f; f = f.parent ? (folders?.find((x) => x.id === f!.parent) ?? null) : null) path.unshift(f);
  useEffect(() => {
    here.set(folder && folder.role !== "viewer" ? id : null);
    if (folder) setTitle(`${folder.name} · Notes`);
    return () => here.set(null);
  }, [id, folder]);
  return (
    <div className="page">
      <PageHead
        kicker={
          path.length > 1 ? (
            <span className="crumbs">
              {path.slice(0, -1).map((f) => (
                <span key={f.id} className="crumb-wrap">
                  <a className="crumb" href={`/folder/${f.id}`} onClick={(e) => link(e, `/folder/${f.id}`)}>
                    {f.name}
                  </a>
                  <span className="crumb-sep">/</span>
                </span>
              ))}
            </span>
          ) : folder?.owner ? (
            t("notes.shared_by", "From {name}", { name: folder.owner.name })
          ) : undefined
        }
        title={folder?.name ?? ""}
        sub={notes ? noteCount(notes.length) : undefined}
        tools={
          <>
            {folder && folder.role !== "viewer" && (
              <button className="tool-pill pill" onClick={() => void act.newNote(id)}>
                <Plus size={18} /> <span className="tool-label">{t("notes.action.new_note", "New note")}</span>
              </button>
            )}
            <ViewToggle />
            {folder && <FolderMenu folder={folder} big />}
          </>
        }
      />
      {kids.length > 0 && (
        <div className="chips folder-chips">
          {kids.map((f) => (
            <a key={f.id} className="chip" href={`/folder/${f.id}`} onClick={(e) => link(e, `/folder/${f.id}`)}>
              <FolderIcon size={16} /> {f.name}
            </a>
          ))}
        </div>
      )}
      <NoteGrid
        notes={notes}
        empty={<Empty bird="first-note" title={t("notes.empty.folder.title", "No notes in this folder")} text={t("notes.empty.folder.text", "New notes made here stay in it.")} action={folder && folder.role !== "viewer" ? <NewButton folder={id} /> : undefined} />}
      />
    </div>
  );
}

export function TagPage({ tag }: { tag: string }) {
  const notes = useResource<{ notes: NoteSummary[] }>(`/api/notes?tag=${encodeURIComponent(tag)}`).data?.notes ?? null;
  useEffect(() => setTitle(`#${tag} · Notes`), [tag]);
  return (
    <div className="page">
      <PageHead kicker={t("notes.tag.kicker", "Tag")} title={`#${tag}`} sub={notes ? noteCount(notes.length) : undefined} tools={<ViewToggle />} />
      <NoteGrid notes={notes} empty={<Empty bird="no-tag" title={t("notes.empty.tag.title", "No notes with this tag")} text={t("notes.empty.tag.text", "Write #{tag} in a note to find it here.", { tag })} />} />
    </div>
  );
}

interface SearchHit {
  id: string;
  title: string;
  subtitle: string;
  kind: string;
  url: string;
  date?: number;
}

/** Search: the server reads every note's words; the notes it finds, newest first. */
export function SearchPage() {
  const path = useLocation();
  const q = new URLSearchParams(path.split("?")[1] ?? "").get("q")?.trim() ?? "";
  const hits = useResource<{ items: SearchHit[] }>(q ? `/api/search?${new URLSearchParams({ q, limit: "100" })}` : null);
  const all = useResource<{ notes: NoteSummary[] }>("/api/notes?view=all").data?.notes ?? null;
  const shared = useResource<{ notes: NoteSummary[] }>("/api/notes?view=shared").data?.notes ?? null;
  useEffect(() => setTitle(`${t("notes.search", "Search")} · Notes`), []);
  const known = new Map([...(all ?? []), ...(shared ?? [])].map((n) => [n.id, n]));
  let notes: NoteSummary[] | null = null;
  if (q && hits.data) {
    notes = hits.data.items.map(
      (h) =>
        known.get(h.id) ?? { id: h.id, folder: null, title: h.title, snippet: h.subtitle, tags: [], pinned: false, locked: false, createdAt: h.date ?? 0, updatedAt: h.date ?? 0, role: "viewer", shared: false, words: 0 },
    );
  } else if (q && hits.error && all) {
    // the server's search isn't answering: the titles and first lines this page already has
    const low = q.toLowerCase();
    notes = all.filter((n) => `${n.title} ${n.snippet} ${n.tags.map((x) => `#${x}`).join(" ")}`.toLowerCase().includes(low));
  }
  return (
    <div className="page">
      <PageHead title={q ? t("notes.search.title", "“{q}”", { q }) : t("notes.search", "Search")} sub={notes ? noteCount(notes.length) : undefined} tools={<ViewToggle />} />
      {q ? (
        <NoteGrid notes={notes} keepOrder empty={<Empty bird="nothing-found" title={t("notes.search.none.title", "Nothing found")} text={t("notes.search.none.text", "No note has these words. Try fewer, or another spelling.")} />} />
      ) : (
        <Empty bird="nothing-found" title={t("notes.search.start.title", "Search every note")} text={t("notes.search.start.text", "Titles, text, checklists and #tags.")} />
      )}
    </div>
  );
}

/** The phone's Folders tab (wide screens have them in the sidebar): folders and tags. */
export function FoldersPage() {
  const folders = useFolders();
  const path = useLocation().split("?")[0];
  useEffect(() => setTitle(`${t("notes.place.folders", "Folders")} · Notes`), []);
  return (
    <div className="page">
      <PageHead
        title={t("notes.place.folders", "Folders")}
        tools={
          <button className="tool-pill pill" onClick={() => act.newFolder(null)}>
            <Plus size={18} /> <span className="tool-label">{t("notes.action.new_folder", "New folder")}</span>
          </button>
        }
      />
      <div className="panel folders-card">
        {[
          { path: "/pinned", label: t("notes.place.pinned", "Pinned"), Icon: Pin },
          { path: "/recent", label: t("notes.place.recent", "Recent"), Icon: Notes },
          { path: "/locked", label: t("notes.place.locked", "Locked"), Icon: Lock },
        ].map(({ path: p, label, Icon }) => (
          <a key={p} href={p} className="tree-link place-link" onClick={(e) => link(e, p)}>
            <Icon size={18} /> <span className="tree-name">{label}</span>
          </a>
        ))}
      </div>
      <h2 className="section-title">{t("notes.folders", "Folders")}</h2>
      <div className="panel folders-card">{folders?.length ? <FolderTree folders={folders} active={path} /> : <p className="side-empty">{t("notes.folders.none", "No folders yet")}</p>}</div>
      <h2 className="section-title">{t("notes.tags", "Tags")}</h2>
      <TagList active={path} />
    </div>
  );
}

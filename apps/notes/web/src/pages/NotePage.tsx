// One note: its header (where it is, who is here, saved or not, pin, share, history, more), the
// editor on its live document, the version history beside it, and the locked card when it is
// locked and this session hasn't been checked again.
import { useEffect, useState, useSyncExternalStore } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import * as Y from "yjs";
import { toast } from "sonner";
import { api, ApiError, confirmIdentity, fromB64, type Block, type Me, type Note, type NoteSummary, type Version } from "../api";
import * as act from "../actions";
import { Blocks } from "../Blocks";
import { NoteEditor } from "../Editor";
import { ArrowLeft, DotsThree, History, Lock, Pin, Restore, Share, Warning, X } from "../icons";
import { LiveNote } from "../live";
import { link, navigate, useLocation } from "../router";
import { changed, dialog, here, setTitle, useFolders, useResource, useVersion } from "../store";
import { initials } from "../shell";
import { longDate, when, wordCount } from "../format";
import { dir, t } from "../i18n";

type Load = { state: "loading" } | { state: "open"; note: Note } | { state: "locked"; note?: NoteSummary } | { state: "error"; error: string };

export function NotePage({ id, me }: { id: string; me: Me }) {
  const path = useLocation();
  const unlocking = new URLSearchParams(path.split("?")[1] ?? "").get("unlock") === "1";
  const v = useVersion();
  const [load, setLoad] = useState<Load & { id: string }>({ state: "loading", id });
  useEffect(() => {
    let live = true;
    const get = () =>
      api.get<Note>(`/api/notes/${encodeURIComponent(id)}`).then(
        (note) => live && setLoad({ state: "open", note, id }),
        (e: Error) => {
          if (!live) return;
          if (e instanceof ApiError && e.stepUp) setLoad({ state: "locked", id });
          else setLoad({ state: "error", error: e.message, id });
        },
      );
    if (unlocking) {
      // back from OwnWing ID's fresh check: this session may open locked notes for a while
      api
        .post("/api/unlock")
        .catch((e: Error) => toast(e.message))
        .finally(() => {
          navigate(`/note/${id}`, { replace: true });
          void get();
        });
    } else void get();
    return () => {
      live = false;
    };
  }, [id, unlocking, v]);
  const current = load.id === id ? load : { state: "loading" as const };
  if (current.state === "loading") return <div className="page note-page" aria-busy />;
  if (current.state === "error")
    return (
      <div className="page note-page">
        <div className="empty">
          <div className="empty-art">
            <Warning size={30} />
          </div>
          <strong>{t("notes.open.failed", "This note couldn't open")}</strong>
          <p>{current.error}</p>
        </div>
      </div>
    );
  if (current.state === "locked") return <LockedCard id={id} />;
  return <OpenNote key={current.note.id} note={current.note} me={me} />;
}

/** A locked note, before the fresh check: say plainly what the lock is and isn't. */
function LockedCard({ id }: { id: string }) {
  useEffect(() => setTitle(`${t("notes.locked.title", "Locked note")} · Notes`), []);
  return (
    <div className="page note-page">
      <div className="locked-card panel">
        <div className="empty-art">
          <Lock size={30} />
        </div>
        <strong>{t("notes.locked.title", "Locked note")}</strong>
        <p>{t("notes.locked.text", "Locked notes need a fresh check with OwnWing ID. This isn't encryption: whoever runs the server can read it.")}</p>
        <button className="btn pill primary" onClick={() => confirmIdentity(id)}>
          {t("notes.locked.action", "Confirm it's you")}
        </button>
      </div>
    </div>
  );
}

/** A colour of the suite's for a person who has no colour from the server yet. */
const fallbackColor = "#F2711C";

function OpenNote({ note, me }: { note: Note; me: Me }) {
  const [live] = useState(() => {
    const doc = new Y.Doc();
    if (note.doc) {
      try {
        Y.applyUpdate(doc, fromB64(note.doc));
      } catch {
        /* the live socket's hello brings the whole document anyway */
      }
    }
    return new LiveNote(note.id, doc);
  });
  useEffect(() => {
    live.start();
    return () => live.stop();
  }, [live]);
  const state = useSyncExternalStore(live.subscribe, live.getState);
  const [history, setHistory] = useState(false);
  const folders = useFolders();
  const folder = note.folder ? folders?.find((f) => f.id === note.folder) : null;
  const role = state.role ?? note.role;
  const editable = role !== "viewer" && !note.trashedAt;
  const mine = state.peers.find((p) => p.id === state.you);
  const [user, setUser] = useState({ name: me.person.name, color: fallbackColor });
  if (mine && (mine.color !== user.color || mine.name !== user.name)) setUser({ name: mine.name, color: mine.color });
  useEffect(() => {
    setTitle(`${note.title || t("notes.untitled", "New note")} · Notes`);
    here.set(note.folder);
    return () => here.set(null);
  }, [note.title, note.folder]);
  const back = folder ? `/folder/${folder.id}` : note.owner ? "/shared" : "/";
  const others = state.peers.filter((p) => p.id !== state.you);
  const status =
    state.status === "offline"
      ? t("notes.status.offline", "Offline: changes are kept here and sent when it's back")
      : state.status === "connecting"
        ? t("notes.status.connecting", "Connecting…")
        : state.pending
          ? t("notes.status.saving", "Saving…")
          : state.savedAt
            ? t("notes.status.saved_at", "Saved {when}", { when: when(state.savedAt) })
            : t("notes.status.saved", "Saved");
  return (
    <div className={`page note-page${history ? " with-history" : ""}`}>
      <div className="note-head">
        <a href={back} className="round panel pressable note-back" onClick={(e) => link(e, back)} aria-label={t("notes.back", "Back")}>
          <ArrowLeft size={20} />
        </a>
        <div className="note-where">
          <span className="note-folder">{note.owner ? t("notes.shared_by", "From {name}", { name: note.owner.name }) : (folder?.name ?? t("notes.place.all", "All notes"))}</span>
          <span className={`note-status${state.status === "offline" ? " off" : ""}`} role="status">
            {status}
            {role === "viewer" && ` · ${t("notes.status.view_only", "View only")}`}
          </span>
        </div>
        {others.length > 0 && (
          <div className="peers" aria-label={t("notes.peers", "Also here: {names}", { names: others.map((p) => p.name).join(", ") })}>
            {others.slice(0, 4).map((p) => (
              <span key={p.id} className="avatar small peer" style={{ background: p.color }} title={p.name}>
                {initials(p)}
              </span>
            ))}
            {others.length > 4 && <span className="avatar small peer more">+{others.length - 4}</span>}
          </div>
        )}
        <div className="note-tools">
          {editable && (
            <button className="tool-btn round panel pressable" aria-pressed={note.pinned} onClick={() => void act.pin(note)} aria-label={note.pinned ? t("notes.action.unpin", "Unpin") : t("notes.action.pin", "Pin")} title={note.pinned ? t("notes.action.unpin", "Unpin") : t("notes.action.pin", "Pin")}>
              <Pin size={19} weight={note.pinned ? "fill" : "regular"} />
            </button>
          )}
          {note.role === "owner" && (
            <button className="tool-btn round panel pressable" onClick={() => dialog.set({ kind: "share", target: "note", id: note.id, name: note.title })} aria-label={t("notes.action.share", "Share…")} title={t("notes.action.share", "Share…")}>
              <Share size={19} />
            </button>
          )}
          <button className="tool-btn round panel pressable" aria-pressed={history} onClick={() => setHistory(!history)} aria-label={t("notes.history", "Version history")} title={t("notes.history", "Version history")}>
            <History size={19} />
          </button>
          <Dropdown.Root dir={dir()} modal={false}>
            <Dropdown.Trigger asChild>
              <button className="tool-btn round panel" aria-label={t("notes.more", "More")}>
                <DotsThree size={20} weight="bold" />
              </button>
            </Dropdown.Trigger>
            <Dropdown.Portal>
              <Dropdown.Content className="menu" align="end" sideOffset={8} collisionPadding={12}>
                <act.NoteItems note={note} />
                <div className="menu-note">{t("notes.facts", "{words} · changed {when}", { words: wordCount(note.words), when: longDate(note.updatedAt) })}</div>
              </Dropdown.Content>
            </Dropdown.Portal>
          </Dropdown.Root>
        </div>
      </div>
      {note.trashedAt && (
        <div className="app-note">
          <Restore size={16} />
          <span>
            {t("notes.trashed.text", "This note is in the trash.")}{" "}
            <button className="link-btn" onClick={() => void act.restore(note)}>
              {t("notes.action.restore", "Put back")}
            </button>
          </span>
        </div>
      )}
      {note.locked && (
        <div className="app-note">
          <Lock size={16} />
          <span>{t("notes.locked.open_hint", "Locked: opening it needs a fresh check with OwnWing ID. It isn't encryption.")}</span>
        </div>
      )}
      <div className="note-layout">
        <NoteEditor noteId={note.id} doc={live.doc} live={live} editable={editable} user={user} />
        {history && <VersionsPanel note={note} editable={editable} close={() => setHistory(false)} />}
      </div>
    </div>
  );
}

/** Earlier versions: kept every few minutes of editing, and by hand; one shown, then restored. */
function VersionsPanel({ note, editable, close }: { note: Note; editable: boolean; close: () => void }) {
  const versions = useResource<{ versions: Version[] }>(`/api/notes/${note.id}/versions`).data?.versions ?? null;
  const [open, setOpen] = useState<string | null>(null);
  const shown = useResource<{ version: Version; blocks: Block[] }>(open ? `/api/notes/${note.id}/versions/${open}` : null).data;
  const keep = async () => {
    try {
      await api.post(`/api/notes/${note.id}/versions`);
      changed();
      toast(t("notes.history.kept", "This version is kept"));
    } catch (e) {
      toast((e as Error).message);
    }
  };
  const restore = async (v: Version) => {
    try {
      await api.post(`/api/notes/${note.id}/versions/${v.id}/restore`);
      changed();
      setOpen(null);
      toast(t("notes.history.restored", "Restored the version from {when}. The text before it is kept as a version too.", { when: longDate(v.createdAt) }));
    } catch (e) {
      toast((e as Error).message);
    }
  };
  return (
    <>
      <div className="details-scrim" onClick={close} />
      <aside className="versions panel" aria-label={t("notes.history", "Version history")}>
        <div className="details-head">
          <strong>{t("notes.history", "Version history")}</strong>
          <button className="icon-btn small" onClick={close} aria-label={t("notes.close", "Close")}>
            <X size={16} />
          </button>
        </div>
        {editable && (
          <div className="versions-keep">
            <button className="chip-btn" onClick={() => void keep()}>
              <History size={15} /> {t("notes.history.keep", "Keep this moment")}
            </button>
          </div>
        )}
        {!versions ? (
          <div className="details-skel" />
        ) : versions.length === 0 ? (
          <p className="side-empty">{t("notes.history.none", "No earlier versions yet. They are kept as the note changes.")}</p>
        ) : (
          <ul className="version-list">
            {versions.map((v) => (
              <li key={v.id}>
                <button className="version-row" data-on={open === v.id || undefined} onClick={() => setOpen(open === v.id ? null : v.id)}>
                  <span className="version-when">{longDate(v.createdAt)}</span>
                  <span className="version-by muted">
                    {v.by.name} · {wordCount(v.words)}
                  </span>
                </button>
                {open === v.id && (
                  <div className="version-preview">
                    {shown ? <Blocks blocks={shown.blocks} /> : <div className="details-skel" />}
                    {editable && (
                      <button className="btn pill primary wide" onClick={() => void restore(v)}>
                        <Restore size={17} /> {t("notes.history.restore", "Restore this version")}
                      </button>
                    )}
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}
      </aside>
    </>
  );
}

// What people do to notes and folders, from any page: each calls the server, says what happened
// (a toast, with Undo where it can be undone) and asks the lists again.
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { toast } from "sonner";
import { api, ApiError, download, exportUrl, type Folder, type Note, type NoteSummary } from "./api";
import { Download, FolderAdd, Lock, Move, Notes, Pencil, Pin, Restore, Share, Trash, Unlock } from "./icons";
import { navigate } from "./router";
import { changed, dialog, here } from "./store";
import { t } from "./i18n";

const fail = (e: unknown) => toast(e instanceof Error ? e.message : String(e));

/** A new empty note in the folder on screen (or `folder`), opened at once. */
export async function newNote(folder: string | null = here.get(), replace = false) {
  try {
    const { note } = await api.post<{ note: Note }>("/api/notes", folder ? { folder } : {});
    changed();
    navigate(`/note/${note.id}`, { replace });
  } catch (e) {
    fail(e);
    if (replace) navigate("/", { replace: true });
  }
}

export const newFolder = (parent: string | null = here.get()) => dialog.set({ kind: "new-folder", parent });

export async function pin(n: NoteSummary, on = !n.pinned) {
  try {
    await api.patch(`/api/notes/${n.id}`, { pinned: on });
    changed();
  } catch (e) {
    fail(e);
  }
}

export async function trash(n: NoteSummary) {
  try {
    await api.post(`/api/notes/${n.id}/trash`);
    changed();
    toast(t("notes.toast.trashed", "Moved to the trash"), {
      action: { label: t("notes.undo", "Undo"), onClick: () => void restore(n, true) },
    });
  } catch (e) {
    fail(e);
  }
}

export async function restore(n: NoteSummary, quiet = false) {
  try {
    await api.post(`/api/notes/${n.id}/restore`);
    changed();
    if (!quiet) toast(t("notes.toast.restored", "Put back"));
  } catch (e) {
    fail(e);
  }
}

export function purge(n: NoteSummary) {
  dialog.set({
    kind: "confirm",
    title: t("notes.purge.title", "Delete this note for good?"),
    body: t("notes.purge.body", "“{title}” and its versions and attachments will be gone. This can't be undone.", { title: n.title || t("notes.untitled", "New note") }),
    action: t("notes.purge.action", "Delete for good"),
    danger: true,
    run: async () => {
      try {
        await api.del(`/api/notes/${n.id}`);
        changed();
      } catch (e) {
        fail(e);
      }
    },
  });
}

export function emptyTrash() {
  dialog.set({
    kind: "confirm",
    title: t("notes.empty_trash.title", "Empty the trash?"),
    body: t("notes.empty_trash.body", "Every note in the trash will be deleted for good. This can't be undone."),
    action: t("notes.empty_trash.action", "Empty the trash"),
    danger: true,
    run: async () => {
      try {
        const r = await api.del<{ deleted: number }>("/api/trash");
        changed();
        toast(t("notes.toast.emptied", "{count, plural, one {# note deleted} other {# notes deleted}}", { count: r.deleted }));
      } catch (e) {
        fail(e);
      }
    },
  });
}

/** Locks or unlocks a note. Unlocking (taking the lock off) needs a fresh check, like opening it. */
export async function setLocked(n: NoteSummary, locked: boolean): Promise<boolean> {
  try {
    await api.patch(`/api/notes/${n.id}`, { locked });
    changed();
    toast(locked ? t("notes.toast.locked", "Locked. Opening it will need a fresh check with OwnWing ID.") : t("notes.toast.unlocked", "The lock is off"));
    return true;
  } catch (e) {
    if (e instanceof ApiError && e.stepUp) toast(t("notes.lock.need_check", "Confirm it's you first: open the note and unlock it."));
    else fail(e);
    return false;
  }
}

export async function moveNote(id: string, folder: string | null) {
  try {
    await api.patch(`/api/notes/${id}`, { folder });
    changed();
    toast(t("notes.toast.moved", "Moved"));
  } catch (e) {
    fail(e);
  }
}

export function deleteFolder(f: Folder) {
  dialog.set({
    kind: "confirm",
    title: t("notes.folder.delete.title", "Delete “{name}”?", { name: f.name }),
    body: t("notes.folder.delete.body", "Its notes and folders go to the trash, where you can put them back for 30 days."),
    action: t("notes.folder.delete.action", "Delete folder"),
    danger: true,
    run: async () => {
      try {
        await api.del(`/api/folders/${f.id}`);
        changed();
        if (location.pathname === `/folder/${f.id}`) navigate("/");
      } catch (e) {
        fail(e);
      }
    },
  });
}

/** A note's menu items (the list's "…" and right-click). */
export function NoteItems({ note }: { note: NoteSummary }) {
  const own = note.role === "owner";
  const write = note.role !== "viewer";
  if (note.trashedAt)
    return (
      <>
        <Dropdown.Item className="menu-item" onSelect={() => void restore(note)}>
          <Restore size={17} /> {t("notes.action.restore", "Put back")}
        </Dropdown.Item>
        {own && (
          <Dropdown.Item className="menu-item danger" onSelect={() => purge(note)}>
            <Trash size={17} /> {t("notes.action.purge", "Delete for good")}
          </Dropdown.Item>
        )}
      </>
    );
  return (
    <>
      {write && (
        <Dropdown.Item className="menu-item" onSelect={() => void pin(note)}>
          <Pin size={17} /> {note.pinned ? t("notes.action.unpin", "Unpin") : t("notes.action.pin", "Pin")}
        </Dropdown.Item>
      )}
      {own && (
        <Dropdown.Item className="menu-item" onSelect={() => dialog.set({ kind: "move", noteId: note.id, folder: note.folder })}>
          <Move size={17} /> {t("notes.action.move", "Move to a folder…")}
        </Dropdown.Item>
      )}
      {own && (
        <Dropdown.Item className="menu-item" onSelect={() => dialog.set({ kind: "share", target: "note", id: note.id, name: note.title })}>
          <Share size={17} /> {t("notes.action.share", "Share…")}
        </Dropdown.Item>
      )}
      {own && (
        <Dropdown.Item className="menu-item" onSelect={() => void setLocked(note, !note.locked)}>
          {note.locked ? <Unlock size={17} /> : <Lock size={17} />} {note.locked ? t("notes.action.unlock", "Remove the lock") : t("notes.action.lock", "Lock")}
        </Dropdown.Item>
      )}
      {!note.locked && (
        <>
          <Dropdown.Item className="menu-item" onSelect={() => download(exportUrl("note", note.id, "md"))}>
            <Download size={17} /> {t("notes.action.export_md", "Export as Markdown")}
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={() => download(exportUrl("note", note.id, "pdf"))}>
            <Download size={17} /> {t("notes.action.export_pdf", "Export as PDF")}
          </Dropdown.Item>
        </>
      )}
      {own && (
        <>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item danger" onSelect={() => void trash(note)}>
            <Trash size={17} /> {t("notes.action.trash", "Move to the trash")}
          </Dropdown.Item>
        </>
      )}
    </>
  );
}

/** A folder's menu items. */
export function FolderItems({ folder }: { folder: Folder }) {
  const own = folder.role === "owner";
  return (
    <>
      <Dropdown.Item className="menu-item" onSelect={() => void newNote(folder.id)}>
        <Notes size={17} /> {t("notes.action.new_note_here", "New note here")}
      </Dropdown.Item>
      {own && (
        <Dropdown.Item className="menu-item" onSelect={() => newFolder(folder.id)}>
          <FolderAdd size={17} /> {t("notes.action.new_folder_inside", "New folder inside")}
        </Dropdown.Item>
      )}
      {own && (
        <>
          <Dropdown.Item className="menu-item" onSelect={() => dialog.set({ kind: "rename-folder", folder })}>
            <Pencil size={17} /> {t("notes.action.rename", "Rename…")}
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={() => dialog.set({ kind: "move-folder", folder })}>
            <Move size={17} /> {t("notes.action.move", "Move to a folder…")}
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={() => dialog.set({ kind: "share", target: "folder", id: folder.id, name: folder.name })}>
            <Share size={17} /> {t("notes.action.share", "Share…")}
          </Dropdown.Item>
        </>
      )}
      <Dropdown.Item className="menu-item" onSelect={() => download(exportUrl("folder", folder.id, "md"))}>
        <Download size={17} /> {t("notes.action.export_folder_md", "Export as Markdown (ZIP)")}
      </Dropdown.Item>
      <Dropdown.Item className="menu-item" onSelect={() => download(exportUrl("folder", folder.id, "pdf"))}>
        <Download size={17} /> {t("notes.action.export_pdf", "Export as PDF")}
      </Dropdown.Item>
      {own && (
        <>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item danger" onSelect={() => deleteFolder(folder)}>
            <Trash size={17} /> {t("notes.action.delete_folder", "Delete folder")}
          </Dropdown.Item>
        </>
      )}
    </>
  );
}

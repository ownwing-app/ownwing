// Everything the owner can do to photos, in one place, used by the grid's selection bar and the
// viewer. Each action changes the real files through the API and offers Undo where the server kept
// what it needs (rename, move, trash, metadata).
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { toast } from "sonner";
import { Archive, CaretRight, DownloadSimple, FolderOpen, FolderSimple, FolderSimplePlus, ShareNetwork, Sliders, Trash, Tray, X, RotateLeft, MagicWand, UsersThree } from "./icons";
import { addToShared, useWritableShared } from "./pages/Together";
import { navigate } from "./router";
import { api, type Album, type Asset, type FolderList } from "./api";
import { ask, ConfirmHost } from "./confirm";
import { getTrashDays } from "./prefs";
import { t } from "./i18n";

type SheetKind =
  | { kind: "move"; ids: number[] }
  | { kind: "rename"; asset: Asset }
  | { kind: "date"; ids: number[]; asset?: Asset }
  | { kind: "place"; ids: number[]; asset?: Asset }
  | { kind: "caption"; asset: Asset }
  | { kind: "album"; ids: number[] }
  | { kind: "more"; asset: Asset }
  | { kind: "fileas"; ids: number[] }
  | { kind: "share"; ids?: number[]; albumId?: number; title?: string };

interface Actions {
  favorite(ids: number[], value: boolean): Promise<void>;
  archive(ids: number[], value: boolean): Promise<void>;
  /** mark photos private (off Home, Memories and share links) or not; the owner's choice sticks */
  setPrivate(ids: number[], value: boolean): Promise<void>;
  /** asks first; resolves false when the owner cancels */
  trash(ids: number[]): Promise<boolean>;
  restore(ids: number[]): Promise<void>;
  rotate(id: number): Promise<void>;
  meta(ids: number[], change: Record<string, unknown>, what: string): Promise<boolean>;
  open(sheet: SheetKind): void;
  more(asset: Asset): void;
}

const Ctx = createContext<Actions | null>(null);
export const useActions = () => useContext(Ctx)!;

export const changed = () => window.dispatchEvent(new CustomEvent("photos:changed"));

function undoable(message: string, batch?: string) {
  toast(message, batch ? {
    action: {
      label: t("photos.common.undo", "Undo"),
      onClick: async () => {
        try {
          await api.post("/api/ops/undo", { batch });
          changed();
          toast(t("photos.actions.undone", "Undone"));
        } catch (e) {
          toast.error(t("photos.actions.undo_failed", "Could not undo: {message}", { message: (e as Error).message }));
        }
      },
    },
    duration: 7000,
  } : undefined);
}

export function ActionsProvider({ children }: { children: ReactNode }) {
  const [sheet, setSheet] = useState<SheetKind | null>(null);

  const run = useCallback(async <T,>(p: Promise<T>): Promise<T | null> => {
    try {
      const r = await p;
      changed();
      return r;
    } catch (e) {
      toast.error((e as Error).message);
      return null;
    }
  }, []);

  const actions = useMemo<Actions>(() => ({
    async favorite(ids, value) {
      await run(api.post("/api/assets/flags", { ids, favorite: value }));
    },
    async setPrivate(ids, value) {
      const r = await run(api.post("/api/assets/flags", { ids, private: value }));
      if (r) toast(value
        ? t("photos.actions.marked_private", "{count, plural, one {# photo marked private: kept off Home, Memories and share links} other {# photos marked private: kept off Home, Memories and share links}}", { count: ids.length })
        : t("photos.actions.no_longer_private", "{count, plural, one {# photo no longer private} other {# photos no longer private}}", { count: ids.length }));
    },
    async archive(ids, value) {
      const r = await run(api.post("/api/assets/flags", { ids, archived: value }));
      if (r) toast(value
        ? t("photos.actions.archived", "{count, plural, one {# photo archived} other {# photos archived}}", { count: ids.length })
        : t("photos.actions.unarchived", "{count, plural, one {# photo back in the library} other {# photos back in the library}}", { count: ids.length }));
    },
    async trash(ids) {
      const count = ids.length;
      const days = t("photos.actions.days", "{days, plural, one {# day} other {# days}}", { days: getTrashDays() });
      const ok = await ask({
        title: t("photos.actions.trash_title", "{count, plural, one {Move this photo to the trash?} other {Move # photos to the trash?}}", { count }),
        body: (
          <>
            <p>{t("photos.actions.trash_body1", "{count, plural, one {It leaves the library and its folder on your server. The file is kept in the Photos trash for {days}, then deleted for good.} other {They leave the library and their folders on your server. The files are kept in the Photos trash for {days}, then deleted for good.}}", { count, days })}</p>
            <p>{t("photos.actions.trash_body2", "{count, plural, one {Change your mind: Undo right after, or Restore from the trash puts it back in its folder. A Live Photo''s motion and a RAW file move with their photo.} other {Change your mind: Undo right after, or Restore from the trash puts them back in their folders. A Live Photo''s motion and a RAW file move with their photo.}}", { count })}</p>
          </>
        ),
        action: t("photos.actions.trash_action", "Move to trash"),
        danger: true,
        icon: <Trash size={22} />,
      });
      if (!ok) return false;
      const r = await run(api.post<{ trashed: number; batch: string }>("/api/assets/trash", { ids }));
      if (r) undoable(t("photos.actions.trashed", "{count, plural, one {# photo moved to the trash} other {# photos moved to the trash}}", { count: r.trashed }), r.batch);
      return !!r;
    },
    async restore(ids) {
      const r = await run(api.post<{ restored: number; batch: string }>("/api/assets/restore", { ids }));
      if (r) toast(t("photos.actions.restored", "{count, plural, one {# photo restored to its folder} other {# photos restored to their folders}}", { count: r.restored }));
    },
    async rotate(id) {
      const r = await run(api.post<{ batch: string }>("/api/assets/meta", { ids: [id], rotate: -1 }));
      if (r) undoable(t("photos.actions.rotated", "Rotated (written into the file)"), r.batch);
    },
    async meta(ids, change, what) {
      const r = await run(api.post<{ changed: number; batch: string }>("/api/assets/meta", { ids, ...change }));
      if (r) undoable(t("photos.actions.meta_written", "{count, plural, one {{what} written into # file} other {{what} written into # files}}", { what, count: r.changed }), r.batch);
      return !!r;
    },
    open: setSheet,
    more: (asset) => setSheet({ kind: "more", asset }),
  }), [run]);

  return (
    <Ctx.Provider value={actions}>
      {children}
      <ConfirmHost />
      <Dialog.Root open={!!sheet} onOpenChange={(o) => !o && setSheet(null)}>
        <Dialog.Portal>
          <Dialog.Overlay className="scrim" />
          <Dialog.Content className="sheet" aria-describedby={undefined}>
            {sheet && <SheetBody sheet={sheet} close={() => setSheet(null)} actions={actions} setSheet={setSheet} />}
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
    </Ctx.Provider>
  );
}

function SheetHead({ title, close }: { title: string; close(): void }) {
  return (
    <div className="sheet-head">
      <Dialog.Title className="sheet-title">{title}</Dialog.Title>
      <button className="icon-btn" onClick={close} aria-label={t("photos.common.close", "Close")}><X size={20} /></button>
    </div>
  );
}

function SheetBody({ sheet, close, actions, setSheet }: { sheet: SheetKind; close(): void; actions: Actions; setSheet(s: SheetKind): void }) {
  switch (sheet.kind) {
    case "move":
      return <MoveSheet ids={sheet.ids} close={close} />;
    case "rename":
      return <RenameSheet asset={sheet.asset} close={close} />;
    case "date":
      return <DateSheet ids={sheet.ids} asset={sheet.asset} close={close} actions={actions} />;
    case "place":
      return <PlaceSheet ids={sheet.ids} asset={sheet.asset} close={close} actions={actions} />;
    case "caption":
      return <CaptionSheet asset={sheet.asset} close={close} actions={actions} />;
    case "album":
      return <AlbumSheet ids={sheet.ids} close={close} />;
    case "share":
      return <ShareSheet sheet={sheet} close={close} />;
    case "fileas":
      return <FileAsSheet ids={sheet.ids} close={close} />;
    case "more": {
      // only what the viewer offers nowhere else: the date, caption, place, name, folder and albums
      // live in Details; favourite, rotate, edit and trash sit in the top bar (on phones the bar keeps
      // just the essentials, so rotate, edit and trash show here there)
      const a = sheet.asset;
      const path = a.files[0]?.path ?? "";
      const folder = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
      return (
        <>
          <SheetHead title={t("photos.actions.this_photo", "This photo")} close={close} />
          <div className="menu-list">
            <button className="menu-item" onClick={() => setSheet({ kind: "share", ids: [a.id] })}><ShareNetwork size={19} /> {t("photos.actions.share_link", "Share a link")}</button>
            <a className="menu-item" href={`/api/original/${a.id}`} download onClick={close}><DownloadSimple size={19} /> {t("photos.actions.download_original", "Download the original")}</a>
            {a.status !== "trashed" && (
              <button className="menu-item" onClick={() => { close(); navigate(`/folders/${folder.split("/").map(encodeURIComponent).join("/")}`); }}>
                <FolderOpen size={19} /> {t("photos.actions.show_in_folder", "Show in its folder")}<small dir="auto">{folder || "Photos"}</small>
              </button>
            )}
            {a.status !== "trashed" && (
              <button className="menu-item" onClick={() => { close(); navigate(`/like/${a.id}`); }}><MagicWand size={19} /> {t("photos.actions.more_like_this", "More like this")}</button>
            )}
            <button className="menu-item" onClick={() => { actions.archive([a.id], !a.archived); close(); }}>
              {a.archived ? <Tray size={19} /> : <Archive size={19} />} {a.archived ? t("photos.actions.back_to_library", "Back to the library") : t("photos.actions.archive", "Archive")}
            </button>
            <div className="menu-phone">
              <div className="menu-sep" />
              {a.kind !== "video" && <button className="menu-item" onClick={() => { close(); window.dispatchEvent(new CustomEvent("photos:edit")); }}><Sliders size={19} /> {t("photos.actions.edit", "Edit")}</button>}
              <button className="menu-item" onClick={() => { actions.rotate(a.id); close(); }}><RotateLeft size={19} /> {t("photos.actions.rotate_left", "Rotate left")}</button>
              <button className="menu-item danger" onClick={() => { actions.trash([a.id]); close(); }}><Trash size={19} /> {t("photos.actions.move_to_trash", "Move to the trash")}</button>
            </div>
          </div>
        </>
      );
    }
  }
}

function MoveSheet({ ids, close }: { ids: number[]; close(): void }) {
  const [path, setPath] = useState("");
  const [list, setList] = useState<FolderList | null>(null);
  const [newName, setNewName] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api.get<FolderList>(`/api/folders?path=${encodeURIComponent(path)}`).then(setList).catch(() => setList(null));
  }, [path]);
  const crumbs = path ? path.split("/") : [];
  const move = async (folder: string) => {
    setBusy(true);
    try {
      const r = await api.post<{ moved: number; batch: string }>("/api/assets/move", { ids, folder });
      changed();
      undoable(t("photos.actions.moved", "{count, plural, one {# photo moved to {folder}} other {# photos moved to {folder}}}", { count: r.moved, folder: folder || t("photos.actions.library_root", "the library root") }), r.batch);
      close();
    } catch (e) {
      toast.error((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <SheetHead title={t("photos.actions.move_title", "{count, plural, one {Move # photo} other {Move # photos}}", { count: ids.length })} close={close} />
      <nav className="crumbs" aria-label={t("photos.actions.folder", "Folder")}>
        <button onClick={() => setPath("")}>Photos</button>
        {crumbs.map((c, i) => (
          <span key={i}><CaretRight size={12}  /> <button onClick={() => setPath(crumbs.slice(0, i + 1).join("/"))} dir="auto">{c}</button></span>
        ))}
      </nav>
      <div className="folder-list">
        {list?.folders.filter((f) => !["Camera Uploads", "Duplicates"].includes(f.path)).map((f) => (
          <button key={f.path} className="folder-row" onClick={() => setPath(f.path)}>
            <FolderSimple size={20} /> <span dir="auto">{f.name}</span> <small>{f.count || ""}</small> <CaretRight size={14}  />
          </button>
        ))}
      </div>
      <form className="row-form" onSubmit={(e) => { e.preventDefault(); if (newName.trim()) move(path ? `${path}/${newName.trim()}` : newName.trim()); }}>
        <FolderSimplePlus size={20} />
        <input className="field" value={newName} onChange={(e) => setNewName(e.target.value)} placeholder={t("photos.actions.new_folder_placeholder", "New folder here")} aria-label={t("photos.actions.new_folder_label", "New folder name")} dir="auto" />
      </form>
      <p className="sheet-note">{t("photos.actions.move_note", "Moving changes the real files. Other apps that watch the folder may see a moved file as new.")}</p>
      <div className="sheet-actions">
        <button className="btn" onClick={close}>{t("photos.common.cancel", "Cancel")}</button>
        <button className="btn primary" disabled={busy} onClick={() => move(path)}>{busy ? t("photos.actions.moving", "Moving…") : t("photos.actions.move_here", "Move here")}</button>
      </div>
    </>
  );
}

function RenameSheet({ asset, close }: { asset: Asset; close(): void }) {
  const name = asset.files[0]?.path.split("/").pop() ?? "";
  const dot = name.lastIndexOf(".");
  const [stem, setStem] = useState(dot > 0 ? name.slice(0, dot) : name);
  const ext = dot > 0 ? name.slice(dot) : "";
  const [busy, setBusy] = useState(false);
  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      const r = await api.post<{ path: string; batch: string }>(`/api/asset/${asset.id}/rename`, { name: stem.trim() + ext });
      changed();
      undoable(t("photos.actions.renamed", "Renamed to {name}", { name: r.path.split("/").pop() ?? "" }), r.batch);
      close();
    } catch (err) {
      toast.error((err as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <form onSubmit={save}>
      <SheetHead title={t("photos.actions.rename_title", "Rename the file")} close={close} />
      <label className="form-field">
        <span>{t("photos.actions.file_name", "File name")}</span>
        <span className="name-input"><input className="field" autoFocus value={stem} onChange={(e) => setStem(e.target.value)} dir="auto" spellCheck={false} /><em>{ext}</em></span>
      </label>
      {asset.kind === "live" && <p className="sheet-note">{t("photos.actions.rename_live_note", "The Live Photo''s motion part is renamed with it.")}</p>}
      <div className="sheet-actions">
        <button type="button" className="btn" onClick={close}>{t("photos.common.cancel", "Cancel")}</button>
        <button className="btn primary" disabled={busy || !stem.trim()}>{busy ? t("photos.actions.renaming", "Renaming…") : t("photos.common.rename", "Rename")}</button>
      </div>
    </form>
  );
}

function toLocalInput(ts: number) {
  return new Date(ts * 1000).toISOString().slice(0, 19);
}
function tzString(m: number | null) {
  if (m == null) return "";
  return `${m >= 0 ? "+" : "-"}${String(Math.floor(Math.abs(m) / 60)).padStart(2, "0")}:${String(Math.abs(m) % 60).padStart(2, "0")}`;
}

function DateSheet({ ids, asset, close, actions }: { ids: number[]; asset?: Asset; close(): void; actions: Actions }) {
  const single = ids.length === 1 && asset;
  const [mode, setMode] = useState<"set" | "shift">(single ? "set" : "shift");
  const [value, setValue] = useState(asset ? toLocalInput(asset.taken_at) : "");
  const [tz, setTz] = useState(asset ? tzString(asset.tz_offset) : "");
  const [hours, setHours] = useState("0");
  const [days, setDays] = useState("0");
  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    const ok = mode === "set"
      ? await actions.meta(ids, { taken_local: value.length === 16 ? `${value}:00` : value, tz: tz || undefined }, t("photos.actions.new_date", "New date"))
      : await actions.meta(ids, { shift_secs: Math.round((Number(days) * 24 + Number(hours)) * 3600) }, t("photos.actions.shifted_date", "Shifted date"));
    if (ok) close();
  };
  return (
    <form onSubmit={save}>
      <SheetHead title={single ? t("photos.actions.date_title", "Date and time taken") : t("photos.actions.dates_title", "{count, plural, one {Dates of # photo} other {Dates of # photos}}", { count: ids.length })} close={close} />
      {!single && (
        <div className="seg" role="radiogroup">
          <button type="button" role="radio" aria-checked={mode === "shift"} onClick={() => setMode("shift")}>{t("photos.actions.shift_all", "Shift all")}</button>
          <button type="button" role="radio" aria-checked={mode === "set"} onClick={() => setMode("set")}>{t("photos.actions.set_same_date", "Set the same date")}</button>
        </div>
      )}
      {mode === "set" ? (
        <div className="field-row">
          <label className="form-field"><span>{t("photos.actions.taken", "Taken")}</span><input className="field" dir="ltr" type="datetime-local" step={1} value={value} onChange={(e) => setValue(e.target.value)} required /></label>
          <label className="form-field small"><span>{t("photos.actions.time_zone", "Time zone")}</span><input className="field" dir="ltr" value={tz} onChange={(e) => setTz(e.target.value)} placeholder="-04:00" pattern="[+-]\d{2}:\d{2}" /></label>
        </div>
      ) : (
        <div className="field-row">
          <label className="form-field small"><span>{t("photos.actions.days_label", "Days")}</span><input className="field" dir="ltr" type="number" value={days} onChange={(e) => setDays(e.target.value)} /></label>
          <label className="form-field small"><span>{t("photos.actions.hours_label", "Hours")}</span><input className="field" dir="ltr" type="number" step="0.25" value={hours} onChange={(e) => setHours(e.target.value)} /></label>
        </div>
      )}
      <p className="sheet-note">{t("photos.actions.date_note", "Written into each file''s own metadata, so Files, Finder and every other app see the new date. A copy of each file is kept for 30 days.")}</p>
      <div className="sheet-actions">
        <button type="button" className="btn" onClick={close}>{t("photos.common.cancel", "Cancel")}</button>
        <button className="btn primary">{t("photos.actions.save_into_files", "{count, plural, one {Save into the file} other {Save into the files}}", { count: ids.length })}</button>
      </div>
    </form>
  );
}

function PlaceSheet({ ids, asset, close, actions }: { ids: number[]; asset?: Asset; close(): void; actions: Actions }) {
  const [text, setText] = useState(asset?.lat != null ? `${asset.lat.toFixed(6)}, ${asset.lon!.toFixed(6)}` : "");
  const parsed = useMemo(() => {
    const m = text.match(/(-?\d+(?:\.\d+)?)\s*[,; ]\s*(-?\d+(?:\.\d+)?)/);
    if (!m) return null;
    const lat = Number(m[1]), lon = Number(m[2]);
    return Math.abs(lat) <= 90 && Math.abs(lon) <= 180 ? [lat, lon] : null;
  }, [text]);
  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!parsed) return;
    if (await actions.meta(ids, { gps: parsed }, t("photos.actions.new_place", "New place"))) close();
  };
  const clear = async () => {
    if (await actions.meta(ids, { clear_gps: true }, t("photos.actions.removed_place", "Removed place"))) close();
  };
  return (
    <form onSubmit={save}>
      <SheetHead title={t("photos.actions.place_title", "Where it was taken")} close={close} />
      <label className="form-field">
        <span>{t("photos.actions.coordinates", "Coordinates")}</span>
        <input className="field" dir="ltr" autoFocus value={text} onChange={(e) => setText(e.target.value)} placeholder={t("photos.actions.coordinates_placeholder", "45.5019, -73.5674 (paste from a map)")} inputMode="decimal" />
      </label>
      <p className="sheet-note">{t("photos.actions.place_note", "Paste coordinates from any map app. Choosing on a map arrives with Places.")}</p>
      <div className="sheet-actions">
        {asset?.lat != null && <button type="button" className="btn danger" onClick={clear}>{t("photos.actions.remove_place", "Remove the place")}</button>}
        <button type="button" className="btn" onClick={close}>{t("photos.common.cancel", "Cancel")}</button>
        <button className="btn primary" disabled={!parsed}>{t("photos.actions.save_into_files", "{count, plural, one {Save into the file} other {Save into the files}}", { count: ids.length })}</button>
      </div>
    </form>
  );
}

function CaptionSheet({ asset, close, actions }: { asset: Asset; close(): void; actions: Actions }) {
  const [text, setText] = useState(asset.description ?? "");
  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    if (await actions.meta([asset.id], { description: text }, t("photos.actions.caption_what", "Caption"))) close();
  };
  return (
    <form onSubmit={save}>
      <SheetHead title={t("photos.actions.caption_title", "Caption")} close={close} />
      <label className="form-field">
        <span>{t("photos.actions.caption_label", "What is happening here")}</span>
        <textarea className="field" autoFocus rows={4} value={text} onChange={(e) => setText(e.target.value)} dir="auto" placeholder={t("photos.actions.caption_placeholder", "Family dinner, Rabat")} />
      </label>
      <div className="sheet-actions">
        <button type="button" className="btn" onClick={close}>{t("photos.common.cancel", "Cancel")}</button>
        <button className="btn primary">{t("photos.actions.save_into_file", "Save into the file")}</button>
      </div>
    </form>
  );
}

function AlbumSheet({ ids, close }: { ids: number[]; close(): void }) {
  const [albums, setAlbums] = useState<Album[]>([]);
  // shared albums you own or contribute to (spaces.rs): a copy of each photo goes in
  const shared = useWritableShared();
  const [name, setName] = useState("");
  useEffect(() => {
    api.get<Album[]>("/api/albums").then(setAlbums).catch(() => {});
  }, []);
  const add = async (a: Album) => {
    try {
      await api.post(`/api/albums/${a.id}/assets`, { ids });
      changed();
      toast(t("photos.actions.added_to_album", "Added to {name}", { name: a.name }));
      close();
    } catch (e) {
      toast.error((e as Error).message);
    }
  };
  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    try {
      await api.post("/api/albums", { name: name.trim(), ids });
      changed();
      toast(t("photos.actions.album_created", "Album \u201c{name}\u201d created", { name: name.trim() }));
      close();
    } catch (err) {
      toast.error((err as Error).message);
    }
  };
  return (
    <>
      <SheetHead title={t("photos.actions.album_title", "{count, plural, one {Add # photo to an album} other {Add # photos to an album}}", { count: ids.length })} close={close} />
      <form className="row-form" onSubmit={create}>
        <FolderSimplePlus size={20} />
        <input className="field" value={name} onChange={(e) => setName(e.target.value)} placeholder={t("photos.actions.new_album_placeholder", "New album")} aria-label={t("photos.actions.new_album_label", "New album name")} dir="auto" />
      </form>
      <div className="folder-list">
        {albums.map((a) => (
          <button key={a.id} className="folder-row" onClick={() => add(a)}>
            <span className="album-dot" style={{ background: a.color != null ? `rgb(${(a.color >> 16) & 255} ${(a.color >> 8) & 255} ${a.color & 255})` : undefined }} />
            <span dir="auto">{a.name}</span> <small>{a.count}</small>
          </button>
        ))}
        {shared.length > 0 && <p className="sheet-note">{t("photos.shared.title", "Shared albums")}</p>}
        {shared.map((a) => (
          <button key={`s${a.id}`} className="folder-row" onClick={() => addToShared(a, ids).then((ok) => ok && close())}>
            <UsersThree size={18} />
            <span dir="auto">{a.name}</span> <small>{a.count}</small>
          </button>
        ))}
      </div>
      <p className="sheet-note">{t("photos.actions.album_note", "Albums live in Photos only; the files stay where they are.")}</p>
    </>
  );
}

// the folder names are real folders on the server (what the sorter makes), so they stay as written
const fileAs = (): [string, string, string][] => [
  ["camera", t("photos.actions.file_camera", "Camera"), "Camera/YYYY/YYYY-MM"],
  ["received", t("photos.actions.file_received", "Photos without camera info"), t("photos.actions.file_received_hint", "a real photo whose camera info was stripped")],
  ["screenshot", t("photos.actions.file_screenshots", "Screenshots"), "Screenshots/YYYY"],
  ["meme", t("photos.actions.file_memes", "Memes & graphics"), "Memes & graphics/YYYY"],
  ["document", t("photos.actions.file_documents", "Documents & receipts"), "Documents & receipts/YYYY"],
];

function FileAsSheet({ ids, close }: { ids: number[]; close(): void }) {
  const [busy, setBusy] = useState(false);
  const file = async (category: string) => {
    setBusy(true);
    try {
      const r = await api.post<{ moved: number; batch: string }>("/api/sorter/file", { ids, category });
      changed();
      undoable(t("photos.actions.filed", "{count, plural, one {# photo filed} other {# photos filed}}", { count: r.moved }), r.batch);
      close();
    } catch (e) {
      toast.error((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <SheetHead title={t("photos.actions.file_title", "{count, plural, one {File # photo as} other {File # photos as}}", { count: ids.length })} close={close} />
      <div className="menu">
        {fileAs().map(([k, label, hint]) => (
          <button key={k} className="menu-item tall" disabled={busy} onClick={() => file(k)}>
            <span><strong>{label}</strong><small>{hint}</small></span>
          </button>
        ))}
      </div>
      <p className="sheet-note">{t("photos.actions.file_note", "Each photo goes to the folder for its year (and month for Camera), as the sorter would file it.")}</p>
    </>
  );
}

function ShareSheet({ sheet, close }: { sheet: { ids?: number[]; albumId?: number; title?: string }; close(): void }) {
  const [title, setTitle] = useState(sheet.title ?? "");
  const [days, setDays] = useState("30");
  const [password, setPassword] = useState("");
  const [download, setDownload] = useState(true);
  const [link, setLink] = useState<string | null>(null);
  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const r = await api.post<{ token: string }>("/api/shares", {
        title: title.trim() || undefined, ids: sheet.ids, album_id: sheet.albumId,
        password: password || undefined, expires_days: Number(days) || undefined, allow_download: download,
      });
      setLink(`${location.origin}/s/${r.token}`);
    } catch (err) {
      toast.error((err as Error).message);
    }
  };
  const copy = async () => {
    if (!link) return;
    try {
      await navigator.clipboard.writeText(link);
      toast(t("photos.actions.link_copied", "Link copied"));
    } catch {
      toast(t("photos.actions.link_select", "Select the link to copy it"));
    }
  };
  if (link) {
    return (
      <>
        <SheetHead title={t("photos.actions.link_ready", "Link ready")} close={close} />
        <label className="form-field"><span>{password ? t("photos.actions.link_open_password", "Anyone who can reach your server can open it with the password") : t("photos.actions.link_open", "Anyone who can reach your server can open it")}</span>
          <input className="field" dir="ltr" readOnly value={link} onFocus={(e) => e.currentTarget.select()} /></label>
        <div className="sheet-actions">
          {"share" in navigator && <button className="btn" onClick={() => navigator.share({ url: link, title: title || "Photos" }).catch(() => {})}>{t("photos.actions.share_ellipsis", "Share…")}</button>}
          <button className="btn primary" onClick={copy}>{t("photos.actions.copy_link", "Copy the link")}</button>
        </div>
      </>
    );
  }
  return (
    <form onSubmit={create}>
      <SheetHead title={sheet.albumId ? t("photos.actions.share_album", "Share this album") : t("photos.actions.share_photos", "{count, plural, one {Share # photo} other {Share # photos}}", { count: sheet.ids?.length ?? 0 })} close={close} />
      <label className="form-field"><span>{t("photos.actions.share_title_label", "Title shown to them")}</span><input className="field" value={title} onChange={(e) => setTitle(e.target.value)} placeholder={t("photos.actions.share_title_placeholder", "Weekend away")} dir="auto" /></label>
      <div className="field-row">
        <label className="form-field small"><span>{t("photos.actions.expires", "Expires")}</span>
          <select className="field" value={days} onChange={(e) => setDays(e.target.value)}>
            <option value="1">{t("photos.actions.expires_day", "in a day")}</option><option value="7">{t("photos.actions.expires_week", "in a week")}</option><option value="30">{t("photos.actions.expires_month", "in a month")}</option><option value="0">{t("photos.actions.expires_never", "never")}</option>
          </select>
        </label>
        <label className="form-field"><span>{t("photos.actions.password_optional", "Password (optional)")}</span><input className="field" type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="new-password" /></label>
      </div>
      <label className="check"><input type="checkbox" checked={download} onChange={(e) => setDownload(e.target.checked)} /> {t("photos.actions.allow_download", "Allow downloading the originals")}</label>
      <p className="sheet-note">{t("photos.actions.share_note", "The link works for anyone who can reach your server.")}</p>
      <div className="sheet-actions">
        <button type="button" className="btn" onClick={close}>{t("photos.common.cancel", "Cancel")}</button>
        <button className="btn primary">{t("photos.actions.create_link", "Create the link")}</button>
      </div>
    </form>
  );
}

// A folder: its path (each crumb takes dropped items), its title, sort and view, and its files.
import { useEffect, useMemo } from "react";
import * as ContextMenu from "@radix-ui/react-context-menu";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import type { Node } from "../api";
import * as act from "../actions";
import { Files } from "../Files";
import { sortNodes, fileCount, folderCount, bytes, type SortKey } from "../format";
import { CaretRight, Check, Copy, Download, FolderAdd, Gallery, GridFour, Info, ListBullets, Lock, SortVertical, Upload, UploadFolder } from "../icons";
import { useLook } from "../look";
import { link } from "../router";
import { PageHead, pickFiles, pickFolder } from "../shell";
import { useFolder } from "../store";
import { clipboard, details, here } from "../ui";
import { useSort } from "./sort";
import { dir, t } from "../i18n";

export function FolderPage({ id }: { id: number }) {
  const f = useFolder(id);
  const data = f.data;
  const { sort, desc, setSort } = useSort();
  const items = useMemo(() => (data ? sortNodes(data.items, sort, desc) : []), [data, sort, desc]);
  const name = id === 1 ? t("files.my_drive", "My Drive") : (data?.folder.name ?? "");
  const readonly = !!data?.folder.readonly;
  useEffect(() => {
    here.set({ id, name: name || t("files.the_folder", "the folder"), readonly });
    return () => here.set(null);
  }, [id, name, readonly]);
  // `?open=<id>`: a file to open once the folder is here (the search across the apps links to it)
  useEffect(() => {
    const want = Number(new URLSearchParams(location.search).get("open"));
    if (!want || !data) return;
    const node = items.find((n) => n.id === want && !n.folder);
    history.replaceState(history.state, "", location.pathname);
    if (node) act.open(node, items.filter((n) => !n.folder));
  }, [data, items]);
  useEffect(() => {
    if (name) document.title = t("files.title.page", "{page} · Files", { page: name });
  }, [name]);

  if (f.error && !data)
    return (
      <div className="page">
        <PageHead title={t("files.folder.gone", "This folder isn't here")} sub={f.error} />
        <a className="btn pill primary" href="/drive" onClick={(e) => link(e, "/drive")}>
          {t("files.folder.back", "Back to My Drive")}
        </a>
      </div>
    );
  const files = items.filter((n) => !n.folder);
  const size = files.reduce((s, n) => s + n.size, 0);
  return (
    <ContextMenu.Root dir={dir()} modal={false}>
      <ContextMenu.Trigger asChild>
        <div className="page folder-page" key={id}>
          <PageHead
            kicker={data && data.path.length > 1 ? <Crumbs path={data.path} /> : undefined}
            title={name || " "}
            sub={
              data && items.length
                ? files.length
                  ? t("files.folder.summary_size", "{folders} · {files} · {size}", { folders: folderCount(items.length - files.length), files: fileCount(files.length), size: bytes(size) })
                  : t("files.folder.summary", "{folders} · {files}", { folders: folderCount(items.length - files.length), files: fileCount(files.length) })
                : " "
            }
            tools={<Tools sort={sort} desc={desc} setSort={setSort} folder={data?.folder} />}
          />
          {data?.folder.app && <AppNote node={data.folder} />}
          {!data ? (
            <ListSkeleton />
          ) : (
            <Files
              key={id}
              items={items}
              mode="folder"
              folder={id}
              empty={
                <div className="empty">
                  <div className="empty-art" aria-hidden>
                    <img src="/flock/folder-empty.svg" alt="" />
                  </div>
                  <strong>{id === 1 ? t("files.empty.drive", "Your drive is empty") : t("files.empty.folder", "This folder is empty")}</strong>
                  {readonly ? <p>{t("files.empty.app", "Its app puts files here.")}</p> : <p>{t("files.empty.drop", "Drop files or folders anywhere on this page, or:")}</p>}
                  <div className="empty-actions" hidden={readonly}>
                    <button className="btn pill primary" onClick={pickFiles}>
                      <Upload size={17} /> {t("files.action.upload_files", "Upload files")}
                    </button>
                    <button className="btn pill" onClick={() => act.newFolder(id)}>
                      <FolderAdd size={17} /> {t("files.action.new_folder", "New folder")}
                    </button>
                  </div>
                </div>
              }
            />
          )}
        </div>
      </ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content className="menu" collisionPadding={12}>
          <SpaceMenu id={id} readonly={readonly} folder={data?.folder} />
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}

/** A right-click on the folder's empty space: new things go into this folder. */
function SpaceMenu({ id, readonly, folder }: { id: number; readonly: boolean; folder?: Node }) {
  const clip = clipboard.get();
  return (
    <>
      <ContextMenu.Item className="menu-item" disabled={readonly} onSelect={() => act.newFolder(id)}>
        <FolderAdd size={17} /> {t("files.action.new_folder.ellipsis", "New folder…")} <kbd>N</kbd>
      </ContextMenu.Item>
      <ContextMenu.Item className="menu-item" disabled={readonly} onSelect={pickFiles}>
        <Upload size={17} /> {t("files.action.upload_files", "Upload files")} <kbd>U</kbd>
      </ContextMenu.Item>
      <ContextMenu.Item className="menu-item" disabled={readonly} onSelect={pickFolder}>
        <UploadFolder size={17} /> {t("files.action.upload_folder", "Upload a folder")}
      </ContextMenu.Item>
      {clip && (
        <ContextMenu.Item className="menu-item" disabled={readonly} onSelect={() => void act.paste(id)}>
          <Copy size={17} />{" "}
          {t(
            "files.paste_here",
            '{cut, select, yes {{single, select, yes {Move "{name}" here} other {Move {count, plural, one {# item} other {# items}} here}}} other {{single, select, yes {Paste "{name}" here} other {Paste {count, plural, one {# item} other {# items}} here}}}}',
            { cut: clip.cut ? "yes" : "no", single: clip.ids.length === 1 ? "yes" : "no", name: clip.names[0] ?? "", count: clip.ids.length },
          )}{" "}
          <kbd>⌘V</kbd>
        </ContextMenu.Item>
      )}
      {folder && id !== 1 && (
        <>
          <ContextMenu.Separator className="menu-sep" />
          <ContextMenu.Item className="menu-item" onSelect={() => act.downloadNodes([folder])}>
            <Download size={17} /> {t("files.download_this_folder", "Download this folder (ZIP)")}
          </ContextMenu.Item>
          <ContextMenu.Item className="menu-item" onSelect={() => details.set(id)}>
            <Info size={17} /> {t("files.folder_details", "Folder details")} <kbd>I</kbd>
          </ContextMenu.Item>
        </>
      )}
      {readonly && (
        <div className="menu-note">
          <Lock size={14} /> {t("files.managed_by_its_app", "Managed by its app")}
        </div>
      )}
    </>
  );
}

/** What another OwnWing app does with this folder: a read-only one only reads here, Photos' Photos
 *  shows changes, another app's keeps its name and place. */
export function AppNote({ node }: { node: Node }) {
  const photos = node.app === "photos";
  return (
    <p className={`app-note${node.readonly ? " locked" : ""}`} role="note">
      {node.readonly ? <Lock size={16} /> : photos ? <Gallery size={16} /> : <GridFour size={16} />}
      {node.readonly ? (
        <span>
          <strong>{t("files.app_note.managed.head", "Managed by its app.")}</strong> {t("files.app_note.managed.text", "Open and download these files here; the app keeps them in order, so they change only in the app.")}
        </span>
      ) : photos ? (
        <span>
          <strong>{t("files.app_note.photos.head", "The Photos library.")}</strong> {t("files.app_note.photos.text", "Changes here show in Photos too.")}
        </span>
      ) : (
        <span>
          <strong>{t("files.app_note.app.head", "An app's folder.")}</strong> {t("files.app_note.app.text", "Changes here show in its app too; the folder keeps its name and place.")}
        </span>
      )}
    </p>
  );
}

/** The path above the title; each crumb is a drop target for moving items there. */
export function Crumbs({ path }: { path: { id: number; name: string }[] }) {
  return (
    <nav className="crumbs" aria-label={t("files.folder_path", "Folder path")}>
      {path.slice(0, -1).map((c, i) => (
        <span key={c.id} className="crumb-wrap">
          {i > 0 && <CaretRight size={13} className="crumb-sep" aria-hidden />}
          <a
            href={`/drive/${c.id}`}
            className="crumb"
            onClick={(e) => link(e, c.id === 1 ? "/drive" : `/drive/${c.id}`)}
            onDragOver={(e) => {
              if (!e.dataTransfer.types.includes("application/x-files")) return;
              e.preventDefault();
              e.currentTarget.dataset.drop = "true";
            }}
            onDragLeave={(e) => delete e.currentTarget.dataset.drop}
            onDrop={(e) => {
              delete e.currentTarget.dataset.drop;
              const raw = e.dataTransfer.getData("application/x-files");
              if (!raw) return;
              e.preventDefault();
              e.stopPropagation();
              void act.moveTo(JSON.parse(raw) as Node[], c.id);
            }}
          >
            {c.name}
          </a>
        </span>
      ))}
    </nav>
  );
}

const sorts = (): { k: SortKey; label: string }[] => [
  { k: "name", label: t("files.col.name", "Name") },
  { k: "mtime", label: t("files.col.modified", "Modified") },
  { k: "size", label: t("files.col.size", "Size") },
  { k: "kind", label: t("files.details.kind", "Kind") },
];

export function Tools({ sort, desc, setSort, folder }: { sort: SortKey; desc: boolean; setSort: (k: SortKey, desc: boolean) => void; folder?: Node }) {
  const { view, setView } = useLook();
  return (
    <>
      <Dropdown.Root dir={dir()} modal={false}>
        <Dropdown.Trigger asChild>
          <button className="tool-pill pill" aria-label={t("files.sort", "Sort")}>
            <SortVertical size={17} /> <span className="tool-label">{sorts().find((s) => s.k === sort)?.label}</span>
          </button>
        </Dropdown.Trigger>
        <Dropdown.Portal>
          <Dropdown.Content className="menu" align="end" sideOffset={8}>
            <Dropdown.Label className="menu-label">{t("files.sort_by", "Sort by")}</Dropdown.Label>
            {sorts().map((s) => (
              <Dropdown.Item key={s.k} className="menu-item" onSelect={() => setSort(s.k, s.k === sort ? !desc : s.k === "mtime" || s.k === "size")}>
                <span className="menu-check">{s.k === sort && <Check size={15} weight="bold" />}</span>
                {s.label}
                {s.k === sort && <span className="muted menu-end">{desc ? "↓" : "↑"}</span>}
              </Dropdown.Item>
            ))}
          </Dropdown.Content>
        </Dropdown.Portal>
      </Dropdown.Root>
      <div className="seg" role="radiogroup" aria-label={t("files.view", "View")}>
        <button className={view === "list" ? "on" : ""} onClick={() => setView("list")} role="radio" aria-checked={view === "list"} aria-label={t("files.view.list", "List")} title={t("files.view.list_key", "List (V)")}>
          <ListBullets size={20} className="seg-icon" />
          <span className="tool-label">{t("files.view.list", "List")}</span>
        </button>
        <button className={view === "grid" ? "on" : ""} onClick={() => setView("grid")} role="radio" aria-checked={view === "grid"} aria-label={t("files.view.grid", "Grid")} title={t("files.view.grid_key", "Grid (V)")}>
          <GridFour size={20} className="seg-icon" />
          <span className="tool-label">{t("files.view.grid", "Grid")}</span>
        </button>
      </div>
      {folder && folder.id !== 1 && (
        <button className="tool-btn round" onClick={() => act.downloadNodes([folder])} aria-label={t("files.download_named_zip", "Download {name} as a ZIP", { name: folder.name })} title={t("files.download_this_folder", "Download this folder (ZIP)")}>
          <Download size={19} />
        </button>
      )}
      {folder && folder.id !== 1 && (
        <button className="tool-btn round" onClick={() => details.set(folder.id)} aria-label={t("files.folder_details", "Folder details")} title={t("files.details", "Details")}>
          <Info size={19} />
        </button>
      )}
    </>
  );
}

export function ListSkeleton() {
  return (
    <div className="skeleton-list" aria-hidden>
      {Array.from({ length: 8 }, (_, i) => (
        <div key={i} className="sk-row" style={{ animationDelay: `${i * 60}ms` }}>
          <span className="sk-glyph" />
          <span className="sk-line" style={{ width: `${30 + ((i * 37) % 40)}%` }} />
        </div>
      ))}
    </div>
  );
}

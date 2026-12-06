// The details pane: what an item is, where it lives on the server, what a folder holds. On the right
// beside the list on a computer; a sheet from the bottom on a phone.
import { useEffect, useState } from "react";
import { api, type Details as D } from "./api";
import * as act from "./actions";
import { Cover } from "./filelook";
import { bytes, fileCount, folderCount, kindLabel, longDate } from "./format";
import { Copy, Download, Move, Pencil, Share, Star, Trash, X } from "./icons";
import { ActivityList } from "./Activity";
import { shareSheet } from "./ShareSheet";
import { AppNote } from "./pages/FolderPage";
import { NodeExtras } from "./NodeExtras";
import { navigate } from "./router";
import { useStoreVersion } from "./store";
import { details, dialog } from "./ui";
import { toast } from "sonner";
import { t } from "./i18n";

export function DetailsPane() {
  const id = details.use();
  const v = useStoreVersion();
  const [d, setD] = useState<D | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (id === null) return;
    let live = true;
    api.get<D>(`/api/nodes/${id}`).then(
      (r) => live && (setD(r), setErr(null)),
      (e) => live && setErr((e as Error).message),
    );
    return () => {
      live = false;
    };
  }, [id, v]);
  useEffect(() => {
    if (id === null) return;
    const on = (e: KeyboardEvent) => e.key === "Escape" && !document.querySelector(".viewer") && details.set(null);
    addEventListener("keydown", on);
    return () => removeEventListener("keydown", on);
  }, [id]);
  if (id === null) return null;
  const n = d?.node.id === id ? d.node : null;
  return (
    <>
      <div className="details-scrim" onClick={() => details.set(null)} />
      <aside className="details panel" aria-label={t("files.details", "Details")} data-keep-selection>
        <header className="details-head">
          <strong>{t("files.details", "Details")}</strong>
          <button className="round icon-btn" onClick={() => details.set(null)} aria-label={t("files.details.close", "Close the details")}>
            <X size={18} weight="bold" />
          </button>
        </header>
        {err && !n && <p className="muted pad">{err}</p>}
        {!n && !err && <div className="details-skel" />}
        {n && d && (
          <div className="details-body">
            <div className="details-cover">
              <Cover node={n} />
            </div>
            <h2 className="details-name">
              <bdi>{n.name}</bdi>
            </h2>
            <div className="details-actions">
              {!n.trashed_at && (
                <>
                  <button className="chip-btn" onClick={() => act.downloadNodes([n])}>
                    <Download size={16} /> {n.folder ? t("files.zip", "ZIP") : t("files.download", "Download")}
                  </button>
                  <button className="chip-btn" onClick={() => act.star([n], !n.starred)} aria-pressed={n.starred}>
                    <Star size={16} weight={n.starred ? "fill" : "regular"} /> {n.starred ? t("files.starred", "Starred") : t("files.star.short", "Star")}
                  </button>
                  {n.parent !== null && (
                    <button className="chip-btn" onClick={() => shareSheet.set({ node: n })}>
                      <Share size={16} /> {t("files.share.title", "Share")}
                    </button>
                  )}
                  {act.canChange([n]) && (
                    <>
                      <button className="chip-btn" onClick={() => dialog.set({ kind: "rename", node: n })}>
                        <Pencil size={16} /> {t("files.rename", "Rename")}
                      </button>
                      <button className="chip-btn" onClick={() => dialog.set({ kind: "move", nodes: [n], copy: false })}>
                        <Move size={16} /> {t("files.move", "Move")}
                      </button>
                      <button className="chip-btn danger" onClick={() => (act.trash([n]), details.set(null))}>
                        <Trash size={16} /> {t("files.place.trash", "Trash")}
                      </button>
                    </>
                  )}
                </>
              )}
            </div>
            {n.app && !n.trashed_at && <AppNote node={n} />}
            <dl className="facts">
              <dt>{t("files.details.kind", "Kind")}</dt>
              <dd>{kindLabel(n)}</dd>
              {!n.folder && (
                <>
                  <dt>{t("files.col.size", "Size")}</dt>
                  <dd>{bytes(n.size)}</dd>
                </>
              )}
              {d.contents && (
                <>
                  <dt>{t("files.details.holds", "Holds")}</dt>
                  <dd>
                    {t("files.details.contents", "{files}, {folders} · {size}", { files: fileCount(d.contents.files), folders: folderCount(d.contents.folders), size: bytes(d.contents.bytes) })}
                  </dd>
                </>
              )}
              <dt>{t("files.col.modified", "Modified")}</dt>
              <dd>{longDate(n.mtime)}</dd>
              <dt>{t("files.details.since", "In Files since")}</dt>
              <dd>{longDate(n.added)}</dd>
              {n.opened_at && (
                <>
                  <dt>{t("files.details.opened", "Opened")}</dt>
                  <dd>{longDate(n.opened_at)}</dd>
                </>
              )}
              {n.trashed_at && (
                <>
                  <dt>{t("files.col.trashed", "Trashed")}</dt>
                  <dd>{longDate(n.trashed_at)}</dd>
                </>
              )}
              <dt>{t("files.folder", "Folder")}</dt>
              <dd>
                {d.path.length ? (
                  <span className="crumbs-inline">
                    {d.path.map((c, i) => (
                      <span key={c.id}>
                        {i > 0 && " / "}
                        <button className="where-link" onClick={() => (navigate(`/drive/${c.id}`), details.set(null))}>
                          {c.name}
                        </button>
                      </span>
                    ))}
                  </span>
                ) : (
                  "—"
                )}
              </dd>
              <dt>{t("files.details.on_server", "On the server")}</dt>
              <dd className="where-path">
                <code dir="ltr">{d.where}</code>
                <button
                  className="icon-btn small"
                  aria-label={t("files.details.copy_path", "Copy the path")}
                  onClick={() =>
                    navigator.clipboard?.writeText(d.where).then(
                      () => toast(t("files.toast.path_copied", "Path copied")),
                      () => toast.error(t("files.toast.copy_failed", "Couldn't copy")),
                    )
                  }
                >
                  <Copy size={15} />
                </button>
              </dd>
            </dl>
            <NodeExtras node={n} version={v} />
            <h3 className="details-sub">{t("files.activity", "Activity")}</h3>
            <ActivityList id={n.id} limit={20} />
          </div>
        )}
      </aside>
    </>
  );
}

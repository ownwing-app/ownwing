// Uploads in progress, bottom right (above the tab bar on a phone): one line for everything, the
// files under it, retry and cancel each.
import { useState } from "react";
import { Glyph } from "./filelook";
import { bytes } from "./format";
import { CaretDown, Check, Refresh, Warning, X } from "./icons";
import { t } from "./i18n";
import { navigate } from "./router";
import { cancel, clearFinished, retry, retryAll, useUploads, type Task } from "./uploads";

export function UploadTray() {
  const tasks = useUploads().filter((t) => t.state !== "cancelled");
  const [open, setOpen] = useState(true);
  if (!tasks.length) return null;
  const active = tasks.filter((t) => t.state === "queued" || t.state === "sending");
  const failed = tasks.filter((t) => t.state === "failed");
  const total = tasks.reduce((s, t) => s + t.size, 0) || 1;
  const sent = tasks.reduce((s, t) => s + (t.state === "done" ? t.size : t.sent), 0);
  const pct = Math.round((sent / total) * 100);
  const title = active.length
    ? t("files.tray.uploading", "{count, plural, one {Uploading # file} other {Uploading # files}} · {percent, number, percent}", { count: active.length, percent: pct / 100 })
    : failed.length
      ? t("files.tray.failed", "{count, plural, one {# upload didn't finish} other {# uploads didn't finish}}", { count: failed.length })
      : t("files.tray.complete", "{count, plural, one {# upload complete} other {# uploads complete}}", { count: tasks.length });
  return (
    <section className={`tray panel${open ? " open" : ""}`} aria-label={t("files.tray", "Uploads")} data-keep-selection>
      <header className="tray-head">
        <span className={`tray-state${failed.length && !active.length ? " bad" : !active.length ? " good" : ""}`}>
          {active.length ? <span className="spinner" /> : failed.length ? <Warning size={16} /> : <Check size={16} weight="bold" />}
        </span>
        <strong>{title}</strong>
        {failed.length > 0 && !active.length && (
          <button className="tray-act" onClick={retryAll}>
            {t("files.retry", "Retry")}
          </button>
        )}
        <button className="icon-btn small" onClick={() => setOpen(!open)} aria-label={open ? t("files.tray.fold", "Fold") : t("files.tray.unfold", "Unfold")} aria-expanded={open}>
          <CaretDown size={16} style={{ rotate: open ? "0deg" : "180deg", transition: "rotate .2s" }} />
        </button>
        {!active.length && (
          <button className="icon-btn small" onClick={clearFinished} aria-label={t("files.close", "Close")}>
            <X size={16} weight="bold" />
          </button>
        )}
      </header>
      {active.length > 0 && (
        <div className="tray-bar">
          <span style={{ width: `${pct}%` }} />
        </div>
      )}
      {open && (
        <ul className="tray-list">
          {tasks.slice(-200).map((t) => (
            <Row key={t.key} task={t} />
          ))}
        </ul>
      )}
    </section>
  );
}

function Row({ task }: { task: Task }) {
  const pct = task.size ? Math.round((task.sent / task.size) * 100) : task.state === "done" ? 100 : 0;
  const fake = { id: 0, parent: null, name: task.name, folder: false, size: task.size, mtime: 0, added: 0, kind: kindOf(task.name), mime: "", starred: false, ver: "", thumb: false } as const;
  return (
    <li className={`tray-row s-${task.state}`}>
      <Glyph node={{ ...fake }} size={30} />
      <div className="tray-info">
        <span className="tray-name">
          <bdi>{task.name}</bdi>
        </span>
        <span className="tray-sub">
          {task.state === "failed" ? (
            <span className="bad">{task.error}</span>
          ) : task.state === "done" ? (
            <button className="where-link" onClick={() => navigate(`/drive/${task.node?.parent ?? task.parent}`)}>
              {t("files.tray.in", "in {folder}", { folder: task.dirs.length ? task.dirs[task.dirs.length - 1] : task.where })}
            </button>
          ) : task.state === "queued" ? (
            t("files.tray.waiting", "Waiting · {size}", { size: bytes(task.size) })
          ) : (
            t("files.tray.progress", "{sent} of {size}", { sent: bytes(task.sent), size: bytes(task.size) })
          )}
        </span>
        {task.state === "sending" && (
          <span className="row-bar">
            <span style={{ width: `${pct}%` }} />
          </span>
        )}
      </div>
      {task.state === "failed" && (
        <button className="icon-btn small" onClick={() => retry(task.key)} aria-label={t("files.retry", "Retry")}>
          <Refresh size={16} />
        </button>
      )}
      {(task.state === "queued" || task.state === "sending" || task.state === "failed") && (
        <button className="icon-btn small" onClick={() => cancel(task.key)} aria-label={t("files.cancel", "Cancel")}>
          <X size={15} weight="bold" />
        </button>
      )}
      {task.state === "done" && <Check size={16} weight="bold" className="ok" />}
    </li>
  );
}

function kindOf(name: string) {
  const e = name.split(".").pop()?.toLowerCase() ?? "";
  if (/^(jpe?g|png|gif|webp|heic|heif|avif|tiff?|dng)$/.test(e)) return "image" as const;
  if (/^(mp4|mov|m4v|mkv|webm|avi)$/.test(e)) return "video" as const;
  if (/^(mp3|m4a|wav|flac|aac|ogg)$/.test(e)) return "audio" as const;
  if (e === "pdf") return "pdf" as const;
  if (/^(zip|7z|rar|gz|tgz|tar)$/.test(e)) return "archive" as const;
  return "other" as const;
}

// Quick Look: a darkroom over the page, the file in the middle, ← and → through the list it was
// opened from. Pictures, video, audio, PDFs (pdf.js, bundled: nothing from a CDN), text and code.
// The file itself never runs: PDFs are drawn by pdf.js, text is shown as text.
import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { fileUrl, OFFICE, thumbUrl, type Node } from "./api";
import * as act from "./actions";
import { FileIcon } from "./filelook";
import { bytes, kindLabel, longDate } from "./format";
import { MenuItems } from "./Files";
import { CaretLeft, CaretRight, DotsThree, Download, Info, Pencil, Star, X } from "./icons";
import { OfficeView } from "./OfficeView";
import { details, dialog, viewer } from "./ui";
import { dir, rtl, t } from "./i18n";

const PdfView = lazy(() => import("./PdfView"));
const TextEditor = lazy(() => import("./TextEditor"));

/** Pictures every browser shows; the rest (HEIC, TIFF, RAW) are shown through a large thumbnail. */
const NATIVE = /\.(jpe?g|png|gif|webp|avif|bmp)$/i;
const TEXT_LIMIT = 1 << 20;
/** Texts up to this size are edited in place (the server takes 5 MB; the viewer reads the first 1 MB). */
const EDIT_LIMIT = TEXT_LIMIT;

export function Viewer() {
  const v = viewer.use();
  const detailsOpen = details.use();
  useEffect(() => {
    if (!v) return;
    const prev = document.activeElement as HTMLElement | null;
    document.documentElement.classList.add("viewer-open");
    return () => {
      document.documentElement.classList.remove("viewer-open");
      prev?.focus?.();
      // the details pane opened over the viewer closes with it
      if (!viewer.get()) details.set(null);
    };
  }, [v]);
  // ← and → with the details pane open: it follows the file on screen
  const shown = v?.items[v.index]?.id;
  useEffect(() => {
    const d = details.get();
    if (shown !== undefined && d !== null && d !== shown) details.set(shown);
  }, [shown]);
  useEffect(() => {
    if (!v) return;
    const on = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName))) return;
      // a dialog (rename, move) or an open menu over the viewer has the keys
      if (dialog.get() || document.querySelector("[role=menu]")) return;
      const n = v.items[v.index];
      const go = (d: number) => {
        const i = v.index + d;
        if (i >= 0 && i < v.items.length) viewer.set({ ...v, index: i });
      };
      const mod = e.metaKey || e.ctrlKey || e.altKey;
      if (e.key === "Escape" && details.get() !== null) {
        // the details pane over the viewer closes first
        e.preventDefault();
        e.stopPropagation();
        details.set(null);
      } else if (e.key === "Escape" || (e.key === " " && !t?.closest("video,audio"))) {
        e.preventDefault();
        viewer.set(null);
      } else if (mod) return;
      else if (e.key === "ArrowRight") go(rtl() ? -1 : 1); // next is the way the text reads
      else if (e.key === "ArrowLeft") go(rtl() ? 1 : -1);
      else if (e.key === "d") act.downloadNodes([n]);
      else if (e.key === "i") details.set(details.get() === n.id ? null : n.id);
      else if (e.key === "s") act.star([n], !n.starred);
      else if (e.key === "F2" && act.canChange([n])) {
        e.preventDefault();
        dialog.set({ kind: "rename", node: n });
      } else if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        void act.trash([n]);
      } else return;
      e.stopPropagation();
    };
    addEventListener("keydown", on, true);
    return () => removeEventListener("keydown", on, true);
  }, [v]);
  if (!v) return null;
  const n = v.items[v.index];
  if (!n) return null;
  const info = () => details.set(details.get() === n.id ? null : n.id);
  return (
    <div className="viewer" role="dialog" aria-modal aria-label={n.name} data-overlay-open>
      <header className="viewer-top">
        <button className="v-btn" onClick={() => viewer.set(null)} aria-label={t("files.viewer.close", "Close (Esc)")}>
          <X size={20} weight="bold" />
        </button>
        <div className="viewer-title">
          <strong>
            <bdi>{n.name}</bdi>
          </strong>
          <span>
            {kindLabel(n)} · {bytes(n.size)} · {longDate(n.mtime)}
          </span>
        </div>
        <div className="viewer-tools">
          <button
            className="v-btn"
            onClick={() => act.star([n], !n.starred)}
            aria-label={n.starred ? t("files.unstar", "Remove from Starred") : t("files.star", "Add to Starred")}
            aria-pressed={n.starred}
            title={n.starred ? t("files.viewer.starred", "Starred (S)") : t("files.viewer.star", "Star (S)")}
          >
            <Star size={19} weight={n.starred ? "fill" : "regular"} className={n.starred ? "star-on" : undefined} />
          </button>
          <button className="v-btn" onClick={info} aria-label={t("files.details", "Details")} aria-pressed={detailsOpen === n.id} title={t("files.viewer.details", "Details (I)")}>
            <Info size={19} />
          </button>
          <Dropdown.Root dir={dir()} modal={false}>
            <Dropdown.Trigger asChild>
              <button className="v-btn" aria-label={t("files.more_actions", "More actions")} title={t("files.more", "More")}>
                <DotsThree size={20} weight="bold" />
              </button>
            </Dropdown.Trigger>
            <Dropdown.Portal>
              <Dropdown.Content className="menu" align="end" sideOffset={8} collisionPadding={12}>
                <MenuItems nodes={[n]} mode={n.trashed_at ? "trash" : "viewer"} Item={Dropdown.Item} Sep={Dropdown.Separator} />
              </Dropdown.Content>
            </Dropdown.Portal>
          </Dropdown.Root>
          <button className="v-pill" onClick={() => act.downloadNodes([n])} title={t("files.viewer.download", "Download (D)")}>
            <Download size={18} /> <span>{t("files.download", "Download")}</span>
          </button>
        </div>
      </header>
      <div className="viewer-stage" onClick={(e) => e.target === e.currentTarget && viewer.set(null)}>
        <Preview key={`${n.id}-${n.ver}`} node={n} />
      </div>
      {v.index > 0 && (
        <button className="v-nav prev" onClick={() => viewer.set({ ...v, index: v.index - 1 })} aria-label={t("files.viewer.previous_key", "Previous ({key})", { key: rtl() ? "→" : "←" })}>
          <CaretLeft size={26} weight="bold" />
        </button>
      )}
      {v.index < v.items.length - 1 && (
        <button className="v-nav next" onClick={() => viewer.set({ ...v, index: v.index + 1 })} aria-label={t("files.viewer.next_key", "Next ({key})", { key: rtl() ? "←" : "→" })}>
          <CaretRight size={26} weight="bold" />
        </button>
      )}
      <div className="viewer-count">
        {t("files.viewer.position", "{index, number} / {total, number}", { index: v.index + 1, total: v.items.length })}
      </div>
    </div>
  );
}

function Preview({ node: n }: { node: Node }) {
  const [failed, setFailed] = useState(false);
  const fail = useCallback(() => setFailed(true), []);
  if (failed) return <NoPreview node={n} why={t("files.viewer.failed", "This file couldn't be shown here.")} />;
  switch (n.kind) {
    case "image":
      return <img className="v-img" src={NATIVE.test(n.name) ? fileUrl(n) : thumbUrl(n, "l")} alt={n.name} onError={() => setFailed(true)} draggable={false} />;
    case "video":
      return <video className="v-video" src={fileUrl(n)} controls autoPlay playsInline onError={() => setFailed(true)} />;
    case "audio":
      return (
        <div className="v-audio">
          <span className="v-audio-icon">
            <FileIcon node={n} size={48} />
          </span>
          <audio src={fileUrl(n)} controls autoPlay onError={() => setFailed(true)} />
        </div>
      );
    case "pdf":
      return (
        <Suspense fallback={<div className="v-loading">{t("files.viewer.opening_pdf", "Opening the PDF…")}</div>}>
          <PdfView url={fileUrl(n)} onFail={fail} />
        </Suspense>
      );
    case "text":
    case "code":
      return <TextView node={n} onFail={fail} />;
    default:
      if (OFFICE.test(n.name)) return <OfficeView node={n} onFail={fail} />;
      return (
        <NoPreview
          node={n}
          why={
            n.kind === "doc" || n.kind === "sheet" || n.kind === "slides"
              ? t("files.viewer.no_office_kind", "There's no preview for this kind of document. Download it to open it.")
              : t("files.viewer.no_preview", "There's no preview for this kind of file.")
          }
        />
      );
  }
}

function TextView({ node, onFail }: { node: Node; onFail: () => void }) {
  const [text, setText] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const url = fileUrl(node);
  // E edits (the viewer's keys skip a key typed in the editor itself)
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (e.key !== "e" || e.metaKey || e.ctrlKey || e.altKey || el?.isContentEditable || ["INPUT", "TEXTAREA"].includes(el?.tagName ?? "")) return;
      if (node.readonly || node.trashed_at || node.size > EDIT_LIMIT) return;
      e.preventDefault();
      setEditing(true);
    };
    addEventListener("keydown", on);
    return () => removeEventListener("keydown", on);
  }, [node]);
  useEffect(() => {
    const ac = new AbortController();
    fetch(url, { headers: { Range: `bytes=0-${TEXT_LIMIT - 1}` }, signal: ac.signal })
      .then((r) => (r.ok ? r.text() : Promise.reject(new Error(String(r.status)))))
      .then(setText)
      .catch((e) => e.name !== "AbortError" && onFail());
    return () => ac.abort();
  }, [url, onFail]);
  if (text === null) return <div className="v-loading">{t("files.viewer.opening", "Opening…")}</div>;
  if (editing)
    return (
      <Suspense fallback={<div className="v-loading">{t("files.viewer.opening", "Opening…")}</div>}>
        <TextEditor node={node} text={text} onDone={() => setEditing(false)} />
      </Suspense>
    );
  const lines = text.split("\n");
  const editable = !node.readonly && !node.trashed_at && node.size <= EDIT_LIMIT;
  return (
    <div className="v-text" tabIndex={0}>
      {editable && (
        <button className="v-pill v-edit-open" onClick={() => setEditing(true)} title={t("files.edit.open_key", "Edit (E)")}>
          <Pencil size={16} /> <span>{t("files.edit.open", "Edit")}</span>
        </button>
      )}
      <pre>
        {lines.map((l, i) => (
          <span key={i} className="ln">
            <span className="ln-n" aria-hidden>
              {i + 1}
            </span>
            {l || " "}
            {"\n"}
          </span>
        ))}
      </pre>
      {node.size > TEXT_LIMIT && <p className="v-more">{t("files.viewer.truncated", "Showing the first {shown} of {size}. Download it for the rest.", { shown: bytes(TEXT_LIMIT), size: bytes(node.size) })}</p>}
    </div>
  );
}

function NoPreview({ node, why }: { node: Node; why: string }) {
  return (
    <div className="v-none">
      <span className="v-none-icon">
        <FileIcon node={node} size={56} />
      </span>
      <strong>
        <bdi>{node.name}</bdi>
      </strong>
      <p>{why}</p>
      <button className="btn primary pill" onClick={() => act.downloadNodes([node])}>
        <Download size={18} /> {t("files.viewer.download_size", "Download · {size}", { size: bytes(node.size) })}
      </button>
    </div>
  );
}

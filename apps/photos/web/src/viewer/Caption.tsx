// The caption, written like an agency caption: dateline first, then what happens, then the credit
// line (camera), then the frame (the file itself). Every line that maps to the file is editable.
import { useLayoutEffect, useRef, useState } from "react";
import gsap from "gsap";
import { toast } from "sonner";
import { ArrowUp, CalendarBlank, Camera, Copy, FileImage, FolderSimple, Lock, LockOpen, MagicWand, MapPin, PencilSimple, Images, TextT, UserCircle, X } from "../icons";
import { navigate } from "../router";
import type { Asset } from "../api";
import { bytes, exposure, fullCaptionDate } from "../format";
import { useActions } from "../actions";
import { t, tr } from "../i18n";

export function Caption({ asset, onClose }: { asset: Asset | null; onClose(): void }) {
  const ref = useRef<HTMLElement>(null);
  const actions = useActions();

  // typeset in: lines rise into place one after another
  useLayoutEffect(() => {
    if (!asset || !ref.current || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const lines = ref.current.querySelectorAll(".cap-line");
    gsap.fromTo(lines, { y: 6, opacity: 0 }, { y: 0, opacity: 1, duration: 0.32, stagger: 0.035, ease: "power3.out" });
  }, [asset?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!asset) return <aside className="caption" ref={ref} aria-busy="true" />;
  const file = asset.files.find((f) => f.role === "main") ?? asset.files[0];
  const name = file?.path.split("/").pop() ?? "";
  const folder = file?.path.includes("/") ? file.path.slice(0, file.path.lastIndexOf("/")) : "";
  const camera = [asset.make && asset.model && !asset.model.startsWith(asset.make) ? `${asset.make} ${asset.model}` : asset.model ?? asset.make].filter(Boolean)[0];
  const settings = [asset.fnumber ? `f/${asset.fnumber}` : null, exposure(asset.exposure), asset.iso ? `ISO ${asset.iso}` : null, asset.focal ? `${Math.round(asset.focal)} mm` : null].filter(Boolean).join(" · ");
  const mp = asset.width && asset.height ? `${((asset.width * asset.height) / 1e6).toFixed(1)} MP` : null;
  const ext = name.includes(".") ? name.split(".").pop()!.toUpperCase() : "";
  const srcNote = ({
    exif: () => t("photos.caption.date_exif", "Date from the camera"),
    quicktime: () => t("photos.caption.date_quicktime", "Date from the video"),
    filename: () => t("photos.caption.date_filename", "Date from the file name"),
    createdate: () => t("photos.caption.date_createdate", "Date from the file"),
    folder: () => t("photos.caption.date_folder", "Date from the folder"),
    mtime: () => t("photos.caption.date_mtime", "Date from the file date (no date inside)"),
  } as Record<string, () => string>)[asset.taken_src]?.() ?? t("photos.caption.date", "Date");
  const list = (items: string[]) => tr().list(items, { type: "unit", style: "short" });

  return (
    <aside className="caption" ref={ref} aria-label={t("photos.viewer.details", "Details")}>
      <div className="cap-head">
        <button className="icon-btn" onClick={onClose} aria-label={t("photos.caption.close", "Close details")}><X size={20} /></button>
      </div>
      <button className="cap-line cap-dateline" onClick={() => actions.open({ kind: "date", ids: [asset.id], asset })}>
        <CalendarBlank size={18} />
        <span>
          <strong>{fullCaptionDate(asset.taken_at, asset.tz_offset)}</strong>
          <small>{srcNote}</small>
        </span>
        <PencilSimple size={14} className="cap-edit" />
      </button>
      <button className={`cap-line cap-text${asset.description ? "" : " empty"}`} onClick={() => actions.open({ kind: "caption", asset })} dir="auto">
        {asset.description || t("photos.caption.add_caption", "Add a caption")}
        <PencilSimple size={14} className="cap-edit" />
      </button>
      <button className="cap-line" onClick={() => actions.open({ kind: "place", ids: [asset.id], asset })}>
        <MapPin size={18} />
        <span>
          {asset.place ? <strong dir="auto">{asset.place.name}{asset.place.name_ar ? ` · ${asset.place.name_ar}` : ""}</strong>
            : asset.lat != null ? <strong className="figures">{asset.lat.toFixed(5)}, {asset.lon!.toFixed(5)}</strong> : <strong className="muted">{t("photos.caption.add_place", "Add a place")}</strong>}
          {asset.place && <small dir="auto">{list([asset.place.admin1?.split(" / ")[0], asset.place.country?.split(" / ")[0]].filter((x): x is string => !!x))}</small>}
          {asset.lat != null && <small className="figures">{asset.lat.toFixed(5)}, {asset.lon!.toFixed(5)}</small>}
        </span>
        <PencilSimple size={14} className="cap-edit" />
      </button>
      {(camera || settings) && (
        <div className="cap-line">
          <Camera size={18} />
          <span>
            <strong>{camera ?? t("photos.caption.unknown_camera", "Unknown camera")}</strong>
            {settings && <small className="figures">{settings}</small>}
            {asset.lens && <small>{asset.lens}</small>}
          </span>
        </div>
      )}
      <button className="cap-line" onClick={() => actions.open({ kind: "rename", asset })}>
        <FileImage size={18} />
        <span>
          <strong dir="auto" className="cap-file">{name}</strong>
          <small className="figures">{[ext, mp, asset.width && `${asset.width} × ${asset.height}`, file && bytes(file.size), asset.duration_ms ? `${(asset.duration_ms / 1000).toFixed(1)} s` : null].filter(Boolean).join(" · ")}</small>
        </span>
        <PencilSimple size={14} className="cap-edit" />
      </button>
      <button className="cap-line" onClick={() => actions.open({ kind: "move", ids: [asset.id] })}>
        <FolderSimple size={18} />
        <span>
          <strong dir="auto">{folder || "Photos"}</strong>
          <small>{t("photos.caption.folder", "Folder in your library")}</small>
        </span>
        <PencilSimple size={14} className="cap-edit" />
      </button>
      {asset.backup && (
        <div className="cap-line">
          <ArrowUp size={18} />
          <span>
            <strong dir="auto">{t("photos.caption.backed_up", "Backed up from {device}", { device: asset.backup.device })}</strong>
            <small>{tr().date(asset.backup.at * 1000, { dateStyle: "medium", timeStyle: "short" })}</small>
          </span>
        </div>
      )}
      {asset.faces?.length > 0 && (
        <div className="cap-line cap-faces">
          <UserCircle size={18} />
          <span className="cap-face-row">
            {asset.faces.map((f) => (
              <a key={f.id} className="cap-face" href={f.person_id ? `/people/${f.person_id}` : undefined}
                onClick={(e) => { if (f.person_id) { e.preventDefault(); navigate(`/people/${f.person_id}`); } }}>
                <img src={`/api/face/${f.id}`} alt="" />
                <small dir="auto">{f.name ?? (f.person_id ? t("photos.caption.face_unnamed", "Unnamed") : t("photos.caption.face_unknown", "Unknown"))}</small>
              </a>
            ))}
          </span>
        </div>
      )}
      <button className="cap-line" onClick={() => actions.open({ kind: "album", ids: [asset.id] })}>
        <Images size={18} />
        <span>
          <strong>{asset.albums.length ? list(asset.albums.map((a) => a.name)) : t("photos.caption.add_to_album", "Add to an album")}</strong>
        </span>
      </button>
      {asset.caption && (
        <div className="cap-line cap-sees">
          <MagicWand size={18} />
          <span><small>{t("photos.caption.what_photos_sees", "What Photos sees")}</small><span className="cap-sees-text">{asset.caption}</span></span>
        </div>
      )}
      {asset.text && <PhotoText text={asset.text} />}
      <button className={`cap-line cap-private${asset.private ? " on" : ""}`} onClick={() => actions.setPrivate([asset.id], !asset.private)}>
        {asset.private ? <Lock size={18} /> : <LockOpen size={18} />}
        <span>
          <strong>{asset.private ? t("photos.caption.private", "Private") : t("photos.caption.mark_private", "Mark private")}</strong>
          {/* the reason is a short phrase the server wrote (e.g. an ID document); it is shown as it comes */}
          <small>{asset.private
            ? asset.private_reason
              ? t("photos.caption.private_reason", "{reason}. Off Home, Memories and share links. Tap to undo.", { reason: `${asset.private_reason[0].toUpperCase()}${asset.private_reason.slice(1)}` })
              : t("photos.caption.private_on", "Off Home, Memories and share links. Tap to undo.")
            : t("photos.caption.private_off", "Keep it off Home, Memories and share links")}</small>
        </span>
      </button>
      {asset.raw_id && <a className="cap-line" href={`/api/original/${asset.raw_id}`} download><FileImage size={18} /><span><strong>{t("photos.caption.raw_kept", "RAW file kept with it")}</strong><small>{t("photos.caption.raw_download", "Download the DNG")}</small></span></a>}
      {asset.kind === "live" && <p className="cap-note cap-line">{t("photos.caption.live_note", "Live Photo: hold LIVE to play. Its motion file travels with it.")}</p>}
    </aside>
  );
}

/** The text read in the picture: a few lines, more on request, and a Copy button. */
function PhotoText({ text }: { text: string }) {
  const [all, setAll] = useState(false);
  const lines = text.split("\n");
  const long = lines.length > 6;
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      toast(t("photos.viewer.text_copied", "Text copied"));
    } catch {
      toast.error(t("photos.viewer.copy_needs_https", "Copying needs a secure page (https)"));
    }
  };
  return (
    <div className="cap-line cap-ocr">
      <TextT size={18} />
      <span>
        <small>{t("photos.caption.text_in_photo", "Text in this photo")}</small>
        <span className="cap-ocr-text" dir="auto">{(all || !long ? lines : lines.slice(0, 6)).join("\n")}</span>
        <span className="cap-ocr-tools">
          {long && <button type="button" onClick={() => setAll((v) => !v)}>{all ? t("photos.caption.less", "Less") : t("photos.caption.all_lines", "All {count} lines", { count: lines.length })}</button>}
          <button type="button" onClick={copy}><Copy size={14} /> {t("photos.common.copy", "Copy")}</button>
        </span>
      </span>
    </div>
  );
}

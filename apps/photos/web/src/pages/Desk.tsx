// The Desk: the picture editor's triage. New iPhone uploads are filed into the library folders by
// the built-in sorter; what it is not sure about waits here ("Needs your eye") for one tap.
import { lazy, Suspense, useEffect, useState } from "react";
import { toast } from "sonner";
import { ArrowCounterClockwise, ArrowRight, Broom, Play, Tray, ImagesSquare, Brain, Cards } from "../icons";
import { api, thumbUrl } from "../api";
import { link, navigate } from "../router";
import { changed } from "../actions";
import { PhotoList } from "./PhotoList";
import { duration } from "../format";
import { t, tr } from "../i18n";
import { ago as agoOf } from "./ago";
import { PageHead } from "../shell";
import { PanelSkeleton } from "../skeleton";
import { useCached } from "../cache";

const ReviewDeck = lazy(() => import("./Review").then((m) => ({ default: m.ReviewDeck })));

interface Status {
  mode: "shadow" | "active" | "off";
  inbox_exists: boolean;
  review_count: number;
  recent: {
    path: string; category: string; reason: string; dest: string; final_path: string | null; applied: boolean; batch: string | null; at: number;
    /** the photo the decision is about, where it is now (for a duplicate: the library copy it repeats) */
    asset: number | null; key: string | null; kind: string | null; duration_ms: number | null; now_path: string | null;
  }[];
  agreement: { checked: number; agree: number; differences: { file: string; ours: string; theirs: string }[] } | null;
  categories: { key: string; folder: string }[];
  /** what the sorter learned from the owner's own folders (null until it has trained once) */
  learned: { photos: number; held_out: number; accuracy: number; trusted_share: number; trusted_precision: number; trained_at: number } | null;
  /** photos in To review it is now sure about */
  confident: number;
}

/** The sorter's categories in words (the keys are the server's). */
function catLabel(c: string): string {
  switch (c) {
    case "camera": return t("photos.desk.cat_camera", "Camera");
    case "received": return t("photos.desk.cat_received", "Without camera info");
    case "screenshot": return t("photos.desk.cat_screenshot", "Screenshot");
    case "meme": return t("photos.desk.cat_meme", "Meme or graphic");
    case "document": return t("photos.desk.cat_document", "Document");
    case "unsure": return t("photos.desk.cat_unsure", "To review");
    case "duplicate": return t("photos.desk.cat_duplicate", "Duplicate");
    default: return c;
  }
}
const ago = (ts: number) => agoOf(ts, true);
const sorterToast = (mode: string) =>
  mode === "active" ? t("photos.desk.sorter_active", "The sorter now files new uploads") : mode === "shadow" ? t("photos.desk.sorter_shadow", "Shadow mode: deciding, not moving") : t("photos.desk.sorter_paused", "Sorter paused");

export function DeskPage() {
  const [st, load] = useCached<Status>("/api/sorter");
  const [tidy, setTidy] = useState<{ folder: string; plan: { id: number; dest: string; moves: boolean; category: string }[] } | null>(null);
  const [tidyFolder, setTidyFolder] = useState("To review");
  // the review deck: from the button (first photo) or from a photo clicked in the grid below
  const [reviewing, setReviewing] = useState<{ start?: number; prefill?: boolean } | null>(null);
  // labels given in the review but not applied yet (kept on this device by the review deck)
  const waiting = (() => {
    try {
      return Object.keys(JSON.parse(localStorage.getItem("photos-review-labels") ?? "{}")).length;
    } catch {
      return 0;
    }
  })();
  useEffect(() => {
    // fetch the review deck's code while the Desk is open, so it opens at once
    void import("./Review");
  }, []);

  const setMode = async (mode: string) => {
    await api.post("/api/sorter", { mode });
    load();
    toast(sorterToast(mode));
  };
  const undo = async (batch: string) => {
    await api.post("/api/ops/undo", { batch });
    changed();
    toast(t("photos.desk.moved_back", "Moved back to Camera Uploads"));
  };
  const plan = async () => {
    const p = await api.post<{ id: number; dest: string; moves: boolean; category: string }[]>("/api/sorter/plan", { folder: tidyFolder });
    setTidy({ folder: tidyFolder, plan: p });
  };
  const applyTidy = async () => {
    if (!tidy) return;
    const ids = tidy.plan.filter((p) => p.moves).map((p) => p.id);
    const r = await api.post<{ moved: number; batch: string }>("/api/sorter/file", { ids });
    setTidy(null);
    changed();
    toast(t("photos.desk.filed", "{count, plural, one {# photo filed} other {# photos filed}}", { count: r.moved }), { action: { label: t("photos.common.undo", "Undo"), onClick: () => undo(r.batch) } });
  };
  const byDest = tidy ? Object.entries(tidy.plan.filter((p) => p.moves).reduce<Record<string, number>>((m, p) => ((m[p.dest] = (m[p.dest] ?? 0) + 1), m), {})).sort((a, b) => b[1] - a[1]) : [];

  return (
    <>
      <PageHead title={t("photos.desk.title", "Desk")} note={t("photos.desk.intro", "New iPhone uploads arrive in Camera Uploads; the sorter files them into Camera, Screenshots, Memes & graphics, Documents & receipts or Photos without camera info, by date. What it cannot tell waits below.")} />
      {!st && <div className="desk-top"><PanelSkeleton /><PanelSkeleton lines={2} /></div>}
      {st && (
        <div className="desk-top">
          <section className="desk-card">
            <h2><Tray size={18} /> {t("photos.desk.sorter", "Inbox sorter")}</h2>
            <div className="seg mode-seg" role="radiogroup" aria-label={t("photos.desk.sorter_mode", "Sorter mode")}>
              {(["active", "shadow", "off"] as const).map((m) => (
                <button key={m} role="radio" aria-checked={st.mode === m} onClick={() => setMode(m)}>{m === "active" ? t("photos.desk.mode_active", "Files uploads") : m === "shadow" ? t("photos.desk.mode_shadow", "Shadow") : t("photos.desk.mode_off", "Paused")}</button>
              ))}
            </div>
            <p className="desk-note">
              {st.mode === "shadow" && t("photos.desk.shadow_note", "Shadow: it decides for every upload but moves nothing, so you can compare it with the old inbox service before switching over.")}
              {st.mode === "active" && t("photos.desk.active_note", "It files every upload once it has been untouched for two minutes. Live Photo halves move together; exact copies go to Duplicates.")}
              {st.mode === "off" && t("photos.desk.off_note", "Paused: uploads stay in Camera Uploads.")}
            </p>
            {st.learned && (
              <p className="desk-learned">
                <Brain size={15} />
                <span className="figures">{t("photos.desk.learned", "Learned from your folders: {accuracy} right on {count, plural, one {# photo it had not seen} other {# photos it had not seen}}, sure about {share} of them. Retrained {when}, and again after you file photos.", { accuracy: tr().number(st.learned.accuracy, { style: "percent" }), count: st.learned.held_out, share: tr().number(st.learned.trusted_share, { style: "percent" }), when: ago(st.learned.trained_at) })}</span>
              </p>
            )}
            {st.agreement && st.agreement.checked > 0 && (
              <p className="desk-agree figures">{t("photos.desk.agree", "{agree} of {checked} uploads the old service filed went where this sorter would have put them.", { agree: st.agreement.agree, checked: st.agreement.checked })}</p>
            )}
          </section>
          <a className="desk-card desk-link panel-hover" href="/similar" onClick={(e) => link(e, "/similar")}>
            <h2><ImagesSquare size={18} /> {t("photos.desk.similar", "Similar photos")}</h2>
            <p className="desk-note">{t("photos.desk.similar_note", "Bursts and retakes of the same moment, with the best shot of each picked out. Keep the best, trash the rest, with undo.")}</p>
            <span className="desk-go">{t("photos.common.open", "Open" /* verb */)} <ArrowRight size={15} style={tr().dir === "rtl" ? { transform: "scaleX(-1)" } : undefined} /></span>
          </a>
          <section className="desk-card">
            <h2><Broom size={18} /> {t("photos.desk.tidy", "Tidy a folder")}</h2>
            <form className="row-form" onSubmit={(e) => { e.preventDefault(); plan(); }}>
              <input value={tidyFolder} onChange={(e) => setTidyFolder(e.target.value)} aria-label={t("photos.desk.tidy_folder", "Folder to tidy")} dir="auto" />
              <button className="btn ghost">{t("photos.desk.preview", "Preview")}</button>
            </form>
            {tidy && (
              <div className="tidy-plan">
                {byDest.length === 0 ? <p className="desk-note">{t("photos.desk.tidy_done", "Everything in {folder} is already where the sorter would put it.", { folder: tidy.folder })}</p> : (
                  <>
                    <ul>{byDest.slice(0, 8).map(([d, n]) => <li key={d}><span dir="auto">{d}</span><span className="figures">{n}</span></li>)}</ul>
                    <p className="desk-note">{t("photos.desk.moves_real", "Moves real files.")}</p>
                    <div className="sheet-foot"><button className="btn ghost" onClick={() => setTidy(null)}>{t("photos.common.cancel", "Cancel")}</button><button className="btn primary" onClick={applyTidy}>{t("photos.desk.move", "Move {count}", { count: tidy.plan.filter((p) => p.moves).length })}</button></div>
                  </>
                )}
              </div>
            )}
          </section>
        </div>
      )}

      {st && st.recent.length > 0 && (
        <section className="desk-log">
          <h2>{t("photos.desk.latest", "Latest moves")}</h2>
          <ol>
            {st.recent.slice(0, 12).map((r, i) => {
              const name = r.path.split("/").pop()!;
              const dupe = r.category === "duplicate";
              const where = r.now_path ? r.now_path.slice(0, r.now_path.lastIndexOf("/")) : null;
              const open = r.asset && where != null ? `/folders/${where.split("/").map(encodeURIComponent).join("/")}?photo=${r.asset}` : null;
              const destHref = `/folders/${r.dest.split("/").map(encodeURIComponent).join("/")}`;
              return (
                <li key={i}>
                  {open && r.key ? (
                    <a className="log-thumb" href={open} onClick={(e) => link(e, open)} title={dupe ? t("photos.desk.open_copy", "Open the library copy it repeats") : t("photos.desk.open_photo", "Open the photo")}>
                      <img src={thumbUrl(r.key, "m")} alt="" loading="lazy" decoding="async" />
                      {r.kind === "video" && <span className="log-badge"><Play size={10} weight="fill" />{r.duration_ms ? duration(r.duration_ms / 1000) : ""}</span>}
                    </a>
                  ) : (
                    <span className="log-thumb none" title={t("photos.desk.no_preview", "No preview: the file has moved on or was not indexed")}><ImagesSquare size={20} /></span>
                  )}
                  <span className="log-main">
                    <span className="log-file" dir="auto">{name}</span>
                    <span className="log-route">
                      <span className={`cat cat-${r.category}`}>{catLabel(r.category)}</span>
                      <ArrowRight size={13} className="log-arrow" style={tr().dir === "rtl" ? { transform: "scaleX(-1)" } : undefined} />
                      {r.applied ? <a href={destHref} onClick={(e) => link(e, destHref)} dir="auto">{r.dest}</a> : <span dir="auto">{r.dest}</span>}
                    </span>
                    <span className="log-why">{dupe ? t("photos.desk.same_as", "Same as {path}", { path: r.now_path ?? r.reason.replace(/^exact copy of /, "") }) : r.reason}</span>
                  </span>
                  <span className="log-when">{r.applied ? ago(r.at) : t("photos.desk.would_file", "would file, {when}", { when: ago(r.at) })}</span>
                  {r.applied && r.batch ? <button className="icon-btn" title={t("photos.desk.put_back", "Put back in Camera Uploads")} aria-label={t("photos.desk.put_back", "Put back in Camera Uploads")} onClick={() => undo(r.batch!)}><ArrowCounterClockwise size={18} /></button> : <span />}
                </li>
              );
            })}
          </ol>
        </section>
      )}

      <div className="page-head desk-review-head">
        <div className="page-head-text">
          <h2 className="h2">{t("photos.desk.needs_eye", "Needs your eye")}</h2>
          <p>{st ? (st.review_count ? t("photos.desk.review_count", "{count} in To review. Go through them one by one with the model''s view of each, or select several below and choose File as.", { count: st.review_count }) : t("photos.desk.review_none", "Nothing waiting in To review.")) : ""}</p>
        </div>
        {st && st.review_count > 0 && (
          <div className="head-actions">
            {st.confident > 0 && (
              <button className="btn ghost" onClick={() => setReviewing({ prefill: true })} title={t("photos.desk.prelabel_hint", "Labels them in advance and opens the list, so you check them before anything moves")}>
                {t("photos.desk.prelabel", "Pre-label {count} it is sure about", { count: st.confident })}
              </button>
            )}
            <button className="btn primary" onClick={() => setReviewing({})}><Cards size={18} weight="fill" /> {waiting ? t("photos.desk.review_labelled", "Review one by one · {count} labelled", { count: waiting }) : t("photos.desk.review_one", "Review one by one")}</button>
          </div>
        )}
      </div>
      {reviewing && (
        <Suspense fallback={null}>
          <ReviewDeck open start={reviewing.start} prefill={reviewing.prefill} onClose={() => { setReviewing(null); load(); }}
            onPreview={(id) => navigate(`/desk?photo=${id}`, { replace: true })} />
        </Suspense>
      )}
      <PhotoList query="view=folder&folder=To%20review" fileAs onOpenPhoto={(id) => setReviewing({ start: id })} emptyText={t("photos.desk.empty", "Nothing waiting. The sorter was sure about everything.")} />
    </>
  );
}

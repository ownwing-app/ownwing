// The Desk's one-by-one review of To review: one photo at a time, annotated with what the image
// model sees in it (photo, meme, screenshot, document) and the sorter's suggestion. Choosing only
// labels the photo; the History lists every label to change, and nothing moves until Apply, which
// files (or trashes) them all at once with one undo. Labels wait on this device until applied.
import { useCallback, useEffect, useMemo, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { toast } from "sonner";
import { ArrowLeft, ArrowRight, Check, Eye, Play, Trash, ArrowCounterClockwise, X, ListBullets } from "../icons";
import { api, canPlayHevc, thumbUrl, videoUrl } from "../api";
import { changed } from "../actions";
import { ask } from "../confirm";
import { dateline, duration, num } from "../format";
import { t, tr } from "../i18n";
import { getTrashDays } from "../prefs";

export interface ReviewItem {
  id: number;
  name: string;
  kind: string;
  key: string | null;
  w: number;
  h: number;
  duration_ms: number | null;
  taken_at: number;
  make: string | null;
  size: number;
  scores: [number, number, number, number] | null;
  suggest: string;
  why: string;
  /** the learned sorter is sure enough about this one to label it in advance */
  confident?: boolean;
}

/** The choices, in key order. `folder` is the library folder the sorter files into (a real name on disk). */
export const CHOICES = [
  { key: "camera", folder: "Camera" },
  { key: "received", folder: "Photos without camera info" },
  { key: "screenshot", folder: "Screenshots" },
  { key: "meme", folder: "Memes & graphics" },
  { key: "document", folder: "Documents & receipts" },
] as const;
/** A label's name in words. */
function labelName(cat: string): string {
  switch (cat) {
    case "camera": return t("photos.review.l_camera", "Camera");
    case "received": return t("photos.review.l_received", "Photo, no camera");
    case "screenshot": return t("photos.review.l_screenshot", "Screenshot");
    case "meme": return t("photos.review.l_meme", "Meme or graphic");
    case "document": return t("photos.review.l_document", "Document or receipt");
    case "trash": return t("photos.review.l_trash", "Trash");
    default: return cat;
  }
}
const scoreLabels = () => [t("photos.review.s_photo", "Photo"), t("photos.review.s_meme", "Meme"), t("photos.review.s_screenshot", "Screenshot"), t("photos.review.s_document", "Document")];
const flip = () => (tr().dir === "rtl" ? { transform: "scaleX(-1)" } : undefined);
const SCORE_CATS = ["received", "meme", "screenshot", "document"];

/** Where the photo would land: Camera by month, the others by year (as the sorter files them). */
function destOf(cat: string, folder: string, ts: number) {
  const d = new Date(ts * 1000);
  const y = d.getUTCFullYear();
  return cat === "camera" ? `${folder}/${y}/${y}-${String(d.getUTCMonth() + 1).padStart(2, "0")}` : `${folder}/${y}`;
}

// ---- labels: kept on this device until applied ----
type Labels = Record<number, { cat: string; at: number }>;
const LABELS_KEY = "photos-review-labels";
export function savedLabels(): Labels {
  try {
    return JSON.parse(localStorage.getItem(LABELS_KEY) ?? "{}");
  } catch {
    return {};
  }
}
function saveLabels(l: Labels) {
  try {
    localStorage.setItem(LABELS_KEY, JSON.stringify(l));
  } catch {
    /* private mode: they last for this visit */
  }
}

/** A photo shown at once from its small preview, sharpened by the large one as soon as it arrives. */
function Still({ k, alt }: { k: string; alt: string }) {
  const [sharp, setSharp] = useState(false);
  return (
    <span className="rv-still">
      <img className="rv-lo" src={thumbUrl(k, "l")} alt="" aria-hidden />
      <img className={`rv-hi${sharp ? " in" : ""}`} src={thumbUrl(k, "p")} alt={alt} onLoad={() => setSharp(true)} />
    </span>
  );
}

/** A video waits as its poster; the file loads only when asked to play. */
function Clip({ item }: { item: ReviewItem }) {
  const [play, setPlay] = useState(false);
  if (play) return <video className="rv-video" src={videoUrl(item.id, canPlayHevc)} autoPlay muted loop playsInline controls />;
  return (
    <button type="button" className="rv-poster" onClick={() => setPlay(true)} aria-label={t("photos.review.play", "Play the video")}>
      {item.key && <Still k={item.key} alt={item.name} />}
      <span className="rv-play"><Play size={26} weight="fill" /></span>
    </button>
  );
}

export function ReviewDeck({ open, start, prefill, onClose, onPreview }: {
  open: boolean;
  /** label in advance every photo the learned sorter is sure about, and open on the list to check */
  prefill?: boolean;
  /** the photo to begin with (clicked in the grid); otherwise the newest */
  start?: number;
  onClose(): void;
  /** leave the review and show this photo in the normal viewer */
  onPreview(id: number): void;
}) {
  const [items, setItems] = useState<ReviewItem[] | null>(null);
  const [warming, setWarming] = useState(false);
  const [at, setAt] = useState(0);
  const [labels, setLabelsState] = useState<Labels>(savedLabels);
  const [dir, setDir] = useState<"next" | "back">("next");
  const [hist, setHist] = useState<number[]>([]);
  const [tab, setTab] = useState<"label" | "history">(prefill ? "history" : "label");
  const [applying, setApplying] = useState(false);
  // the last Apply, undoable from inside the deck (the page behind it takes no clicks while it is open)
  const [applied, setApplied] = useState<{ text: string; batches: string[] } | null>(null);

  const setLabels = useCallback((f: (l: Labels) => Labels) => {
    setLabelsState((cur) => {
      const next = f(cur);
      saveLabels(next);
      return next;
    });
  }, []);

  // the queue arrives at once; if the model was still waking up, its view of each photo is filled in
  // a few seconds later without moving anything. Labels of photos no longer in To review are dropped.
  const load = useCallback((first: boolean) =>
    api.get<{ items: ReviewItem[]; warming: boolean }>("/api/sorter/review").then((r) => {
      if (first) {
        setItems(r.items);
        const ids = new Set(r.items.map((x) => x.id));
        setLabels((l) => {
          const kept: Labels = Object.fromEntries(Object.entries(l).filter(([id]) => ids.has(Number(id))));
          if (prefill) {
            const now = Date.now();
            r.items.forEach((x, i) => {
              if (x.confident && !kept[x.id]) kept[x.id] = { cat: x.suggest, at: now + i };
            });
          }
          return kept;
        });
        const want = start ?? r.items.find((x) => !savedLabels()[x.id])?.id;
        const i = want == null ? -1 : r.items.findIndex((x) => x.id === want);
        if (i > 0) setAt(i);
      } else {
        const byId = new Map(r.items.map((x) => [x.id, x]));
        setItems((cur) => cur?.map((x) => (byId.has(x.id) ? { ...x, scores: byId.get(x.id)!.scores, suggest: byId.get(x.id)!.suggest, why: byId.get(x.id)!.why } : x)) ?? cur);
      }
      setWarming(r.warming);
      return r.warming;
    }), [start, prefill, setLabels]);
  useEffect(() => {
    let alive = true;
    let timer = 0;
    const poll = (first: boolean) => load(first).then((w) => { if (alive && w) timer = window.setTimeout(() => poll(false), 4000); }).catch(() => first && alive && setItems([]));
    poll(true);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [load]);

  const item = items?.[at] ?? null;
  const labelled = useMemo(() => (items ?? []).filter((i) => labels[i.id]).sort((a, b) => labels[b.id].at - labels[a.id].at), [items, labels]);
  const counts = useMemo(() => {
    const c: Record<string, number> = {};
    labelled.forEach((i) => (c[labels[i.id].cat] = (c[labels[i.id].cat] ?? 0) + 1));
    return c;
  }, [labelled, labels]);

  // keep the next photos warm so each one appears at once
  useEffect(() => {
    if (!items) return;
    for (const n of items.slice(at + 1, at + 5)) {
      if (!n.key) continue;
      new Image().src = thumbUrl(n.key, "l");
      new Image().src = thumbUrl(n.key, "p");
    }
  }, [items, at]);

  /** The next photo without a label (wrapping round to any left earlier). */
  const advance = (from: number, l: Labels) => {
    if (!items) return;
    setDir("next");
    for (let i = from + 1; i < items.length; i++) if (!l[items[i].id]) return setAt(i);
    for (let i = 0; i < from; i++) if (!l[items[i].id]) return setAt(i);
    setAt(Math.min(from + 1, items.length)); // everything is labelled: walk on to the end
  };

  const label = (cat: string) => {
    if (!item) return;
    const next = { ...labels, [item.id]: { cat, at: Date.now() } };
    setLabels(() => next);
    setHist((h) => [...h, at]);
    advance(at, next);
  };

  const unlabel = (id: number) => setLabels((l) => {
    const c = { ...l };
    delete c[id];
    return c;
  });

  const skip = () => {
    if (!items || at >= items.length) return;
    setHist((h) => [...h, at]);
    setDir("next");
    setAt(Math.min(at + 1, items.length));
  };

  const back = () => {
    if (!hist.length) return;
    setDir("back");
    setAt(hist[hist.length - 1]);
    setHist(hist.slice(0, -1));
  };

  /** Z: take back the most recent label and show that photo again. */
  const undo = () => {
    const last = labelled[0];
    if (!last || !items) return;
    unlabel(last.id);
    setDir("back");
    setAt(items.findIndex((x) => x.id === last.id));
  };

  const jump = (id: number) => {
    if (!items) return;
    setHist((h) => [...h, at]);
    setDir("back");
    setAt(items.findIndex((x) => x.id === id));
    setTab("label");
  };

  /** Apply every label: files moved to their folders, trashed ones to the trash; one undo for all. */
  const apply = async () => {
    if (!labelled.length || applying) return;
    const parts = Object.entries(counts).sort((a, b) => b[1] - a[1]);
    const ok = await ask({
      title: t("photos.review.apply_title", "{count, plural, one {Apply # label?} other {Apply # labels?}}", { count: labelled.length }),
      body: (
        <>
          <ul className="rv-apply-list">
            {parts.map(([cat, n]) => (
              <li key={cat} className={`c-${cat === "trash" ? "trash" : cat}`}><span className="rv-dot" aria-hidden />{cat === "trash" ? t("photos.review.to_trash", "{days, plural, one {Move to the trash (kept # day)} other {Move to the trash (kept # days)}}", { days: getTrashDays() }) : CHOICES.find((c) => c.key === cat)!.folder}<strong className="figures">{num.format(n)}</strong></li>
            ))}
          </ul>
          <p>{t("photos.review.apply_body", "The files move now, on disk too. One Undo puts them all back in To review.")}</p>
        </>
      ),
      action: t("photos.review.apply", "Apply"),
      danger: !!counts.trash,
      icon: <Check size={22} />,
    });
    if (!ok) return;
    setApplying(true);
    const batches: string[] = [];
    let moved = 0, trashed = 0;
    const done: number[] = [];
    try {
      for (const [cat] of parts) {
        const ids = labelled.filter((i) => labels[i.id].cat === cat).map((i) => i.id);
        if (cat === "trash") {
          const r = await api.post<{ trashed: number; batch: string }>("/api/assets/trash", { ids });
          trashed += r.trashed;
          batches.push(r.batch);
        } else {
          const r = await api.post<{ moved: number; batch: string }>("/api/sorter/file", { ids, category: cat });
          moved += r.moved;
          batches.push(r.batch);
        }
        done.push(...ids);
      }
    } catch (e) {
      toast.error(t("photos.review.apply_failed", "Some photos could not be moved: {error}. Their labels are kept.", { error: (e as Error).message }));
    }
    // applied labels go; the queue reloads without the moved photos
    setLabels((l) => Object.fromEntries(Object.entries(l).filter(([id]) => !done.includes(Number(id)))));
    setHist([]);
    setTab("label");
    setApplying(false);
    changed();
    setApplied({ text: tr().list([moved ? t("photos.review.n_filed", "{count} filed", { count: num.format(moved) }) : "", trashed ? t("photos.review.n_trashed", "{count} in the trash", { count: num.format(trashed) }) : ""].filter(Boolean)) || t("photos.review.nothing_moved", "Nothing moved"), batches });
    setAt(0);
    await load(true);
  };

  const undoApplied = async (inDeck = true) => {
    if (!applied) return;
    const { batches } = applied;
    setApplied(null);
    for (const b of [...batches].reverse()) await api.post("/api/ops/undo", { batch: b }).catch(() => {});
    changed();
    if (inDeck) await load(true);
    toast(t("photos.review.back_in", "Back in To review"));
  };

  const close = () => {
    if (applied) {
      const a = applied;
      toast(a.text, { action: { label: t("photos.common.undo", "Undo"), onClick: () => { setApplied(a); void (async () => { for (const b of [...a.batches].reverse()) await api.post("/api/ops/undo", { batch: b }).catch(() => {}); changed(); toast(t("photos.review.back_in", "Back in To review")); })(); } }, duration: 10000 });
    }
    if (labelled.length) toast(t("photos.review.kept", "{count, plural, one {# label is kept for later: apply it from the review} other {# labels are kept for later: apply them from the review}}", { count: labelled.length }));
    onClose();
  };

  const preview = () => {
    if (!item) return;
    const id = item.id;
    close();
    onPreview(id);
  };

  // keyboard: 1–5 label, Enter takes the suggestion, Delete labels for the trash, Space or → skips,
  // ← goes back, Z takes back the last label, H shows the history, P opens the normal preview
  useEffect(() => {
    if (!open) return;
    const on = (e: KeyboardEvent) => {
      if (document.querySelector(".confirm") || e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
      if ((e.target as HTMLElement).closest("select, input")) return;
      const n = Number(e.key);
      if (n >= 1 && n <= CHOICES.length && item) label(CHOICES[n - 1].key);
      else if (e.key === "Enter" && item) label(item.suggest);
      else if ((e.key === "Delete" || e.key === "Backspace") && item) label("trash");
      else if (e.key === " " || e.key === (tr().dir === "rtl" ? "ArrowLeft" : "ArrowRight")) skip();
      else if (e.key === (tr().dir === "rtl" ? "ArrowRight" : "ArrowLeft")) back();
      else if (e.key.toLowerCase() === "z") undo();
      else if (e.key.toLowerCase() === "h") setTab((cur) => (cur === "history" ? "label" : "history"));
      else if (e.key.toLowerCase() === "p") preview();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  });

  const mine = item ? labels[item.id] : undefined;
  const atEnd = items && items.length > 0 && at >= items.length;

  return (
    <Dialog.Root open={open} onOpenChange={(o) => !o && close()}>
      <Dialog.Portal>
        <Dialog.Content className="review-deck" aria-describedby={undefined} tabIndex={-1}
          onOpenAutoFocus={(e) => { e.preventDefault(); (e.currentTarget as HTMLElement | null)?.focus(); }}>
          <header className="rv-top">
            <div className="rv-heading">
              <Dialog.Title className="rv-title">{t("photos.review.title", "Needs your eye")}</Dialog.Title>
              {items && items.length > 0 && <span className="rv-count figures">{t("photos.review.progress", "{done} of {total} labelled", { done: num.format(labelled.length), total: num.format(items.length) })}</span>}
            </div>
            {items && items.length > 0 && (
              <span className="rv-bar" role="progressbar" aria-valuemin={0} aria-valuemax={items.length} aria-valuenow={labelled.length}>
                <span style={{ width: `${(labelled.length / items.length) * 100}%` }} />
              </span>
            )}
            <button type="button" className="icon-btn rv-close" onClick={close} aria-label={t("photos.review.close", "Close the review")} title={t("photos.review.close_title", "Close (Esc); labels are kept")}><X size={20} /></button>
          </header>

          {!items && (
            <div className="rv-body">
              <div className="rv-left"><span className="rv-stage skeleton" /></div>
              <aside className="rv-panel"><span className="skeleton rv-skel-card" /><span className="skeleton rv-skel-list" /></aside>
            </div>
          )}
          {items && items.length === 0 && (
            <div className="rv-empty"><Check size={34} /><p>{t("photos.review.empty", "Nothing waits in To review. The sorter was sure about everything.")}</p><button className="btn primary" onClick={close}>{t("photos.review.to_desk", "Back to the Desk")}</button></div>
          )}

          {items && items.length > 0 && (
            <div className="rv-body">
              <section className="rv-left">
                {atEnd || !item ? (
                  <div className="rv-stage rv-end-card">
                    <Check size={34} />
                    <p>{labelled.length ? t("photos.review.end_labelled", "You have labelled {done} of {total}. Check them in the History, then apply.", { done: num.format(labelled.length), total: num.format(items.length) }) : t("photos.review.end", "You reached the end of To review.")}</p>
                    <button className="btn ghost" onClick={() => { setAt(0); setDir("back"); }}>{t("photos.review.first", "Back to the first photo")}</button>
                  </div>
                ) : (
                  <figure className={`rv-stage rv-${dir}`} key={item.id}>
                    {item.kind === "video" ? <Clip item={item} /> : item.key ? <Still k={item.key} alt={item.name} /> : <span className="rv-noimg">{t("photos.review.no_preview", "No preview yet")}</span>}
                    {mine && <span className={`rv-stamp c-${mine.cat}`}>{t("photos.review.stamp", "Labelled: {label}", { label: labelName(mine.cat) })}</span>}
                  </figure>
                )}
                {item && !atEnd && (
                  <div className="rv-meta">
                    <span className="rv-pos figures">{num.format(at + 1)}</span>
                    <span className="rv-name">
                      <strong dir="auto">{item.name}</strong>
                      <span className="figures">{item.kind === "video" ? (item.duration_ms ? t("photos.review.meta_video_len", "{date} · video, {length}", { date: dateline(item.taken_at), length: duration(item.duration_ms / 1000) }) : t("photos.review.meta_video", "{date} · video", { date: dateline(item.taken_at) })) : t("photos.review.meta_size", "{date} · {width} × {height}", { date: dateline(item.taken_at), width: num.format(item.w), height: num.format(item.h) })}</span>
                    </span>
                    <button type="button" className="btn ghost rv-open" onClick={preview} title={t("photos.review.preview_title", "Open in the normal preview (P)")}><Eye size={18} /> {t("photos.review.preview", "Open preview")}</button>
                  </div>
                )}
              </section>

              <aside className="rv-panel">
                <div className="seg rv-tabs" role="tablist" aria-label={t("photos.review.tabs", "Review")}>
                  <button role="tab" aria-selected={tab === "label"} onClick={() => setTab("label")}>{t("photos.review.tab_label", "Label")}</button>
                  <button role="tab" aria-selected={tab === "history"} onClick={() => setTab("history")} title={t("photos.review.history_title", "History (H)")}>
                    <ListBullets size={16} /> {t("photos.review.tab_history", "History")} {labelled.length > 0 && <span className="rv-badge figures">{num.format(labelled.length)}</span>}
                  </button>
                </div>

                {/* only the middle scrolls: the tabs above and the actions and Apply below stay put */}
                <div className="rv-scroll">
                {tab === "label" && item && !atEnd && (
                  <>
                    <section className="rv-card rv-sees">
                      <h3>{t("photos.review.sees", "What the model sees")}</h3>
                      {item.scores ? (
                        <ul>
                          {item.scores.map((s, i) => ({ s, i })).sort((a, b) => b.s - a.s).map(({ s, i }) => (
                            <li key={i} className={`c-${SCORE_CATS[i]}`}>
                              <span>{scoreLabels()[i]}</span>
                              <span className="rv-meter"><span style={{ width: `${Math.max(2, s * 100)}%` }} /></span>
                              <span className="figures">{Math.round(s * 100)}%</span>
                            </li>
                          ))}
                        </ul>
                      ) : (
                        <p className="rv-why">{warming ? t("photos.review.warming", "The model is waking up; its view appears in a few seconds.") : t("photos.review.not_analysed", "Not analysed yet.")}</p>
                      )}
                      <p className="rv-why">{item.make ? `${t("photos.review.camera_make", "Camera: {make}.", { make: item.make })} ` : ""}{item.why.replace(/^no camera info/, "No camera info").replace(/; not analysed yet$/, "")}.</p>
                    </section>

                    <section className="rv-choices" aria-label={t("photos.review.label_as", "Label as")}>
                      {CHOICES.map((c, i) => {
                        const sug = c.key === item.suggest && (!!item.scores || !!item.make);
                        const on = mine?.cat === c.key;
                        return (
                          <button key={c.key} type="button" className={`rv-choice c-${c.key}${sug ? " suggested" : ""}${on ? " on" : ""}`} onClick={() => label(c.key)} aria-pressed={on}>
                            <kbd>{i + 1}</kbd>
                            <span className="rv-choice-text">
                              <strong><span className="rv-dot" aria-hidden />{labelName(c.key)}</strong>
                              <small dir="auto">{destOf(c.key, c.folder, item.taken_at)}</small>
                            </span>
                            {on ? <span className="rv-sug">{t("photos.review.labelled", "Labelled")}</span> : sug && <span className="rv-sug">{t("photos.review.suggested", "Suggested")}</span>}
                          </button>
                        );
                      })}
                    </section>
                  </>
                )}

                {tab === "history" && (
                  <section className="rv-card rv-history" aria-label={t("photos.review.history", "Labelled photos")}>
                    {labelled.length === 0 ? (
                      <p className="rv-why">{t("photos.review.history_empty", "No labels yet. Each label you give appears here, newest first, to change before applying.")}</p>
                    ) : (
                      <ol>
                        {labelled.map((x) => (
                          <li key={x.id} className={`c-${labels[x.id].cat}`}>
                            <button type="button" className="rv-h-img" onClick={() => jump(x.id)} title={t("photos.review.show", "Show this photo")} aria-label={t("photos.review.show_named", "Show {name}", { name: x.name })}>
                              {x.key ? <img src={thumbUrl(x.key, "s")} alt="" loading="lazy" /> : <span />}
                            </button>
                            <button type="button" className="rv-h-name" onClick={() => jump(x.id)} dir="auto" title={x.name}>{x.name}</button>
                            <label className="rv-h-pick">
                              <span className="rv-dot" aria-hidden />
                              <select value={labels[x.id].cat} aria-label={t("photos.review.label_for", "Label for {name}", { name: x.name })}
                                onChange={(e) => { const v = e.target.value; setLabels((l) => ({ ...l, [x.id]: { ...l[x.id], cat: v } })); }}>
                                {CHOICES.map((c) => <option key={c.key} value={c.key}>{labelName(c.key)}</option>)}
                                <option value="trash">{labelName("trash")}</option>
                              </select>
                            </label>
                            <button type="button" className="icon-btn rv-h-clear" onClick={() => unlabel(x.id)} aria-label={t("photos.review.remove_named", "Remove the label of {name}", { name: x.name })} title={t("photos.review.remove", "Remove the label")}><X size={16} /></button>
                          </li>
                        ))}
                      </ol>
                    )}
                  </section>
                )}
                </div>

                <div className="rv-foot">
                {item && !atEnd && (
                  <div className="rv-actions">
                      <button type="button" className="btn ghost" onClick={back} disabled={!hist.length} title={t("photos.review.previous_title", "Previous ({key})", { key: tr().dir === "rtl" ? "→" : "←" })} aria-label={t("photos.common.previous", "Previous")}><ArrowLeft size={18} style={flip()} /></button>
                      <button type="button" className="btn ghost" onClick={skip} title={t("photos.review.skip_title", "Next without a label (Space)")}>{t("photos.review.skip", "Skip")} <ArrowRight size={16} style={flip()} /></button>
                      <button type="button" className={`btn ghost danger${mine?.cat === "trash" ? " on" : ""}`} onClick={() => label("trash")} title={t("photos.review.trash_title", "Label for the trash (Delete)")}><Trash size={18} /> {labelName("trash")}</button>
                      <button type="button" className="btn ghost" onClick={undo} title={t("photos.review.take_back_title", "Take back the last label (Z)")} aria-label={t("photos.review.take_back", "Take back the last label")} disabled={!labelled.length}><ArrowCounterClockwise size={18} /></button>
                  </div>
                )}
                <div className="rv-apply">
                  {applied && (
                    <div className="rv-applied" role="status">
                      <Check size={18} /> <span>{applied.text}</span>
                      <button type="button" className="btn ghost" onClick={() => undoApplied()}>{t("photos.common.undo", "Undo")}</button>
                    </div>
                  )}
                  <button type="button" className="btn primary rv-apply-btn" onClick={apply} disabled={!labelled.length || applying}>
                    {applying ? t("photos.review.applying", "Applying…") : labelled.length ? t("photos.review.apply_n", "{count, plural, one {Apply # label} other {Apply # labels}}", { count: labelled.length }) : t("photos.review.apply_labels", "Apply labels")}
                  </button>
                  {labelled.length > 0 && <span className="rv-apply-note">{t("photos.review.apply_note", "Nothing moves until you apply. Labels are kept on this device.")}</span>}
                </div>
                <p className="rv-keys" aria-hidden>
                  <span><kbd>1</kbd>–<kbd>5</kbd> {t("photos.review.key_label", "label")}</span>
                  <span><kbd>↵</kbd> {t("photos.review.key_suggestion", "suggestion")}</span>
                  <span><kbd>Del</kbd> {t("photos.review.key_trash", "trash")}</span>
                  <span><kbd>Space</kbd> {t("photos.review.key_skip", "skip")}</span>
                  <span><kbd>Z</kbd> {t("photos.review.key_take_back", "take back")}</span>
                  <span><kbd>H</kbd> {t("photos.review.key_history", "history")}</span>
                </p>
                </div>
              </aside>
            </div>
          )}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

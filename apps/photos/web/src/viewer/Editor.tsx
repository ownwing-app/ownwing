// The editor: Apple Photos' model (Adjust, Filters, Crop; round tools with their amount drawn as a
// ring; a ruler you drag under a fixed pointer; press and hold the photo to see the original) in the
// app's own calm console. Opening it asks the NAS once for the photo (upright, unedited); from then
// on everything is drawn here, on the GPU (glPreview.ts), with a port of the NAS's own renderer
// (editMath.ts, checked against packages/contracts/photos/edit-golden.json), so the preview is what Save writes.
// Nothing goes to the NAS while editing: Save sends the edit once, Cancel sends nothing; Save writes
// the edit into the file and keeps the original, Revert puts the original back.
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { toast } from "sonner";
import { ArrowUUpLeft, ArrowUUpRight, ArrowsCounterClockwise, FlipHorizontal, X, RotateLeft } from "../icons";
import { Glyph, type GlyphName } from "./glyphs";
import { api, SAME_APP, type Asset } from "../api";
import { changed } from "../actions";
import { ask } from "../confirm";
import { t, tr } from "../i18n";
import { autoLevels, cropRect, geometry, lumaHistogram, NO_LEVELS, shadeImage, shadeOf, view, type Geometry, type Levels, type Rect } from "./editMath";
import { createPreview, drawGeometry, type Preview, type Source } from "./glPreview";

type Num = "exposure" | "brilliance" | "highlights" | "shadows" | "contrast" | "brightness" | "blacks" | "saturation" | "vibrance" | "warmth" | "tint" | "vignette";
type Edit = Record<Num, number> & {
  crop: [number, number, number, number] | null;
  turns: number;
  straighten: number;
  flip: boolean;
  auto: boolean;
  filter: string | null;
  filter_amount: number;
};
const EMPTY: Edit = {
  crop: null, turns: 0, straighten: 0, flip: false, auto: false, filter: null, filter_amount: 1,
  exposure: 0, brilliance: 0, highlights: 0, shadows: 0, contrast: 0, brightness: 0, blacks: 0, saturation: 0, vibrance: 0, warmth: 0, tint: 0, vignette: 0,
};
type ToolKey = Num | "auto";
const tools = (): { k: ToolKey; label: string }[] => [
  { k: "auto", label: t("photos.editor.tool_auto", "Auto") },
  { k: "exposure", label: t("photos.editor.tool_exposure", "Exposure") },
  { k: "brilliance", label: t("photos.editor.tool_brilliance", "Brilliance") },
  { k: "highlights", label: t("photos.editor.tool_highlights", "Highlights") },
  { k: "shadows", label: t("photos.editor.tool_shadows", "Shadows") },
  { k: "contrast", label: t("photos.editor.tool_contrast", "Contrast") },
  { k: "brightness", label: t("photos.editor.tool_brightness", "Brightness") },
  { k: "blacks", label: t("photos.editor.tool_blacks", "Black point") },
  { k: "saturation", label: t("photos.editor.tool_saturation", "Saturation") },
  { k: "vibrance", label: t("photos.editor.tool_vibrance", "Vibrance") },
  { k: "warmth", label: t("photos.editor.tool_warmth", "Warmth") },
  { k: "tint", label: t("photos.editor.tool_tint", "Tint") },
  { k: "vignette", label: t("photos.editor.tool_vignette", "Vignette") },
];
const filters = (): { id: string | null; label: string }[] => [
  { id: null, label: t("photos.editor.filter_original", "Original") },
  { id: "vivid", label: t("photos.editor.filter_vivid", "Vivid") },
  { id: "vivid-warm", label: t("photos.editor.filter_vivid_warm", "Vivid warm") },
  { id: "vivid-cool", label: t("photos.editor.filter_vivid_cool", "Vivid cool") },
  { id: "dramatic", label: t("photos.editor.filter_dramatic", "Dramatic") },
  { id: "dramatic-warm", label: t("photos.editor.filter_dramatic_warm", "Dramatic warm") },
  { id: "dramatic-cool", label: t("photos.editor.filter_dramatic_cool", "Dramatic cool") },
  { id: "mono", label: t("photos.editor.filter_mono", "Mono") },
  { id: "silvertone", label: t("photos.editor.filter_silvertone", "Silvertone") },
  { id: "noir", label: t("photos.editor.filter_noir", "Noir") },
];
const aspects = (): { label: string; r: number | null }[] => [
  { label: t("photos.editor.aspect_free", "Free"), r: null }, { label: t("photos.editor.aspect_original", "Original"), r: -1 }, { label: t("photos.editor.aspect_square", "Square"), r: 1 }, { label: "4:5", r: 4 / 5 }, { label: "3:4", r: 3 / 4 },
  { label: "2:3", r: 2 / 3 }, { label: "9:16", r: 9 / 16 },
];
type Mode = "adjust" | "filters" | "crop";
const modes = (): { m: Mode; label: string }[] => [
  { m: "adjust", label: t("photos.editor.mode_adjust", "Adjust") },
  { m: "filters", label: t("photos.editor.mode_filters", "Filters") },
  { m: "crop", label: t("photos.editor.mode_crop", "Crop") },
];

const same = (a: Edit, b: Edit) => JSON.stringify(a) === JSON.stringify(b);
const isEmpty = (e: Edit) => same({ ...e, filter_amount: 1 }, EMPTY);

/** The photo to edit: the NAS's upright, unedited preview, and a small copy for the filter strip. */
type Base = { full: Source; small: Source };

async function loadBase(id: number): Promise<Base> {
  // an empty edit: the NAS answers the upright, unedited preview (from the kept original if edited before)
  const r = await fetch(`/api/asset/${id}/edit/preview`, { method: "POST", headers: { ...SAME_APP, "content-type": "application/json" }, body: "{}" });
  if (!r.ok) throw new Error((await r.text()) || r.statusText);
  const full = await createImageBitmap(await r.blob());
  const k = Math.min(1, 512 / Math.max(full.width, full.height));
  const small = await createImageBitmap(full, { resizeWidth: Math.max(1, Math.round(full.width * k)), resizeHeight: Math.max(1, Math.round(full.height * k)), resizeQuality: "high" });
  return { full: { image: full, w: full.width, h: full.height }, small: { image: small, w: small.width, h: small.height } };
}

/**
 * Auto's levels, from the photos histogram of the cropped photo. Point samples (no smoothing) of about
 * a million pixels keep the 0.4 % / 99.6 % points where the full-size histogram has them; an averaged
 * small copy would pull them in.
 */
function levelsOf(base: Base, geo: Geometry, crop: Rect): Levels {
  const v = view(geo, crop, crop, Math.min(1024, Math.max(crop[2] * geo.w, crop[3] * geo.h)));
  const ctx = drawGeometry(new OffscreenCanvas(1, 1), base.full, v, false);
  return autoLevels(lumaHistogram(ctx.getImageData(0, 0, v.outW, v.outH).data, 4));
}

export function Editor({ asset, onClose }: { asset: Asset; onClose(): void }) {
  const [e, setE] = useState<Edit>(EMPTY);
  const [hist, setHist] = useState<{ stack: Edit[]; i: number }>({ stack: [EMPTY], i: 0 });
  const [mode, setMode] = useState<Mode>("adjust");
  const [tool, setTool] = useState<ToolKey>("exposure");
  const [muted, setMuted] = useState<Set<Num>>(new Set());
  const [base, setBase] = useState<Base | null>(null);
  const [comparing, setComparing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [aspect, setAspect] = useState<number | null>(null);
  const [portrait, setPortrait] = useState(true);
  const img = useRef<HTMLCanvasElement>(null);
  const preview = useRef<{ canvas: HTMLCanvasElement; p: Preview } | null>(null);

  // the one request: the photo itself; everything after is drawn here
  useEffect(() => {
    let alive = true;
    let got: Base | null = null;
    loadBase(asset.id).then((b) => {
      got = b;
      if (alive) setBase(b);
      else [b.full.image, b.small.image].forEach((i) => (i as ImageBitmap).close());
    }).catch((err) => alive && toast.error(t("photos.editor.open_failed", "Couldn''t open the photo for editing: {message}", { message: (err as Error).message })));
    return () => {
      alive = false;
      if (got) [got.full.image, got.small.image].forEach((i) => (i as ImageBitmap).close());
      preview.current?.p.dispose();
      preview.current = null;
    };
  }, [asset.id]);

  // the saved edit (if any) is where editing starts
  useEffect(() => {
    api.get<{ edit: Partial<Edit> | null }>(`/api/asset/${asset.id}/edit`).then((r) => {
      if (!r.edit) return;
      const start = { ...EMPTY, ...r.edit } as Edit;
      setE(start);
      setHist({ stack: [start], i: 0 });
    }).catch(() => {});
  }, [asset.id]);

  // muted tools (tap the active tool to compare it) render as zero but keep their amount
  const effective = useMemo<Edit>(() => {
    const o = { ...e };
    muted.forEach((k) => (o[k] = 0));
    return o;
  }, [e, muted]);

  // geometry (turns, flip, straighten) and the crop, as the NAS applies them
  const geo = useMemo(() => base && geometry(base.full.w, base.full.h, { turns: e.turns, flip: e.flip, straighten: e.straighten }), [base, e.turns, e.flip, e.straighten]);
  const cropKey = JSON.stringify(cropRect(e.crop));
  // auto levels come from the cropped photo, like the NAS's
  const levels = useMemo<Levels>(() => (base && geo && e.auto ? levelsOf(base, geo, JSON.parse(cropKey) as Rect) : NO_LEVELS), [base, geo, cropKey, e.auto]);
  const shade = useMemo(() => shadeOf(effective, levels), [effective, levels]);

  // draw: the cropped photo, the whole straightened one while cropping (the frame shows the crop),
  // the untouched photo while comparing; one frame per change
  useEffect(() => {
    const canvas = img.current;
    if (!base || !geo || !canvas) return;
    const raf = requestAnimationFrame(() => {
      if (preview.current?.canvas !== canvas) {
        preview.current?.p.dispose();
        preview.current = { canvas, p: createPreview(canvas) };
      }
      const p = preview.current.p;
      const crop = JSON.parse(cropKey) as Rect;
      const whole: Rect = [0, 0, 1, 1];
      const g = comparing ? geometry(base.full.w, base.full.h, { turns: 0, flip: false, straighten: 0 }) : geo;
      const region = comparing || mode === "crop" ? whole : crop;
      const long = Math.max(region[2] * g.w, region[3] * g.h);
      // the GPU keeps the photo's pixels (small crops drawn up to a sharp size); the CPU works smaller
      const edge = p.kind === "webgl2" ? Math.min(2560, Math.max(long, 1600)) : Math.min(long, 1280);
      p.draw(base.full, view(g, region, comparing ? whole : crop, edge), comparing ? shadeOf({}, NO_LEVELS) : shade);
    });
    return () => cancelAnimationFrame(raf);
  }, [base, geo, cropKey, shade, mode, comparing]);

  const commit = useCallback((next: Edit) => {
    setHist((h) => (same(h.stack[h.i], next) ? h : { stack: [...h.stack.slice(0, h.i + 1), next].slice(-80), i: Math.min(h.i + 1, 79) }));
  }, []);
  const change = (patch: Partial<Edit>, done = true) => {
    setE((cur) => {
      const next = { ...cur, ...patch };
      if (done) commit(next);
      return next;
    });
  };
  const undo = () => setHist((h) => {
    if (h.i === 0) return h;
    setE(h.stack[h.i - 1]);
    return { ...h, i: h.i - 1 };
  });
  const redo = () => setHist((h) => {
    if (h.i >= h.stack.length - 1) return h;
    setE(h.stack[h.i + 1]);
    return { ...h, i: h.i + 1 };
  });

  // keyboard: ⌘Z / ⇧⌘Z, Escape cancels
  useEffect(() => {
    const on = (ev: KeyboardEvent) => {
      // a confirmation open on top owns the keys (Enter, Esc)
      if (document.querySelector(".confirm")) return;
      if ((ev.target as HTMLElement).closest("input,textarea")) return;
      if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "z") {
        ev.preventDefault();
        ev.stopPropagation();
        if (ev.shiftKey) redo();
        else undo();
      } else if (ev.key === "Escape") {
        ev.stopPropagation();
        // same path as the Cancel button, which asks first when there are unsaved changes
        (document.querySelector(".ed-cancel") as HTMLElement | null)?.click();
      }
      ev.stopPropagation();
    };
    window.addEventListener("keydown", on, true);
    return () => window.removeEventListener("keydown", on, true);
  }, [onClose]);

  // press and hold the photo to see the original
  const holdTimer = useRef(0);
  const startCompare = () => {
    if (mode === "crop") return;
    holdTimer.current = window.setTimeout(() => setComparing(true), 180);
  };
  const endCompare = () => {
    clearTimeout(holdTimer.current);
    setComparing(false);
  };

  // crop: drag the inside to move, corners and edges to resize (normalised to the shown image)
  const drag = (h: "move" | "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se") => (ev: React.PointerEvent) => {
    ev.preventDefault();
    ev.stopPropagation();
    const box = img.current!.getBoundingClientRect();
    const start = { x: ev.clientX, y: ev.clientY };
    const c0 = e.crop ?? [0, 0, 1, 1];
    const imgAr = box.width / box.height;
    const ar = aspect === null ? null : aspect === -1 ? imgAr : aspect;
    let last: [number, number, number, number] = c0;
    const move = (m: PointerEvent) => {
      const dx = (m.clientX - start.x) / box.width, dy = (m.clientY - start.y) / box.height;
      let [x, y, w, hh] = c0;
      if (h === "move") {
        x = Math.min(1 - w, Math.max(0, x + dx));
        y = Math.min(1 - hh, Math.max(0, y + dy));
      } else {
        if (h.includes("w")) { x = Math.min(c0[0] + c0[2] - 0.06, Math.max(0, c0[0] + dx)); w = c0[0] + c0[2] - x; }
        if (h.includes("e")) w = Math.min(1 - x, Math.max(0.06, c0[2] + dx));
        if (h.includes("n")) { y = Math.min(c0[1] + c0[3] - 0.06, Math.max(0, c0[1] + dy)); hh = c0[1] + c0[3] - y; }
        if (h.includes("s")) hh = Math.min(1 - y, Math.max(0.06, c0[3] + dy));
        if (ar) {
          // keep the chosen shape (in pixels): the dragged side leads
          if (h === "n" || h === "s") w = Math.min((hh * ar) / imgAr, 1 - x);
          hh = Math.min((w * imgAr) / ar, h.includes("n") ? c0[1] + c0[3] : 1 - y);
          w = (hh * ar) / imgAr;
          if (h.includes("n")) y = c0[1] + c0[3] - hh;
          if (h.includes("w")) x = c0[0] + c0[2] - w;
        }
      }
      last = [x, y, w, hh];
      setE((cur) => ({ ...cur, crop: last }));
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      commit({ ...e, crop: last });
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const pickAspect = (r: number | null, flipShape = portrait) => {
    setAspect(r);
    if (r === null || !img.current) return;
    const box = img.current.getBoundingClientRect();
    const imgAr = box.width / box.height;
    let target = r === -1 ? imgAr : r;
    if (r !== -1 && r !== 1 && !flipShape) target = 1 / target;
    // the largest centred frame of that shape
    let w = 1, h = imgAr / target;
    if (h > 1) { h = 1; w = target / imgAr; }
    change({ crop: [(1 - w) / 2, (1 - h) / 2, w, h] });
  };

  const save = async () => {
    setBusy(true);
    try {
      const r = await api.post<{ path: string }>(`/api/asset/${asset.id}/edit`, effective);
      changed();
      toast(r.path.toLowerCase().endsWith(".jpg") && asset.files[0]?.path.toLowerCase().endsWith(".dng")
        ? t("photos.editor.saved_beside_raw", "Saved as {name} beside the RAW file", { name: r.path.split("/").pop() ?? "" })
        : t("photos.editor.saved", "Saved into the file. The original is kept; Revert brings it back."));
      onClose();
    } catch (err) {
      toast.error((err as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const revert = async () => {
    const ok = await ask({
      title: t("photos.editor.revert_title", "Revert to the original?"),
      body: <p>{t("photos.editor.revert_body", "Every edit saved into this photo is removed and the untouched original Photos kept goes back in its place, under the same name and folder.")}</p>,
      action: t("photos.editor.revert", "Revert"),
      danger: true,
    });
    if (!ok) return;
    setBusy(true);
    try {
      await api.post(`/api/asset/${asset.id}/revert`);
      changed();
      toast(t("photos.editor.reverted", "Back to the original"));
      onClose();
    } catch (err) {
      toast.error((err as Error).message);
    } finally {
      setBusy(false);
    }
  };

  // leaving with unsaved changes asks first
  const dirtyNow = !same(e, hist.stack[0]) || muted.size > 0;
  const leave = async () => {
    if (dirtyNow && !(await ask({ title: t("photos.editor.discard_title", "Discard your changes?"), body: <p>{t("photos.editor.discard_body", "The edits you made since opening the editor are dropped. The photo stays exactly as it is.")}</p>, action: t("photos.editor.discard", "Discard"), danger: true }))) return;
    onClose();
  };


  const shown = !!base && !!geo;
  const imgAr = geo ? geo.w / geo.h : 0.75;
  const c = e.crop;
  const dirty = dirtyNow;

  return (
    <div className="editor" role="dialog" aria-label={t("photos.editor.dialog", "Edit photo")}>
      <header className="ed-top">
        <button className="round pressable ed-cancel" onClick={leave} aria-label={t("photos.common.cancel", "Cancel")} title={t("photos.editor.cancel_hint", "Cancel (Esc)")}><X size={20} /></button>
        <div className="ed-history">
          <button className="icon-btn" onClick={undo} disabled={hist.i === 0} aria-label={t("photos.common.undo", "Undo")} title={t("photos.editor.undo_hint", "Undo (⌘Z)")}><ArrowUUpLeft size={19} /></button>
          <button className="icon-btn" onClick={redo} disabled={hist.i >= hist.stack.length - 1} aria-label={t("photos.editor.redo", "Redo")} title={t("photos.editor.redo_hint", "Redo (⇧⌘Z)")}><ArrowUUpRight size={19} /></button>
          <button className="icon-btn" onClick={() => { change({ ...EMPTY }); setMuted(new Set()); setAspect(null); }} disabled={isEmpty(e)} aria-label={t("photos.editor.reset_all", "Reset all")} title={t("photos.editor.reset_all", "Reset all")}><ArrowsCounterClockwise size={19} /></button>
        </div>
        <div className="ed-actions">
          {asset.edited && <button className="btn" disabled={busy} onClick={revert}>{t("photos.editor.revert", "Revert")}</button>}
          <button className="btn primary" disabled={busy || !dirty} onClick={save}>{busy ? t("photos.editor.saving", "Saving…") : t("photos.common.save", "Save")}</button>
        </div>
      </header>

      <div className="ed-stage" onPointerDown={startCompare} onPointerUp={endCompare} onPointerLeave={endCompare} onPointerCancel={endCompare}>
        <div className={`ed-pic${mode === "crop" ? " cropping" : ""}`}>
          {shown && <canvas ref={img} role="img" aria-label={comparing ? t("photos.editor.original_photo", "The original photo") : t("photos.editor.edited_photo", "The edited photo")} />}
          {!shown && <div className="ed-wait skeleton" aria-busy="true" />}
          {mode === "crop" && shown && (
            <div className="ed-crop" style={{ left: `${(c?.[0] ?? 0) * 100}%`, top: `${(c?.[1] ?? 0) * 100}%`, width: `${(c?.[2] ?? 1) * 100}%`, height: `${(c?.[3] ?? 1) * 100}%` }}
              onPointerDown={drag("move")}>
              <span className="ed-thirds" aria-hidden />
              {(["n", "s", "e", "w"] as const).map((k) => <span key={k} className={`ed-edge ${k}`} onPointerDown={drag(k)} />)}
              {(["nw", "ne", "sw", "se"] as const).map((k) => <span key={k} className={`ed-h ${k}`} onPointerDown={drag(k)} />)}
            </div>
          )}
        </div>
        {comparing && <span className="ed-badge">{t("photos.editor.original", "Original")}</span>}
      </div>

      <div className="ed-panel">
        {mode === "adjust" && (
          <>
            {tool === "auto" ? (
              <p className="ed-note">{e.auto ? t("photos.editor.auto_on", "Auto sets the black and white points and the mid-tones from this photo. Tap Auto again to turn it off.") : t("photos.editor.auto_off", "Tap Auto to let Photos balance the light for you.")}</p>
            ) : (
              <Ruler key={tool} label={tools().find((x) => x.k === tool)!.label} value={Math.round(e[tool as Num] * 100)} min={-100} max={100}
                onChange={(v) => { setMuted((m) => (m.has(tool as Num) ? new Set([...m].filter((x) => x !== tool)) : m)); change({ [tool]: v / 100 } as Partial<Edit>, false); }}
                onCommit={() => setE((cur) => { commit(cur); return cur; })} />
            )}
            <div className="ed-tools" role="toolbar" aria-label={t("photos.editor.adjustments", "Adjustments")}>
              {tools().map((tl) => {
                const v = tl.k === "auto" ? (e.auto ? 100 : 0) : Math.round(e[tl.k] * 100);
                const off = tl.k !== "auto" && muted.has(tl.k);
                return (
                  <ToolDial key={tl.k} label={tl.label} glyph={tl.k} value={off ? 0 : v} active={tool === tl.k} muted={off}
                    onClick={() => {
                      if (tl.k === "auto") {
                        setTool("auto");
                        change({ auto: !e.auto });
                        return;
                      }
                      if (tool === tl.k && e[tl.k] !== 0) {
                        // tap the active tool to see the photo without it (Apple's quick compare)
                        const k = tl.k;
                        setMuted((m) => {
                          const n = new Set(m);
                          if (n.has(k)) n.delete(k);
                          else n.add(k);
                          return n;
                        });
                      } else setTool(tl.k);
                    }} />
                );
              })}
            </div>
          </>
        )}
        {mode === "filters" && (
          <>
            {e.filter ? (
              <Ruler key="filter" label={filters().find((f) => f.id === e.filter)?.label ?? t("photos.editor.filter", "Filter")} value={Math.round(e.filter_amount * 100)} min={0} max={100}
                onChange={(v) => change({ filter_amount: v / 100 }, false)} onCommit={() => setE((cur) => { commit(cur); return cur; })} />
            ) : (
              <p className="ed-note">{t("photos.editor.pick_look", "Pick a look; your adjustments stay on top of it.")}</p>
            )}
            <FilterStrip photo={base} geo={geo} crop={cropKey} levels={levels} base={effective} value={e.filter} onPick={(f) => change({ filter: f, filter_amount: f === e.filter ? e.filter_amount : 1 })} />
          </>
        )}
        {mode === "crop" && (
          <>
            <Ruler key="straighten" label={t("photos.editor.straighten", "Straighten")} value={Math.round(e.straighten * 10)} min={-450} max={450} perUnit={0.5} major={50} minor={10}
              format={(v) => `${v < 0 ? "−" : ""}${tr().number(Math.abs(v) / 10, { minimumFractionDigits: 1, maximumFractionDigits: 1 })}°`}
              onChange={(v) => change({ straighten: v / 10 }, false)} onCommit={() => setE((cur) => { commit(cur); return cur; })} />
            <div className="ed-shapes" role="radiogroup" aria-label={t("photos.editor.shape", "Shape")}>
              {aspects().map((a) => {
                // the shape as it will crop: the ratio drawn to scale, its numbers under it
                const r = a.r === null ? 1.25 : a.r === -1 ? imgAr : a.r === 1 ? 1 : portrait ? a.r : 1 / a.r;
                const box = 28;
                const w = r >= 1 ? box : Math.round(box * r);
                const h = r >= 1 ? Math.round(box / r) : box;
                const text = a.r === null ? t("photos.editor.shape_free", "Free") : a.r === -1 ? t("photos.editor.shape_orig", "Orig" /* short for Original, on a small shape button */) : a.r === 1 ? "1:1" : portrait ? a.label : a.label.split(":").reverse().join(":");
                return (
                  <button key={a.label} type="button" role="radio" aria-checked={aspect === a.r} aria-label={a.r === null ? t("photos.editor.shape_free", "Free") : a.r === -1 ? t("photos.editor.shape_original", "Original shape") : text}
                    className={`ed-shape${aspect === a.r ? " on" : ""}`} onClick={() => pickAspect(a.r)}>
                    <span className={a.r === null ? "ed-shape-box free" : "ed-shape-box"} style={{ width: w, height: h }} />
                    <span>{text}</span>
                  </button>
                );
              })}
            </div>
            <div className="ed-crop-tools">
              <button type="button" className="ed-act" onClick={() => { const p = !portrait; setPortrait(p); if (aspect !== null && aspect !== -1 && aspect !== 1) pickAspect(aspect, p); }}>
                <span className={`shape-glyph${portrait ? "" : " wide"}`} aria-hidden /> {portrait ? t("photos.editor.portrait", "Portrait") : t("photos.editor.landscape", "Landscape")}
              </button>
              <button type="button" className={`ed-act${e.flip ? " on" : ""}`} onClick={() => { change({ flip: !e.flip, crop: c ? [1 - c[0] - c[2], c[1], c[2], c[3]] : null }); }}><FlipHorizontal size={17} /> {t("photos.editor.flip", "Flip")}</button>
              <button type="button" className="ed-act" onClick={() => { change({ turns: (e.turns + 3) % 4, crop: null }); setAspect(null); }}><RotateLeft size={17} /> {t("photos.editor.rotate", "Rotate")}</button>
              <button type="button" className="ed-act" onClick={() => { change({ crop: null, straighten: 0, turns: 0, flip: false }); setAspect(null); }}
                disabled={!c && !e.straighten && !e.turns && !e.flip}><ArrowsCounterClockwise size={17} /> {t("photos.editor.reset", "Reset")}</button>
            </div>
          </>
        )}
        <Modes mode={mode} onMode={setMode} />
      </div>
    </div>
  );
}

function Modes({ mode, onMode }: { mode: Mode; onMode(m: Mode): void }) {
  return (
    <div className="seg ed-modes" role="tablist" aria-label={t("photos.editor.modes", "Edit")}>
      {modes().map(({ m, label }) => (
        <button key={m} role="tab" aria-selected={mode === m} data-active={mode === m} onClick={() => onMode(m)}>
          <Glyph name={m} size={18} /> <span>{label}</span>
        </button>
      ))}
    </div>
  );
}

/** A round tool: its icon, or its amount while it is the one being adjusted; a ring shows how much is applied. */
function ToolDial({ label, glyph, value, active, muted, onClick }: { label: string; glyph: GlyphName; value: number; active: boolean; muted: boolean; onClick(): void }) {
  const r = 26;
  const len = 2 * Math.PI * r;
  const frac = Math.min(1, Math.abs(value) / 100);
  return (
    <button type="button" className={`tool${active ? " active" : ""}${value ? " set" : ""}${muted ? " muted" : ""}`} onClick={onClick} aria-pressed={active} aria-label={muted ? t("photos.editor.dial_off", "{label}, off", { label }) : value ? t("photos.editor.dial_value", "{label}, {value}", { label, value }) : label}>
      <span className="tool-face">
        <svg viewBox="0 0 56 56" aria-hidden>
          <circle cx="28" cy="28" r={r} className="ring-bg" />
          {frac > 0 && <circle cx="28" cy="28" r={r} className="ring" strokeDasharray={`${frac * len} ${len}`} style={{ transform: `rotate(-90deg)${value < 0 ? " scaleY(-1)" : ""}` } as CSSProperties} />}
        </svg>
        {active && value && !muted ? <b className="figures">{value > 0 ? `+${value}` : `−${-value}`}</b> : <Glyph name={glyph} size={20} />}
      </span>
      <span className="tool-label">{label}</span>
    </button>
  );
}

/**
 * The ruler: tick marks slide under a fixed pointer, like Apple's. Drag it, scroll it, or use the
 * arrow keys; it settles on zero as it passes; double-click puts it back to zero.
 */
function Ruler({ label, value, min, max, onChange, onCommit, format, perUnit = 4, major = 25, minor = 5 }: {
  label: string; value: number; min: number; max: number; onChange(v: number): void; onCommit(): void;
  format?: (v: number) => string; perUnit?: number; major?: number; minor?: number;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(0);
  const wheelTimer = useRef(0);
  useEffect(() => {
    const el = host.current!;
    const ro = new ResizeObserver(() => setW(el.clientWidth));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const clamp = (v: number) => Math.min(max, Math.max(min, Math.round(v)));
  const snap = (v: number, prev: number) => {
    // settle on zero when passing through it
    if (min < 0 && ((prev > 0 && v <= 0) || (prev < 0 && v >= 0)) && Math.abs(v) < 6) {
      navigator.vibrate?.(6);
      return 0;
    }
    return v;
  };
  const onDown = (ev: React.PointerEvent) => {
    ev.preventDefault();
    (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
    const x0 = ev.clientX;
    const v0 = value;
    let prev = value;
    let held = false;
    const move = (m: PointerEvent) => {
      const v = clamp(v0 - (m.clientX - x0) / perUnit);
      const s = snap(v, prev);
      if (s === 0 && prev !== 0) held = true;
      if (held && Math.abs(v) < 4) return;
      held = false;
      prev = s;
      onChange(s);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      onCommit();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  const onWheel = (ev: React.WheelEvent) => {
    const d = Math.abs(ev.deltaX) > Math.abs(ev.deltaY) ? ev.deltaX : ev.deltaY;
    onChange(snap(clamp(value + d / perUnit / 2), value));
    clearTimeout(wheelTimer.current);
    wheelTimer.current = window.setTimeout(onCommit, 300);
  };
  const onKey = (ev: React.KeyboardEvent) => {
    const step = ev.shiftKey ? 10 : 1;
    let v: number | null = null;
    if (ev.key === "ArrowRight" || ev.key === "ArrowUp") v = value + step;
    else if (ev.key === "ArrowLeft" || ev.key === "ArrowDown") v = value - step;
    else if (ev.key === "Home") v = min;
    else if (ev.key === "End") v = max;
    else if (ev.key === "0") v = 0;
    if (v === null) return;
    ev.preventDefault();
    onChange(clamp(v));
    onCommit();
  };
  const span = (max - min) * perUnit;
  const offset = w / 2 - (value - min) * perUnit;
  const shown = format ? format(value) : value > 0 ? `+${value}` : value < 0 ? `−${-value}` : "0";
  return (
    <div className="ruler">
      <div className="ruler-head">
        <span className="ruler-label">{label}</span>
        <span className={`ruler-value figures${value ? " set" : ""}`}>{shown}</span>
      </div>
      <div ref={host} className="ruler-track" role="slider" tabIndex={0} aria-label={label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value} aria-valuetext={shown}
        onPointerDown={onDown} onWheel={onWheel} onKeyDown={onKey} onDoubleClick={() => { onChange(min < 0 ? 0 : max); onCommit(); }}>
        <div className="ruler-strip" style={{ width: span, transform: `translate3d(${offset}px,0,0)` }}>
          <svg aria-hidden stroke="currentColor" strokeWidth="2" strokeLinecap="round">
            {Array.from({ length: Math.floor((max - min) / minor) + 1 }, (_, i) => {
              const v = min + i * minor;
              const x = (v - min) * perUnit;
              return <line key={v} x1={x} x2={x} y1={v % major ? "30%" : "5%"} y2={v % major ? "70%" : "95%"} stroke={v === 0 ? "#FFFFFF" : undefined} />;
            })}
          </svg>
        </div>
        <span className="ruler-pointer" aria-hidden />
      </div>
    </div>
  );
}

/** The looks, each shown on this photo with the current adjustments (drawn here from a small copy). */
function FilterStrip({ photo, geo, crop, levels, base, value, onPick }: {
  photo: Base | null; geo: Geometry | null; crop: string; levels: Levels; base: Edit; value: string | null; onPick(f: string | null): void;
}) {
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const key = JSON.stringify({ ...base, filter: null, filter_amount: 1, crop: null });
  useEffect(() => {
    if (!photo || !geo) return;
    const t = setTimeout(() => {
      const v = view(geo, JSON.parse(crop) as Rect, JSON.parse(crop) as Rect, 200);
      const src = drawGeometry(document.createElement("canvas"), photo.small, v).getImageData(0, 0, v.outW, v.outH);
      const out = document.createElement("canvas");
      out.width = v.outW;
      out.height = v.outH;
      const ctx = out.getContext("2d")!;
      const made: Record<string, string> = {};
      for (const f of filters()) {
        const px = new ImageData(new Uint8ClampedArray(src.data), v.outW, v.outH);
        shadeImage(shadeOf({ ...JSON.parse(key), filter: f.id, filter_amount: 1 }, levels), px.data, v.outW, v.vig);
        ctx.putImageData(px, 0, 0);
        made[f.id ?? "none"] = out.toDataURL("image/jpeg", 0.85);
      }
      setThumbs(made);
    }, 60);
    return () => clearTimeout(t);
  }, [photo, geo, crop, levels, key]);
  return (
    <div className="ed-filters" role="radiogroup" aria-label={t("photos.editor.mode_filters", "Filters")}>
      {filters().map((f) => (
        <button key={f.label} role="radio" aria-checked={value === f.id} className={`ed-filter${value === f.id ? " on" : ""}`} onClick={() => onPick(f.id)}>
          <span className={`ed-filter-img${thumbs[f.id ?? "none"] ? "" : " skeleton"}`} style={thumbs[f.id ?? "none"] ? { backgroundImage: `url(${thumbs[f.id ?? "none"]})` } : undefined} />
          <span>{f.label}</span>
        </button>
      ))}
    </div>
  );
}

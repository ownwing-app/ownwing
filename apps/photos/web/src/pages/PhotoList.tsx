// A list of photos (library, favorites, videos, archive, trash, a folder, an album): the grid, its
// selection bar, and the viewer opened over it. The viewer's photo lives in the URL (?photo=id) so
// Back closes it and a link opens it.
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { ShareNetwork, ArrowCounterClockwise, Archive, CalendarBlank, FolderSimple, Heart, Images, MapPin, Trash, X, SquaresFour, Newspaper, Rows, GridFour, ListBullets, Minus, Plus, UsersThree } from "../icons";
import { FLAG, api, fetchTimeline, isFamily, type Timeline } from "../api";
import { moveFamily, useTogether } from "./Together";
import { Grid, type GridHandle } from "../grid/Grid";
import type { View } from "../grid/layout";
import { useSlideIndicator } from "../motion";
import { Viewer } from "../viewer/Viewer";
import { useActions } from "../actions";
import { t } from "../i18n";
import { navigate, useLocation } from "../router";
import { GridSkeleton } from "../skeleton";
import { useStuck } from "../shell";

interface Props {
  query: string; // timeline query, e.g. "view=library", or "search:q=..."
  head?: ReactNode;
  flat?: boolean; // relevance order: no datelines, no view switcher
  fileAs?: boolean; // the Desk's review queue: offer "File as"
  /** a click on a photo goes here instead of the viewer (the Desk opens its review deck) */
  onOpenPhoto?: (id: number) => void;
  readonly?: boolean; // a share link's visitor: no selection or actions
  /** the selection bar's actions, in place of the library's (a shared album: Remove) */
  selectionActions?: (ids: number[], clear: () => void) => ReactNode;
  shareDownload?: boolean;
  trash?: boolean;
  emptyText?: string;
}

// the last few lists stay in memory, so going back to a page paints at once. Library views then
// revalidate (cheap: the ETag answers 304 when nothing changed); a search is only run again when the
// library changed since, so coming back to results never searches from scratch.
const tlCache = new Map<string, { tl: Timeline; gen: number }>();
let gen = 0;
window.addEventListener("photos:changed", () => gen++);
const remember = (query: string, tl: Timeline) => {
  tlCache.delete(query);
  tlCache.set(query, { tl, gen });
  while (tlCache.size > 10) tlCache.delete(tlCache.keys().next().value!);
};
// one request per list at a time: the search page's count and its grid share the same answer
const inflight = new Map<string, Promise<Timeline>>();
function fetchShared(query: string, prev: Timeline | null) {
  let p = inflight.get(query);
  if (!p) {
    p = fetchTimeline(query, prev).finally(() => inflight.delete(query));
    inflight.set(query, p);
  }
  return p;
}

export function useTimeline(query: string) {
  const [state, setState] = useState<{ query: string; tl: Timeline } | null>(() => {
    const c = tlCache.get(query);
    return c ? { query, tl: c.tl } : null;
  });
  const cur = useRef(state);
  const load = useCallback(() => {
    const c = tlCache.get(query);
    const show = (tl: Timeline) => {
      if (cur.current?.query === query && cur.current.tl === tl) return;
      cur.current = { query, tl };
      setState(cur.current);
    };
    if (c && c.gen === gen && query.startsWith("search:")) return show(c.tl);
    const prev = cur.current?.query === query ? cur.current.tl : c?.tl ?? null;
    fetchShared(query, prev).then((next) => {
      remember(query, next);
      show(next);
    }).catch(() => {});
  }, [query]);
  useEffect(() => {
    load();
  }, [load]);
  useEffect(() => {
    window.addEventListener("photos:changed", load);
    return () => window.removeEventListener("photos:changed", load);
  }, [load]);
  return state?.query === query ? state.tl : tlCache.get(query)?.tl ?? null;
}

const VIEW_KEY = "photos-view";
type Kind = "stories" | "grid" | "squares" | "list";
type Size = "s" | "m" | "l";
const KIND_NAMES: Kind[] = ["stories", "grid", "squares", "list"];
const kinds = (): { kind: Kind; label: string; icon: typeof Rows; note: string }[] => [
  { kind: "stories", label: t("photos.list.stories", "Stories"), icon: Newspaper, note: t("photos.list.stories_note", "Each day led by its best photo") },
  { kind: "grid", label: t("photos.list.grid", "Grid"), icon: Rows, note: t("photos.list.grid_note", "Every photo in rows, at its own shape") },
  { kind: "squares", label: t("photos.list.squares", "Squares"), icon: GridFour, note: t("photos.list.squares_note", "Even squares, cropped to fill") },
  { kind: "list", label: t("photos.list.list", "List"), icon: ListBullets, note: t("photos.list.list_note", "Names, dates, places and folders") },
];
const viewOf = (kind: Kind, size: Size): View => (kind === "stories" || kind === "list" ? kind : `${kind}-${size}`);
function readView(): { kind: Kind; size: Size } {
  try {
    const v = localStorage.getItem(VIEW_KEY);
    if (v) {
      const [k, z] = v.split("-") as [Kind, Size | undefined];
      if (KIND_NAMES.includes(k)) return { kind: k, size: z === "s" || z === "l" ? z : "m" };
    }
    // the older Stories / Days / Months choice
    const d = localStorage.getItem("photos-density");
    if (d === "1") return { kind: "grid", size: "m" };
    if (d === "2") return { kind: "grid", size: "s" };
  } catch {
    /* private mode */
  }
  return { kind: "stories", size: "m" };
}

let labelCache: Record<string, string> | null = null;
function useDayLabels(enabled: boolean) {
  const [labels, setLabels] = useState<Record<string, string> | null>(labelCache);
  useEffect(() => {
    if (!enabled) return;
    const load = () => api.get<Record<string, string>>("/api/daylabels").then((l) => { labelCache = l; setLabels(l); }).catch(() => {});
    load();
    window.addEventListener("photos:changed", load);
    return () => window.removeEventListener("photos:changed", load);
  }, [enabled]);
  return enabled ? labels : null;
}

export function PhotoList({ query, head, trash, emptyText, flat, fileAs, readonly, shareDownload, onOpenPhoto, selectionActions }: Props) {
  const { family } = useTogether();
  const tl = useTimeline(query);
  const dayLabels = useDayLabels(!flat && !trash && !readonly);
  const grid = useRef<GridHandle>(null);
  const loc = useLocation();
  const actions = useActions();
  const [{ kind, size }, setLook] = useState(readView);
  const view: View = flat ? "flat" : readonly && kind === "list" ? "grid-m" : viewOf(kind, size);
  const sized = kind === "grid" || kind === "squares";
  // zooming: in and out through the sizes of the current view (pinching stories moves to the grid)
  const zoom = useCallback((dir: 1 | -1) => {
    setLook((cur) => {
      if (cur.kind === "list") return cur;
      if (cur.kind === "stories") return { kind: "grid", size: dir > 0 ? "l" : "m" };
      const order: Size[] = ["s", "m", "l"];
      const i = order.indexOf(cur.size) + dir;
      return { ...cur, size: order[Math.min(2, Math.max(0, i))] };
    });
  }, []);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [selQuery, setSelQuery] = useState(query);
  if (selQuery !== query) {
    // a different list: start with nothing selected
    setSelQuery(query);
    setSelected(new Set());
  }
  const anchorId = useRef<number | null>(null);
  const selecting = selected.size > 0;

  const photoId = useMemo(() => {
    const p = new URLSearchParams(loc.split("?")[1] ?? "").get("photo");
    return p ? Number(p) : null;
  }, [loc]);
  const index = useMemo(() => {
    if (!tl || photoId == null) return -1;
    for (let i = 0; i < tl.n; i++) if (tl.ids[i] === photoId) return i;
    return -1;
  }, [tl, photoId]);

  const pushed = useRef(false);
  const setPhoto = useCallback((id: number | null, replace = false) => {
    if (id == null && pushed.current && !replace) {
      // opening pushed a history entry: closing pops it, so Back and close agree
      pushed.current = false;
      history.back();
      return;
    }
    if (id != null && !replace) pushed.current = true;
    const u = new URL(location.href);
    if (id == null) u.searchParams.delete("photo");
    else u.searchParams.set("photo", String(id));
    navigate(u.pathname + u.search, { replace });
  }, []);

  useEffect(() => {
    try {
      localStorage.setItem(VIEW_KEY, kind === "stories" || kind === "list" ? kind : `${kind}-${size}`);
    } catch {
      /* private mode */
    }
  }, [kind, size]);

  // pinch on the grid (or ctrl + wheel) zooms, like Apple Photos
  useEffect(() => {
    let acc = 0;
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey || document.documentElement.classList.contains("viewer-open")) return;
      e.preventDefault();
      acc += e.deltaY;
      if (Math.abs(acc) > 60) {
        zoom(acc > 0 ? -1 : 1);
        acc = 0;
      }
    };
    let d0 = 0;
    const onTouch = (e: TouchEvent) => {
      if (document.documentElement.classList.contains("viewer-open")) return;
      if (e.type === "touchstart" && e.touches.length === 2) {
        d0 = Math.hypot(e.touches[0].clientX - e.touches[1].clientX, e.touches[0].clientY - e.touches[1].clientY);
      } else if (e.type === "touchmove" && e.touches.length === 2 && d0) {
        const d = Math.hypot(e.touches[0].clientX - e.touches[1].clientX, e.touches[0].clientY - e.touches[1].clientY);
        if (d / d0 > 1.35 || d / d0 < 0.74) {
          zoom(d < d0 ? -1 : 1);
          d0 = 0;
        }
      } else if (e.type === "touchend") d0 = 0;
    };
    window.addEventListener("wheel", onWheel, { passive: false });
    window.addEventListener("touchstart", onTouch, { passive: true });
    window.addEventListener("touchmove", onTouch, { passive: true });
    window.addEventListener("touchend", onTouch, { passive: true });
    return () => {
      window.removeEventListener("wheel", onWheel);
      window.removeEventListener("touchstart", onTouch);
      window.removeEventListener("touchmove", onTouch);
      window.removeEventListener("touchend", onTouch);
    };
  }, [zoom]);

  // selection
  const onSelect = useCallback((ids: number[], mode: "toggle" | "add" | "range-to") => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (mode === "toggle") {
        for (const id of ids) {
          if (next.has(id)) next.delete(id);
          else next.add(id);
        }
        anchorId.current = ids[ids.length - 1];
      } else if (mode === "add") {
        ids.forEach((id) => next.add(id));
      } else if (tl && anchorId.current != null) {
        let a = -1, b = -1;
        for (let i = 0; i < tl.n; i++) {
          if (tl.ids[i] === anchorId.current) a = i;
          if (tl.ids[i] === ids[0]) b = i;
        }
        if (a >= 0 && b >= 0) for (let i = Math.min(a, b); i <= Math.max(a, b); i++) next.add(tl.ids[i]);
      }
      return next;
    });
  }, [tl]);
  const clear = () => setSelected(new Set());
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      // a dialog or menu on top owns Escape
      if (document.querySelector(".sheet, .menu-pop")) return;
      if (e.key === "Escape" && selecting && photoId == null) clear();
      if ((e.key === "a") && (e.metaKey || e.ctrlKey) && tl && photoId == null && !(e.target as HTMLElement).closest("input,textarea")) {
        e.preventDefault();
        setSelected(new Set(tl.ids));
      }
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, [selecting, photoId, tl]);

  const ids = [...selected];
  const favAll = tl ? ids.length > 0 && ids.every((id) => { const i = tl.ids.indexOf(id); return i >= 0 && tl.flags[i] & FLAG.favorite; }) : false;
  // a cancelled confirmation keeps the selection
  const done = (p: Promise<unknown>) => p.then((r) => r !== false && clear());

  return (
    <>
      {head}
      {!tl && <GridSkeleton />}
      {tl && (
        <>
          {!flat && tl.n > 0 && (
            <ViewBar count={tl.n} kind={kind} sized={sized} size={size} noList={!!readonly}
              onKind={(k) => setLook((cur) => ({ ...cur, kind: k }))} onZoom={zoom} />
          )}
          <Grid ref={grid} timeline={tl} view={view} selected={selected} selecting={selecting}
            onOpen={(i) => (onOpenPhoto ? onOpenPhoto(tl.ids[i]) : setPhoto(tl.ids[i]))} onSelect={onSelect}
            onLongPress={(i) => !readonly && onSelect([tl.ids[i]], "toggle")}
            hidden={photoId ?? undefined} emptyText={emptyText} dayLabels={dayLabels ?? undefined} />
        </>
      )}
      {selecting && !readonly && (
        <div className="selbar" role="toolbar" aria-label={t("photos.list.selection", "Selection")}>
          <button className="icon-btn" onClick={clear} aria-label={t("photos.list.clear_selection", "Clear the selection")}><X size={20} /></button>
          <span className="sel-count">{t("photos.list.selected", "{count, plural, one {# selected} other {# selected}}", { count: selected.size })}</span>
          <div className="sel-actions">
            {selectionActions ? selectionActions(ids, clear) : trash ? (
              <button className="btn primary" onClick={() => done(actions.restore(ids))}><ArrowCounterClockwise size={18} /> {t("photos.common.restore", "Restore")}</button>
            ) : (
              <>
                {fileAs && <button className="btn primary" onClick={() => actions.open({ kind: "fileas", ids })}>{t("photos.list.file_as", "File as…")}</button>}
                <button className="icon-btn" title={favAll ? t("photos.list.unfavorite", "Remove from favorites") : t("photos.list.favorite", "Favorite")} onClick={() => done(actions.favorite(ids, !favAll))}><Heart size={20} weight={favAll ? "fill" : "regular"} /></button>
                <button className="icon-btn" title={t("photos.list.add_to_album", "Add to an album")} onClick={() => actions.open({ kind: "album", ids })}><Images size={20} /></button>
                {family && (ids.every(isFamily)
                  ? <button className="icon-btn" title={t("photos.family.to_mine", "Move to my library")} onClick={() => done(moveFamily(ids, "personal"))}><UsersThree size={20} weight="fill" /></button>
                  : <button className="icon-btn" title={t("photos.family.to_family", "Move to the family library")} onClick={() => done(moveFamily(ids, "family"))}><UsersThree size={20} /></button>)}
                <button className="icon-btn" title={t("photos.list.share_link", "Share a link")} onClick={() => actions.open({ kind: "share", ids })}><ShareNetwork size={20} /></button>
                <button className="icon-btn" title={t("photos.list.move", "Move to a folder")} onClick={() => actions.open({ kind: "move", ids })}><FolderSimple size={20} /></button>
                <button className="icon-btn" title={t("photos.list.change_dates", "Change the dates")} onClick={() => actions.open({ kind: "date", ids })}><CalendarBlank size={20} /></button>
                <button className="icon-btn" title={t("photos.list.change_place", "Change the place")} onClick={() => actions.open({ kind: "place", ids })}><MapPin size={20} /></button>
                <button className="icon-btn" title={query.includes("archive") ? t("photos.list.unarchive", "Unarchive") : t("photos.list.archive", "Archive")} onClick={() => done(actions.archive(ids, !query.includes("archive")))}><Archive size={20} /></button>
                <button className="icon-btn danger" title={t("photos.list.trash", "Move to the trash")} onClick={() => done(actions.trash(ids))}><Trash size={20} /></button>
              </>
            )}
            <button className="icon-btn" title={t("photos.list.select_all", "Select all")} onClick={() => tl && setSelected(new Set(tl.ids))}><SquaresFour size={20} /></button>
          </div>
        </div>
      )}
      {tl && index >= 0 && createPortal(
        // drawn at the top of the page, so no sheet or card it was opened from can put the app's bars over it
        <Viewer timeline={tl} index={index} shareDownload={shareDownload}
          rectOf={(i) => grid.current?.rectOf(i) ?? null}
          onIndex={(i) => { setPhoto(tl.ids[i], true); grid.current?.scrollToIndex(i); }}
          onClose={() => { grid.current?.scrollToIndex(index); setPhoto(null, !pushed.current); }} />,
        document.body,
      )}
    </>
  );
}

/** The view switcher: Stories, Grid, Squares, List with a sliding black pill, and zoom for the sized views. */
function ViewBar({ count, kind, sized, size, noList, onKind, onZoom }: { count: number; kind: Kind; sized: boolean; size: Size; noList: boolean; onKind(k: Kind): void; onZoom(d: 1 | -1): void }) {
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(kind);
  const all = kinds();
  const shown = noList ? all.filter((k) => k.kind !== "list") : all;
  const bar = useStuck<HTMLDivElement>();
  return (
    <div className="list-bar" ref={bar}>
      <span className="list-count figures">{t("photos.list.items", "{count, plural, one {# item} other {# items}}", { count })}</span>
      <span className="list-explain">{all.find((k) => k.kind === kind)?.note}</span>
      <div className="view-tools">
        {sized && (
          <div className="zoom" role="group" aria-label={t("photos.list.size", "Size")}>
            <button type="button" onClick={() => onZoom(-1)} disabled={size === "s"} aria-label={t("photos.list.smaller", "Smaller")} title={t("photos.list.smaller_hint", "Smaller (pinch or ctrl + scroll)")}><Minus size={16} weight="bold" /></button>
            <button type="button" onClick={() => onZoom(1)} disabled={size === "l"} aria-label={t("photos.list.larger", "Larger")} title={t("photos.list.larger", "Larger")}><Plus size={16} weight="bold" /></button>
          </div>
        )}
        <div className="density views" role="radiogroup" aria-label={t("photos.list.view", "View")} ref={container} data-slide>
          <span ref={indicator} aria-hidden className="slide-ind" />
          {shown.map(({ kind: k, label, icon: Icon }) => (
            <button key={k} type="button" role="radio" aria-checked={kind === k} data-active={kind === k} title={label} aria-label={label} onClick={() => onKind(k)}>
              <Icon size={17} weight={kind === k ? "fill" : "regular"} />
              <span className="view-label">{label}</span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

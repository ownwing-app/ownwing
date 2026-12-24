// The library grid: a virtualised list of photos over the window's native scroll, in any of the
// views (stories, justified grid, squares, list).
// Tiles are pooled DOM nodes; each gets its box once when assigned and native scrolling moves it,
// so a fast fling runs no JavaScript per frame. Images load only once the fling slows; until then a
// tile shows the photo's average colour, then its thumbhash ("ghost cells"), so nothing reflows.
import { useEffect, useImperativeHandle, useRef, useState, forwardRef } from "react";
import { thumbHashToDataURL } from "thumbhash";
import { FLAG, api, keyHex, thumbUrl, type Timeline } from "../api";
import { bytes, clock, dateline, datelineShort, duration, monthLine } from "../format";
import { t } from "../i18n";
import type { Layout, View } from "./layout";
import { Empty } from "../shell";
import { Scrubber } from "./Scrubber";

// The grid's words. They live out here because the drawing code below names its tiles `t`.
const noDate = () => t("photos.grid.no_date", "No date");
const itemCount = (count: number) => t("photos.grid.items", "{count, plural, one {# item} other {# items}}", { count });
const undatedCount = (count: number) =>
  t("photos.grid.undated", "{count, plural, one {# item has no date in the file · set one from a photo''s details} other {# items have no date in the file · set one from a photo''s details}}", { count });
const rowKind = (video: boolean, live: boolean, seconds: number, w: number, h: number) =>
  video
    ? t("photos.grid.kind_video", "Video · {duration}", { duration: duration(seconds) })
    : live
      ? t("photos.grid.kind_live", "Live photo · {w} × {h}", { w: String(w), h: String(h) })
      : t("photos.grid.kind_photo", "Photo · {w} × {h}", { w: String(w), h: String(h) });
const privateLabel = () => t("photos.grid.private", "Private");
const gridLabel = () => t("photos.grid.label", "Photos");
const emptyLabel = () => t("photos.grid.empty", "Nothing here yet.");

export interface GridHandle {
  rectOf(index: number): DOMRect | null;
  scrollToIndex(index: number): void;
  scrollToY(y: number): void;
}

interface Props {
  timeline: Timeline;
  view: View;
  selected: Set<number>;
  selecting: boolean;
  onOpen(index: number): void;
  onSelect(ids: number[], mode: "toggle" | "add" | "range-to"): void;
  onLongPress(index: number): void;
  emptyText?: string;
  /** the bird over it */
  emptyBird?: string;
  hidden?: number; // asset id hidden while the viewer shows it
  dayLabels?: Record<string, string>; // day number -> main place that day
}

const hashCache = new Map<number, string>();
const hashPending = new Set<number>();
// the list view's per-row details (name, folder, size, place, camera), fetched a screenful at a time
export interface Brief { name: string; folder: string; size: number | null; place: string | null; camera: string | null; caption: string | null }
const briefCache = new Map<number, Brief>();
const briefPending = new Set<number>();
window.addEventListener("photos:changed", () => briefCache.clear());

function cssColor(c: number) {
  return `rgb(${(c >> 16) & 255} ${(c >> 8) & 255} ${c & 255})`;
}

export const Grid = forwardRef<GridHandle, Props>(function Grid(props, ref) {
  const { timeline: tl, view } = props;
  const host = useRef<HTMLDivElement>(null);
  const [lay, setLay] = useState<Layout | null>(null);
  const [width, setWidth] = useState(0);
  const propsRef = useRef(props);
  propsRef.current = props;
  const layRef = useRef<Layout | null>(null);
  layRef.current = lay;
  const assigned = useRef(new Map<number, HTMLElement>());
  const anchor = useRef<{ index: number; offset: number } | null>(null);

  // --- width -> layout (in a worker) ---
  useEffect(() => {
    const el = host.current!;
    const ro = new ResizeObserver(() => setWidth(Math.floor(el.clientWidth)));
    ro.observe(el);
    setWidth(Math.floor(el.clientWidth));
    return () => ro.disconnect();
  }, []);

  const worker = useRef<Worker | null>(null);
  const seq = useRef(0);
  useEffect(() => {
    worker.current = new Worker(new URL("./layout.worker.ts", import.meta.url), { type: "module" });
    return () => worker.current?.terminate();
  }, []);
  useEffect(() => {
    if (!width || !worker.current) return;
    // remember what is at the top of the screen, to keep it there after re-layout
    const cur = layRef.current;
    if (cur && host.current) {
      const top = window.scrollY - (host.current.getBoundingClientRect().top + window.scrollY) + 120;
      const i = firstVisible(cur, top);
      if (i >= 0) anchor.current = { index: i, offset: cur.boxes[i * 4 + 1] - top };
    }
    const s = ++seq.current;
    const w = worker.current;
    const onMsg = (e: MessageEvent<Layout & { seq: number }>) => {
      if (e.data.seq === s) setLay(e.data);
    };
    w.addEventListener("message", onMsg);
    w.postMessage({ seq: s, n: tl.n, w: tl.w, h: tl.h, taken: tl.taken, flags: tl.flags, flags2: tl.flags2, width, view, phone: width < 700 });
    return () => w.removeEventListener("message", onMsg);
  }, [tl, width, view]);

  // --- the virtualiser ---
  useEffect(() => {
    const L = lay;
    const el = host.current;
    if (!L || !el || L.boxes.length !== tl.n * 4) return;
    const pool: HTMLElement[] = [];
    const heads: HTMLElement[] = [];
    const headMap = new Map<number, HTMLElement>();
    const map = assigned.current;
    map.forEach((n) => n.remove());
    map.clear();
    el.querySelectorAll(".tile,.dateline").forEach((n) => n.remove());

    const isList = L.view === "list";
    const fillRow = (t: HTMLElement, i: number) => {
      const b = briefCache.get(tl.ids[i]);
      const q = (c: string) => t.querySelector(c) as HTMLElement;
      const f = tl.flags[i];
      const when = tl.flags[i] & FLAG.undated ? noDate() : `${datelineShort(tl.taken[i])} · ${clock(tl.taken[i])}`;
      const kind = rowKind(!!(f & FLAG.video), !!(f & FLAG.live), tl.dur[i], tl.w[i], tl.h[i]);
      q(".r-name").textContent = b?.name ?? "";
      q(".r-name").dir = "auto";
      q(".r-sub").textContent = b ? [b.caption, b.camera].filter(Boolean).join(" · ") || when : when;
      q(".r-date").textContent = when;
      q(".r-kind").textContent = kind;
      q(".r-size").textContent = b?.size ? bytes(b.size) : "";
      q(".r-where").textContent = b ? [b.place, b.folder].filter(Boolean).join(" · ") : "";
      q(".r-where").dir = "auto";
      t.classList.toggle("pending", !b);
    };

    let lastY = window.scrollY;
    let lastT = performance.now();
    let velocity = 0;
    let settleTimer = 0;
    let raf = 0;

    const sizeFor = (h: number): "s" | "m" | "l" => {
      const px = h * (window.devicePixelRatio || 1);
      return px <= 150 ? "s" : px <= 400 ? "m" : "l";
    };

    const makeTile = () => {
      const t = document.createElement("a");
      t.className = "tile";
      t.draggable = false;
      const img = document.createElement("img");
      img.decoding = "async";
      img.draggable = false;
      img.alt = "";
      img.addEventListener("load", () => {
        if (!img.complete) return;
        t.classList.add("loaded");
      });
      img.addEventListener("error", () => t.classList.add("broken"));
      t.appendChild(img);
      const badge = document.createElement("span");
      badge.className = "badge";
      t.appendChild(badge);
      const lock = document.createElement("span");
      lock.className = "lock";
      lock.setAttribute("aria-label", privateLabel());
      t.appendChild(lock);
      if (isList) {
        const row = document.createElement("span");
        row.className = "r-cols";
        row.innerHTML = '<span class="r-main"><b class="r-name"></b><small class="r-sub"></small></span><span class="r-date"></span><span class="r-kind"></span><span class="r-size"></span><span class="r-where"></span>';
        t.appendChild(row);
      }
      el.appendChild(t);
      return t;
    };

    const setImage = (t: HTMLElement, i: number) => {
      const img = t.firstChild as HTMLImageElement;
      if (tl.flags[i] & FLAG.noThumb) return;
      const want = thumbUrl(keyHex(tl, i), sizeFor(L.boxes[i * 4 + 3]));
      if (img.getAttribute("src") !== want) {
        t.classList.remove("loaded");
        img.src = want;
        if (img.complete && img.naturalWidth) t.classList.add("loaded", "instant");
      }
    };

    const assign = (i: number, fast: boolean) => {
      let t = map.get(i);
      if (t) {
        if (!fast) setImage(t, i);
        return;
      }
      t = pool.pop() ?? makeTile();
      const x = L.boxes[i * 4], y = L.boxes[i * 4 + 1], w = L.boxes[i * 4 + 2], h = L.boxes[i * 4 + 3];
      t.style.transform = `translate3d(${x}px,${y}px,0)`;
      t.style.width = `${w}px`;
      t.style.height = `${h}px`;
      t.style.backgroundColor = cssColor(tl.color[i]);
      const id = tl.ids[i];
      const hash = hashCache.get(id);
      t.style.backgroundImage = hash ? `url(${hash})` : "";
      t.dataset.i = String(i);
      t.dataset.id = String(id);
      (t as HTMLAnchorElement).href = `#photo-${id}`;
      t.className = isList ? "tile line" : "tile";
      const f = tl.flags[i];
      if (f & FLAG.video) t.classList.add("is-video");
      if (f & FLAG.live) t.classList.add("is-live");
      if (f & FLAG.favorite) t.classList.add("is-fav");
      if (tl.flags2[i] & 2) t.classList.add("is-private");
      if (propsRef.current.selected.has(id)) t.classList.add("selected");
      if (propsRef.current.hidden === id) t.classList.add("away");
      (t.querySelector(".badge") as HTMLElement).textContent = isList ? "" : f & FLAG.video ? duration(tl.dur[i]) : f & FLAG.stack ? "RAW" : "";
      if (isList) fillRow(t, i);
      t.style.display = "";
      const img = t.firstChild as HTMLImageElement;
      if (fast) img.removeAttribute("src");
      else setImage(t, i);
      map.set(i, t);
    };

    const release = (i: number) => {
      const t = map.get(i)!;
      map.delete(i);
      t.style.display = "none";
      (t.firstChild as HTMLImageElement).removeAttribute("src");
      t.classList.remove("loaded", "instant");
      pool.push(t);
    };

    const placeHead = (s: number) => {
      if (headMap.has(s) || L.header === 0) return;
      const sec = L.sections[s];
      const hd = heads.pop() ?? document.createElement("div");
      hd.className = "dateline";
      hd.style.transform = `translate3d(${sec.x}px,${sec.y}px,0)`;
      hd.style.height = `${L.header}px`;
      hd.style.width = `${sec.w}px`;
      hd.classList.toggle("packed", sec.packed);
      const count = sec.end - sec.start;
      const t = tl.taken[sec.start];
      hd.innerHTML = "";
      const title = document.createElement("span");
      title.className = "dl-title";
      const place = L.group === "month" ? undefined : propsRef.current.dayLabels?.[String(Math.floor(t / 86400))];
      const when = L.group === "month" ? monthLine(t) : sec.packed && sec.w < 300 ? datelineShort(t) : dateline(t);
      title.textContent = sec.key === -1 ? noDate() : place ? `${place}, ${when}` : when;
      title.title = title.textContent;
      const meta = document.createElement("span");
      meta.className = "dl-count";
      meta.textContent = sec.key === -1 ? undatedCount(count) : itemCount(count);
      hd.append(title, meta);
      hd.dataset.s = String(s);
      if (!hd.parentNode) el.appendChild(hd);
      hd.style.display = "";
      headMap.set(s, hd);
    };

    const loadHashes = (ids: number[]) => {
      const need = ids.filter((id) => !hashCache.has(id) && !hashPending.has(id)).slice(0, 400);
      if (!need.length) return;
      need.forEach((id) => hashPending.add(id));
      api.post<Record<string, string>>("/api/thumbhashes", { ids: need }).then((m) => {
        const apply = () => {
          for (const [k, b64] of Object.entries(m)) {
            const id = Number(k);
            try {
              const bin = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
              hashCache.set(id, thumbHashToDataURL(bin));
            } catch {
              /* ignore */
            }
            hashPending.delete(id);
          }
          map.forEach((t) => {
            const h = hashCache.get(Number(t.dataset.id));
            if (h && !t.classList.contains("loaded")) t.style.backgroundImage = `url(${h})`;
          });
        };
        (window.requestIdleCallback ?? ((f: () => void) => setTimeout(f, 30)))(apply);
      }).catch(() => need.forEach((id) => hashPending.delete(id)));
    };

    const loadBriefs = (ids: number[]) => {
      if (!isList) return;
      const need = ids.filter((id) => !briefCache.has(id) && !briefPending.has(id)).slice(0, 300);
      if (!need.length) return;
      need.forEach((id) => briefPending.add(id));
      api.post<Record<string, Brief>>("/api/assets/brief", { ids: need }).then((m) => {
        for (const [k, v] of Object.entries(m)) briefCache.set(Number(k), v);
        need.forEach((id) => briefPending.delete(id));
        map.forEach((t, i) => {
          if (t.classList.contains("pending")) fillRow(t, i);
        });
      }).catch(() => need.forEach((id) => briefPending.delete(id)));
    };

    const update = () => {
      raf = 0;
      const now = performance.now();
      const sy = window.scrollY;
      velocity = Math.abs(sy - lastY) / Math.max(1, now - lastT) * 1000;
      lastY = sy;
      lastT = now;
      const fast = velocity > 3500;
      const top0 = el.getBoundingClientRect().top + sy;
      const vh = window.innerHeight;
      const top = sy - top0 - vh * 0.75;
      const bottom = sy - top0 + vh * 1.75;
      const first = firstVisible(L, top);
      const want = new Set<number>();
      if (first >= 0) {
        for (let i = first; i < tl.n; i++) {
          const y = L.boxes[i * 4 + 1];
          if (y > bottom) break;
          if (y + L.boxes[i * 4 + 3] >= top) want.add(i);
        }
      }
      map.forEach((_, i) => {
        if (!want.has(i)) release(i);
      });
      want.forEach((i) => assign(i, fast));
      // headers
      const wantS = new Set<number>();
      // packed bands share a y: step back to the band's first section
      let s0 = sectionAt(L, top);
      while (s0 > 0 && L.sections[s0 - 1].y === L.sections[s0].y) s0--;
      for (let s = s0; s < L.sections.length && L.sections[s].y <= bottom; s++) if (s >= 0) wantS.add(s);
      headMap.forEach((hd, s) => {
        if (!wantS.has(s)) {
          headMap.delete(s);
          hd.style.display = "none";
          heads.push(hd);
        }
      });
      wantS.forEach(placeHead);
      if (fast) {
        clearTimeout(settleTimer);
        settleTimer = window.setTimeout(() => schedule(), 90);
      } else {
        loadHashes([...want].map((i) => tl.ids[i]));
        loadBriefs([...want].map((i) => tl.ids[i]));
      }
    };
    const schedule = () => {
      if (!raf) raf = requestAnimationFrame(update);
    };

    // restore the anchor after a re-layout (resize, density change, new photos)
    if (anchor.current && anchor.current.index < tl.n) {
      const top0 = el.getBoundingClientRect().top + window.scrollY;
      window.scrollTo({ top: top0 + L.boxes[anchor.current.index * 4 + 1] - anchor.current.offset - 120, behavior: "instant" as ScrollBehavior });
      anchor.current = null;
    }
    update();
    window.addEventListener("scroll", schedule, { passive: true });
    window.addEventListener("resize", schedule, { passive: true });
    return () => {
      window.removeEventListener("scroll", schedule);
      window.removeEventListener("resize", schedule);
      cancelAnimationFrame(raf);
      clearTimeout(settleTimer);
    };
  }, [lay, tl, props.dayLabels]);

  // selection / hidden classes without re-laying anything
  useEffect(() => {
    assigned.current.forEach((t) => {
      const id = Number(t.dataset.id);
      t.classList.toggle("selected", props.selected.has(id));
      t.classList.toggle("away", props.hidden === id);
    });
  }, [props.selected, props.hidden]);

  // --- pointer: open, long-press to select, drag-select, shift-range ---
  useEffect(() => {
    const el = host.current!;
    let pressTimer = 0;
    let pressStart: { x: number; y: number; i: number; pointer: number } | null = null;
    let dragging = false;
    let dragFrom = -1;
    let suppressClick = false;
    const tileAt = (target: EventTarget | null) => {
      const t = (target as HTMLElement | null)?.closest?.(".tile") as HTMLElement | null;
      return t ? Number(t.dataset.i) : -1;
    };
    const onDown = (e: PointerEvent) => {
      const i = tileAt(e.target);
      if (i < 0 || e.button !== 0) return;
      pressStart = { x: e.clientX, y: e.clientY, i, pointer: e.pointerId };
      if (e.pointerType !== "mouse") {
        pressTimer = window.setTimeout(() => {
          if (!pressStart) return;
          suppressClick = true;
          navigator.vibrate?.(8);
          propsRef.current.onLongPress(pressStart.i);
          dragging = true;
          dragFrom = pressStart.i;
        }, 420);
      } else if (propsRef.current.selecting) {
        dragging = true;
        dragFrom = i;
      }
    };
    const onMove = (e: PointerEvent) => {
      if (!pressStart) return;
      const moved = Math.hypot(e.clientX - pressStart.x, e.clientY - pressStart.y);
      if (!dragging && moved > 10) {
        clearTimeout(pressTimer);
        pressStart = null;
        return;
      }
      if (dragging) {
        const i = tileAt(document.elementFromPoint(e.clientX, e.clientY));
        if (i >= 0 && i !== dragFrom && moved > 6) {
          e.preventDefault();
          suppressClick = true;
          const lo = Math.min(dragFrom, i), hi = Math.max(dragFrom, i);
          const ids: number[] = [];
          for (let k = lo; k <= hi; k++) ids.push(tl.ids[k]);
          propsRef.current.onSelect(ids, "add");
        }
      }
    };
    const onUp = () => {
      clearTimeout(pressTimer);
      pressStart = null;
      dragging = false;
    };
    const onClick = (e: MouseEvent) => {
      const i = tileAt(e.target);
      if (i < 0) return;
      e.preventDefault();
      if (suppressClick) {
        suppressClick = false;
        return;
      }
      const p = propsRef.current;
      const onCheck = (e.target as HTMLElement).closest(".check-hit");
      if (e.shiftKey && p.selected.size) p.onSelect([tl.ids[i]], "range-to");
      else if (p.selecting || onCheck || e.metaKey || e.ctrlKey) p.onSelect([tl.ids[i]], "toggle");
      else p.onOpen(i);
    };
    const onContext = (e: MouseEvent) => {
      if (tileAt(e.target) >= 0 && (e as PointerEvent).pointerType !== "mouse") e.preventDefault();
    };
    el.addEventListener("pointerdown", onDown);
    window.addEventListener("pointermove", onMove, { passive: false });
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    el.addEventListener("click", onClick);
    el.addEventListener("contextmenu", onContext);
    return () => {
      el.removeEventListener("pointerdown", onDown);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
      el.removeEventListener("click", onClick);
      el.removeEventListener("contextmenu", onContext);
    };
  }, [tl]);

  useImperativeHandle(ref, () => ({
    rectOf(index) {
      const L = layRef.current;
      const el = host.current;
      if (!L || !el || index < 0 || index >= tl.n) return null;
      const r = el.getBoundingClientRect();
      if (L.view === "list") {
        // the row's thumbnail (see .tile.line img in app.css)
        const h = L.boxes[index * 4 + 3];
        return new DOMRect(r.left + 8, r.top + L.boxes[index * 4 + 1] + 6, h - 12, h - 12);
      }
      return new DOMRect(r.left + L.boxes[index * 4], r.top + L.boxes[index * 4 + 1], L.boxes[index * 4 + 2], L.boxes[index * 4 + 3]);
    },
    scrollToIndex(index) {
      const L = layRef.current;
      const el = host.current;
      if (!L || !el) return;
      const r = el.getBoundingClientRect();
      const y = r.top + window.scrollY + L.boxes[index * 4 + 1];
      const vh = window.innerHeight;
      const cur = window.scrollY;
      if (y < cur + 80 || y + L.boxes[index * 4 + 3] > cur + vh - 90) window.scrollTo({ top: y - vh / 3, behavior: "instant" as ScrollBehavior });
    },
    scrollToY(y) {
      const el = host.current;
      if (!el) return;
      window.scrollTo({ top: el.getBoundingClientRect().top + window.scrollY + y, behavior: "instant" as ScrollBehavior });
    },
  }), [tl]);

  return (
    <div className={`grid-wrap view-${view}${props.selecting ? " selecting" : ""}`}>
      <div className="grid" ref={host} style={{ height: lay?.height ?? 0 }} aria-label={gridLabel()} role="list" />
      {tl.n === 0 && <Empty bird={props.emptyBird ?? "no-photos"}><p>{props.emptyText ?? emptyLabel()}</p></Empty>}
      {lay && tl.n > 30 && view !== "flat" && <Scrubber layout={lay} timeline={tl} hostRef={host} />}
    </div>
  );
});

export function firstVisible(L: Layout, top: number): number {
  const n = L.boxes.length / 4;
  if (!n) return -1;
  // boxes are in row order, so y is non-decreasing except a lead spanning two rows (it comes first)
  let lo = 0, hi = n - 1;
  const target = top - 600;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (L.boxes[mid * 4 + 1] < target) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

export function sectionAt(L: Layout, y: number): number {
  let lo = 0, hi = L.sections.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (L.sections[mid].y <= y) lo = mid;
    else hi = mid - 1;
  }
  return lo;
}

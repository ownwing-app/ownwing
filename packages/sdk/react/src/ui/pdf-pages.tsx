// The PDF half of the `document` block, loaded by import() the first time a PDF block appears (it carries pdf.js).
// Pages are drawn to canvases at devicePixelRatio, at most 8 bitmaps at a time, with pdf.js's text layer on top
// (selectable, and what screen readers read; the canvas is aria-hidden) and links drawn as real anchors.
// PDF scripts, forms and JavaScript never run: pdf.js 6 has no eval path and this viewer never builds its scripting or form layers.
import { useEffect, useMemo, useRef, useState } from "react";
import * as pdfjs from "pdfjs-dist";
import type { PDFDocumentProxy } from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import "pdfjs-dist/web/pdf_viewer.css";
import { linkHref } from "../runtime/richtext.ts";
import { t } from "../i18n/index.ts";

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

export const MAX_PAGES = 500;
export const MAX_BITMAPS = 8;
export const MAX_SIDE = 4096;

export type PdfFailure = "password" | "corrupt" | "pages";
export interface PdfProps {
  data: Uint8Array;
  zoom: number;
  onLoaded: (pages: number) => void;
  onCurrent: (page: number) => void;
  onFail: (why: PdfFailure) => void;
  /** scroll to `page` (1-based) each time `seq` changes */
  goTo: { page: number; seq: number } | null;
  /** the wrapper element: the viewer's scroll and keyboard target */
  wrapRef: React.RefObject<HTMLDivElement | null>;
}

interface Link {
  box: [number, number, number, number];
  url?: string;
  dest?: unknown;
  title: string;
}

export default function PdfPages({ data, zoom, onLoaded, onCurrent, onFail, goTo, wrapRef }: PdfProps) {
  const [doc, setDoc] = useState<PDFDocumentProxy | null>(null);
  const [sizes, setSizes] = useState<[number, number][]>([]);
  const [width, setWidth] = useState(0);
  const [near, setNear] = useState<Set<number>>(new Set([0]));
  const [current, setCurrent] = useState(0);
  const els = useRef<(HTMLElement | null)[]>([]);
  const cb = useRef({ onLoaded, onCurrent, onFail });
  useEffect(() => {
    cb.current = { onLoaded, onCurrent, onFail };
  });

  // open the document; sizes come in the background (placeholders have the first page's proportions until then)
  useEffect(() => {
    let dead = false;
    const task = pdfjs.getDocument({ data: data.slice(), useSystemFonts: false, standardFontDataUrl: new URL("assets/pdf-fonts/", document.baseURI).href });
    task.promise.then(
      async (d) => {
        if (dead) return;
        if (d.numPages > MAX_PAGES) return cb.current.onFail("pages");
        const first = (await d.getPage(1)).getViewport({ scale: 1 });
        if (dead) return;
        setSizes(Array.from({ length: d.numPages }, () => [first.width, first.height]));
        setDoc(d);
        cb.current.onLoaded(d.numPages);
        const all: [number, number][] = Array.from({ length: d.numPages }, () => [first.width, first.height]);
        for (let i = 2; i <= d.numPages && !dead; i++) {
          const v = (await d.getPage(i)).getViewport({ scale: 1 });
          all[i - 1] = [v.width, v.height];
          if (i % 20 === 0 || i === d.numPages) setSizes([...all]);
        }
      },
      (e: Error) => {
        if (!dead) cb.current.onFail(e?.name === "PasswordException" ? "password" : "corrupt");
      },
    );
    return () => {
      dead = true;
      void task.destroy();
    };
  }, [data]);

  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const measure = () => setWidth(el.clientWidth - 16); // between the column's own edges (`.ow-pdf-col`)
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [wrapRef]);

  // which pages are near the viewport (to build) and which one is the current page (the most visible)
  const count = sizes.length;
  useEffect(() => {
    if (!count) return;
    const nearSet = new Set<number>();
    const area = new Map<number, number>();
    const index = (e: Element) => Number((e as HTMLElement).dataset.page);
    const a = new IntersectionObserver((es) => {
      for (const e of es) {
        if (e.isIntersecting) nearSet.add(index(e.target));
        else nearSet.delete(index(e.target));
      }
      setNear(new Set(nearSet));
    }, { rootMargin: "700px 0px" });
    const b = new IntersectionObserver((es) => {
      for (const e of es) area.set(index(e.target), e.isIntersecting ? e.intersectionRect.height : 0);
      let best = -1;
      let bestArea = 0;
      for (const [i, h] of area) if (h > bestArea || (h === bestArea && h > 0 && i < best)) [best, bestArea] = [i, h];
      if (best >= 0) {
        setCurrent(best);
        cb.current.onCurrent(best + 1);
      }
    }, { threshold: [0, 0.1, 0.25, 0.5, 0.75, 1] });
    for (const el of els.current) {
      if (!el) continue;
      a.observe(el);
      b.observe(el);
    }
    return () => {
      a.disconnect();
      b.disconnect();
    };
  }, [count]);

  useEffect(() => {
    if (!goTo) return;
    els.current[Math.max(0, Math.min(count - 1, goTo.page - 1))]?.scrollIntoView({ block: "start" });
  }, [goTo, count]);

  // at most 8 bitmaps: the near pages closest to the current one
  const build = useMemo(() => new Set([...near].sort((p, q) => Math.abs(p - current) - Math.abs(q - current) || p - q).slice(0, MAX_BITMAPS)), [near, current]);
  const cssW = Math.max(1, width * zoom);
  const goPage = (n: number) => els.current[Math.max(0, Math.min(count - 1, n - 1))]?.scrollIntoView({ block: "start" });

  return (
    <div className="ow-pdf-col" style={{ width: Math.max(width, cssW) + 16 }}>
      {sizes.map(([w, h], i) => (
        <div
          key={i}
          ref={(n) => void (els.current[i] = n)}
          data-page={i}
          className="ow-pdf-page"
          role="group"
          aria-label={t("ui.document.pageOf", "Page {n} of {total}", { n: i + 1, total: count })}
          style={{ width: cssW, height: (cssW * h) / w }}
        >
          {doc ? <PageView doc={doc} index={i} cssW={cssW} active={build.has(i)} goPage={goPage} /> : null}
        </div>
      ))}
    </div>
  );
}

function PageView({ doc, index, cssW, active, goPage }: { doc: PDFDocumentProxy; index: number; cssW: number; active: boolean; goPage: (n: number) => void }) {
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const text = useRef<HTMLDivElement | null>(null);
  const [links, setLinks] = useState<Link[]>([]);

  useEffect(() => {
    const cv = canvas.current;
    const tx = text.current;
    if (!cv || !tx) return;
    if (!active) {
      // release the bitmap
      cv.width = 0;
      cv.height = 0;
      tx.replaceChildren();
      return;
    }
    let dead = false;
    let render: { cancel: () => void; promise: Promise<unknown> } | undefined;
    let layer: { cancel: () => void } | undefined;
    // a zoom in progress waits: the old bitmap is stretched meanwhile
    const timer = setTimeout(async () => {
      try {
        const page = await doc.getPage(index + 1);
        if (dead) return;
        const one = page.getViewport({ scale: 1 });
        const css = cssW / one.width;
        const out = Math.min(css * (window.devicePixelRatio || 1), MAX_SIDE / Math.max(one.width, one.height));
        const viewport = page.getViewport({ scale: out });
        const fresh = document.createElement("canvas");
        fresh.width = Math.max(1, Math.floor(viewport.width));
        fresh.height = Math.max(1, Math.floor(viewport.height));
        const ctx = fresh.getContext("2d");
        if (!ctx) return;
        render = page.render({ canvas: fresh, canvasContext: ctx, viewport });
        await render.promise;
        if (dead) return;
        cv.width = fresh.width;
        cv.height = fresh.height;
        cv.getContext("2d")?.drawImage(fresh, 0, 0);
        const cssView = page.getViewport({ scale: css });
        tx.replaceChildren();
        tx.style.setProperty("--scale-factor", String(css));
        tx.style.setProperty("--total-scale-factor", String(css));
        const tl = new pdfjs.TextLayer({ textContentSource: page.streamTextContent(), container: tx, viewport: cssView });
        layer = tl;
        await tl.render();
        const anns = await page.getAnnotations({ intent: "display" });
        if (dead) return;
        const found: Link[] = [];
        for (const a of anns as { subtype?: string; rect?: number[]; url?: string; dest?: unknown; unsafeUrl?: string; title?: string }[]) {
          if (a.subtype !== "Link" || !a.rect || (!a.url && !a.dest)) continue;
          const [x1, y1] = cssView.convertToViewportPoint(a.rect[0]!, a.rect[1]!) as [number, number];
          const [x2, y2] = cssView.convertToViewportPoint(a.rect[2]!, a.rect[3]!) as [number, number];
          found.push({ box: [Math.min(x1, x2), Math.min(y1, y2), Math.abs(x2 - x1), Math.abs(y2 - y1)], url: a.url, dest: a.dest, title: a.url ?? "" });
        }
        setLinks(found);
      } catch {
        /* cancelled, or this page failed: the placeholder stays */
      }
    }, 90);
    return () => {
      dead = true;
      clearTimeout(timer);
      render?.cancel();
      layer?.cancel();
    };
  }, [doc, index, cssW, active]);

  const follow = async (l: Link) => {
    if (l.url) {
      // http, https and mailto follow `open`'s rules; anything else does nothing
      const href = linkHref(l.url);
      if (href) window.open(href, "_blank", "noopener,noreferrer");
      return;
    }
    try {
      const dest = typeof l.dest === "string" ? await doc.getDestination(l.dest) : (l.dest as unknown[] | null);
      const ref = dest?.[0];
      const idx = ref && typeof ref === "object" ? await doc.getPageIndex(ref as never) : typeof ref === "number" ? ref : null;
      if (idx !== null && idx !== undefined) goPage(idx + 1);
    } catch {
      /* a broken destination goes nowhere */
    }
  };

  return (
    <>
      <canvas ref={canvas} className="ow-pdf-canvas" aria-hidden="true" />
      <div ref={text} className="textLayer ow-pdf-text" />
      {active && links.length ? (
        <div className="ow-pdf-links">
          {links.map((l, i) => (
            <a key={i} href={l.url ? (linkHref(l.url) ?? undefined) : undefined} role="link" tabIndex={0} title={l.title || undefined} aria-label={l.url ?? t("ui.document.goToPage", "Go to a page")} style={{ left: l.box[0], top: l.box[1], width: l.box[2], height: l.box[3] }} onClick={(e) => { e.preventDefault(); void follow(l); }} />
          ))}
        </div>
      ) : null}
    </>
  );
}

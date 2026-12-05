// A PDF drawn by pdf.js (bundled with the app, its worker included): pages appear as they scroll
// into view, sharp on any screen. Loaded only when a PDF is opened.
import { useEffect, useRef, useState } from "react";
import * as pdfjs from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { t } from "./i18n";

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

export default function PdfView({ url, onFail }: { url: string; onFail: () => void }) {
  const [doc, setDoc] = useState<pdfjs.PDFDocumentProxy | null>(null);
  const [width, setWidth] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const task = pdfjs.getDocument({ url, withCredentials: true, cMapUrl: "/pdfjs/cmaps/", cMapPacked: true, standardFontDataUrl: "/pdfjs/standard_fonts/", wasmUrl: "/pdfjs/wasm/" });
    task.promise.then(setDoc, (e) => {
      console.warn(e);
      onFail();
    });
    return () => void task.destroy();
  }, [url, onFail]);
  useEffect(() => {
    if (!box.current) return;
    const ro = new ResizeObserver(([e]) => setWidth(Math.min(960, e.contentRect.width - 32)));
    ro.observe(box.current);
    return () => ro.disconnect();
  }, []);
  return (
    <div className="v-pdf" ref={box} tabIndex={0}>
      {!doc && <div className="v-loading">{t("files.viewer.opening_pdf", "Opening the PDF…")}</div>}
      {doc && width > 0 && Array.from({ length: doc.numPages }, (_, i) => <Page key={i} doc={doc} n={i + 1} width={width} />)}
    </div>
  );
}

function Page({ doc, n, width }: { doc: pdfjs.PDFDocumentProxy; n: number; width: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [ratio, setRatio] = useState(1.294);
  const [seen, setSeen] = useState(n <= 2);
  useEffect(() => {
    const el = canvas.current;
    if (!el || seen) return;
    const io = new IntersectionObserver(([e]) => e.isIntersecting && setSeen(true), { rootMargin: "600px 0px" });
    io.observe(el);
    return () => io.disconnect();
  }, [seen]);
  useEffect(() => {
    if (!seen) return;
    let task: pdfjs.RenderTask | null = null;
    let live = true;
    void doc.getPage(n).then((page) => {
      if (!live || !canvas.current) return;
      const base = page.getViewport({ scale: 1 });
      setRatio(base.height / base.width);
      const scale = (width / base.width) * Math.min(2, devicePixelRatio || 1);
      const vp = page.getViewport({ scale });
      const c = canvas.current;
      c.width = Math.floor(vp.width);
      c.height = Math.floor(vp.height);
      task = page.render({ canvas: c, viewport: vp });
      task.promise.catch(() => {});
    });
    return () => {
      live = false;
      task?.cancel();
    };
  }, [doc, n, width, seen]);
  return <canvas ref={canvas} className="pdf-page" style={{ width, height: width * ratio }} aria-label={t("files.viewer.page", "Page {n, number}", { n })} />;
}

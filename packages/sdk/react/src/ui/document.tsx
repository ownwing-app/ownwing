// The `document` block (packages/contracts/ui/README.md § 4.8): an embedded viewer for one PDF or image, inside the page.
// The file is fetched with the person's session when the block first becomes visible, kept in memory and never
// cached offline. PDFs go to pdf-pages.tsx (pdf.js, loaded the first time one appears); images are an <img> of a
// blob URL with CSS zoom and pan. Download, share and print go through the browser.
import { lazy, Suspense, useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { str } from "@ownwing/sdk/ui";
import { getPath, isLocalPath, truthyJson } from "../runtime/values.ts";
import { Frame } from "./frame.tsx";
import { register, type BlockProps } from "./block.tsx";
import { useApp, useEval, useScreen } from "./context.tsx";
import { Icon } from "./icons.tsx";
import { t } from "../i18n/index.ts";
import type { PdfFailure } from "./pdf-pages.tsx";

export const LIMITS = { pdf: 25 * 1024 * 1024, image: 10 * 1024 * 1024 };
export const MIN_ZOOM = 0.5;
export const MAX_ZOOM = 5;
const loadPdf = () => import("./pdf-pages.tsx");
const PdfPages = lazy(loadPdf);

export type Kind = "pdf" | "image";
export type Failure = "locked" | "offline" | "size" | "type" | "http" | "redirect" | PdfFailure;

export class DocError extends Error {
  constructor(public why: Failure) {
    super(why);
  }
}
const IMAGE_TYPE = /^image\/(png|jpeg|gif|webp)\s*(;|$)/i;
/** Does the answer's Content-Type belong to the kind? (never SVG) */
export const typeMatches = (kind: Kind, type: string | null) => (kind === "pdf" ? /^application\/pdf\s*(;|$)/i.test(type ?? "") : IMAGE_TYPE.test(type ?? ""));
export const clampZoom = (z: number) => Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, z));
const EXT: Record<string, string> = { "image/png": "png", "image/jpeg": "jpg", "image/gif": "gif", "image/webp": "webp", "application/pdf": "pdf" };

/** The file name of a download or share: the title with the extension of its type. */
export function fileName(title: string, type: string): string {
  // eslint-disable-next-line no-control-regex
  const base = title.replace(/[\\/:*?"<>|\u0000-\u001f]+/g, "_").trim().slice(0, 120) || "document";
  const ext = EXT[type.split(";")[0]!.trim().toLowerCase()] ?? "bin";
  return base.toLowerCase().endsWith(`.${ext}`) ? base : `${base}.${ext}`;
}

/** `src` as a request (revision 3): a path alone is a GET. */
export interface DocRequest {
  path: string;
  method: string;
  body?: unknown;
}
export function readRequest(v: unknown): DocRequest | null {
  if (typeof v === "string") return isLocalPath(v) ? { path: v, method: "GET" } : null;
  if (v && typeof v === "object" && !Array.isArray(v)) {
    const o = v as { path?: unknown; method?: unknown; body?: unknown };
    if (!isLocalPath(o.path)) return null;
    const m = typeof o.method === "string" ? o.method.toUpperCase() : "GET";
    return { path: o.path, method: m, body: o.body };
  }
  return null;
}

async function fetchFile(url: string, headers: Record<string, string>, kind: Kind, signal: AbortSignal, req?: DocRequest): Promise<{ bytes: Uint8Array; type: string }> {
  let res: Response;
  try {
    const withBody = req && req.method !== "GET" && req.body !== undefined;
    res = await fetch(url, { method: req?.method ?? "GET", headers: withBody ? { ...headers, "Content-Type": "application/json" } : headers, body: withBody ? JSON.stringify(req.body) : undefined, credentials: "same-origin", redirect: "follow", signal });
  } catch (e) {
    if ((e as Error).name === "AbortError") throw e;
    throw new DocError("offline");
  }
  // a redirect to another host is never followed
  if (res.url && new URL(res.url, location.href).origin !== new URL(url, location.href).origin) throw new DocError("redirect");
  if (!res.ok) throw new DocError("http");
  const type = res.headers.get("Content-Type");
  if (!typeMatches(kind, type)) throw new DocError("type");
  const limit = LIMITS[kind];
  const declared = Number(res.headers.get("Content-Length"));
  if (declared > limit) throw new DocError("size");
  const reader = res.body?.getReader();
  if (!reader) {
    const buf = new Uint8Array(await res.arrayBuffer());
    if (buf.length > limit) throw new DocError("size");
    return { bytes: buf, type: type! };
  }
  const chunks: Uint8Array[] = [];
  let n = 0;
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    n += value.length;
    if (n > limit) {
      void reader.cancel();
      throw new DocError("size");
    }
    chunks.push(value);
  }
  const bytes = new Uint8Array(n);
  let o = 0;
  for (const c of chunks) {
    bytes.set(c, o);
    o += c.length;
  }
  return { bytes, type: type! };
}

function reasonText(why: Failure, kind: Kind): string {
  switch (why) {
    case "locked": return t("ui.document.notUnlocked", "Not unlocked");
    case "size": return t("ui.document.tooLarge", "Too large (limit {mb} MB)", { mb: LIMITS[kind] / 1024 / 1024 });
    case "password": return t("ui.document.password", "Password-protected documents can't be shown");
    case "offline": return t("ui.document.offline", "You're offline");
    case "pages": return t("ui.document.tooManyPages", "Too many pages (limit {n})", { n: 500 });
    case "type": return t("ui.document.wrongType", "This isn't the kind of file expected");
    default: return t("ui.document.failed", "The file couldn't be loaded");
  }
}

type Bar = { zoom: boolean; pages: boolean; download: boolean; share: boolean; print: boolean };

function Document({ block }: BlockProps) {
  const x = useEval();
  const { client } = useApp();
  const { ctrl, snap } = useScreen();
  const wrap = useRef<HTMLDivElement | null>(null);
  const root = useRef<HTMLElement | null>(null);
  const pageField = useRef<HTMLInputElement | null>(null);
  const kind: Kind = x.val(block.kind) === "image" ? "image" : "pdf";
  const srcValue = x.deep(block.src);
  const requestKey = JSON.stringify(readRequest(srcValue));
  const { host } = useScreen();
  const stepUp = truthyJson(x.val(block.stepUp));
  const reason = block.reason === undefined ? undefined : str(x.val(block.reason));
  // the evaluated request settles 250 ms after it last changed; the pages on screen stay until the new ones arrive
  const [settled, setSettled] = useState(requestKey);
  useEffect(() => {
    if (requestKey === settled) return;
    const h = setTimeout(() => setSettled(requestKey), 250);
    return () => clearTimeout(h);
  }, [requestKey, settled]);
  const title = str(x.val(block.title)) || t("ui.document.untitled", "Document");
  const tbv = x.deep(block.toolbar);
  const bar: Bar | null =
    tbv === false ? null : {
      zoom: !(tbv && typeof tbv === "object" && !Array.isArray(tbv)) || tbv.zoom === undefined || truthyJson(tbv.zoom),
      pages: kind === "pdf" && (!(tbv && typeof tbv === "object" && !Array.isArray(tbv)) || tbv.pages === undefined || truthyJson(tbv.pages)),
      download: !(tbv && typeof tbv === "object" && !Array.isArray(tbv)) || tbv.download === undefined || truthyJson(tbv.download),
      share: typeof navigator !== "undefined" && "canShare" in navigator && (!(tbv && typeof tbv === "object" && !Array.isArray(tbv)) || tbv.share === undefined || truthyJson(tbv.share)),
      print: !(tbv && typeof tbv === "object" && !Array.isArray(tbv)) || tbv.print === undefined || truthyJson(tbv.print),
    };
  const heightV = x.val(block.height);
  const scrolls = typeof heightV === "number" || heightV === "fill";

  // fetch when the block first becomes visible
  const [started, setStarted] = useState(false);
  useEffect(() => {
    if (kind === "pdf") void loadPdf();
    const el = root.current;
    if (!el || typeof IntersectionObserver === "undefined") return setStarted(true);
    const io = new IntersectionObserver((es) => es.some((e) => e.isIntersecting) && (setStarted(true), io.disconnect()), { rootMargin: "200px" });
    io.observe(el);
    return () => io.disconnect();
  }, [kind]);

  const [file, setFile] = useState<{ bytes: Uint8Array; type: string; url: string } | null>(null);
  const [error, setError] = useState<Failure | null>(null);
  const [attempt, setAttempt] = useState(0);
  const shownUrl = useRef<string | null>(null);
  useEffect(() => () => {
    if (shownUrl.current) URL.revokeObjectURL(shownUrl.current);
  }, []);
  const hostRef = useRef(host);
  hostRef.current = host;
  useEffect(() => {
    if (!started) return;
    const req = readRequest(JSON.parse(settled) as unknown);
    if (!req) {
      setError("http");
      return;
    }
    const ctl = new AbortController();
    setError(null);
    void (async () => {
      try {
        if (stepUp && !(await hostRef.current.stepUp(reason, { actions: [], scope: {}, block: String(block.id ?? "document") }))) return setError("locked");
        const f = await fetchFile(client.url(req.path), client.headers({ Accept: kind === "pdf" ? "application/pdf" : "image/*" }), kind, ctl.signal, req);
        if (ctl.signal.aborted) return;
        const url = URL.createObjectURL(new Blob([f.bytes.slice().buffer], { type: f.type }));
        if (shownUrl.current) URL.revokeObjectURL(shownUrl.current);
        shownUrl.current = url;
        setFile({ ...f, url });
      } catch (e) {
        if ((e as Error).name !== "AbortError") setError(e instanceof DocError ? e.why : "http");
      }
    })();
    return () => ctl.abort();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [started, settled, kind, client, attempt, stepUp]);

  // zoom, pages, the bound page
  const [zoom, setZoom] = useState(1);
  const [pages, setPages] = useState(0);
  const [current, setCurrent] = useState(1);
  const [goTo, setGoTo] = useState<{ page: number; seq: number } | null>(null);
  const [pageText, setPageText] = useState<string | null>(null);
  const pagePath = kind === "pdf" && typeof block.page === "string" ? block.page : undefined;
  const bound = pagePath ? getPath(snap.state, pagePath) : null;
  const written = useRef(1);
  const onCurrent = useCallback(
    (n: number) => {
      setCurrent(n);
      if (pagePath && written.current !== n) {
        written.current = n;
        ctrl.setState(pagePath, n);
      }
    },
    [pagePath, ctrl],
  );
  useEffect(() => {
    // a `set` of the page scrolls to it (out of range is clamped)
    if (typeof bound !== "number" || !pages || bound === written.current) return;
    const n = Math.max(1, Math.min(pages, Math.round(bound)));
    written.current = n;
    setGoTo((g) => ({ page: n, seq: (g?.seq ?? 0) + 1 }));
  }, [bound, pages]);
  const jump = (n: number) => pages && setGoTo((g) => ({ page: Math.max(1, Math.min(pages, n)), seq: (g?.seq ?? 0) + 1 }));
  const zoomBy = (f: number) => setZoom((z) => clampZoom(z * f));

  // ctrl/⌘ + wheel zooms, a double tap or click toggles fit and 2×
  useEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      setZoom((z) => clampZoom(z * Math.exp(-e.deltaY * 0.01)));
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  }, [file]);
  // a two-finger pinch zooms (touch); the wrapper owns it for both kinds
  useEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const pts = new Map<number, { x: number; y: number }>();
    let start: { d: number; z: number } | null = null;
    const gap = () => {
      const [a, b] = [...pts.values()] as [{ x: number; y: number }, { x: number; y: number }];
      return Math.hypot(a.x - b.x, a.y - b.y) || 1;
    };
    const down = (e: PointerEvent) => {
      if (e.pointerType !== "touch") return;
      pts.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (pts.size === 2) setZoom((z) => ((start = { d: gap(), z }), z));
    };
    const move = (e: PointerEvent) => {
      if (!pts.has(e.pointerId)) return;
      pts.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (pts.size === 2 && start) setZoom(clampZoom(start.z * (gap() / start.d)));
    };
    const up = (e: PointerEvent) => {
      pts.delete(e.pointerId);
      if (pts.size < 2) start = null;
    };
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
    return () => {
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
  }, [file]);

  // image pan
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const dragging = useRef<{ x: number; y: number; px: number; py: number } | null>(null);
  useEffect(() => {
    if (zoom <= 1) setPan({ x: 0, y: 0 });
  }, [zoom]);

  const act = {
    download: () => {
      if (!file) return;
      const a = document.createElement("a");
      a.href = file.url;
      a.download = fileName(title, file.type);
      document.body.appendChild(a);
      a.click();
      a.remove();
    },
    share: async () => {
      if (!file) return;
      const f = new File([file.bytes.slice().buffer], fileName(title, file.type), { type: file.type.split(";")[0]! });
      try {
        if (navigator.canShare?.({ files: [f] })) await navigator.share({ files: [f], title });
      } catch {
        /* dismissed */
      }
    },
    print: () => {
      if (!file) return;
      const frame = document.createElement("iframe");
      frame.setAttribute("aria-hidden", "true");
      frame.title = title;
      frame.style.cssText = "position:fixed;width:0;height:0;border:0;visibility:hidden";
      frame.src = file.url;
      frame.onload = () => {
        try {
          frame.contentWindow?.focus();
          frame.contentWindow?.print();
        } finally {
          setTimeout(() => frame.remove(), 60_000);
        }
      };
      document.body.appendChild(frame);
    },
  };

  const onKey = (e: KeyboardEvent<HTMLElement>) => {
    const tag = (e.target as HTMLElement).tagName;
    if (tag === "INPUT" || tag === "BUTTON") return;
    const scroller = scrolls ? wrap.current : null;
    const by = (dy: number) => (scroller ? scroller.scrollBy({ top: dy }) : window.scrollBy({ top: dy }));
    const vh = scroller ? scroller.clientHeight : window.innerHeight;
    switch (e.key) {
      case "PageDown": by(vh * 0.9); break;
      case "PageUp": by(-vh * 0.9); break;
      case " ": by(e.shiftKey ? -vh * 0.9 : vh * 0.9); break;
      case "Home": if (kind === "pdf") jump(1); else return; break;
      case "End": if (kind === "pdf") jump(pages); else return; break;
      case "+": case "=": zoomBy(1.25); break;
      case "-": zoomBy(0.8); break;
      case "0": setZoom(1); break;
      case "g": case "G": if (!pageField.current) return; pageField.current.focus(); pageField.current.select(); break;
      default: return;
    }
    e.preventDefault();
  };

  const btn = (label: string, icon: string | null, onClick: () => void, text?: string, disabled?: boolean) => (
    <button type="button" className="ow-doc-btn" aria-label={label} title={label} disabled={disabled} onClick={onClick}>
      {icon ? <Icon name={icon} size={18} /> : null}
      {text ? <span>{text}</span> : null}
    </button>
  );
  const ready = !!file && !error;
  const toolbar: ReactNode = bar && (bar.zoom || bar.pages || bar.download || bar.share || bar.print) ? (
    <div className="ow-doc-bar" role="toolbar" aria-label={t("ui.document.toolbar", "Document tools")}>
      {bar.zoom ? (
        <>
          {btn(t("ui.document.zoomOut", "Zoom out"), "remove", () => zoomBy(0.8), undefined, !ready || zoom <= MIN_ZOOM)}
          <span className="ow-doc-zoom" aria-live="off">{Math.round(zoom * 100)}%</span>
          {btn(t("ui.document.zoomIn", "Zoom in"), "add", () => zoomBy(1.25), undefined, !ready || zoom >= MAX_ZOOM)}
          {btn(t("ui.document.fit", "Fit to width"), null, () => setZoom(1), t("ui.document.fitShort", "Fit"), !ready)}
        </>
      ) : null}
      {bar.pages && pages ? (
        <span className="ow-doc-pages">
          <input
            ref={pageField}
            className="ow-doc-page-input"
            inputMode="numeric"
            aria-label={t("ui.document.pageField", "Page number")}
            value={pageText ?? String(current)}
            size={Math.max(1, String(pages).length)}
            onFocus={(e) => e.currentTarget.select()}
            onChange={(e) => setPageText(e.target.value.replace(/\D/g, ""))}
            onBlur={() => setPageText(null)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                const n = Number(pageText);
                if (n) jump(n);
                setPageText(null);
                e.currentTarget.blur();
              }
              e.stopPropagation();
            }}
          />
          <span aria-hidden="true">/ {pages}</span>
          <span className="ow-sr">{t("ui.document.ofTotal", "of {total}", { total: pages })}</span>
        </span>
      ) : null}
      <span className="ow-doc-gap" />
      {bar.download ? btn(t("ui.document.download", "Download"), "download", act.download, undefined, !ready) : null}
      {bar.share ? btn(t("ui.document.share", "Share"), "share", () => void act.share(), undefined, !ready) : null}
      {bar.print ? btn(t("ui.document.print", "Print"), null, act.print, t("ui.document.print", "Print"), !ready) : null}
    </div>
  ) : null;

  let body: ReactNode;
  if (error) {
    body = (
      <div className="ow-doc-state is-error" role="alert">
        <Icon name="doc" size={32} />
        <strong>{t("ui.document.cant", "Can't show this document")}</strong>
        <span className="ow-doc-reason">{reasonText(error, kind)}</span>
        <button type="button" className="ow-btn is-secondary is-small" onClick={() => setAttempt((n) => n + 1)}>{t("ui.document.retry", "Retry")}</button>
      </div>
    );
  } else if (!file) {
    body = (
      <div className="ow-doc-state" role="status" aria-label={t("ui.loading", "Loading")}>
        <span className="ow-spinner" />
      </div>
    );
  } else if (kind === "pdf") {
    body = (
      <Suspense fallback={<div className="ow-doc-state"><span className="ow-spinner" /></div>}>
        <PdfPages
          data={file.bytes}
          zoom={zoom}
          wrapRef={wrap}
          goTo={goTo}
          onLoaded={setPages}
          onCurrent={onCurrent}
          onFail={(why) => setError(why)}
        />
      </Suspense>
    );
  } else {
    body = (
      <div
        className="ow-doc-image"
        style={{ cursor: zoom > 1 ? "grab" : undefined, touchAction: zoom > 1 ? "none" : undefined }}
        onDoubleClick={() => setZoom((z) => (z > 1 ? 1 : 2))}
        onPointerDown={(e) => {
          if (zoom <= 1) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          dragging.current = { x: e.clientX, y: e.clientY, px: pan.x, py: pan.y };
        }}
        onPointerMove={(e) => {
          const d = dragging.current;
          if (d) setPan({ x: d.px + e.clientX - d.x, y: d.py + e.clientY - d.y });
        }}
        onPointerUp={() => void (dragging.current = null)}
        onPointerCancel={() => void (dragging.current = null)}
      >
        <img src={file.url} alt={title} draggable={false} style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }} />
      </div>
    );
  }

  const { onTap: _t, onLongPress: _l, onDrag: _d, onPinch: _p, ...rest } = block;
  void _t; void _l; void _d; void _p;
  return (
    <Frame
      block={{ ...rest, a11y: { ...block.a11y, label: undefined } }}
      role="document"
      elRef={(n) => void (root.current = n)}
      className={`ow-document is-${kind}${scrolls ? " is-scrolls" : ""}`}
      attrs={{
        "aria-label": block.a11y?.label !== undefined ? String(x.val(block.a11y.label) ?? "") : title,
        tabIndex: 0,
        onKeyDown: onKey,
      }}
    >
      {toolbar}
      <div ref={wrap} className="ow-doc-body" data-state={error ? "error" : file ? "ready" : "loading"}>{body}</div>
    </Frame>
  );
}

register({ document: Document });

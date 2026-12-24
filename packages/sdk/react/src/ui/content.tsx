// Primitives that draw: text, image, icon, shape, path (packages/contracts/ui/README.md § 4.2).
import { useContext, useEffect, useId, useRef, useState, type CSSProperties } from "react";
import { evaluate, pathProblem, str, type Env, type Json } from "@ownwing/sdk/ui";
import { countAt, countDuration } from "../runtime/count.ts";
import { color, radius, textColor, TEXT_STYLES, WEIGHTS } from "../runtime/style.ts";
import { fillSvg, patternSvg, readFill } from "../runtime/fill.ts";
import { isLocalPath, isMap, truthyJson, warn } from "../runtime/values.ts";
import { Frame } from "./frame.tsx";
import { register, type BlockProps } from "./block.tsx";
import { LayoutContext, useApp, useEval } from "./context.tsx";
import { Icon } from "./icons.tsx";

export function textStyle(x: ReturnType<typeof useEval>, block: BlockProps["block"], dflt = "body"): CSSProperties {
  const ts = TEXT_STYLES[String(x.val(block.style) ?? dflt)] ?? TEXT_STYLES[dflt]!;
  const w = x.val(block.weight);
  const asked = typeof w === "string" ? WEIGHTS[w] : undefined;
  // the display face has one weight, 800: a title asked for lighter is set in the reading face
  const display = ts.display === true && (asked === undefined || asked >= 600);
  const s: CSSProperties = { fontSize: ts.size, fontWeight: display ? 800 : (asked ?? ts.weight), lineHeight: ts.lh, color: textColor(x.val(block.color)) ?? "var(--ink)" };
  if (display) s.fontFamily = "var(--display)";
  const align = x.val(block.align);
  if (align === "start" || align === "center" || align === "end") s.textAlign = align;
  if (truthyJson(x.val(block.italic))) s.fontStyle = "italic";
  if (truthyJson(x.val(block.strike))) s.textDecoration = "line-through";
  if (truthyJson(x.val(block.monospacedDigits))) s.fontVariantNumeric = "tabular-nums";
  if (ts.size >= 20) s.letterSpacing = ts.size >= 40 ? "-0.03em" : "-0.02em";
  const lines = x.val(block.lines);
  if (typeof lines === "number" && lines > 0) Object.assign(s, { display: "-webkit-box", WebkitBoxOrient: "vertical", WebkitLineClamp: Math.floor(lines), overflow: "hidden", overflowWrap: "anywhere" });
  if (truthyJson(x.val(block.selectable))) s.userSelect = "text";
  return s;
}

const formatCount = (v: number | null, format: Json, env: Env): string => {
  if (v === null) return "";
  const r = evaluate("formatNumber(v, o)", { v, o: isMap(format) ? format : {} }, env);
  return typeof r.value === "string" ? r.value : String(v);
};

/** `text.count` (README § 4.12.6): the final number is what a screen reader gets; the sighted see it count. */
function CountText({ block }: BlockProps) {
  const x = useEval();
  const { reducedMotion } = useApp();
  const layout = useContext(LayoutContext);
  const c = x.deep(block.count) as Record<string, Json>;
  const value = typeof c.value === "number" && Number.isFinite(c.value) ? c.value : null;
  const format = (c.format ?? {}) as Json;
  const duration = countDuration(c.duration);
  const finalText = formatCount(value, format, x.env);
  const [shown, setShown] = useState(finalText);
  const last = useRef<number | null>(null);
  const formatKey = JSON.stringify(format);
  useEffect(() => {
    const from = last.current;
    last.current = value;
    if (value === null || from === null || from === value || reducedMotion || duration === 0 || document.hidden) {
      setShown(finalText);
      return;
    }
    let raf = 0;
    const t0 = performance.now();
    const step = (now: number) => {
      const at = countAt(from, value, now - t0, duration);
      setShown(at === value ? finalText : formatCount(at, JSON.parse(formatKey) as Json, x.env));
      if (at !== value) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
    // a new number starts a count; the format and the language only re-draw it
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value, formatKey, duration, reducedMotion, finalText]);
  const aligned = (x.val(block.align) === "center" || x.val(block.align) === "end") && layout.axis === "col" && block.maxWidth === undefined; // one with a widest of its own stays where its stack puts it
  return (
    <Frame block={block} as="p" className="ow-text ow-counting" style={{ margin: 0, ...(aligned ? { alignSelf: "stretch" } : {}), ...textStyle(x, block), fontVariantNumeric: "tabular-nums" }}>
      <span aria-hidden>{shown}</span>
      <span className="ow-sr">{finalText}</span>
    </Frame>
  );
}

function Text({ block }: BlockProps) {
  return isMap(block.count as Json) ? <CountText block={block} /> : <PlainText block={block} />;
}

function PlainText({ block }: BlockProps) {
  const x = useEval();
  const layout = useContext(LayoutContext);
  const heading = block.a11y?.role === "header";
  // text aligned to the centre or end takes its parent's width, so the alignment shows
  const aligned = (x.val(block.align) === "center" || x.val(block.align) === "end") && layout.axis === "col" && block.maxWidth === undefined; // one with a widest of its own stays where its stack puts it
  return (
    <Frame block={block} as={heading ? "h2" : "p"} className="ow-text" style={{ margin: 0, ...(aligned ? { alignSelf: "stretch" } : {}), ...textStyle(x, block) }}>
      {str(x.val(block.text))}
    </Frame>
  );
}

/** A path on this app (the cookie goes with it) or an https address; nothing else is loaded. */
export function useSrc() {
  const { client } = useApp();
  return (src: unknown): string | null => {
    if (typeof src !== "string") return null;
    if (isLocalPath(src)) return client.url(src);
    return /^https:\/\//i.test(src) ? src : null;
  };
}

function Image({ block }: BlockProps) {
  const x = useEval();
  const srcOf = useSrc();
  const src = srcOf(x.val(block.src));
  const [failed, setFailed] = useState(false);
  const decorative = block.decorative === true;
  const alt = decorative ? "" : String(x.val(block.alt) ?? "");
  const fit = x.val(block.fit) === "fit" ? "contain" : "cover";
  return (
    <Frame block={block} className="ow-image" style={{ position: "relative", overflow: "hidden", background: "var(--well)", minWidth: 0 }} attrs={decorative ? { "aria-hidden": true } : undefined}>
      {src && !failed ? (
        <img src={src} alt={alt} loading="lazy" decoding="async" onError={() => setFailed(true)} style={{ width: "100%", height: "100%", objectFit: fit, display: "block" }} />
      ) : (
        <span className="ow-image-ph" role={decorative ? undefined : "img"} aria-label={decorative ? undefined : alt}>
          <Icon name={typeof block.placeholder === "string" ? block.placeholder : "image"} size={24} />
        </span>
      )}
    </Frame>
  );
}

function IconBlock({ block }: BlockProps) {
  const x = useEval();
  const size = x.val(block.size);
  const label = block.label === undefined ? undefined : String(x.val(block.label));
  return (
    <Frame block={block} as="span" className="ow-iconblock" style={{ color: textColor(x.val(block.color)) ?? "var(--ink)", display: "inline-flex", flexShrink: 0 }}>
      <Icon name={String(x.val(block.name))} size={typeof size === "number" ? size : 22} label={label} />
    </Frame>
  );
}

function Shape({ block }: BlockProps) {
  const x = useEval();
  const kind = String(x.val(block.shape) ?? "rect");
  const stroke = color(x.val(block.stroke));
  const sw = typeof x.val(block.strokeWidth) === "number" ? (x.val(block.strokeWidth) as number) : 1;
  const style: CSSProperties = { boxSizing: "border-box", minWidth: 0, minHeight: 0 };
  if (stroke) style.border = `${sw}px ${Array.isArray(block.dash) ? "dashed" : "solid"} ${stroke}`;
  style.borderRadius = kind === "circle" ? "50%" : kind === "capsule" ? 9999 : kind === "rounded" ? (radius(x.val(block.radius)) ?? 14) : 0;
  const sized = block.width !== undefined || block.height !== undefined || block.frame !== undefined || block.aspectRatio !== undefined;
  return <Frame block={block} className="ow-shape" style={style} paint={x.deep(block.fill)} attrs={{ "data-fill": sized ? undefined : "", "aria-hidden": block.a11y?.label ? undefined : true }} />;
}

/** A pattern fill's `<pattern>` (README § 3, Pattern fills). */
export function SvgPatternDef({ id, p }: { id: string; p: ReturnType<typeof patternSvg> }) {
  return (
    <pattern id={id} {...p.attrs}>
      {p.marks.map((m, i) => (m.tag === "rect" ? <rect key={i} {...m.attrs} /> : m.tag === "line" ? <line key={i} {...m.attrs} /> : <circle key={i} {...m.attrs} />))}
    </pattern>
  );
}

/** The path data, or nothing for data that doesn't parse (an expression over data that hasn't arrived yet): the browser would log it. */
function pathD(v: unknown): string {
  const d = typeof v === "string" ? v : "";
  if (!d) return "";
  const bad = pathProblem(d);
  if (bad === null) return d;
  warn(`path: d ${bad}: nothing is drawn`);
  return "";
}

function PathBlock({ block }: BlockProps) {
  const x = useEval();
  const vb = Array.isArray(x.val(block.viewBox)) ? (x.val(block.viewBox) as number[]) : [24, 24];
  const sw = typeof x.val(block.strokeWidth) === "number" ? (x.val(block.strokeWidth) as number) : 1;
  const { rtl } = useApp();
  const gid = `g${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const f = block.fill === undefined ? null : readFill(x.deep(block.fill), warn);
  const gradient = f?.kind === "gradient" ? fillSvg(f, rtl) : null;
  const pattern = f?.kind === "pattern" ? patternSvg(f.pattern, rtl) : null;
  const fill = gradient || pattern ? `url(#${gid})` : f ? color(f.value as string) : undefined;
  const stroke = color(x.val(block.stroke));
  return (
    <Frame block={block} className="ow-path" style={{ display: "flex", minWidth: 0 }} attrs={{ "aria-hidden": block.a11y?.label ? undefined : true }}>
      <svg viewBox={`0 0 ${vb[0]} ${vb[1]}`} width="100%" height="100%" style={{ display: "block", overflow: "visible", aspectRatio: `${vb[0]} / ${vb[1]}` }} preserveAspectRatio="xMidYMid meet">
        {pattern ? <defs><SvgPatternDef id={gid} p={pattern} /></defs> : null}
        {gradient ? (
          <defs>
            {gradient.tag === "linearGradient" ? (
              <linearGradient id={gid} {...gradient.attrs}>{gradient.stops.map((st, i) => <stop key={i} offset={st.offset} style={{ stopColor: st.color }} />)}</linearGradient>
            ) : (
              <radialGradient id={gid} {...gradient.attrs}>{gradient.stops.map((st, i) => <stop key={i} offset={st.offset} style={{ stopColor: st.color }} />)}</radialGradient>
            )}
          </defs>
        ) : null}
        <path d={pathD(x.val(block.d))} fill={fill ?? "none"} stroke={stroke ?? "none"} strokeWidth={sw} strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    </Frame>
  );
}

function Media({ block }: BlockProps) {
  const x = useEval();
  const srcOf = useSrc();
  const kind = String(x.val(block.kind));
  const src = srcOf(x.val(block.src));
  const poster = block.poster === undefined ? undefined : (srcOf(x.val(block.poster)) ?? undefined);
  const title = block.title === undefined ? "" : str(x.val(block.title));
  const controls = block.controls === undefined || truthyJson(x.val(block.controls));
  const autoplay = truthyJson(x.val(block.autoplay));
  const loop = truthyJson(x.val(block.loop));
  let body;
  if (!src) body = <span className="ow-image-ph"><Icon name="image" size={24} /></span>;
  else if (kind === "image") body = <img src={src} alt={str(x.val(block.alt))} loading="lazy" style={{ width: "100%", display: "block" }} />;
  else if (kind === "video") body = <video src={src} poster={poster} controls={controls} autoPlay={autoplay} muted={autoplay} loop={loop} playsInline preload="metadata" aria-label={title || undefined} style={{ width: "100%", display: "block" }} />;
  else if (kind === "audio") body = <audio src={src} controls={controls} autoPlay={autoplay} muted={autoplay} loop={loop} aria-label={title || undefined} style={{ width: "100%" }} />;
  else
    body = (
      <a className="ow-btn is-secondary" href={src} target="_blank" rel="noopener noreferrer">
        <Icon name="description" size={18} />
        <span>{title || str(x.val(block.src))}</span>
      </a>
    );
  return <Frame block={block} className="ow-media">{body}</Frame>;
}

register({ text: Text, image: Image, icon: IconBlock, shape: Shape, path: PathBlock, media: Media });

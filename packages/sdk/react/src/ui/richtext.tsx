// The `richtext` block (packages/contracts/ui/README.md § 4.10): a document of the limited format drawn as React
// elements, never as HTML. Unknown nodes and properties are dropped; every href and src is re-checked here.
import { Fragment, useState, type CSSProperties, type ReactNode } from "react";
import { isMap, truthyJson } from "../runtime/values.ts";
import { Budget, RT, align, imageSrc, linkHref, runColor } from "../runtime/richtext.ts";
import { Frame } from "./frame.tsx";
import { register, type BlockProps } from "./block.tsx";
import { useApp, useEval } from "./context.tsx";
import { tr } from "../i18n/index.ts";

type Node = Record<string, unknown>;
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const MARKERS = ["•", "◦", "▪"];

function inlines(items: unknown, b: Budget, max: number): ReactNode[] {
  const out: ReactNode[] = [];
  list(items).slice(0, max).forEach((n, i) => {
    if (!b.take()) return;
    if (typeof n === "string") return void out.push(n.slice(0, RT.run));
    if (!isMap(n as never)) return;
    const node = n as Node;
    if (node.type === "br") return void out.push(<br key={i} />);
    if (node.type === "text" && typeof node.text === "string") {
      let el: ReactNode = node.text.slice(0, RT.run);
      if (node.code === true) el = <code className="ow-rt-code">{el}</code>;
      if (node.bold === true) el = <strong>{el}</strong>;
      if (node.italic === true) el = <em>{el}</em>;
      if (node.underline === true) el = <u>{el}</u>;
      if (node.strike === true) el = <s>{el}</s>;
      const c = runColor(node.color);
      out.push(c ? <span key={i} style={{ color: c }}>{el}</span> : <Fragment key={i}>{el}</Fragment>);
      return;
    }
    if (node.type === "link") {
      const kids = inlines(node.inline, b, RT.linkInlines);
      const href = linkHref(node.href);
      // no valid address: the text is drawn, without a link; the address a person sees is the real one (title)
      out.push(href ? <a key={i} className="ow-rt-link" href={href} title={href} target="_blank" rel="noopener noreferrer nofollow">{kids}</a> : <Fragment key={i}>{kids}</Fragment>);
    }
  });
  return out;
}

function RtImage({ node }: { node: Node }) {
  const { client } = useApp();
  const [failed, setFailed] = useState(false);
  const src = imageSrc(node.src);
  if (!src) return null;
  const decorative = node.decorative === true;
  const alt = decorative ? "" : typeof node.alt === "string" ? node.alt.slice(0, 500) : "";
  const a = align(node.align);
  const w = typeof node.width === "number" && node.width > 0 && Number.isFinite(node.width) ? node.width : undefined;
  const margin: CSSProperties = a === "center" ? { marginInline: "auto" } : a === "end" ? { marginInlineStart: "auto" } : {};
  const style: CSSProperties = { display: "block", maxWidth: "100%", height: "auto", borderRadius: 8, ...margin, ...(w ? { width: w } : {}) };
  if (failed) return <div className="ow-rt-img-ph" role={decorative ? undefined : "img"} aria-label={decorative ? undefined : alt} style={{ ...margin, width: w ?? 160 }} />;
  return <img src={src.kind === "data" ? src.src : client.url(src.src)} alt={alt} loading="lazy" decoding="async" referrerPolicy="no-referrer" onError={() => setFailed(true)} style={style} />;
}

function blocks(items: unknown, b: Budget, depth: number, nf: (n: number) => string): ReactNode[] {
  const out: ReactNode[] = [];
  if (depth > RT.depth) return out;
  list(items).forEach((n, i) => {
    if (!isMap(n as never) || !b.take()) return;
    const node = n as Node;
    const al = align(node.align);
    const st: CSSProperties | undefined = al ? { textAlign: al } : undefined;
    switch (node.type) {
      case "paragraph":
        out.push(<p key={i} className="ow-rt-p" style={st}>{inlines(node.inline, b, RT.inlines)}</p>);
        break;
      case "heading": {
        const lv = node.level === 1 || node.level === 2 || node.level === 3 ? node.level : 3;
        const H = (`h${lv}`) as "h1" | "h2" | "h3";
        out.push(<H key={i} className={`ow-rt-h ow-rt-h${lv}`} style={st}>{inlines(node.inline, b, RT.inlines)}</H>);
        break;
      }
      case "bulletList":
      case "numberedList": {
        const ordered = node.type === "numberedList";
        const start = ordered && typeof node.start === "number" && Number.isFinite(node.start) ? Math.floor(node.start) : 1;
        const ListTag = ordered ? "ol" : "ul";
        out.push(
          <ListTag key={i} className="ow-rt-list" {...(ordered ? { start } : {})}>
            {list(node.items).slice(0, RT.items).map((it, k) => {
              if (!isMap(it as never) || !b.take()) return null;
              return (
                <li key={k}>
                  <span className="ow-rt-marker" aria-hidden="true">{ordered ? `${nf(start + k)}.` : MARKERS[Math.min(depth - 1, 2)]}</span>
                  <div className="ow-rt-item">{blocks((it as Node).blocks, b, depth + 1, nf)}</div>
                </li>
              );
            })}
          </ListTag>,
        );
        break;
      }
      case "quote":
        out.push(<blockquote key={i} className="ow-rt-quote">{blocks(node.blocks, b, depth + 1, nf)}</blockquote>);
        break;
      case "divider":
        out.push(<hr key={i} className="ow-rt-hr" />);
        break;
      case "image": {
        const src = imageSrc(node.src);
        if (src && b.image(src)) out.push(<RtImage key={i} node={node} />);
        break;
      }
      case "table": {
        const header = list(node.header).slice(0, RT.cells);
        const cell = (c: unknown, k: number, th: boolean) => {
          if (!isMap(c as never) || !b.take()) return null;
          const a = align((c as Node).align);
          const content = inlines((c as Node).inline, b, RT.inlines);
          return th ? <th key={k} scope="col" style={a ? { textAlign: a } : undefined}>{content}</th> : <td key={k} style={a ? { textAlign: a } : undefined}>{content}</td>;
        };
        out.push(
          <div key={i} className="ow-rt-tablewrap" tabIndex={0} role="region" aria-label={tr().t("ui.richtext.table", "Table")}>
            <table className="ow-rt-table">
              {header.length ? <thead><tr>{header.map((c, k) => cell(c, k, true))}</tr></thead> : null}
              <tbody>
                {list(node.rows).slice(0, RT.rows).map((row, r) => (
                  <tr key={r}>{list(row).slice(0, RT.cells).map((c, k) => cell(c, k, false))}</tr>
                ))}
              </tbody>
            </table>
          </div>,
        );
        break;
      }
      case "spacer": {
        const size = typeof node.size === "number" && Number.isFinite(node.size) ? Math.max(1, Math.min(RT.spacer, node.size)) : 0;
        if (size) out.push(<div key={i} aria-hidden="true" style={{ height: size }} />);
        break;
      }
    }
  });
  return out;
}

/** A rich text document as React elements (exported for the tests). */
export function renderRichText(content: unknown, nf: (n: number) => string = String): ReactNode[] {
  if (!isMap(content as never)) return [];
  return blocks((content as Node).blocks, new Budget(), 1, nf);
}

function RichText({ block }: BlockProps) {
  const x = useEval();
  const content = x.val(block.content);
  const selectable = block.selectable === undefined || truthyJson(x.val(block.selectable));
  const mw = x.val(block.maxWidth);
  const col = mw === "readable" ? 680 : typeof mw === "number" ? mw : undefined;
  const nf = (n: number) => new Intl.NumberFormat(String(x.env.locale)).format(n);
  return (
    <Frame block={{ ...block, maxWidth: undefined }} className="ow-richtext" style={{ minWidth: 0, userSelect: selectable ? "text" : "none", WebkitUserSelect: selectable ? "text" : "none" }}>
      <div className="ow-rt-col" style={col ? { maxWidth: col } : undefined}>{renderRichText(content, nf)}</div>
    </Frame>
  );
}

register({ richtext: RichText });

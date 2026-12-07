// Rich text for the `richtext` block (packages/contracts/ui/README.md § 4.10): helpers a server uses to turn HTML or
// Markdown into the block's own limited format. The result is data (no HTML survives): an allow-list of
// elements, scripts, styles, event handlers and remote images dropped, links limited to http, https and
// mailto, CSS reduced to a text colour and alignment. The Rust twin (`ownwing::ui::richtext`) gives the same
// output for the same input: `packages/contracts/ui/richtext-vectors.json` holds them to it.
import { parseHex, relativeLuminance } from "./fill.js";
import { RICHTEXT_LIMITS } from "./richtext-limits.js";
import type { RichAlign, RichBlock, RichInline, RichText, RichTextRun } from "./types.js";

/** The images a result may hold: how many, and how many characters of `data:` images. */
class ImageBudget {
  images = 0;
  data = 0;
  take(src: string): boolean {
    if (this.images >= RICHTEXT_LIMITS.images || (src.startsWith("data:") && this.data + src.length > RICHTEXT_LIMITS.dataTotal)) return false;
    this.images++;
    if (src.startsWith("data:")) this.data += src.length;
    return true;
  }
}

export interface RichTextOptions {
  /** A remote image's address in, the path on your extension that serves it out (or null: drop the image). Without it, remote images are dropped. */
  proxyImage?: (url: string) => string | null;
  /** Most nodes in the result (default and ceiling: 2000); the rest of the input is dropped. */
  maxNodes?: number;
}

/** Lower case for ASCII letters only: tag and attribute names are ASCII, and the Rust twin does the same. */
const lc = (s: string) => s.replace(/[A-Z]/g, (c) => c.toLowerCase());

/** The most input looked at, in characters; the rest is dropped. */
export const MAX_INPUT = 2 * 1024 * 1024;
const MAX_OPEN = 256;
const MAX_TEXT = 100000;
const MAX_INLINE = 1000;

const NAMED: Record<string, string> = {
  amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " ", copy: "©", reg: "®", trade: "™", hellip: "…", mdash: "—", ndash: "–",
  lsquo: "‘", rsquo: "’", ldquo: "“", rdquo: "”", bull: "•", euro: "€",
};

/** Code points that never reach a text: controls but tab and newline, DEL and C1, the bidirectional overrides and isolates, the byte order mark. */
function stripped(cp: number): boolean {
  return (cp < 0x20 && cp !== 9 && cp !== 10) || (cp >= 0x7f && cp <= 0x9f) || (cp >= 0x202a && cp <= 0x202e) || (cp >= 0x2066 && cp <= 0x2069) || cp === 0xfeff || cp === 0x200e || cp === 0x200f;
}
function clean(s: string): string {
  let out = "";
  for (const ch of s) if (!stripped(ch.codePointAt(0)!)) out += ch;
  return out;
}
function cut(s: string, n: number): string {
  const cps = [...s];
  return cps.length > n ? cps.slice(0, n).join("") : s;
}

/** `&amp;` and friends (a short list), `&#65;` and `&#x41;`; anything else stays as written. */
export function decodeEntities(s: string): string {
  return s.replace(/&(#[0-9]{1,7}|#[xX][0-9A-Fa-f]{1,6}|[A-Za-z]{2,8});/g, (m, body: string) => {
    if (body[0] !== "#") return Object.hasOwn(NAMED, body) ? NAMED[body]! : m;
    const cp = body[1] === "x" || body[1] === "X" ? parseInt(body.slice(2), 16) : parseInt(body.slice(1), 10);
    if (cp > 0x10ffff || (cp >= 0xd800 && cp <= 0xdfff) || stripped(cp) || cp === 0) return "";
    return String.fromCodePoint(cp);
  });
}

// --- the checks every link, image and colour goes through ----------------------------------------------

/** The address of a link, or null when it isn't an `http:`, `https:` or `mailto:` one (whitespace and control characters, which browsers ignore inside a scheme, are removed first). */
export function safeHref(raw: string): string | null {
  let h = "";
  for (const ch of raw) {
    const cp = ch.codePointAt(0)!;
    if (cp > 0x20 && !(cp >= 0x7f && cp <= 0x9f) && !stripped(cp)) h += ch;
  }
  const m = /^(https?|mailto):/i.exec(h);
  if (!m || [...h].length > 2000) return null;
  const scheme = m[1]!.toLowerCase();
  const rest = h.slice(m[0].length);
  if (scheme === "mailto") return rest.length > 0 ? `mailto:${rest}` : null;
  if (!rest.startsWith("//")) return null;
  const authority = rest.slice(2).split(/[/?#]/, 1)[0]!;
  if (authority === "" || authority.includes("@") || authority.includes("\\")) return null;
  return `${scheme}:${rest}`;
}

/** A path on the extension, or null: it starts with one `/`, has no space and no backslash. */
function safePath(s: string): string | null {
  return /^\/([^/\s\\][^\s\\]*)?$/.test(s) && [...s].length <= 2000 && [...s].every((c) => !stripped(c.codePointAt(0)!)) ? s : null;
}

/** An image's `src` the format allows: an extension path, or a small `data:` png, jpeg, gif or webp. */
function safeSrc(raw: string, opts: RichTextOptions): string | null {
  const s = raw.trim();
  if (s.startsWith("/")) return safePath(s);
  const d = /^data:image\/(png|jpeg|gif|webp);base64,([A-Za-z0-9+/=]+)$/i.exec(s);
  if (d) return s.length <= RICHTEXT_LIMITS.dataImage ? `data:image/${d[1]!.toLowerCase()};base64,${d[2]}` : null;
  if (/^https?:\/\//i.test(s) && opts.proxyImage) {
    const p = opts.proxyImage(s);
    return p ? safePath(p) : null;
  }
  return null;
}

/** `#RGB` or `#RRGGBB` as `#RRGGBB`; null for anything else, and for the near-black and near-white that would vanish in one appearance (the default ink is used instead). */
export function safeColor(raw: string): string | null {
  const v = raw.trim().replace(/\s*!important$/i, "");
  let hex: string | null = null;
  let m = /^#([0-9A-Fa-f]{3})$/.exec(v);
  if (m) hex = "#" + [...m[1]!].map((c) => c + c).join("").toUpperCase();
  m = /^#([0-9A-Fa-f]{6})$/.exec(v);
  if (m) hex = "#" + m[1]!.toUpperCase();
  if (!hex) return null;
  const [r, g, b] = parseHex(hex)!;
  const l = relativeLuminance(r, g, b);
  return l < 0.05 || l > 0.85 ? null : hex;
}

function styleValue(style: string | undefined, prop: string): string | null {
  if (!style) return null;
  let found: string | null = null;
  for (const decl of style.split(";")) {
    const i = decl.indexOf(":");
    if (i > 0 && lc(decl.slice(0, i).trim()) === prop) found = decl.slice(i + 1);
  }
  return found;
}

function alignOf(v: string | null | undefined): RichAlign | null {
  switch (lc((v ?? "").trim())) {
    case "left": case "start": return "start";
    case "right": case "end": return "end";
    case "center": return "center";
    case "justify": return "justify";
    default: return null;
  }
}

// --- inline content, as built (merged, trimmed and written out at the end) ---------------------------

interface Run {
  text: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
  code?: boolean;
  color?: string;
}
type In = { k: "run"; r: Run } | { k: "link"; href: string; inner: In[] } | { k: "br" };
type Mark = "bold" | "italic" | "underline" | "strike" | "code";

const sameMarks = (a: Run, b: Run) => !!a.bold === !!b.bold && !!a.italic === !!b.italic && !!a.underline === !!b.underline && !!a.strike === !!b.strike && !!a.code === !!b.code && a.color === b.color;

function merge(list: In[]): In[] {
  const out: In[] = [];
  for (const x of list) {
    if (x.k === "run") {
      if (x.r.text === "") continue;
      const prev = out[out.length - 1];
      if (prev && prev.k === "run" && sameMarks(prev.r, x.r)) prev.r = { ...prev.r, text: prev.r.text + x.r.text };
      else out.push({ k: "run", r: { ...x.r } });
    } else if (x.k === "link") {
      const inner = merge(x.inner);
      if (inner.length) out.push({ k: "link", href: x.href, inner });
    } else out.push(x);
  }
  return out;
}

function trimStart(l: In[]): void {
  while (l.length) {
    const f = l[0]!;
    if (f.k === "br") l.shift();
    else if (f.k === "run") {
      f.r.text = f.r.text.replace(/^ +/, "");
      if (f.r.text === "") l.shift();
      else return;
    } else {
      trimStart(f.inner);
      if (f.inner.length === 0) l.shift();
      else return;
    }
  }
}
function trimEnd(l: In[]): void {
  while (l.length) {
    const f = l[l.length - 1]!;
    if (f.k === "br") l.pop();
    else if (f.k === "run") {
      f.r.text = f.r.text.replace(/ +$/, "");
      if (f.r.text === "") l.pop();
      else return;
    } else {
      trimEnd(f.inner);
      if (f.inner.length === 0) l.pop();
      else return;
    }
  }
}

function outRun(r: Run): RichInline {
  const marks: Partial<RichTextRun> = {};
  if (r.bold) marks.bold = true;
  if (r.italic) marks.italic = true;
  if (r.underline) marks.underline = true;
  if (r.strike) marks.strike = true;
  if (r.code) marks.code = true;
  if (r.color) marks.color = r.color as RichTextRun["color"];
  return Object.keys(marks).length ? { type: "text", text: r.text, ...marks } : r.text;
}
function outInline(l: In[]): RichInline[] {
  return l.slice(0, MAX_INLINE).map((x): RichInline => (x.k === "run" ? outRun(x.r) : x.k === "br" ? { type: "br" } : { type: "link", href: x.href, inline: x.inner.slice(0, 200).map((y) => (y.k === "run" ? outRun(y.r) : y.k === "br" ? { type: "br" as const } : "")).filter((y) => y !== "") }));
}
/** The inline nodes of a paragraph, heading or cell: merged, trimmed, written out; empty when nothing is left. */
function finish(list: In[]): RichInline[] {
  const l = merge(list);
  trimStart(l);
  trimEnd(l);
  return outInline(l);
}
/** What a block of these inline nodes counts toward the node limit: itself, each node, and each node inside a link. */
const nodesOf = (l: RichInline[]) => l.reduce((n, x) => n + 1 + (typeof x === "object" && x.type === "link" ? (x.inline ?? []).length : 0), 1);

// --- HTML ---------------------------------------------------------------------------------------------

type Tok = { t: "text"; text: string } | { t: "start"; name: string; attrs: Map<string, string> } | { t: "end"; name: string };

const isLetter = (c: string | undefined) => !!c && /[A-Za-z]/.test(c);
const isSpace = (c: string | undefined) => c === " " || c === "\t" || c === "\n" || c === "\r" || c === "\f";
const isNameChar = (c: string) => /[A-Za-z0-9:-]/.test(c);
const RAW = ["script", "style", "textarea", "title", "xmp"];

/** Splits HTML into tags and text, tolerantly: comments, doctypes and processing instructions vanish, script and style bodies are skipped, a tag cut off by the end of the input is dropped. */
function tokenize(html: string): Tok[] {
  const out: Tok[] = [];
  let i = 0;
  const n = html.length;
  let text = "";
  let lower: string | null = null;
  const flush = () => {
    if (text) out.push({ t: "text", text: decodeEntities(text) });
    text = "";
  };
  while (i < n) {
    const c = html[i]!;
    if (c !== "<") {
      text += c;
      i++;
      continue;
    }
    const next = html[i + 1];
    if (html.startsWith("<!--", i)) {
      flush();
      const e = html.indexOf("-->", i + 4);
      i = e < 0 ? n : e + 3;
    } else if (next === "!" || next === "?") {
      flush();
      const e = html.indexOf(">", i);
      i = e < 0 ? n : e + 1;
    } else if (next === "/" && isLetter(html[i + 2])) {
      flush();
      let j = i + 2;
      while (j < n && isNameChar(html[j]!)) j++;
      out.push({ t: "end", name: lc(html.slice(i + 2, j)) });
      const e = html.indexOf(">", j);
      i = e < 0 ? n : e + 1;
    } else if (isLetter(next)) {
      flush();
      let j = i + 1;
      while (j < n && isNameChar(html[j]!)) j++;
      const name = lc(html.slice(i + 1, j));
      const attrs = new Map<string, string>();
      let closed = false;
      while (j < n) {
        while (j < n && (isSpace(html[j]) || html[j] === "/")) j++;
        if (j >= n) break;
        if (html[j] === ">") {
          closed = true;
          j++;
          break;
        }
        const s = j;
        while (j < n && !isSpace(html[j]) && html[j] !== "=" && html[j] !== ">" && html[j] !== "/") j++;
        const an = lc(html.slice(s, j));
        while (j < n && isSpace(html[j])) j++;
        let val = "";
        if (html[j] === "=") {
          j++;
          while (j < n && isSpace(html[j])) j++;
          if (html[j] === '"' || html[j] === "'") {
            const q = html[j]!;
            const e = html.indexOf(q, j + 1);
            val = html.slice(j + 1, e < 0 ? n : e);
            j = e < 0 ? n : e + 1;
          } else {
            const vs = j;
            while (j < n && !isSpace(html[j]) && html[j] !== ">") j++;
            val = html.slice(vs, j);
          }
        }
        if (an && !attrs.has(an)) attrs.set(an, decodeEntities(val));
      }
      if (!closed) {
        i = n;
        break;
      }
      out.push({ t: "start", name, attrs });
      i = j;
      if (RAW.includes(name)) {
        lower ??= lc(html);
        const e = lower.indexOf(`</${name}`, i);
        const g = e < 0 ? -1 : html.indexOf(">", e);
        i = e < 0 || g < 0 ? n : g + 1;
        out.push({ t: "end", name });
      }
    } else {
      text += c;
      i++;
    }
  }
  flush();
  return out;
}

/** Elements dropped together with everything inside. */
const DROP = new Set(["iframe", "object", "embed", "svg", "math", "template", "noscript", "head", "select", "button", "audio", "video", "canvas", "applet", "frame", "frameset", "noframes"]);
const VOID = new Set(["br", "hr", "img", "input", "meta", "link", "base", "area", "col", "param", "source", "track", "wbr", "embed"]);
const BLOCKISH = new Set(["div", "section", "article", "header", "footer", "main", "nav", "aside", "address", "figure", "figcaption", "details", "summary", "dl", "dt", "dd", "form", "fieldset", "legend", "center"]);
const MARKS: Record<string, Mark> = {
  b: "bold", strong: "bold", i: "italic", em: "italic", cite: "italic", dfn: "italic", var: "italic", u: "underline", ins: "underline",
  s: "strike", strike: "strike", del: "strike", code: "code", kbd: "code", samp: "code", tt: "code",
};
const MAX_CONTAINERS = RICHTEXT_LIMITS.depth - 1;

interface Cell {
  inline?: RichInline[];
  align?: RichAlign;
}
interface Frame {
  kind: "root" | "quote" | "para" | "list" | "item" | "table" | "row" | "cell";
  blocks: RichBlock[];
  pending: In[];
  links: number[];
  level?: number;
  align?: RichAlign;
  pre?: boolean;
  ordered?: boolean;
  start?: number;
  items: { blocks: RichBlock[] }[];
  header?: Cell[];
  rows: Cell[][];
  cells: Cell[];
  allTh?: boolean;
}
const frame = (kind: Frame["kind"], extra: Partial<Frame> = {}): Frame => ({ kind, blocks: [], pending: [], links: [], items: [], rows: [], cells: [], ...extra });

interface Open {
  name: string;
  mark?: Mark;
  color?: string;
  align?: RichAlign;
  href?: string;
  id: number;
  frame?: Frame;
}

class HtmlConverter {
  frames: Frame[] = [frame("root")];
  open: Open[] = [];
  nodes = 0;
  done = false;
  nextId = 1;
  skip: { name: string; depth: number } | null = null;
  budget = new ImageBudget();
  constructor(
    private opts: RichTextOptions,
    private max: number,
  ) {}

  private get top(): Frame {
    return this.frames[this.frames.length - 1]!;
  }
  private count(n = 1): boolean {
    if (this.done) return false;
    this.nodes += n;
    if (this.nodes > this.max) this.done = true;
    return !this.done;
  }
  private canContain(): boolean {
    return this.frames.filter((f) => f.kind === "item" || f.kind === "quote").length < MAX_CONTAINERS;
  }
  private nearestAlign(): RichAlign | undefined {
    for (let i = this.open.length - 1; i >= 0; i--) if (this.open[i]!.align) return this.open[i]!.align;
    return undefined;
  }
  private inCell(): boolean {
    return this.top.kind === "cell";
  }
  private holdsBlocks(): boolean {
    const k = this.top.kind;
    return k === "root" || k === "quote" || k === "item";
  }
  private align(f: Frame): RichAlign | undefined {
    const a = f.align ?? this.nearestAlign();
    return a && a !== "start" ? a : undefined;
  }

  /** Inline content waiting in the top frame: a paragraph in a block frame, a line break in a cell. */
  flush(): void {
    const f = this.top;
    if (f.kind === "cell") {
      const last = f.pending[f.pending.length - 1];
      if (last && last.k !== "br") this.add({ k: "br" }, 0);
    } else if (f.kind === "root" || f.kind === "quote" || f.kind === "item") {
      const inline = finish(f.pending);
      f.pending = [];
      f.links = [];
      if (inline.length && this.count(nodesOf(inline))) {
        const a = this.align(f);
        f.blocks.push(a ? { type: "paragraph", inline, align: a } : { type: "paragraph", inline });
      }
    }
  }

  private accepts(): Frame | null {
    const f = this.top;
    return f.kind === "table" || f.kind === "row" || f.kind === "list" ? null : f;
  }

  /** Adds an inline node to the top frame; `link` is the id of the `<a>` it is inside (0: none), so neighbours share one link. */
  add(node: In, link: number): void {
    const f = this.accepts();
    if (!f || this.done || f.pending.length >= MAX_INLINE) return;
    const last = f.pending[f.pending.length - 1];
    if (node.k === "br" && !f.pre) {
      // never first, and at most two in a row
      if (!last) return;
      if (last.k === "br" && f.pending[f.pending.length - 2]?.k === "br") return;
    }
    if (link && last && last.k === "link" && f.links[f.links.length - 1] === link) {
      if (last.inner.length < 200) last.inner.push(node);
      return;
    }
    if (link && node.k !== "link") {
      f.pending.push({ k: "link", href: this.hrefOf(link), inner: [node] });
    } else f.pending.push(node);
    f.links.push(link);
  }
  private hrefOf(id: number): string {
    for (const o of this.open) if (o.id === id) return o.href!;
    return "";
  }

  text(raw: string): void {
    if (this.done) return;
    const f = this.top;
    if (f.kind === "table" || f.kind === "row" || f.kind === "list") return;
    let s = clean(raw);
    if (!f.pre) {
      s = s.replace(/[ \t\n]+/g, " ");
      const last = f.pending[f.pending.length - 1];
      let lastText: string | null = null;
      if (last) {
        const tail = last.k === "link" ? last.inner[last.inner.length - 1] : last;
        if (tail && tail.k === "run") lastText = tail.r.text;
      }
      if (!last || last.k === "br" || (lastText !== null && lastText.endsWith(" "))) s = s.replace(/^ /, "");
    } else if (f.pending.length === 0 && s.startsWith("\n")) s = s.slice(1);
    if (!s) return;
    const run: Run = { text: cut(s, MAX_TEXT) };
    let link = 0;
    for (let i = this.open.length - 1; i >= 0; i--) {
      const o = this.open[i]!;
      if (o.mark) run[o.mark] = true;
      if (o.color && !run.color) run.color = o.color;
      if (o.href && !link) link = o.id;
    }
    if (f.pre) run.code = true;
    const parts = f.pre ? run.text.split("\n") : [run.text];
    parts.forEach((part, k) => {
      if (k > 0) this.add({ k: "br" }, link);
      if (part) this.add({ k: "run", r: { ...run, text: part } }, link);
    });
  }

  // closing frames: the frame on top ends and goes into its parent
  private closeTop(): void {
    const f = this.frames.pop()!;
    const parent = this.top;
    switch (f.kind) {
      case "para": {
        const inline = finish(f.pending);
        if (inline.length && this.count(nodesOf(inline))) {
          const a = this.align(f);
          const b: RichBlock = f.level ? { type: "heading", level: f.level as 1 | 2 | 3, inline } : { type: "paragraph", inline };
          if (a) (b as { align?: RichAlign }).align = a;
          parent.blocks.push(b);
        }
        break;
      }
      case "item":
        this.frames.push(f);
        this.flush();
        this.frames.pop();
        if (f.blocks.length && parent.items.length < 500 && this.count()) parent.items.push({ blocks: f.blocks });
        break;
      case "list":
        if (f.items.length && this.count()) parent.blocks.push(f.ordered ? (f.start !== undefined && f.start !== 1 ? { type: "numberedList", items: f.items, start: f.start } : { type: "numberedList", items: f.items }) : { type: "bulletList", items: f.items });
        break;
      case "quote":
        this.frames.push(f);
        this.flush();
        this.frames.pop();
        if (f.blocks.length && this.count()) parent.blocks.push({ type: "quote", blocks: f.blocks });
        break;
      case "table":
        if (f.rows.length && this.count()) parent.blocks.push(f.header ? { type: "table", header: f.header, rows: f.rows } : { type: "table", rows: f.rows });
        break;
      case "row":
        if (f.cells.length) {
          if (!parent.header && parent.rows.length === 0 && f.allTh) parent.header = f.cells;
          else if (parent.rows.length < 200) parent.rows.push(f.cells);
        }
        break;
      case "cell": {
        const inline = finish(f.pending);
        const cell: Cell = {};
        if (inline.length) cell.inline = inline;
        if (f.align && f.align !== "start") cell.align = f.align;
        if (parent.cells.length < 20 && this.count(nodesOf(inline))) parent.cells.push(cell);
        break;
      }
      default:
    }
  }
  /** Closes frames up to and including `f` (a frame already closed implicitly is left alone). */
  private closeThrough(f: Frame): void {
    if (!this.frames.includes(f) || f.kind === "root") return;
    while (this.top !== f) this.closeTop();
    this.closeTop();
  }
  private frameOf(kind: Frame["kind"]): Frame | undefined {
    for (let i = this.frames.length - 1; i >= 0; i--) if (this.frames[i]!.kind === kind) return this.frames[i];
    return undefined;
  }
  private closeParaIfTop(): void {
    if (this.top.kind === "para") this.closeTop();
  }
  private nearestOpen(...names: string[]): Open | undefined {
    for (let i = this.open.length - 1; i >= 0; i--) if (names.includes(this.open[i]!.name)) return this.open[i];
    return undefined;
  }

  start(name: string, attrs: Map<string, string>): void {
    if (this.done) return;
    if (this.skip) {
      if (name === this.skip.name) this.skip.depth++;
      return;
    }
    if (DROP.has(name)) {
      if (!VOID.has(name)) this.skip = { name, depth: 1 };
      return;
    }
    const style = attrs.get("style");
    const entry: Open = { name, id: this.nextId++ };
    const col = name === "font" && attrs.has("color") ? safeColor(attrs.get("color")!) : safeColor(styleValue(style, "color") ?? "");
    if (col) entry.color = col;
    const al = alignOf(attrs.get("align")) ?? alignOf(styleValue(style, "text-align"));
    if (al) entry.align = al;
    if (name === "center") entry.align = "center";
    if (MARKS[name]) entry.mark = MARKS[name];
    const keep = () => {
      if (!VOID.has(name) && this.open.length < MAX_OPEN) this.open.push(entry);
    };
    const cell = this.inCell();
    switch (name) {
      case "a": {
        const href = attrs.has("href") ? safeHref(attrs.get("href")!) : null;
        if (href) entry.href = href;
        break;
      }
      case "br":
        this.add({ k: "br" }, 0);
        return;
      case "hr":
        this.closeParaIfTop();
        this.flush();
        if (this.holdsBlocks() && this.count()) this.top.blocks.push({ type: "divider" });
        return;
      case "p": case "h1": case "h2": case "h3": case "h4": case "h5": case "h6": case "pre":
        this.closeParaIfTop();
        this.flush();
        if (this.holdsBlocks()) {
          const f = frame("para", { align: entry.align, pre: name === "pre" });
          if (name[0] === "h") f.level = Math.min(3, Number(name[1]));
          this.frames.push(f);
          entry.frame = f;
          entry.align = undefined;
        }
        break;
      case "ul": case "ol":
        this.closeParaIfTop();
        this.flush();
        if (!cell && this.canContain()) {
          if (this.top.kind === "list") this.openItem();
          if (this.holdsBlocks()) {
            const f = frame("list", { ordered: name === "ol" });
            const st = (attrs.get("start") ?? "").trim();
            if (name === "ol" && /^[0-9]{1,7}$/.test(st)) f.start = Number(st);
            this.frames.push(f);
            entry.frame = f;
          }
        }
        break;
      case "li": {
        if (cell) {
          this.flush();
          break;
        }
        const list = this.nearestOpen("ul", "ol");
        if (!list || !list.frame || !this.frames.includes(list.frame)) {
          this.closeParaIfTop();
          this.flush();
          break;
        }
        // the previous item of this list, and whatever is open in it, ends
        const idx = this.frames.indexOf(list.frame);
        if (this.frames.length > idx + 1) this.closeThrough(this.frames[idx + 1]!);
        if (this.canContain()) entry.frame = this.openItem();
        break;
      }
      case "blockquote":
        this.closeParaIfTop();
        this.flush();
        if (!cell && this.holdsBlocks() && this.canContain()) {
          const f = frame("quote");
          this.frames.push(f);
          entry.frame = f;
        }
        break;
      case "table":
        if (this.frameOf("table")) break;
        this.closeParaIfTop();
        this.flush();
        if (this.holdsBlocks() && this.canContain()) {
          const f = frame("table");
          this.frames.push(f);
          entry.frame = f;
        }
        break;
      case "tr": {
        const t = this.frameOf("table");
        if (!t) break;
        const idx = this.frames.indexOf(t);
        if (this.frames.length > idx + 1) this.closeThrough(this.frames[idx + 1]!);
        const f = frame("row", { allTh: true });
        this.frames.push(f);
        entry.frame = f;
        break;
      }
      case "td": case "th": {
        const t = this.frameOf("table");
        if (!t) break;
        const idx = this.frames.indexOf(t);
        if (this.frames.length > idx + 2) this.closeThrough(this.frames[idx + 2]!);
        if (this.top.kind === "table") this.frames.push(frame("row", { allTh: true }));
        if (this.top.kind === "row") {
          if (name === "td") this.top.allTh = false;
          const f = frame("cell", { align: entry.align });
          this.frames.push(f);
          entry.frame = f;
          entry.align = undefined;
        }
        break;
      }
      case "img": {
        const alt = cut(clean(attrs.get("alt") ?? "").replace(/[ \t\n]+/g, " ").trim(), 500);
        let src = attrs.has("src") ? safeSrc(attrs.get("src")!, this.opts) : null;
        if (src && !this.budget.take(src)) src = null;
        const k = this.top.kind;
        if (src && !cell && (k === "root" || k === "quote" || k === "item" || k === "para")) {
          const p = this.top;
          if (k === "para") this.closeTop();
          else this.flush();
          if (this.count()) this.top.blocks.push(imageBlock(src, alt, attrs.get("width")));
          if (k === "para") {
            const f = frame("para", { align: p.align, pre: p.pre, level: p.level });
            this.frames.push(f);
            const owner = this.open.slice().reverse().find((o) => o.frame === p);
            if (owner) owner.frame = f;
          }
        } else if (alt) this.text(alt);
        return;
      }
      default:
        if (BLOCKISH.has(name)) {
          this.closeParaIfTop();
          this.flush();
        }
    }
    keep();
  }

  private openItem(): Frame {
    const f = frame("item");
    this.frames.push(f);
    return f;
  }

  end(name: string): void {
    if (this.done) return;
    if (this.skip) {
      if (name === this.skip.name && --this.skip.depth === 0) this.skip = null;
      return;
    }
    let at = -1;
    for (let i = this.open.length - 1; i >= 0; i--) {
      if (this.open[i]!.name === name) {
        at = i;
        break;
      }
    }
    if (at < 0) return;
    while (this.open.length > at) {
      const e = this.open.pop()!;
      if (e.frame) this.closeThrough(e.frame);
      else if (BLOCKISH.has(e.name) || e.name === "li") this.flush();
    }
  }

  finish(): RichText {
    while (this.frames.length > 1) this.closeTop();
    this.flush();
    return { blocks: this.frames[0]!.blocks };
  }
}

function imageBlock(src: string, alt: string, width: string | undefined): RichBlock {
  const b: { type: "image"; src: string; alt?: string; decorative?: boolean; width?: number } = { type: "image", src };
  if (alt) b.alt = alt;
  else b.decorative = true;
  const w = (width ?? "").trim();
  if (/^[0-9]{1,4}$/.test(w) && Number(w) >= 1 && Number(w) <= 4000) b.width = Number(w);
  return b;
}

/** HTML to rich text: an allow-list conversion that never fails and never lets markup through (README § 4.10.4). */
export function htmlToRichText(html: string, opts: RichTextOptions = {}): RichText {
  const input = html.length > MAX_INPUT ? html.slice(0, MAX_INPUT) : html;
  const c = new HtmlConverter(opts, Math.min(opts.maxNodes ?? RICHTEXT_LIMITS.nodes, RICHTEXT_LIMITS.nodes));
  for (const t of tokenize(input)) {
    if (c.done) break;
    if (t.t === "text") {
      if (!c.skip) c.text(t.text);
    } else if (t.t === "start") c.start(t.name, t.attrs);
    else c.end(t.name);
  }
  return c.finish();
}

// --- Markdown -----------------------------------------------------------------------------------------

type MdItem = { inline: In } | { image: RichBlock };
const MAX_EMPHASIS_DEPTH = 6;
const MAX_LINK_SCAN = 2100;
const isAlnum = (c: string) => /[A-Za-z0-9]/.test(c);
const isPunct = (c: string) => /[!-/:-@[-`{-~]/.test(c);

/** For each `[` of `s`, the index of its matching `]` (escaped brackets skipped). */
function bracketMatches(s: string): Map<number, number> {
  const out = new Map<number, number>();
  const stack: number[] = [];
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "\\") i++;
    else if (c === "[") stack.push(i);
    else if (c === "]" && stack.length) out.set(stack.pop()!, i);
  }
  return out;
}

/** `[text](url "title")` starting at the `[` at `at`: the text, the address and where it ends; null when it isn't one. */
function mdLink(s: string, at: number, match: Map<number, number>): { text: string; url: string; end: number } | null {
  const i = match.get(at);
  if (i === undefined || s[i + 1] !== "(") return null;
  const text = s.slice(at + 1, i);
  // the address and title are short: looking further would let a long run of "[a](" cost a pass over the rest each time
  const limit = Math.min(s.length, i + 2 + MAX_LINK_SCAN);
  let j = i + 2;
  while (s[j] === " ") j++;
  let url: string;
  if (s[j] === "<") {
    const e = s.indexOf(">", j);
    if (e < 0 || e >= limit) return null;
    url = s.slice(j + 1, e);
    j = e + 1;
  } else {
    let p = 0;
    const st = j;
    while (j < limit && !/\s/.test(s[j]!)) {
      if (s[j] === "(") p++;
      else if (s[j] === ")") {
        if (p === 0) break;
        p--;
      }
      j++;
    }
    url = s.slice(st, j);
  }
  while (s[j] === " ") j++;
  if (s[j] === '"' || s[j] === "'") {
    const q = s[j]!;
    const e = s.indexOf(q, j + 1);
    if (e < 0 || e >= limit) return null;
    j = e + 1;
    while (s[j] === " ") j++;
  }
  if (s[j] !== ")") return null;
  return { text, url: decodeEntities(url), end: j + 1 };
}

function mdInline(s: string, marks: Run, opts: RichTextOptions, bud: ImageBudget, depth: number, inLink: boolean): MdItem[] {
  const out: MdItem[] = [];
  const noClose = new Set<string>();
  const match = bracketMatches(s);
  let buf = "";
  const emit = (text: string, extra: Partial<Run> = {}) => {
    if (text) out.push({ inline: { k: "run", r: { ...marks, ...extra, text: cut(clean(text), MAX_TEXT) } } });
  };
  const flushBuf = () => {
    emit(decodeEntities(buf));
    buf = "";
  };
  let i = 0;
  while (i < s.length) {
    const c = s[i]!;
    if (c === "\\" && i + 1 < s.length && isPunct(s[i + 1]!)) {
      buf += s[i + 1];
      i += 2;
      continue;
    }
    if (c === "\u0001") {
      flushBuf();
      out.push({ inline: { k: "br" } });
      i++;
      continue;
    }
    if (c === "`") {
      let n = 0;
      while (s[i + n] === "`") n++;
      let j = i + n;
      let found = -1;
      while (j < s.length) {
        if (s[j] === "`") {
          let m = 0;
          while (s[j + m] === "`") m++;
          if (m === n) {
            found = j;
            break;
          }
          j += m;
        } else j++;
      }
      if (found >= 0) {
        flushBuf();
        let code = s.slice(i + n, found).replace(/\n/g, " ");
        if (code.length > 2 && code.startsWith(" ") && code.endsWith(" ") && code.trim()) code = code.slice(1, -1);
        emit(code, { code: true });
        i = found + n;
      } else {
        buf += s.slice(i, i + n);
        i += n;
      }
      continue;
    }
    if (depth <= MAX_EMPHASIS_DEPTH && !inLink && (c === "[" || (c === "!" && s[i + 1] === "["))) {
      const img = c === "!";
      const l = mdLink(s, img ? i + 1 : i, match);
      if (l) {
        flushBuf();
        if (img) {
          let src = safeSrc(l.url, opts);
          if (src && !bud.take(src)) src = null;
          const alt = cut(clean(l.text).replace(/[ \t\n]+/g, " ").trim(), 500);
          if (src) out.push({ image: alt ? { type: "image", src, alt } : { type: "image", src, decorative: true } });
          else if (alt) emit(alt);
        } else {
          const href = safeHref(l.url);
          const inner = mdInline(l.text, marks, opts, bud, depth + 1, true).flatMap((x) => ("inline" in x ? [x.inline] : []));
          if (href && inner.length) out.push({ inline: { k: "link", href, inner: inner.slice(0, 200) } });
          else for (const x of inner) out.push({ inline: x });
        }
        i = l.end;
        continue;
      }
    }
    if (c === "<" && !inLink) {
      const m = /^<((?:https?:\/\/|mailto:)[^\s<>]+)>/i.exec(s.slice(i, i + 2100));
      const href = m ? safeHref(m[1]!) : null;
      if (m && href) {
        flushBuf();
        out.push({ inline: { k: "link", href, inner: [{ k: "run", r: { ...marks, text: cut(clean(m[1]!), MAX_TEXT) } }] } });
        i += m[0].length;
        continue;
      }
    }
    if ((c === "*" || c === "_" || c === "~") && depth <= MAX_EMPHASIS_DEPTH) {
      let n = 0;
      while (s[i + n] === c) n++;
      const before = i > 0 ? s[i - 1]! : " ";
      const after = s[i + n] ?? " ";
      // how many of the run open one: ~~ strikes; ** bolds; *** bolds and italicises; * italicises
      const len = c === "~" ? (n >= 2 ? 2 : 0) : n >= 3 ? 3 : n;
      const canOpen = len > 0 && !/\s/.test(after) && (c !== "_" || !isAlnum(before));
      if (canOpen) {
        const delim = c.repeat(len);
        let close = -1;
        if (!noClose.has(delim)) {
          let j = i + len;
          while (j < s.length) {
            if (s[j] === "\\") {
              j += 2;
              continue;
            }
            if (s[j] === "`") {
              let m = 0;
              while (s[j + m] === "`") m++;
              const e = s.indexOf("`".repeat(m), j + m);
              j = e < 0 ? j + m : e + m;
              continue;
            }
            if (s[j] === c && s.startsWith(delim, j) && j > i + len && !/\s/.test(s[j - 1]!)) {
              let run = 0;
              while (s[j + run] === c) run++;
              if ((len < 3 && run > len && c !== "~") || (c === "_" && isAlnum(s[j + run] ?? " "))) {
                j += run;
                continue;
              }
              close = j;
              break;
            }
            j++;
          }
          if (close < 0) noClose.add(delim);
        }
        if (close >= 0) {
          flushBuf();
          const inner: Run = { ...marks };
          if (c === "~") inner.strike = true;
          else {
            if (len >= 2) inner.bold = true;
            if (len !== 2) inner.italic = true;
          }
          out.push(...mdInline(s.slice(i + len, close), inner, opts, bud, depth + 1, inLink));
          i = close + len;
          continue;
        }
      }
      buf += s.slice(i, i + n);
      i += n;
      continue;
    }
    buf += c;
    i++;
  }
  flushBuf();
  return out;
}

const BULLET = /^( {0,3})([-*+])[ \t]+(.*)$/;
const ORDERED = /^( {0,3})([0-9]{1,9})[.)][ \t]+(.*)$/;
const HR = /^ {0,3}([-*_])(?:[ \t]*\1){2,}[ \t]*$/;
const FENCE = /^ {0,3}(```+|~~~+)/;
const HEADING = /^ {0,3}(#{1,6})(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$/;
const QUOTE = /^ {0,3}>/;

function startsBlock(line: string): boolean {
  if (HEADING.test(line) || FENCE.test(line) || HR.test(line) || QUOTE.test(line) || BULLET.test(line)) return true;
  const o = ORDERED.exec(line);
  return !!o && o[2] === "1";
}
const indentOf = (l: string) => l.length - l.trimStart().length;

class Counter {
  nodes = 0;
  constructor(readonly max: number) {}
  take(n = 1): boolean {
    if (this.nodes + n > this.max) return false;
    this.nodes += n;
    return true;
  }
}

function mdParagraph(text: string, opts: RichTextOptions, bud: ImageBudget, blocks: RichBlock[], ctr: Counter, level?: number): void {
  const prepared = text.replace(/ {2,}\n/g, "\u0001").replace(/\\\n/g, "\u0001").replace(/\n/g, " ").trim();
  let run: In[] = [];
  const end = () => {
    const inline = finish(run);
    run = [];
    if (inline.length && ctr.take(nodesOf(inline))) blocks.push(level ? { type: "heading", level: level as 1 | 2 | 3, inline } : { type: "paragraph", inline });
  };
  for (const it of mdInline(prepared, {} as Run, opts, bud, 0, false)) {
    if ("inline" in it) run.push(it.inline);
    else {
      end();
      if (ctr.take()) blocks.push(it.image);
    }
  }
  end();
}

function mdBlocks(lines: string[], opts: RichTextOptions, bud: ImageBudget, ctr: Counter, depth: number): RichBlock[] {
  const out: RichBlock[] = [];
  const canNest = depth < RICHTEXT_LIMITS.depth;
  let i = 0;
  while (i < lines.length && ctr.nodes < ctr.max) {
    const line = lines[i]!;
    if (line.trim() === "") {
      i++;
      continue;
    }
    const fence = FENCE.exec(line);
    if (fence) {
      const f = fence[1]!;
      const body: string[] = [];
      i++;
      while (i < lines.length) {
        const t = lines[i]!.trim();
        if (t.length >= f.length && [...t].every((ch) => ch === f[0])) break;
        body.push(lines[i++]!);
      }
      i++;
      const inline: In[] = [];
      body.forEach((l, k) => {
        if (k > 0) inline.push({ k: "br" });
        if (l) inline.push({ k: "run", r: { text: cut(clean(l), MAX_TEXT), code: true } });
      });
      const n = finish(inline);
      if (n.length && ctr.take(nodesOf(n))) out.push({ type: "paragraph", inline: n });
      continue;
    }
    if (HR.test(line)) {
      if (ctr.take()) out.push({ type: "divider" });
      i++;
      continue;
    }
    const h = HEADING.exec(line);
    if (h) {
      mdParagraph(h[2] ?? "", opts, bud, out, ctr, Math.min(3, h[1]!.length));
      i++;
      continue;
    }
    if (canNest && QUOTE.test(line)) {
      const inner: string[] = [];
      while (i < lines.length && QUOTE.test(lines[i]!)) inner.push(lines[i++]!.replace(/^ {0,3}> ?/, ""));
      if (ctr.take()) {
        const blocks = mdBlocks(inner, opts, bud, ctr, depth + 1);
        if (blocks.length) out.push({ type: "quote", blocks });
      }
      continue;
    }
    const bm = BULLET.exec(line);
    const om = bm ? null : ORDERED.exec(line);
    if (canNest && (bm || om)) {
      const ordered = !!om;
      const marker = ordered ? ORDERED : BULLET;
      const items: { blocks: RichBlock[] }[] = [];
      const start = om ? Number(om[2]) : undefined;
      while (i < lines.length) {
        const m = marker.exec(lines[i]!);
        if (!m) break;
        const contentIndent = m[1]!.length + (ordered ? m[2]!.length + 1 : 1) + 1;
        const body = [m[3]!];
        i++;
        while (i < lines.length) {
          const l = lines[i]!;
          if (l.trim() === "") {
            let k = i;
            while (k < lines.length && lines[k]!.trim() === "") k++;
            if (k < lines.length && indentOf(lines[k]!) >= contentIndent) {
              body.push("");
              i++;
              continue;
            }
            break;
          }
          if (indentOf(l) >= contentIndent) body.push(l.slice(contentIndent));
          else if (body[body.length - 1] !== "" && !startsBlock(l)) body.push(l.trim());
          else break;
          i++;
        }
        if (items.length < 500 && ctr.take()) items.push({ blocks: mdBlocks(body, opts, bud, ctr, depth + 1) });
        let k = i;
        while (k < lines.length && lines[k]!.trim() === "") k++;
        if (k > i && k < lines.length && marker.test(lines[k]!)) i = k;
      }
      if (items.length && ctr.take()) out.push(ordered ? (start !== undefined && start !== 1 ? { type: "numberedList", items, start } : { type: "numberedList", items }) : { type: "bulletList", items });
      continue;
    }
    const para: string[] = [line.replace(/^ {1,3}/, "")];
    i++;
    while (i < lines.length && lines[i]!.trim() !== "" && !(canNest ? startsBlock(lines[i]!) : HEADING.test(lines[i]!) || FENCE.test(lines[i]!) || HR.test(lines[i]!))) para.push(lines[i++]!.replace(/^ +/, ""));
    mdParagraph(para.join("\n"), opts, bud, out, ctr);
  }
  return out;
}

/** Markdown to rich text: headings (`#`), paragraphs, bold, italic, strike, code, links, images, quotes, bullet and numbered lists, rules and fenced code. Raw HTML in it is shown as text, never read as markup; tables and setext headings are not converted. */
export function markdownToRichText(md: string, opts: RichTextOptions = {}): RichText {
  const input = md.length > MAX_INPUT ? md.slice(0, MAX_INPUT) : md;
  const lines = clean(input.replace(/\r\n?/g, "\n").replace(/\t/g, "    ")).split("\n");
  const ctr = new Counter(Math.min(opts.maxNodes ?? RICHTEXT_LIMITS.nodes, RICHTEXT_LIMITS.nodes));
  return { blocks: mdBlocks(lines, opts, new ImageBudget(), ctr, 1) };
}

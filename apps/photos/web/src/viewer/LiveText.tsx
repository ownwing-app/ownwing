// Text on the photo, selectable where it sits (like Live Text): every line Photos read is laid over
// the picture as invisible text, word by word on the words' own spans, so a drag (desktop) or a long
// press (phone) selects it and the system's Copy works. The layer lives inside the zoomed media, so
// it follows pinch, pan and the full-resolution swap. On phones it only takes touches in text mode
// (the button at the bottom right), so swipes still move through the story.
import { Fragment, useMemo } from "react";
import { useCached } from "../cache";

export interface TextLine {
  /** the text, words separated by single spaces */
  t: string;
  /** corners in reading order (top-left, top-right, bottom-right, bottom-left), fractions of the picture */
  q: number[];
  /** each word's (start, end) along the line, fractions of its width, left to right on the picture */
  w?: [number, number][];
  /** right to left (Arabic) */
  r?: 1;
}

const FONT = "sans-serif";
let measurer: CanvasRenderingContext2D | null = null;
function measure(text: string, size: number) {
  measurer ??= document.createElement("canvas").getContext("2d");
  if (!measurer) return text.length * size * 0.5;
  measurer.font = `${size}px ${FONT}`;
  return measurer.measureText(text).width;
}

interface Placed {
  left: number;
  top: number;
  width: number;
  height: number;
  angle: number;
  size: number;
  rtl: boolean;
  lead: number;
  words: { text: string; width: number; scale: number; gap: number }[];
}

/** Lay a line out in pixels: its rotated box, then each word stretched over its own span. */
function place(l: TextLine, W: number, H: number): Placed | null {
  if (l.q.length !== 8) return null;
  const p = [0, 1, 2, 3].map((k) => ({ x: l.q[2 * k] * W, y: l.q[2 * k + 1] * H }));
  const d = (a: { x: number; y: number }, b: { x: number; y: number }) => Math.hypot(b.x - a.x, b.y - a.y);
  const width = (d(p[0], p[1]) + d(p[3], p[2])) / 2;
  const height = (d(p[0], p[3]) + d(p[1], p[2])) / 2;
  if (width < 2 || height < 2) return null;
  const size = Math.max(4, height * 0.72);
  const rtl = !!l.r;
  const texts = l.t.split(" ").filter(Boolean);
  // spans along the line, in reading order, measured from where reading starts (the right for Arabic)
  let spans: [number, number][] = l.w && l.w.length === texts.length ? l.w : [[0.02, 0.98]];
  const parts = spans.length === texts.length ? texts : [l.t];
  if (rtl) spans = spans.map(([s, e]) => [1 - e, 1 - s]);
  const words = parts.map((text, i) => {
    const [s, e] = spans[i];
    const w = Math.max(1, (e - s) * width);
    const next = spans[i + 1];
    const gap = next ? Math.max(0, (next[0] - e) * width) : 0;
    return { text, width: w, scale: w / Math.max(1, measure(text, size)), gap };
  });
  return { left: p[0].x, top: p[0].y, width, height, angle: Math.atan2(p[1].y - p[0].y, p[1].x - p[0].x), size, rtl, lead: Math.max(0, spans[0][0] * width), words };
}

export function useTextLines(id: number | null, has: boolean) {
  const [data] = useCached<{ lines: TextLine[] }>(id && has ? `/api/asset/${id}/lines` : null);
  return data?.lines ?? null;
}

/** The selected part of the text layer, one line per line on the photo (absolutely placed lines
 *  would otherwise copy as one run, or not at all, depending on the browser). */
export function selectedText(root: HTMLElement): string | null {
  const sel = window.getSelection();
  if (!sel || sel.isCollapsed || sel.rangeCount === 0) return null;
  const r = sel.getRangeAt(0);
  const out: string[] = [];
  for (const el of root.querySelectorAll<HTMLElement>(".lt-line")) {
    if (!r.intersectsNode(el)) continue;
    const lr = document.createRange();
    lr.selectNodeContents(el);
    if (r.compareBoundaryPoints(Range.START_TO_START, lr) > 0) lr.setStart(r.startContainer, r.startOffset);
    if (r.compareBoundaryPoints(Range.END_TO_END, lr) < 0) lr.setEnd(r.endContainer, r.endOffset);
    const t = lr.toString().trim();
    if (t) out.push(t);
  }
  return out.length ? out.join("\n") : null;
}

export function LiveText({ lines, w, h, on }: { lines: TextLine[]; w: number; h: number; on: boolean }) {
  const placed = useMemo(() => lines.map((l) => place(l, w, h)), [lines, w, h]);
  return (
    <div
      className={`lt${on ? " on" : ""}`}
      onCopy={(e) => {
        const t = selectedText(e.currentTarget);
        if (t) {
          e.clipboardData.setData("text/plain", t);
          e.preventDefault();
        }
      }}
    >
      {placed.map((p, i) => p && (
        <div key={i} className="lt-line no-gesture" dir={p.rtl ? "rtl" : "ltr"}
          style={{ left: p.left, top: p.top, width: p.width, height: p.height, transform: `rotate(${p.angle}rad)`, fontSize: p.size, lineHeight: `${p.height}px`, paddingInlineStart: p.lead }}>
          {p.words.map((wd, j) => (
            <Fragment key={j}>
              <span className="lt-w" style={{ width: wd.width }}><span style={{ transform: `scaleX(${wd.scale})` }}>{wd.text}</span></span>
              {j < p.words.length - 1 && <span className="lt-s" style={{ width: wd.gap }}> </span>}
            </Fragment>
          ))}
        </div>
      ))}
    </div>
  );
}

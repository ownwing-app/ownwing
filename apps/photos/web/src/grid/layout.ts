// The library layouts, pure and allocation-light so they run in a worker.
//   stories   each day gets a dateline and, when it has enough photos, a lead photo two rows tall
//   grid-*    justified rows: small groups by month, medium and large by day
//   squares-* uniform square tiles: small groups by month, medium and large by day
//   list      one row per photo (thumbnail, name, date, details), grouped by month
//   flat      one justified block, no datelines (search results by relevance)

export type View = "stories" | "grid-s" | "grid-m" | "grid-l" | "squares-s" | "squares-m" | "squares-l" | "list" | "flat";

export interface LayoutInput {
  n: number;
  w: Uint16Array;
  h: Uint16Array;
  taken: Float64Array;
  flags: Uint8Array;
  flags2: Uint8Array;
  width: number;
  view: View;
  phone: boolean;
}

export interface Section {
  start: number; // first item index
  end: number; // one past the last
  y: number; // header top
  x: number; // header left (days packed side by side share a row)
  w: number; // header width
  packed: boolean;
  key: number; // day number (taken / 86400) or month number (year * 12 + month)
  lead: number; // index of the lead photo, or -1
}

export interface Layout {
  width: number;
  view: View;
  group: "day" | "month" | "none";
  height: number;
  header: number;
  boxes: Float32Array; // x, y, w, h per item
  sections: Section[];
}

interface Spec {
  kind: "justified" | "squares" | "list";
  group: "day" | "month" | "none";
  rowH: number; // justified row height, list row height
  target: number; // squares: wanted tile size
  header: number;
  lead: boolean;
  pack: boolean; // small days share a band
  small: boolean; // tighter spacing between groups
}

function spec(view: View, phone: boolean): Spec {
  const p = phone;
  switch (view) {
    case "stories": return { kind: "justified", group: "day", rowH: p ? 148 : 236, target: 0, header: p ? 52 : 64, lead: true, pack: true, small: false };
    case "grid-l": return { kind: "justified", group: "day", rowH: p ? 190 : 320, target: 0, header: p ? 52 : 64, lead: false, pack: true, small: false };
    case "grid-m": return { kind: "justified", group: "day", rowH: p ? 104 : 168, target: 0, header: p ? 44 : 52, lead: false, pack: true, small: false };
    case "grid-s": return { kind: "justified", group: "month", rowH: p ? 62 : 92, target: 0, header: p ? 38 : 44, lead: false, pack: false, small: true };
    case "squares-l": return { kind: "squares", group: "day", rowH: 0, target: p ? 180 : 300, header: p ? 52 : 60, lead: false, pack: false, small: false };
    case "squares-m": return { kind: "squares", group: "day", rowH: 0, target: p ? 120 : 190, header: p ? 44 : 52, lead: false, pack: false, small: false };
    case "squares-s": return { kind: "squares", group: "month", rowH: 0, target: p ? 74 : 110, header: p ? 38 : 44, lead: false, pack: false, small: true };
    case "list": return { kind: "list", group: "month", rowH: p ? 68 : 64, target: 0, header: p ? 48 : 56, lead: false, pack: false, small: false };
    default: return { kind: "justified", group: "none", rowH: p ? 104 : 168, target: 0, header: 0, lead: false, pack: false, small: false };
  }
}

export function dayOf(t: number) {
  return Math.floor(t / 86400);
}
export function monthOf(t: number) {
  const d = new Date(t * 1000);
  return d.getUTCFullYear() * 12 + d.getUTCMonth();
}

export function layout(inp: LayoutInput): Layout {
  const { n, width: W, view, phone } = inp;
  const sp = spec(view, phone);
  const gap = sp.kind === "list" ? 0 : phone ? 3 : 5;
  const { rowH, header } = sp;
  const boxes = new Float32Array(n * 4);
  const sections: Section[] = [];
  const ratio = (i: number) => {
    const r = inp.h[i] > 0 ? inp.w[i] / inp.h[i] : 1;
    return Math.min(3, Math.max(0.5, r));
  };
  // photos with no date at all (only the file's time) form one "No date" group at the end
  const undated = (i: number) => (inp.flags[i] & 64) !== 0;
  const groupKey = sp.group === "none" ? () => 0 : sp.group === "month" ? (i: number) => (undated(i) ? -1 : monthOf(inp.taken[i])) : (i: number) => (undated(i) ? -1 : dayOf(inp.taken[i]));
  const groupGap = sp.small ? 6 : 14;

  if (sp.kind !== "justified") {
    // squares and list: every group is a header and a regular block
    let y = 0;
    let i = 0;
    const cols = sp.kind === "list" ? 1 : Math.max(phone ? 2 : 3, Math.round((W + gap) / (sp.target + gap)));
    const size = sp.kind === "list" ? 0 : (W - (cols - 1) * gap) / cols;
    while (i < n) {
      const key = groupKey(i);
      let end = i + 1;
      while (end < n && groupKey(end) === key) end++;
      sections.push({ start: i, end, y, x: 0, w: W, packed: false, key, lead: -1 });
      y += header;
      for (let k = i; k < end; k++) {
        const c = (k - i) % cols;
        const r = Math.floor((k - i) / cols);
        if (sp.kind === "list") {
          boxes[k * 4] = 0;
          boxes[k * 4 + 1] = y + r * rowH;
          boxes[k * 4 + 2] = W;
          boxes[k * 4 + 3] = rowH;
        } else {
          boxes[k * 4] = c * (size + gap);
          boxes[k * 4 + 1] = y + r * (size + gap);
          boxes[k * 4 + 2] = size;
          boxes[k * 4 + 3] = size;
        }
      }
      const rows = Math.ceil((end - i) / cols);
      y += sp.kind === "list" ? rows * rowH : rows * (size + gap) - gap;
      y += sp.kind === "list" ? 18 : groupGap + 8;
      i = end;
    }
    return { width: W, view, group: sp.group, height: Math.ceil(y), header, boxes, sections };
  }

  // lay a list of items (indices) as justified rows inside [x0, x0 + avail], starting at y; returns
  // [new y, how many items were placed]. maxRows limits the rows; stretchLast justifies a short last row.
  const rows = (items: number[], x0: number, avail: number, y: number, maxRows: number, stretchLast: boolean, maxScale = 1.9): [number, number] => {
    let i = 0;
    let made = 0;
    while (i < items.length && made < maxRows) {
      let sum = 0;
      let j = i;
      while (j < items.length) {
        sum += ratio(items[j]);
        j++;
        if (sum * rowH + (j - i - 1) * gap >= avail) break;
      }
      const count = j - i;
      const full = sum * rowH + (count - 1) * gap >= avail;
      let h = full || stretchLast ? (avail - (count - 1) * gap) / sum : rowH;
      h = Math.min(h, rowH * maxScale);
      let x = x0;
      for (let k = i; k < j; k++) {
        const it = items[k];
        const w = k === j - 1 && (full || (stretchLast && h < rowH * maxScale)) ? x0 + avail - x : ratio(it) * h;
        boxes[it * 4] = x;
        boxes[it * 4 + 1] = y;
        boxes[it * 4 + 2] = w;
        boxes[it * 4 + 3] = h;
        x += w + gap;
      }
      y += h + gap;
      i = j;
      made++;
    }
    return [y, i];
  };
  const range = (from: number, to: number) => Array.from({ length: to - from }, (_, k) => from + k);

  // small days are packed side by side in one band (each keeps its own short dateline)
  const dayGap = phone ? 14 : 22;
  const minHead = phone ? 104 : 150;
  let band: { y: number; x: number } | null = null;
  const closeBand = () => {
    if (band) {
      y = band.y + header + rowH + gap + groupGap;
      band = null;
    }
  };
  const natural = (from: number, to: number) => {
    let s = 0;
    for (let k = from; k < to; k++) s += ratio(k);
    return s * rowH + (to - from - 1) * gap;
  };

  let y = 0;
  let i = 0;
  while (i < n) {
    const key = groupKey(i);
    let end = i + 1;
    while (end < n && groupKey(end) === key) end++;
    const count = end - i;
    const nat = sp.pack ? natural(i, end) : Infinity; // flat and months never pack
    if (key !== -1 && nat <= W * 0.6 && !(sp.lead && count >= 5)) {
      const gw = Math.max(nat, minHead);
      if (band && band.x + gw > W) closeBand();
      if (!band) band = { y, x: 0 };
      sections.push({ start: i, end, y: band.y, x: band.x, w: gw, packed: true, key, lead: -1 });
      let x = band.x;
      for (let k = i; k < end; k++) {
        const w = ratio(k) * rowH;
        boxes[k * 4] = x;
        boxes[k * 4 + 1] = band.y + header;
        boxes[k * 4 + 2] = w;
        boxes[k * 4 + 3] = rowH;
        x += w + gap;
      }
      band.x += gw + dayGap;
      i = end;
      continue;
    }
    closeBand();
    const sec: Section = { start: i, end, y, x: 0, w: W, packed: false, key, lead: -1 };
    y += header;
    if (sp.lead && count >= 5 && W >= 300 && key !== -1) {
      // the lead: the day's first favourite real photo, else its first real photo (never a screenshot
      // or graphic unless that is all the day has)
      let lead = -1;
      for (let k = i; k < end && lead < 0; k++) if (inp.flags[k] & 4 && !inp.flags2[k]) lead = k;
      for (let k = i; k < end && lead < 0; k++) if (!inp.flags2[k] && !(inp.flags[k] & 1)) lead = k;
      if (lead < 0) lead = i;
      const rest = range(i, end).filter((k) => k !== lead);
      sec.lead = lead;
      if (phone) {
        // phones: the lead runs full width above the day's justified run
        const lh = Math.min(W / Math.max(ratio(lead), 0.8), rowH * 2.4);
        boxes[lead * 4] = 0;
        boxes[lead * 4 + 1] = y;
        boxes[lead * 4 + 2] = W;
        boxes[lead * 4 + 3] = lh;
        [y] = rows(rest, 0, W, y + lh + gap, Infinity, false);
      } else {
        // size the lead so the rest of the day fills exactly two rows beside it (no hole, no giant
        // tile); a long day keeps the lead at its natural width and flows the rest below
        const leadH0 = rowH * 2 + gap;
        let sum = 0;
        for (const k of rest) sum += ratio(k);
        const fill = (sum * rowH) / 2 + gap * Math.max(0, rest.length / 2 - 1);
        const natural = Math.max(ratio(lead), 0.75) * leadH0;
        const leadW = Math.min(Math.max(W - gap - fill, natural, W * 0.3), W * 0.6);
        const sideX = leadW + gap;
        const sideW = W - sideX;
        const y0 = y;
        const [ySide, placed] = rows(rest, sideX, sideW, y0, 2, true, 1.25);
        boxes[lead * 4] = 0;
        boxes[lead * 4 + 1] = y0;
        boxes[lead * 4 + 2] = leadW;
        boxes[lead * 4 + 3] = Math.max(ySide - gap - y0, rowH);
        [y] = rows(rest.slice(placed), 0, W, Math.max(ySide, y0 + rowH + gap), Infinity, false);
      }
    } else {
      [y] = rows(range(i, end), 0, W, y, Infinity, false);
    }
    y += groupGap;
    sections.push(sec);
    i = end;
  }
  closeBand();
  return { width: W, view, group: sp.group, height: Math.ceil(y), header, boxes, sections };
}

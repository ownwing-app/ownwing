// The `chart` block as SVG: line, bar, area, pie (packages/contracts/ui/README.md § 4.3), with axes, a legend,
// titles for hovering and an offscreen table of the points for screen readers (§ 9).
import { useId, useLayoutEffect, useRef, useState } from "react";
import { evaluate, str, type Json } from "@ownwing/sdk/ui";
import { chartColors } from "../runtime/room.ts";
import { color } from "../runtime/style.ts";
import { fillCss, fillSvg, patternSvg, readFill, type SvgPaint, type SvgPattern } from "../runtime/fill.ts";
import { donutSlices, gaugeArc, gaugeFraction, innerRadiusOf, slicePath } from "../runtime/arc.ts";
import { SvgPatternDef } from "./content.tsx";
import { ev, isMap, truthyJson, warn } from "../runtime/values.ts";
import { Frame } from "./frame.tsx";
import type { BlockProps } from "./block.tsx";
import { useApp, useEnv, useEval, useScreen } from "./context.tsx";
import { accentVars } from "./screen.tsx";

function Gradient({ id, p }: { id: string; p: SvgPaint }) {
  const stops = p.stops.map((st, i) => <stop key={i} offset={st.offset} style={{ stopColor: st.color }} />);
  return p.tag === "linearGradient" ? <linearGradient id={id} {...p.attrs}>{stops}</linearGradient> : <radialGradient id={id} {...p.attrs}>{stops}</radialGradient>;
}

export interface Point {
  x: Json;
  y: number;
  s: string;
}

const DAY = 86_400_000;

/** The days a chart's x runs over, every one from the first to the last, when all its points are whole days
 * (`2026-12-21`, not a time); null otherwise. Two years at most: beyond, a bar would be thinner than a line. */
export function dayAxis(xs: string[]): string[] | null {
  if (!xs.length || !xs.every((v) => /^\d{4}-\d{2}-\d{2}$/.test(v))) return null;
  const at = xs.map((v) => Date.parse(v)).sort((a, b) => a - b);
  const n = Math.round((at[at.length - 1]! - at[0]!) / DAY) + 1;
  if (!(n >= 1 && n <= 731)) return null;
  return Array.from({ length: n }, (_, i) => new Date(at[0]! + i * DAY).toISOString().slice(0, 10));
}

/** Which of `n` places along the axis get a label: evenly apart, the last one always, at most `max`. */
export function labelled(n: number, max: number): number[] {
  const step = Math.max(1, Math.ceil(n / Math.max(1, max)));
  const out: number[] = [];
  for (let i = n - 1; i >= 0; i -= step) out.unshift(i);
  return out;
}

/** Nice axis ticks covering [lo, hi]. */
export function ticks(lo: number, hi: number, n = 4): number[] {
  if (!(hi > lo)) return [lo];
  const raw = (hi - lo) / n;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * pow).find((s) => s >= raw) ?? pow * 10;
  const out: number[] = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-9; v += step) out.push(Math.round(v / step) * step);
  return out;
}

export default function Chart({ block }: BlockProps) {
  const x = useEval();
  const wrap = useRef<HTMLDivElement | null>(null);
  const compact = truthyJson(x.val(block.compact));
  const compactNow = useRef(compact);
  compactNow.current = compact;
  const [width, setWidth] = useState(320);
  useLayoutEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const measure = () => setWidth(Math.max(compactNow.current ? 16 : 120, el.clientWidth));
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const kind = String(x.val(block.kind));
  const height = typeof x.val(block.height) === "number" ? (x.val(block.height) as number) : compact ? 40 : kind === "gauge" ? 160 : 220;
  const list = x.val(block.data);
  const items = Array.isArray(list) ? list : [];
  const { rtl } = useApp();
  const { app } = useEnv();
  const { ctrl } = useScreen();
  const cid = `c${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const given = x.deep(block.colors);
  const accent = accentVars(x.val(ctrl.doc.accent), String(x.env.colorScheme ?? "light"))?.["--piece"] ?? (isMap(app) ? String(app.color) : "");
  const rawColors = Array.isArray(given) && given.length ? given : chartColors(accent);
  // each colour is a fill (README § 3): a gradient is an SVG paint over the mark's own box (`fill`) or the plot (`stroke`: a flat line has no box)
  const plot = { x: 44, y: 8, w: Math.max(1, width - 44 - 20), h: Math.max(1, height - 24 - 8) };
  const paints = rawColors.map((c, i) => {
    const f = readFill(c, warn);
    if (f?.kind === "gradient") {
      const first = color(f.gradient.stops[0]!.color) ?? "var(--accent)";
      return { fill: `url(#${cid}-${i})`, stroke: `url(#${cid}-${i}s)`, solid: first, css: fillCss(f, rtl, { w: 12, h: 12 }) ?? first, gradient: fillSvg(f, rtl), plain: fillSvg(f, rtl, plot), pattern: null as SvgPattern | null };
    }
    if (f?.kind === "pattern") {
      const solid = color(f.pattern.color) ?? "var(--accent)";
      return { fill: `url(#${cid}-${i})`, stroke: solid, solid, css: fillCss(f, rtl) ?? solid, gradient: null, plain: null, pattern: patternSvg(f.pattern, rtl) as SvgPattern | null };
    }
    const c1 = f ? color(f.value as string) ?? "var(--accent)" : "var(--accent)";
    return { fill: c1, stroke: c1, solid: c1, css: c1, gradient: null, plain: null, pattern: null as SvgPattern | null };
  });
  const colors = paints.map((p) => p.fill);
  const defs = paints.some((p) => p.gradient || p.pattern) ? (
    <defs>
      {paints.map((p, i) => (p.gradient && p.plain ? <g key={i}><Gradient id={`${cid}-${i}`} p={p.gradient} /><Gradient id={`${cid}-${i}s`} p={p.plain} /></g> : p.pattern ? <SvgPatternDef key={i} id={`${cid}-${i}`} p={p.pattern} /> : null))}
    </defs>
  ) : null;
  const stacked = truthyJson(x.val(block.stacked));
  const xType = String(x.val(block.xType) ?? "category");
  const fmt = (v: number) => {
    const o = isMap(block.yFormat as Json) ? (block.yFormat as Json) : {};
    const r = evaluate("formatNumber(v, o)", { v, o }, x.env);
    return typeof r.value === "string" ? r.value : String(v);
  };
  const fmtX = (v: Json) => (xType === "date" ? (evaluate("formatDate(v, 'dayMonth')", { v }, x.env).value as string) ?? str(v) : str(v));

  if (kind === "gauge") {
    const min = typeof x.val(block.min) === "number" ? (x.val(block.min) as number) : 0;
    const max = typeof x.val(block.max) === "number" ? (x.val(block.max) as number) : 1;
    const raw = x.val(block.value);
    const value = typeof raw === "number" ? raw : min;
    const clamped = Math.max(min, Math.min(max, value));
    const lw = x.val(block.lineWidth);
    const g = gaugeArc(x.val(block.arc), gaugeFraction(value, min, max), height, typeof lw === "number" ? lw : undefined, rtl);
    const f = block.color === undefined ? null : readFill(x.deep(block.color), warn);
    const gid = `${cid}-g`;
    const box = { x: 0, y: 0, w: g.width, h: g.width };
    const paint = f?.kind === "gradient" ? { def: <Gradient id={gid} p={fillSvg(f, rtl, box)} />, stroke: `url(#${gid})` } : f?.kind === "pattern" ? { def: <SvgPatternDef id={gid} p={patternSvg(f.pattern, rtl)} />, stroke: `url(#${gid})` } : { def: null, stroke: f ? color(f.value as string) ?? "var(--accent)" : "var(--accent)" };
    const centerV = block.centerText === undefined ? fmt(clamped) : str(x.val(block.centerText));
    const labelV = block.label === undefined ? "" : str(x.val(block.label));
    const spoken = block.a11y?.label ? undefined : [labelV, centerV || fmt(clamped)].filter(Boolean).join(": ");
    const half = g.height < g.width;
    return (
      <Frame block={{ ...block, height: undefined }} role="img" className="ow-chart ow-gauge" style={{ minWidth: 0 }} attrs={spoken ? { "aria-label": spoken } : undefined}>
        <div className={`ow-gauge-box${half ? " is-half" : ""}`} style={{ width: g.width, height: g.height }}>
          <svg viewBox={`0 0 ${g.width} ${g.height}`} width={g.width} height={g.height} aria-hidden>
            {paint.def ? <defs>{paint.def}</defs> : null}
            <path d={g.track} fill="none" stroke="var(--track, var(--line))" strokeWidth={g.lineWidth} strokeLinecap="round" />
            {g.value ? <path d={g.value} fill="none" stroke={paint.stroke} strokeWidth={g.lineWidth} strokeLinecap="round" /> : null}
          </svg>
          {centerV || labelV ? (
            <div className="ow-gauge-text" aria-hidden style={{ maxWidth: Math.max(0, g.radius * 1.5 - g.lineWidth / 2), fontSize: Math.max(13, Math.min(32, g.radius * 0.42)) }}>
              {centerV ? <span className="ow-gauge-value">{centerV}</span> : null}
              {labelV ? <span className="ow-gauge-label">{labelV}</span> : null}
            </div>
          ) : null}
        </div>
      </Frame>
    );
  }

  const pts: Point[] = items.map((item, index) => {
    const sc = { ...x.scope, item: item as Json, index };
    const y = ev(block.y, sc, x.env);
    return { x: block.x === undefined ? index : ev(block.x, sc, x.env), y: typeof y === "number" ? y : 0, s: block.series === undefined ? "" : str(ev(block.series, sc, x.env)) };
  });
  const series = [...new Set(pts.map((p) => p.s))];
  const cats = [...new Set(pts.map((p) => str(p.x)))];
  const colorOf = (key: string, i: number) => colors[(kind === "pie" || kind === "donut" ? cats.indexOf(key) : series.indexOf(key)) % colors.length] ?? colors[i % colors.length]!;

  // a few bars of one series say their own numbers: each has its value over it, and there is no axis to read across
  const said = !compact && kind === "bar" && series.length <= 1 && pts.length > 0 && pts.length <= 12 && pts.every((p) => p.y >= 0) && pts.length === cats.length && (xType === "category" || (dayAxis(cats)?.length ?? 99) <= 12) && x.val(block.yMin) === undefined;
  const slotsN = said ? (xType === "date" ? dayAxis(cats)!.length : cats.length) : 0;
  const numbered = said && pts.every((p) => fmt(p.y).length * 7.5 <= width / slotsN - 2);
  const padL = compact ? 2 : numbered ? 0 : 44;
  const padR = compact ? 2 : numbered ? 0 : 20;
  const padB = compact ? 3 : 26;
  const padT = compact ? 3 : numbered ? 26 : 8;
  const w = width;
  const plotW = w - padL - padR;
  const plotH = height - padB - padT;
  let body: React.ReactNode;
  let legend: { name: string; c: string }[];

  const donut = kind === "donut";
  let hole = 0;
  if (kind === "pie" || donut) {
    const totals = cats.map((c) => pts.filter((p) => str(p.x) === c).reduce((n, p) => n + Math.max(0, p.y), 0));
    const r = compact ? Math.max(1, Math.min(w, height) / 2 - 1) : Math.min(plotW, height - 16) / 2;
    const cx = w / 2;
    const cy = height / 2;
    const inner = donut ? r * innerRadiusOf(x.val(block.innerRadius)) : 0;
    hole = inner;
    // clockwise from the top (counter-clockwise in right-to-left); a lone slice is a whole ring
    body = donutSlices(totals, rtl).map((sl, i) => (
      <path key={i} d={slicePath(cx, cy, r, inner, sl.a0, sl.a1)} fillRule="evenodd" fill={colors[i % colors.length]} stroke={compact ? "none" : "var(--backing, var(--surface))"} strokeWidth={2}><title>{`${cats[i]}: ${fmt(totals[i]!)}`}</title></path>
    ));
    legend = compact ? [] : cats.map((c, i) => ({ name: c, c: paints[i % paints.length]!.css }));
  } else {
    // x positions
    const numeric = xType !== "category";
    const xv = (p: Point) => (xType === "date" ? Date.parse(str(p.x)) : Number(p.x));
    const xs = pts.map(xv).filter(Number.isFinite);
    const xlo = Math.min(...xs);
    const xhi = Math.max(...xs);
    const xpos = (p: Point) => (numeric ? padL + (xhi > xlo ? ((xv(p) - xlo) / (xhi - xlo)) * plotW : plotW / 2) : padL + ((cats.indexOf(str(p.x)) + 0.5) / cats.length) * plotW);
    const days = xType === "date" ? dayAxis(pts.map((p) => str(p.x))) : null;
    // y range
    const byX = new Map<string, number>();
    for (const p of pts) byX.set(str(p.x), (byX.get(str(p.x)) ?? 0) + p.y);
    const hiData = kind === "bar" && stacked ? Math.max(0, ...byX.values()) : Math.max(0, ...pts.map((p) => p.y));
    const loData = compact && kind !== "bar" ? Math.min(...pts.map((p) => p.y), hiData) : Math.min(0, ...pts.map((p) => p.y));
    const yMin = typeof x.val(block.yMin) === "number" ? (x.val(block.yMin) as number) : loData;
    const yMax = typeof x.val(block.yMax) === "number" ? (x.val(block.yMax) as number) : hiData || 1;
    const ty = compact ? [] : ticks(yMin, yMax);
    const lo = compact ? yMin : Math.min(yMin, ty[0] ?? yMin);
    const hi = compact || numbered ? yMax : Math.max(yMax, ty[ty.length - 1] ?? yMax);
    const ypos = (v: number) => padT + plotH - ((v - lo) / (hi - lo || 1)) * plotH;
    const grid = numbered ? [] : ty.map((v) => (
      <g key={v}>
        <line x1={padL} x2={w - padR} y1={ypos(v)} y2={ypos(v)} stroke="var(--line)" />
        <text x={padL - 6} y={ypos(v) + 4} textAnchor="end" className="ow-axis">{fmt(v)}</text>
      </g>
    ));
    // no point with an x (no data yet): no labels, rather than an invalid date
    const most = Math.max(2, Math.floor(plotW / 64));
    const slots = days ?? cats;
    const slotAt = (i: number) => padL + ((i + 0.5) / slots.length) * plotW;
    // whole days: a label under its own bar or point; else evenly along a number or a time, or under each category
    const xl = compact || !xs.length ? [] : days
      ? labelled(days.length, numbered ? days.length : Math.min(5, most)).map((i) => ({ label: fmtX(days[i]!), at: kind === "bar" ? slotAt(i) : xpos({ x: days[i]! } as Point) }))
      : numeric
        ? [0, 0.25, 0.5, 0.75, 1].map((f) => ({ label: fmtX(xType === "date" ? new Date(xlo + f * (xhi - xlo)).toISOString().slice(0, 10) : xlo + f * (xhi - xlo)), at: padL + f * plotW }))
        : cats.map((c, i) => ({ label: c, at: slotAt(i) })).filter((_, i) => i % Math.ceil(cats.length / Math.max(2, Math.floor(plotW / 52))) === 0);
    const labels = xl.map((l, i) => <text key={i} x={l.at} y={height - 6} textAnchor="middle" className="ow-axis">{l.label}</text>);
    const names = series.length ? series : [""];
    legend = !compact && (series.length > 1 || (series.length === 1 && series[0] !== "")) ? series.map((s, i) => ({ name: s, c: paints[i % paints.length]!.css })) : [];
    let marks: React.ReactNode;
    if (kind === "bar") {
      const slot = plotW / Math.max(1, slots.length);
      const place = new Map(slots.map((v, i) => [v, i]));
      const bw = Math.max(2, numbered ? Math.min(72, slot - 10) : Math.min(40, (slot * 0.76) / (stacked ? 1 : names.length)));
      // among days with today in them, today stands out: the others are its soft ground (only for the app's own colour)
      const todayAt = numbered && xType === "date" && rawColors[0] === "accent" ? str(evaluate("today()", {}, x.env).value as Json).slice(0, 10) : "";
      const marked = todayAt !== "" && cats.includes(todayAt);
      const acc = new Map<string, number>();
      marks = pts.map((p, i) => {
        const si = names.indexOf(p.s);
        const cx = slotAt(place.get(str(p.x)) ?? 0);
        const base = stacked ? (acc.get(str(p.x)) ?? 0) : 0;
        if (stacked) acc.set(str(p.x), base + p.y);
        if (p.y === 0) return null; // nothing there: no sliver on the axis
        const x0 = stacked ? cx - bw / 2 : cx - (bw * names.length) / 2 + si * bw;
        const y1 = ypos(base + Math.max(p.y, 0));
        const y0 = ypos(base + Math.min(p.y, 0));
        const bar = <rect key={i} x={x0} y={Math.min(y0, y1)} width={bw - (stacked || numbered ? 0 : 2)} height={Math.max(1, Math.abs(y0 - y1))} rx={Math.min(10, bw / 3, Math.abs(y0 - y1) / 2)} fill={marked && str(p.x) !== todayAt ? "var(--accent-soft)" : colorOf(p.s, si)}><title>{`${str(p.x)}${p.s ? ` · ${p.s}` : ""}: ${fmt(p.y)}`}</title></rect>;
        return numbered ? <g key={i}>{bar}<text x={cx} y={Math.min(y0, y1) - 8} textAnchor="middle" className="ow-bar-value">{fmt(p.y)}</text></g> : bar;
      });
    } else {
      marks = names.map((s, si) => {
        const mine = pts.filter((p) => p.s === s).sort((a, b) => (numeric ? xv(a) - xv(b) : cats.indexOf(str(a.x)) - cats.indexOf(str(b.x))));
        if (!mine.length) return null;
        const d = mine.map((p, i) => `${i ? "L" : "M"} ${xpos(p).toFixed(1)} ${ypos(p.y).toFixed(1)}`).join(" ");
        const pi = (series.indexOf(s) >= 0 ? series.indexOf(s) : si) % paints.length;
        const pt = paints[pi]!;
        const grad = pt.gradient !== null || pt.pattern !== null;
        const c = kind === "area" ? pt.solid : pt.stroke;
        return (
          <g key={si}>
            {kind === "area" ? <path d={`${d} L ${xpos(mine[mine.length - 1]!).toFixed(1)} ${ypos(Math.max(lo, 0))} L ${xpos(mine[0]!).toFixed(1)} ${ypos(Math.max(lo, 0))} Z`} fill={grad ? pt.fill : c} opacity={grad ? 1 : 0.18} /> : null}
            <path d={d} fill="none" stroke={c} strokeWidth={compact ? 2 : 3} strokeLinejoin="round" strokeLinecap="round" />
            {!compact && mine.length <= 40 ? mine.map((p, i) => <circle key={i} cx={xpos(p)} cy={ypos(p.y)} r={mine.length <= 14 ? 4.5 : 8} fill={mine.length <= 14 ? c : "transparent"}><title>{`${fmtX(p.x)}: ${fmt(p.y)}`}</title></circle>) : null}
          </g>
        );
      });
    }
    body = (<>{compact ? null : grid}{labels}{marks}</>);
  }
  return (
    <Frame block={{ ...block, height: undefined }} className={`ow-chart${compact ? " is-compact" : ""}${donut ? " is-donut" : ""}`} style={{ minWidth: 0 }}>
      <div ref={wrap} className="ow-chart-plot">
        <svg viewBox={`0 0 ${w} ${height}`} width={w} height={height} aria-hidden>{defs}{body}</svg>
        {donut && !compact && block.centerText !== undefined && str(x.val(block.centerText)) ? (
          <div className="ow-donut-text" aria-hidden style={{ width: Math.max(0, hole * 1.7), insetBlockStart: height / 2 }}>{str(x.val(block.centerText))}</div>
        ) : null}
      </div>
      {legend.length ? (
        <ul className="ow-legend">
          {legend.map((l) => <li key={l.name}><span style={{ background: l.c }} />{l.name}</li>)}
        </ul>
      ) : null}
      <table className="ow-sr">
        <caption>{block.a11y?.label ? str(x.val(block.a11y.label)) : ""}</caption>
        <tbody>{pts.slice(0, 500).map((p, i) => <tr key={i}><th scope="row">{str(p.x)}</th>{p.s ? <td>{p.s}</td> : null}<td>{fmt(p.y)}</td></tr>)}</tbody>
      </table>
    </Frame>
  );
}

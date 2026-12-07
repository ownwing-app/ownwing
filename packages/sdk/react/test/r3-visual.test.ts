// Revision 3's visual rules that need no browser: pattern fills as CSS and SVG, the donut's and gauge's geometry, the
// counting number's maths, and the document's request form.
import { describe, expect, it } from "vitest";
import { patternCss, patternSvg, readFill } from "../src/runtime/fill.ts";
import { arcPath, donutSlices, gaugeArc, gaugeFraction, gaugeShape, innerRadiusOf, polar, slicePath } from "../src/runtime/arc.ts";
import { countAt, countDuration, easeOut } from "../src/runtime/count.ts";
import { readRequest } from "../src/ui/document.tsx";

const pat = (p: Record<string, unknown>) => {
  const f = readFill({ pattern: p } as never);
  if (f?.kind !== "pattern") throw new Error("not a pattern");
  return f.pattern;
};

describe("pattern fills", () => {
  it("fills in the defaults: 45 degrees, a gap of 6, 1.5 wide lines, 2 wide dots, clear background", () => {
    expect(pat({ kind: "stripes", color: "accent" })).toEqual({ kind: "stripes", color: "accent", background: null, angle: 45, gap: 6, width: 1.5 });
    expect(pat({ kind: "dots", color: "ink2", background: "clear" })).toMatchObject({ width: 2, background: null });
  });
  it("stripes run along the angle (0 toward the top): the gradient axis crosses them, 90 degrees on", () => {
    expect(patternCss(pat({ kind: "stripes", color: "accent", angle: 0, gap: 8, width: 2 }), false)).toBe("repeating-linear-gradient(90deg, var(--accent) 0, var(--accent) 2px, transparent 2px, transparent 8px)");
    expect(patternCss(pat({ kind: "stripes", color: "#112233", angle: 45 }), false)).toMatch(/^repeating-linear-gradient\(135deg, #112233 0, #112233 1.5px, transparent 1.5px, transparent 6px\)$/);
  });
  it("mirrors the angle in right-to-left", () => {
    expect(patternCss(pat({ kind: "stripes", color: "accent", angle: 45 }), true)).toMatch(/^repeating-linear-gradient\(45deg,/);
    expect(patternCss(pat({ kind: "stripes", color: "accent", angle: 0 }), true)).toMatch(/^repeating-linear-gradient\(90deg,/);
  });
  it("puts the background colour under the lines, and none when it is clear", () => {
    expect(patternCss(pat({ kind: "stripes", color: "accent", background: "accentSoft" }), false)).toMatch(/, var\(--accent-soft\)$/);
    expect(patternCss(pat({ kind: "stripes", color: "accent" }), false)).not.toMatch(/accent-soft/);
  });
  it("draws dots on a lattice anchored at the top-start corner, and a grid as two sets of lines at right angles", () => {
    expect(patternCss(pat({ kind: "dots", color: "red", gap: 10, width: 4 }), false)).toBe("radial-gradient(circle at 5px 5px, var(--c-red) 2px, transparent 2.6px) left top / 10px 10px");
    expect(patternCss(pat({ kind: "dots", color: "red", gap: 10, width: 4 }), true)).toContain("right top / 10px 10px");
    const g = patternCss(pat({ kind: "grid", color: "ink", angle: 0 }), false);
    expect(g.match(/repeating-linear-gradient/g)).toHaveLength(2);
    expect(g).toContain("90deg");
    expect(g).toContain("180deg");
  });
  it("is an SVG pattern in user space, turned by patternTransform (dots need no turn)", () => {
    const s = patternSvg(pat({ kind: "stripes", color: "accent", background: "surface2", angle: -45, gap: 10, width: 3 }), false);
    expect(s.attrs).toEqual({ patternUnits: "userSpaceOnUse", width: 10, height: 10, patternTransform: "rotate(-45)" });
    expect(s.marks.map((m) => m.tag)).toEqual(["rect", "line"]);
    expect(patternSvg(pat({ kind: "stripes", color: "accent", angle: 30 }), true).attrs.patternTransform).toBe("rotate(330)");
    const d = patternSvg(pat({ kind: "dots", color: "accent" }), false);
    expect(d.attrs).not.toHaveProperty("patternTransform");
    expect(d.marks[0]).toMatchObject({ tag: "circle", attrs: { r: 1 } });
    expect(patternSvg(pat({ kind: "grid", color: "accent" }), false).marks.map((m) => m.tag)).toEqual(["line", "line"]);
  });
  it("refuses an invalid pattern: nothing is drawn", () => {
    expect(readFill({ pattern: { kind: "stripes", color: "accent", gap: 1 } } as never)).toBeNull();
    expect(readFill({ pattern: { kind: "waves", color: "accent" } } as never)).toBeNull();
  });
});

describe("arcs", () => {
  it("measures angles from the top, clockwise", () => {
    const top = polar(50, 50, 40, 0);
    expect([top.x, top.y]).toEqual([50, 10]);
    const right = polar(50, 50, 40, 90);
    expect([Math.round(right.x), Math.round(right.y)]).toEqual([90, 50]);
  });
  it("draws a quarter arc with the small-arc flag, a three-quarter arc with the large one, a full turn as two halves", () => {
    expect(arcPath(50, 50, 40, 0, 90)).toBe("M 50 10 A 40 40 0 0 1 90 50");
    expect(arcPath(50, 50, 40, 0, 270)).toContain("0 1 1");
    expect(arcPath(50, 50, 40, 0, 360).match(/A /g)).toHaveLength(2);
  });
  it("cuts a donut in slices clockwise from the top, counter-clockwise in right-to-left", () => {
    expect(donutSlices([1, 1, 2])).toEqual([{ a0: 0, a1: 90 }, { a0: 90, a1: 180 }, { a0: 180, a1: 360 }]);
    expect(donutSlices([1, 1, 2], true)).toEqual([{ a0: 270, a1: 360 }, { a0: 180, a1: 270 }, { a0: 0, a1: 180 }]);
    expect(donutSlices([0, 0])).toEqual([{ a0: 0, a1: 0 }, { a0: 0, a1: 0 }]);
    expect(donutSlices([-5, 5])[0]).toEqual({ a0: 0, a1: 0 });
  });
  it("closes a slice through the hole's edge, and a lone slice is a ring", () => {
    expect(slicePath(50, 50, 40, 20, 0, 90)).toBe("M 50 10 A 40 40 0 0 1 90 50 L 70 50 A 20 20 0 0 0 50 30 Z");
    expect(slicePath(50, 50, 40, 20, 0, 360).match(/Z/g)).toHaveLength(2);
    expect(slicePath(50, 50, 40, 0, 0, 90)).toMatch(/^M 50 50 L 50 10/);
  });
  it("keeps the hole's radius between 0 and 0.9, 0.6 by default", () => {
    expect([innerRadiusOf(undefined), innerRadiusOf(0.62), innerRadiusOf(2), innerRadiusOf(-1)]).toEqual([0.6, 0.62, 0.9, 0]);
  });
  it("gives each gauge its arc: 180 open at the bottom, 270 open at the bottom, 360 a ring from the top", () => {
    expect(gaugeShape(180)).toEqual({ start: -90, end: 90, heightRatio: 0.5 });
    expect(gaugeShape(270)).toEqual({ start: -135, end: 135, heightRatio: 1 });
    expect(gaugeShape(360)).toEqual({ start: 0, end: 360, heightRatio: 1 });
    expect(gaugeShape(undefined).end).toBe(90);
  });
  it("clamps the value into its range", () => {
    expect([gaugeFraction(5, 0, 10), gaugeFraction(-3, 0, 10), gaugeFraction(30, 0, 10), gaugeFraction(1, 5, 5), gaugeFraction(612, 0, 1000)]).toEqual([0.5, 0, 1, 0, 0.612]);
  });
  it("sizes a gauge: line width 12 % of the diameter by default, the half gauge shorter than wide", () => {
    const g = gaugeArc(180, 0.5, 160);
    expect(g.lineWidth).toBeCloseTo(19.2);
    expect(g.width).toBe(160);
    expect(g.height).toBeLessThan(160);
    expect(g.value).toMatch(/^M 9.6 80 /);
    expect(gaugeArc(180, 0, 160).value).toBe("");
    expect(gaugeArc(360, 1, 100, 10).value.match(/A /g)).toHaveLength(2);
    expect(gaugeArc(360, 0.5, 100, 10).height).toBe(100);
  });
  it("mirrors a gauge in right-to-left: the value fills from the other end", () => {
    const ltr = gaugeArc(180, 0.25, 100, 10, false);
    const rtl = gaugeArc(180, 0.25, 100, 10, true);
    expect(rtl.track).toBe(ltr.track); // the track is symmetric
    expect(rtl.value).not.toBe(ltr.value);
    expect(ltr.value.startsWith("M 5 50")).toBe(true);
    expect(rtl.value.includes("95 50")).toBe(true);
  });
});

describe("counting numbers", () => {
  it("takes 600 ms by default and 0 to 2,000 at most", () => {
    expect([countDuration(undefined), countDuration(250), countDuration(-5), countDuration(9000), countDuration("x")]).toEqual([600, 250, 0, 2000, 600]);
  });
  it("eases out: quick first, then settling", () => {
    expect([easeOut(0), easeOut(1), easeOut(-1), easeOut(2)]).toEqual([0, 1, 0, 1]);
    expect(easeOut(0.5)).toBeGreaterThan(0.5);
    expect(easeOut(0.2)).toBeGreaterThan(easeOut(0.1) * 1.5 - 1e-9);
  });
  it("goes from the old number to the new, and stops on it", () => {
    expect(countAt(100, 200, 0, 600)).toBe(100);
    expect(countAt(100, 200, 600, 600)).toBe(200);
    expect(countAt(100, 200, 900, 600)).toBe(200);
    const mid = countAt(100, 200, 300, 600);
    expect(mid).toBeGreaterThan(150);
    expect(mid).toBeLessThan(200);
    expect(countAt(200, 100, 300, 600)).toBeLessThan(150);
    expect(countAt(1, 2, 10, 0)).toBe(2);
  });
});

describe("document src as a request", () => {
  it("reads a path as a GET, an object as its method and body, and refuses another host", () => {
    expect(readRequest("/api/a.pdf")).toEqual({ path: "/api/a.pdf", method: "GET" });
    expect(readRequest({ path: "/api/preview", method: "post", body: { a: 1 } })).toEqual({ path: "/api/preview", method: "POST", body: { a: 1 } });
    expect(readRequest({ path: "/api/preview" })).toEqual({ path: "/api/preview", method: "GET", body: undefined });
    expect(readRequest("https://evil.example/x.pdf")).toBeNull();
    expect(readRequest({ path: "//evil.example" })).toBeNull();
    expect(readRequest(null)).toBeNull();
  });
});

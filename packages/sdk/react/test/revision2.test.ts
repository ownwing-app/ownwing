// Revision 2's vector sections through the renderer's own code: durations (the shared evaluator behind `ev`),
// timers (the arithmetic every renderer ports), fills (what the renderer draws, and the ink it asks for).
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { nextChange, parseHex, timerText, type Env, type Json, type TimerSpec } from "@ownwing/sdk/ui";
import { ev } from "../src/runtime/values.ts";
import { fillCss, fillSvg, gradientInk, gradientLine, readFill } from "../src/runtime/fill.ts";
import { instantMs, spokenDuration } from "../src/ui/timer.tsx";

interface Case { group: string; expr: string; expect?: Json; warn?: string; error?: "parse"; env?: Partial<Env>; loose?: boolean }
interface TimerCase { name: string; spec: TimerSpec; format: string; now: number; locale?: string; expect: string; next: number | null }
interface InkCase { name: string; fill: Json; scheme: "light" | "dark"; luminance: number; ink: "light" | "dark" }
const v = JSON.parse(readFileSync(join(import.meta.dirname, "../../../contracts/ui/vectors.json"), "utf8")) as {
  env: Env;
  scope: Record<string, Json>;
  durations: { cases: Case[] };
  timers: { cases: TimerCase[] };
  fills: { tokens: Record<"light" | "dark", Record<string, string>>; valid: { name: string; fill: Json; ok: boolean }[]; ink: InkCase[] };
};
const loose = (x: Json): Json => (typeof x === "string" ? x.replace(/[\u00a0\u202f\u2009]/g, " ") : x);

describe("durations (formatDuration, durationSince) through ev()", () => {
  for (const c of v.durations.cases) {
    it(c.expr + (c.env ? " " + JSON.stringify(c.env) : ""), () => {
      const logged: string[] = [];
      const got = ev(`=${c.expr}`, v.scope, { ...v.env, ...c.env } as Env, (m) => logged.push(m));
      if (c.error === "parse") return void expect(got).toBeNull();
      expect(c.loose ? loose(got) : got).toEqual(c.loose ? loose(c.expect ?? null) : (c.expect ?? null));
      if (c.warn) expect(logged.some((m) => m.startsWith(`${c.warn}:`))).toBe(true);
      else expect(logged).toEqual([]);
    });
  }
});

describe("timers: what the block draws and when it next changes", () => {
  for (const c of v.timers.cases) {
    it(c.name, () => {
      expect(loose(timerText(c.spec, c.now, c.format, { locale: c.locale ?? "en-US" })!)).toBe(loose(c.expect));
      expect(nextChange(c.spec, c.now, c.format)).toBe(c.next);
    });
  }
  it("a timer's instants: epoch ms as they are, ISO in any form (a local one in the person's zone)", () => {
    const env = { ...v.env, timeZone: "Europe/Paris" } as Env;
    expect(instantMs(1800000000000, env)).toBe(1800000000000);
    expect(instantMs("2026-12-04T10:25:00Z", env)).toBe(Date.parse("2026-12-04T10:25:00Z"));
    expect(instantMs("2026-12-04T10:25:00", env)).toBe(Date.parse("2026-12-04T09:25:00Z"));
    expect(instantMs(null, env)).toBeNull();
    expect(instantMs("soon", env)).toBeNull();
    expect(instantMs(Number.NaN, env)).toBeNull();
  });
  it("is spelled out for a screen reader, in the person's language", () => {
    expect(spokenDuration(3909000, "hms", "en-US")).toBe("1 hour, 5 minutes, 9 seconds");
    expect(spokenDuration(3909000, "hm", "en-US")).toBe("1 hour, 5 minutes");
    expect(spokenDuration(0, "auto", "en-US")).toBe("0 seconds");
    expect(spokenDuration(61000, "auto", "fr-FR").replace(/[\u00a0\u202f]/g, " ")).toBe("1 minute et 1 seconde");
  });
});

describe("fills", () => {
  const resolverOf = (scheme: "light" | "dark") => (s: string) => parseHex(s) ?? parseHex(v.fills.tokens[scheme][s] ?? "");
  for (const c of v.fills.valid) it(`readFill: ${c.name}`, () => expect(readFill(c.fill) !== null).toBe(c.ok));
  for (const c of v.fills.ink) {
    it(`ink: ${c.name} (${c.scheme})`, () => {
      const f = readFill(c.fill)!;
      const ink = gradientInk(f, resolverOf(c.scheme), parseHex(v.fills.tokens[c.scheme].surface!)!);
      if (f.kind === "color") return void expect(ink).toBeNull(); // only a gradient changes the ink
      expect(ink?.ink).toBe(c.ink === "dark" ? "#000000" : "#FFFFFF");
    });
  }
  const g = (angle: number) => readFill({ gradient: { kind: "linear", angle, stops: [{ color: "accent", at: 0 }, { color: "#00000080", at: 0.5 }, { color: "indigo", at: 0.5 }, { color: "indigo", at: 1 }] } })!;
  it("draws a linear gradient as CSS, with the angle mirrored in right-to-left and hard edges kept", () => {
    expect(fillCss(g(135), false)).toBe("linear-gradient(135deg, var(--accent) 0%, #00000080 50%, var(--c-indigo) 50%, var(--c-indigo) 100%)");
    expect(fillCss(g(135), true)).toMatch(/^linear-gradient\(225deg,/);
    expect(fillCss(g(90), true)).toMatch(/^linear-gradient\(270deg,/);
    expect(fillCss(g(180), true)).toMatch(/^linear-gradient\(180deg,/);
  });
  it("draws a radial gradient with the radius in px of the longer side, and x mirrored", () => {
    const r = readFill({ gradient: { kind: "radial", center: { x: 0.2, y: 0 }, radius: 1, stops: [{ color: "orange", at: 0 }, { color: "red", at: 1 }] } })!;
    expect(fillCss(r, false, { w: 200, h: 100 })).toBe("radial-gradient(circle 200px at 20% 0%, var(--c-orange) 0%, var(--c-red) 100%)");
    expect(fillCss(r, true, { w: 200, h: 100 })).toContain("at 80% 0%");
    expect(fillCss(r, false)).toBeUndefined(); // the box is not known yet
  });
  it("gives a solid colour as its token's variable or the hex", () => {
    expect(fillCss(readFill("surface2"), false)).toBe("var(--surface-2)");
    expect(fillCss(readFill("#1068F080"), false)).toBe("#1068F080");
  });
  it("puts the first colour on one corner and the last on the opposite one (CSS's rule)", () => {
    const l = gradientLine(90, { w: 200, h: 100 });
    expect([l.x1, l.y1, l.x2, l.y2].map(Math.round)).toEqual([0, 50, 200, 50]);
    const d = gradientLine(135, { w: 200, h: 100 });
    expect(Math.round(d.x1)).toBe(25);
    expect(Math.round(d.y1)).toBe(-25);
    expect(Math.round(d.x2)).toBe(175);
    expect(Math.round(d.y2)).toBe(125);
    const t = gradientLine(0, { w: 200, h: 100 });
    expect([t.x1, t.y1, t.x2, t.y2].map(Math.round)).toEqual([100, 100, 100, 0]);
  });
  it("makes SVG paints: over the shape's box, or in user space for a flat line", () => {
    const f = g(180);
    if (f.kind !== "gradient") throw new Error("not a gradient");
    const box = fillSvg(f, false);
    expect(box.tag).toBe("linearGradient");
    expect(box.attrs).toMatchObject({ gradientUnits: "objectBoundingBox" });
    expect(Number(box.attrs.y1)).toBeCloseTo(0, 5);
    expect(Number(box.attrs.y2)).toBeCloseTo(1, 5);
    const space = fillSvg(f, false, { x: 44, y: 8, w: 300, h: 150 });
    expect(space.attrs).toMatchObject({ gradientUnits: "userSpaceOnUse" });
    expect(Math.round(Number(space.attrs.y2))).toBe(158);
  });
});

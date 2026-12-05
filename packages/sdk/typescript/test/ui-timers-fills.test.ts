import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { validateDocument, checkFill, fillLuminance, inkOn, nextChange, parseHex, timerText, INK_THRESHOLD, type TimerSpec } from "../src/ui/index.js";

// the timer's arithmetic and the fills' rules every renderer shares (packages/contracts/ui/vectors.json)
interface TimerCase { name: string; spec: TimerSpec; format: string; now: number; locale?: string; expect: string; next: number | null }
interface FillCase { name: string; fill: unknown; ok: boolean }
interface InkCase { name: string; fill: unknown; scheme: "light" | "dark"; luminance: number; ink: "light" | "dark" }
const v = JSON.parse(readFileSync(new URL("../../../contracts/ui/vectors.json", import.meta.url), "utf8")) as {
  timers: { cases: TimerCase[] };
  fills: { threshold: number; tokens: Record<"light" | "dark", Record<string, string>>; valid: FillCase[]; ink: InkCase[]; patterns: { valid: FillCase[]; ink: InkCase[] } };
};
const loose = (x: string) => x.replace(/[   ]/g, " ");

describe("timers in packages/contracts/ui/vectors.json", () => {
  for (const c of v.timers.cases) {
    it(c.name, () => {
      expect(loose(timerText(c.spec, c.now, c.format, { locale: c.locale ?? "en-US" })!)).toBe(loose(c.expect));
      expect(nextChange(c.spec, c.now, c.format)).toBe(c.next);
    });
  }
  it("never changes its text before the next change it announces, and does at it", () => {
    for (const c of v.timers.cases) {
      if (c.next === null) continue;
      const env = { locale: c.locale ?? "en-US" };
      const at = timerText(c.spec, c.now, c.format, env);
      // every wall-clock second before `next` shows the same text, `next` a different one (a finished countdown reaches 0 and stops)
      for (let t = Math.floor(c.now / 1000) * 1000 + 1000; t < c.next; t += 1000) expect(timerText(c.spec, t, c.format, env), `${c.name} at +${t - c.now}`).toBe(at);
      expect(timerText(c.spec, c.next, c.format, env), c.name).not.toBe(at);
    }
  });
});

describe("fills in packages/contracts/ui/vectors.json", () => {
  it("uses the threshold of the spec", () => {
    expect(v.fills.threshold).toBe(INK_THRESHOLD);
  });
  for (const c of v.fills.valid) it(`valid: ${c.name}`, () => expect(checkFill(c.fill).ok).toBe(c.ok));
  // the schema and the validator say the same of every fill that isn't an expression
  for (const c of v.fills.valid) {
    if (JSON.stringify(c.fill)?.includes('"=')) continue;
    it(`the validator agrees: ${c.name}`, () => expect(validateDocument({ version: 1, body: { type: "shape", shape: "rect", fill: c.fill } }).ok).toBe(c.ok));
  }
  for (const c of v.fills.ink) {
    it(`ink: ${c.name} (${c.scheme})`, () => {
      const tokens = v.fills.tokens[c.scheme];
      const resolve = (s: string) => parseHex(s) ?? parseHex(tokens[s] ?? "");
      const surface = parseHex(tokens.surface!)!;
      expect(fillLuminance(c.fill, resolve, surface)!).toBeCloseTo(c.luminance, 4);
      expect(inkOn(c.fill, resolve, surface)).toBe(c.ink);
    });
  }
  for (const c of v.fills.patterns.valid) it(`pattern valid: ${c.name}`, () => expect(checkFill(c.fill).ok).toBe(c.ok));
  for (const c of v.fills.patterns.valid) {
    if (JSON.stringify(c.fill)?.includes('"=')) continue;
    it(`pattern, the validator agrees: ${c.name}`, () => expect(validateDocument({ version: 1, body: { type: "shape", shape: "rect", fill: c.fill } }).ok).toBe(c.ok));
    it(`pattern, as a background: ${c.name}`, () => expect(validateDocument({ version: 1, body: { type: "vstack", background: c.fill } }).ok).toBe(c.ok));
  }
  for (const c of v.fills.patterns.ink) {
    it(`pattern ink: ${c.name} (${c.scheme})`, () => {
      const tokens = v.fills.tokens[c.scheme];
      const resolve = (s: string) => parseHex(s) ?? parseHex(tokens[s] ?? "");
      const surface = parseHex(tokens.surface!)!;
      expect(fillLuminance(c.fill, resolve, surface)!).toBeCloseTo(c.luminance, 4);
      expect(inkOn(c.fill, resolve, surface)).toBe(c.ink);
    });
  }
  it("gives no ink for an invalid fill or a colour it can't resolve", () => {
    const none = () => null;
    expect(inkOn("accent", none, [255, 255, 255, 1])).toBeNull();
    expect(inkOn("fuchsia", (s) => parseHex(s), [255, 255, 255, 1])).toBeNull();
  });
});

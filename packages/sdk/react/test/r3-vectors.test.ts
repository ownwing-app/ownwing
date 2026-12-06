// Revision 3's vector sections that touch the web renderer: the maths and parsing helpers through ev(), and the pattern
// fills' validity and ink verdicts through the renderer's own fill code.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parseHex, type Env, type Json } from "@ownwing/sdk/ui";
import { ev } from "../src/runtime/values.ts";
import { gradientInk, readFill } from "../src/runtime/fill.ts";

interface Case { group: string; expr: string; expect?: Json; warn?: string; error?: "parse"; env?: Partial<Env>; approx?: boolean; decimal?: string }
const v = JSON.parse(readFileSync(join(import.meta.dirname, "../../../contracts/ui/vectors.json"), "utf8")) as {
  env: Env;
  scope: Record<string, Json>;
  math: { cases: Case[] };
  parsing: { cases: Case[] };
  fills: { tokens: Record<"light" | "dark", Record<string, string>>; patterns: { valid: { name: string; fill: Json; ok: boolean }[]; ink: { name: string; fill: Json; scheme: "light" | "dark"; ink: "light" | "dark" }[] } };
};

function run(c: Case) {
  const logged: string[] = [];
  const env = { ...v.env, ...c.env, ...(c.decimal ? { decimal: c.decimal } : {}) } as Env;
  const got = ev(`=${c.expr}`, v.scope, env, (m) => logged.push(m));
  if (c.error === "parse") return void expect(got).toBeNull();
  const want = c.expect ?? null;
  if (c.approx && typeof want === "number" && typeof got === "number") expect(want === 0 ? got : Math.abs(got - want) / Math.abs(want)).toBeLessThanOrEqual(want === 0 ? 0 : 1e-12);
  else expect(got).toEqual(want);
  if (c.warn) expect(logged.some((m) => m.startsWith(`${c.warn}:`))).toBe(true);
  else expect(logged).toEqual([]);
}

describe("math (sqrt, sin, cos, atan2, pi) through ev()", () => {
  for (const c of v.math.cases) it(c.expr, () => run(c));
});
describe("parsing (parseNumber, parseDuration, urlEncode) through ev()", () => {
  for (const c of v.parsing.cases) it(`${c.expr}${c.env ? " " + JSON.stringify(c.env) : ""}`, () => run(c));
});
describe("fills.patterns", () => {
  for (const c of v.fills.patterns.valid) it(`readFill: ${c.name}`, () => expect(readFill(c.fill) !== null).toBe(c.ok));
  for (const c of v.fills.patterns.ink) {
    it(`ink: ${c.name} (${c.scheme})`, () => {
      const f = readFill(c.fill)!;
      const resolve = (s: string) => parseHex(s) ?? parseHex(v.fills.tokens[c.scheme][s] ?? "");
      expect(gradientInk(f, resolve, parseHex(v.fills.tokens[c.scheme].surface!)!)?.ink).toBe(c.ink === "dark" ? "#000000" : "#FFFFFF");
    });
  }
});

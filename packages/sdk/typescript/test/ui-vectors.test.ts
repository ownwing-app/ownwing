import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { evaluate, parse, type Env, type Json } from "../src/ui/expr.js";

// the cases every evaluator shares (packages/contracts/ui/vectors.json)
interface Case {
  group: string;
  expr: string;
  expect?: Json;
  warn?: string;
  error?: "parse";
  env?: Partial<Env>;
  budget?: number;
  loose?: boolean;
  approx?: boolean;
}
const v = JSON.parse(readFileSync(new URL("../../../contracts/ui/vectors.json", import.meta.url), "utf8")) as { env: Env; scope: Record<string, Json>; cases: Case[]; durations: { cases: Case[] }; math: { cases: Case[] }; parsing: { cases: Case[] } };
const loose = (x: Json): Json => (typeof x === "string" ? x.replace(/[   ]/g, " ") : x);

describe("packages/contracts/ui/vectors.json", () => {
  it("has a few hundred cases in every group", () => {
    expect(v.cases.length).toBeGreaterThan(300);
    expect(v.durations.cases.length).toBeGreaterThan(80);
    expect(v.math.cases.length).toBeGreaterThan(50);
    expect(v.parsing.cases.length).toBeGreaterThan(200);
  });
  for (const c of [...v.cases, ...v.durations.cases, ...v.math.cases, ...v.parsing.cases]) {
    it(`${c.group}: ${c.expr}${c.env ? " " + JSON.stringify(c.env) : ""}`, () => {
      const env = { ...v.env, ...c.env } as Env;
      if (c.error === "parse") {
        expect(() => parse(c.expr)).toThrow();
        const r = evaluate(c.expr, v.scope, env);
        expect(r.value).toBeNull();
        expect(r.warnings.map((w) => w.code)).toEqual(["parse"]);
        return;
      }
      const r = evaluate(c.expr, v.scope, env, { budget: c.budget });
      const want = c.expect ?? null;
      if (c.approx && typeof want === "number") {
        // sin, cos and atan2 differ in the last digits between platforms: a relative error of 1e-12
        expect(typeof r.value).toBe("number");
        expect(Math.abs((r.value as number) - want)).toBeLessThanOrEqual(1e-12 * Math.abs(want));
      } else expect(c.loose ? loose(r.value) : r.value).toEqual(c.loose ? loose(want) : want);
      if (c.warn) expect(r.warnings.map((w) => w.code)).toContain(c.warn);
      else expect(r.warnings).toEqual([]);
    });
  }
});

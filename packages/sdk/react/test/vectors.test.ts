// The renderer evaluates every property through `ev` (values.ts), which is the SDK's evaluator:
// the shared vectors (packages/contracts/ui/vectors.json) must pass through it unchanged.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Env, Json } from "@ownwing/sdk/ui";
import { ev } from "../src/runtime/values.ts";

interface Case {
  group: string;
  expr: string;
  expect?: Json;
  warn?: string;
  error?: "parse";
  env?: Partial<Env>;
  loose?: boolean;
  budget?: number;
}
const v = JSON.parse(readFileSync(join(import.meta.dirname, "../../../contracts/ui/vectors.json"), "utf8")) as { env: Env; scope: Record<string, Json>; cases: Case[] };
const loose = (x: Json): Json => (typeof x === "string" ? x.replace(/[\u00a0\u202f\u2009]/g, " ") : x);

describe("packages/contracts/ui/vectors.json through the renderer's ev()", () => {
  const cases = v.cases.filter((c) => c.budget === undefined); // the budget is an evaluator option the renderer doesn't set
  for (const c of cases) {
    it(`${c.group}: ${c.expr}${c.env ? " " + JSON.stringify(c.env) : ""}`, () => {
      const logged: string[] = [];
      const env = { ...v.env, ...c.env } as Env;
      const got = ev(`=${c.expr}`, v.scope, env, (m) => logged.push(m));
      const want = c.expect ?? null;
      if (c.error === "parse") {
        expect(got).toBeNull();
        expect(logged[0]).toMatch(/^parse:/);
        return;
      }
      expect(c.loose ? loose(got) : got).toEqual(c.loose ? loose(want) : want);
      if (c.warn) expect(logged.some((m) => m.startsWith(`${c.warn}:`))).toBe(true);
      else expect(logged).toEqual([]);
    });
  }
});

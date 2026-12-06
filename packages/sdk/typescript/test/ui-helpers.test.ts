import { readFileSync, writeFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { HELPERS } from "../src/ui/index.js";

// packages/contracts/ui/helpers.json: every helper's arity and the places a lambda goes, for the SDKs that only
// parse expressions (Rust). Regenerate with: OWNWING_UPDATE=1 npm test -- ui-helpers
const file = new URL("../../../contracts/ui/helpers.json", import.meta.url);

function table() {
  const out: Record<string, { min: number; max: number | null; fn: number[] }> = {};
  for (const name of Object.keys(HELPERS).sort()) {
    const h = HELPERS[name]!;
    out[name] = { min: h.min, max: Number.isFinite(h.max) ? h.max : null, fn: h.fn };
  }
  return out;
}

describe("packages/contracts/ui/helpers.json", () => {
  it("is the evaluator's table", () => {
    const text = JSON.stringify({ about: "Generated from HELPERS in packages/sdk/typescript/src/ui/expr.ts (OWNWING_UPDATE=1 npm test -- ui-helpers): each helper's argument count (max null: any number) and the argument places a function (x => …) goes.", helpers: table() }, null, 1) + "\n";
    if (process.env.OWNWING_UPDATE) writeFileSync(file, text);
    expect(readFileSync(file, "utf8")).toBe(text);
  });
});

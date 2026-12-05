import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { normalizeShortcut, parseShortcut } from "../src/ui/index.js";

// keyboard shortcuts (packages/contracts/ui/vectors.json `shortcuts`)
interface Case { input: string; canonical?: string; bare?: boolean; refused?: string }
const v = JSON.parse(readFileSync(new URL("../../../contracts/ui/vectors.json", import.meta.url), "utf8")) as { shortcuts: { cases: Case[] } };

describe("shortcuts in packages/contracts/ui/vectors.json", () => {
  it("has accepted and refused cases of every reason", () => {
    expect(v.shortcuts.cases.length).toBeGreaterThan(100);
    expect(new Set(v.shortcuts.cases.map((c) => c.refused ?? "ok"))).toEqual(new Set(["ok", "syntax", "modifier", "key", "refused"]));
  });
  for (const c of v.shortcuts.cases) {
    it(`${JSON.stringify(c.input)} ${c.canonical ? "is " + c.canonical : "is refused: " + c.refused}`, () => {
      const r = parseShortcut(c.input);
      if (c.canonical !== undefined) {
        expect(r.ok && r.canonical).toBe(c.canonical);
        expect(r.ok && r.bare).toBe(c.bare);
        expect(normalizeShortcut(c.input)).toBe(c.canonical);
        // canonical forms are fixed points
        expect(normalizeShortcut(c.canonical)).toBe(c.canonical);
      } else {
        expect(r.ok ? "ok" : r.reason).toBe(c.refused);
        expect(normalizeShortcut(c.input)).toBeNull();
      }
    });
  }
});

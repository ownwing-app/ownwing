import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { act, barcodeChecks, BARCODE_FORMATS, field, normalizeBarcode, scanner, screen, upceToUpca, validateDocument, vstack } from "../src/ui/index.js";

// revision 5 (packages/contracts/ui/README.md § 4.13): the live barcode scanner
const contracts = (rel: string) => readFileSync(new URL(`../../../contracts/ui/${rel}`, import.meta.url), "utf8");
interface Case { text: string; format: string; formats?: string[]; expect: { code: string; format: string } | null }
const vectors = JSON.parse(contracts("vectors.json")) as { barcodes: { cases: Case[] } };
const warns = (v: { warnings: { message: string }[] }) => v.warnings.map((e) => e.message).join("\n");

describe("barcodes in packages/contracts/ui/vectors.json", () => {
  it("covers every format, reported and dropped", () => {
    expect(vectors.barcodes.cases.length).toBeGreaterThanOrEqual(50);
    const reported = new Set(vectors.barcodes.cases.filter((c) => c.expect).map((c) => c.expect!.format));
    expect([...reported].sort()).toEqual([...BARCODE_FORMATS].sort());
    expect(vectors.barcodes.cases.some((c) => c.expect === null)).toBe(true);
  });
  for (const c of vectors.barcodes.cases) {
    const name = `${JSON.stringify(c.text.length > 40 ? c.text.slice(0, 20) + "…" : c.text)} as ${c.format}${c.formats ? ` of ${c.formats.join(",") || "[]"}` : ""}`;
    it(name, () => expect(normalizeBarcode(c.text, c.format, c.formats)).toEqual(c.expect));
  }
  it("writes a UPC-E out as its UPC-A", () => {
    expect(upceToUpca("04252614")).toBe("042100005264");
    expect(upceToUpca("01234565")).toBe("012345000065");
    expect(upceToUpca("24252614")).toBeNull();
    expect(barcodeChecks("042100005264", "upca")).toBe(true);
  });
});

describe("the scanner block", () => {
  const doc = (extra: Record<string, unknown> = {}) =>
    screen({ title: "Scan", state: { code: null }, body: vstack([scanner({ bind: "code", fallback: field({ kind: "text", label: "Code", bind: "code" }), ...extra })]) });

  it("validates with a fallback, the formats and onScan", () => {
    const v = validateDocument(doc({ formats: ["ean13", "qr"], onScan: act.toast("=event.code"), paused: "=state.code != null", torch: false, hint: "Point at a barcode" }));
    expect(v.errors).toEqual([]);
    expect(v.warnings).toEqual([]);
  });
  it("refuses an unknown format, a repeated one and an empty list", () => {
    for (const formats of [["ean-13"], ["qr", "qr"], []]) expect(validateDocument(doc({ formats })).ok).toBe(false);
  });
  it("warns without a fallback, without bind or onScan, and on a second scanner", () => {
    expect(warns(validateDocument(screen({ title: "Scan", state: { code: null }, body: scanner({ bind: "code" }) })))).toContain("scanner-fallback");
    expect(warns(validateDocument(screen({ title: "Scan", body: scanner({ fallback: field({ kind: "text", label: "Code", name: "c" }) }) })))).toContain("nobody gets");
    const two = screen({ title: "Scan", state: { a: null, b: null }, body: vstack([scanner({ bind: "a", fallback: vstack([]) }), scanner({ bind: "b", fallback: vstack([]) })]) });
    expect(warns(validateDocument(two))).toContain("one camera");
  });
  it("warns when it binds state the document doesn't declare", () => {
    expect(warns(validateDocument(screen({ title: "Scan", body: scanner({ bind: "code", fallback: vstack([]) }) })))).toContain("binds code");
  });
  it("checks the expressions of onScan", () => {
    const v = validateDocument(doc({ onScan: act.toast("=event.code +") }));
    expect(v.ok).toBe(false);
  });
  it("the example validates with no warning", () => {
    const v = validateDocument(JSON.parse(contracts("examples/scanner.json")));
    expect(v.errors).toEqual([]);
    expect(v.warnings).toEqual([]);
  });
});

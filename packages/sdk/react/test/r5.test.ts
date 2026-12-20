// Revision 5 (packages/contracts/ui/README.md § 4.13): the scanner's rules without a camera: the formats, "once while
// it stays in view", the detectors' names, and when the browser's own BarcodeDetector is used. The camera itself is
// e2e/r5.mjs (Chromium with a fake camera filming a barcode).
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { BARCODE_FORMATS } from "@ownwing/sdk/ui";
import { DETECTOR_NAMES, formatsOf, fromDetector, fromZxing, GONE_MS, nativeDetector, reportable, SeenCodes, ZXING_NAMES } from "../src/runtime/scan.ts";

describe("scanner: the formats", () => {
  it("reads the product codes when the block gives none, and known names only, each once", () => {
    expect(formatsOf(undefined)).toEqual(["ean13", "ean8", "upca", "upce"]);
    expect(formatsOf([])).toEqual(["ean13", "ean8", "upca", "upce"]);
    expect(formatsOf(["qr", "qr", "nope", 3, "ean13"])).toEqual(["qr", "ean13"]);
  });
  it("names every format for both detectors, and maps the answers back", () => {
    for (const f of BARCODE_FORMATS) {
      expect(fromDetector(DETECTOR_NAMES[f])).toBe(f);
      expect(ZXING_NAMES[f]).toBeTruthy();
    }
    expect(fromDetector("unknown")).toBeNull();
    expect(fromZxing("EAN13", "EANUPC")).toBe("ean13");
    expect(fromZxing("ISBN", "EANUPC")).toBe("ean13");
    expect(fromZxing("UPCA", "EANUPC")).toBe("upca");
    expect(fromZxing("UPCE", "EANUPC")).toBe("upce");
    expect(fromZxing("EAN8", "EANUPC")).toBe("ean8");
    expect(fromZxing("EAN5", "EANUPC")).toBeNull();
    expect(fromZxing("QRCodeModel2", "QRCode")).toBe("qr");
    expect(fromZxing("MicroQRCode", "QRCode")).toBeNull();
    expect(fromZxing("ITF14", "ITF")).toBe("itf");
    expect(fromZxing("Code39Std", "Code39")).toBe("code39");
    expect(fromZxing("PZN", "Code39")).toBeNull();
    expect(fromZxing("AztecCode", "Aztec")).toBe("aztec");
    expect(fromZxing("CompactPDF417", "PDF417")).toBe("pdf417");
    expect(fromZxing("DataMatrix", "DataMatrix")).toBe("dataMatrix");
    expect(fromZxing("Code128", "Code128")).toBe("code128");
    expect(fromZxing("Codabar", "Codabar")).toBe("codabar");
    expect(fromZxing("Code93", "Code93")).toBe("code93");
    expect(fromZxing("MaxiCode", "MaxiCode")).toBeNull();
  });
});

describe("scanner: what a frame reports", () => {
  it("normalizes, drops bad reads and repeats", () => {
    expect(reportable([
      { text: "0036000291452", format: "ean13" },
      { text: "4006381333932", format: "ean13" },
      { text: "036000291452", format: "upca" },
      { text: "https://example.com", format: "qr" },
    ], ["ean13", "upca"])).toEqual([{ code: "036000291452", format: "upca" }]);
  });
});

describe("scanner: once while it stays in view", () => {
  it("reports a code once while it is seen, again after it was gone for more than 1.5 s", () => {
    const s = new SeenCodes();
    expect(s.frame(["A"], 0, true)).toBe("A");
    expect(s.frame(["A"], 500, true)).toBeNull();
    expect(s.frame([], 900, true)).toBeNull();
    expect(s.frame(["A"], 500 + GONE_MS, true)).toBeNull();
    expect(s.frame(["A"], 500 + 2 * GONE_MS + 1, true)).toBe("A");
  });
  it("reports another code at once, then the first again", () => {
    const s = new SeenCodes();
    expect(s.frame(["A"], 0, true)).toBe("A");
    expect(s.frame(["B", "A"], 100, true)).toBe("B");
    expect(s.frame(["A"], 200, true)).toBe("A");
  });
  it("reports one code per frame, the first new one", () => {
    const s = new SeenCodes();
    expect(s.frame(["A", "B"], 0, true)).toBe("A");
    expect(s.frame(["A", "B"], 100, true)).toBe("B");
    expect(s.frame(["A", "B"], 200, true)).toBe("A");
  });
  it("while not reporting, keeps the last code in view and drops the others", () => {
    const s = new SeenCodes();
    expect(s.frame(["A"], 0, true)).toBe("A");
    for (let t = 1000; t <= 5000; t += 1000) expect(s.frame(["A", "B"], t, false)).toBeNull();
    // A never left: not reported again when reporting resumes; B was dropped, so it is new
    expect(s.frame(["A", "B"], 5100, true)).toBe("B");
    const s2 = new SeenCodes();
    s2.frame(["A"], 0, true);
    s2.frame(["A"], 1000, false);
    expect(s2.frame(["A"], 2000, true)).toBeNull();
  });
});

describe("scanner: the browser's own detector", () => {
  class Fake {
    static formats = ["ean_13", "ean_8", "upc_a", "upc_e", "qr_code"];
    static async getSupportedFormats() {
      return Fake.formats;
    }
    constructor(public opts: { formats: string[] }) {}
    async detect() {
      return [{ rawValue: "4006381333931", format: "ean_13" }, { rawValue: "x", format: "made_up" }];
    }
  }
  it("is used when it reads every asked format", async () => {
    const d = await nativeDetector(["ean13", "qr"], { BarcodeDetector: Fake });
    expect(d).not.toBeNull();
    expect(await d!(null as never)).toEqual([{ text: "4006381333931", format: "ean13" }]);
  });
  it("isn't when a format is missing, or there is none", async () => {
    expect(await nativeDetector(["ean13", "aztec"], { BarcodeDetector: Fake })).toBeNull();
    expect(await nativeDetector(["ean13"], {})).toBeNull();
  });
});

describe("scanner: the wasm stays on the renderer's own host", () => {
  it("loads zxing's .wasm from the build's assets, never a CDN", () => {
    const src = readFileSync(join(import.meta.dirname, "../src/runtime/scan.ts"), "utf8");
    expect(src).toContain("zxing_reader.wasm?url");
    expect(src).toContain("locateFile");
  });
});

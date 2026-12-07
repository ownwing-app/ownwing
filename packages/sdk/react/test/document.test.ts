// The document viewer's rules that need no browser: content types, names, limits, zoom.
import { describe, expect, it } from "vitest";
import { LIMITS, MAX_ZOOM, MIN_ZOOM, clampZoom, fileName, typeMatches } from "../src/ui/document.tsx";
import { MAX_BITMAPS, MAX_PAGES, MAX_SIDE } from "../src/ui/pdf-pages.tsx";

describe("document", () => {
  it("accepts exactly the kind's Content-Type: a PDF is a PDF, an image is a png, jpeg, gif or webp (never SVG)", () => {
    expect(typeMatches("pdf", "application/pdf")).toBe(true);
    expect(typeMatches("pdf", "Application/PDF; charset=binary")).toBe(true);
    expect(typeMatches("pdf", "application/json")).toBe(false);
    expect(typeMatches("pdf", "image/png")).toBe(false);
    expect(typeMatches("pdf", null)).toBe(false);
    for (const t of ["image/png", "image/jpeg", "image/gif", "image/webp", "image/png; foo=bar"]) expect(typeMatches("image", t), t).toBe(true);
    for (const t of ["image/svg+xml", "image/png-x", "text/html", "application/pdf", "image/", null]) expect(typeMatches("image", t as never), String(t)).toBe(false);
  });
  it("has the spec's limits", () => {
    expect(LIMITS).toEqual({ pdf: 25 * 1024 * 1024, image: 10 * 1024 * 1024 });
    expect(MAX_PAGES).toBe(500);
    expect(MAX_BITMAPS).toBe(8);
    expect(MAX_SIDE).toBe(4096);
    expect([MIN_ZOOM, MAX_ZOOM]).toEqual([0.5, 5]);
    expect(clampZoom(0.1)).toBe(0.5);
    expect(clampZoom(9)).toBe(5);
    expect(clampZoom(2)).toBe(2);
  });
  it("names a download or share after the title, with its type's extension", () => {
    expect(fileName("INV-0042", "application/pdf")).toBe("INV-0042.pdf");
    expect(fileName("Receipt for INV-0042", "image/jpeg")).toBe("Receipt for INV-0042.jpg");
    expect(fileName("scan.PNG", "image/png")).toBe("scan.PNG");
    expect(fileName("../../etc/passwd", "application/pdf")).toBe(".._.._etc_passwd.pdf");
    expect(fileName("a:b*c?", "image/webp")).toBe("a_b_c_.webp");
    expect(fileName("   ", "application/pdf")).toBe("document.pdf");
    expect(fileName("x", "weird/type")).toBe("x.bin");
  });
});

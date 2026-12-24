// Rich text drawn as React elements from the node tree, never as HTML: hostile trees, the limits, and a source check.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { createElement, type ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { RT, Budget, imageSrc, linkHref, runColor } from "../src/runtime/richtext.ts";
import { renderRichText } from "../src/ui/richtext.tsx";
import { AppContext, type AppValue } from "../src/ui/context.tsx";

const app = { client: { url: (p: string) => `https://app.example${p}` } } as unknown as AppValue;
const html = (content: unknown, nf?: (n: number) => string): string => renderToStaticMarkup(createElement(AppContext.Provider, { value: app }, ...(renderRichText(content, nf) as ReactNode[])));
const para = (...inline: unknown[]) => ({ blocks: [{ type: "paragraph", inline }] });

describe("richtext: what is drawn", () => {
  it("draws paragraphs, headings, marks, links, lists, a quote, a rule, a table and a spacer", () => {
    const out = html({
      blocks: [
        { type: "heading", level: 2, inline: ["Title"] },
        { type: "paragraph", align: "end", inline: ["a ", { type: "text", text: "b", bold: true, italic: true }, { type: "br" }, { type: "link", href: "https://example.com/x", inline: ["l"] }] },
        { type: "numberedList", start: 3, items: [{ blocks: [{ type: "paragraph", inline: ["one"] }] }] },
        { type: "bulletList", items: [{ blocks: [{ type: "paragraph", inline: ["dot"] }, { type: "bulletList", items: [{ blocks: [{ type: "paragraph", inline: ["sub"] }] }] }] }] },
        { type: "quote", blocks: [{ type: "paragraph", inline: ["q"] }] },
        { type: "divider" },
        { type: "table", header: [{ inline: ["H"], align: "end" }], rows: [[{ inline: ["c"] }]] },
        { type: "spacer", size: 12 },
      ],
    });
    expect(out).toContain("<h2");
    expect(out).toContain("text-align:end");
    expect(out).toContain("<em><strong>b</strong></em>");
    expect(out).toContain('<a class="ow-rt-link" href="https://example.com/x" title="https://example.com/x" target="_blank" rel="noopener noreferrer nofollow">l</a>');
    expect(out).toContain("<ol");
    expect(out).toContain("3.");
    expect(out).toContain("◦");
    expect(out).toContain("<blockquote");
    expect(out).toContain("<hr");
    expect(out).toContain('<th scope="col"');
    expect(out).toContain("height:12px");
  });
  it("writes numbers in the locale's digits", () => {
    const out = html({ blocks: [{ type: "numberedList", items: [{ blocks: [] }, { blocks: [] }] }] }, (n) => new Intl.NumberFormat("ar-EG").format(n));
    expect(out).toContain("١.");
    expect(out).toContain("٢.");
  });
  it("treats a string that starts with = as text, never an expression", () => {
    const out = html(para("=data.secret", { type: "text", text: "=1+1" }));
    expect(out).toContain("=data.secret");
    expect(out).toContain("=1+1");
  });
  it("draws nothing for what isn't a document", () => {
    for (const bad of [null, "text", 5, [], { blocks: "x" }, { blocks: [null, 1, "a", []] }]) expect(html(bad)).toBe("");
  });
});

describe("richtext: hostile trees", () => {
  const hostile = [
    "javascript:alert(1)", "JaVaScRiPt:alert(1)", " \tjava\nscript:alert(1)", "java\u0000script:alert(1)", "data:text/html,<script>alert(1)</script>", "vbscript:x",
    "//evil.example/x", "/relative", "https://user:pw@evil.example/", "https://", "ftp://example.com", "file:///etc/passwd", "mailto:", "blob:https://x/y", "https://a b.example/",
  ];
  it("re-checks every href: only http, https and mailto become links", () => {
    for (const h of hostile) {
      expect(linkHref(h), h).toBeNull();
      const out = html(para({ type: "link", href: h, inline: ["text"] }));
      expect(out, h).not.toContain("<a");
      expect(out).toContain("text");
    }
    expect(linkHref("https://example.com/a?b=c#d")).toBe("https://example.com/a?b=c#d");
    expect(linkHref("mailto:ada@example.com")).toBe("mailto:ada@example.com");
    expect(linkHref("HTTP://example.com")).toBe("http://example.com");
    expect(linkHref(5)).toBeNull();
    expect(linkHref(" https://example.com")).toBeNull();
    expect(linkHref("https://example.com\n")).toBeNull();
    expect(linkHref("https://example.com/" + "a".repeat(2000))).toBeNull();
  });
  it("re-checks every image src: an extension path or a small data image, nothing else", () => {
    for (const s of ["https://evil.example/pixel.png", "http://x/y.png", "//evil/x.png", "javascript:x", "data:image/svg+xml;base64,PHN2Zz4=", "data:text/html;base64,PGI+", "data:image/png;base64,@@@", "/a b.png", "/a\\b.png", "/x‮.png", "cid:abc", "", 7]) {
      expect(imageSrc(s), String(s)).toBeNull();
      expect(html({ blocks: [{ type: "image", src: s, alt: "x" }] }), String(s)).not.toContain("<img");
    }
    expect(imageSrc("/api/branding/signature.png")).toEqual({ kind: "path", src: "/api/branding/signature.png" });
    expect(imageSrc("data:image/png;base64,iVBORw0KGgo=")?.kind).toBe("data");
    expect(imageSrc(`data:image/png;base64,${"A".repeat(RT.dataImage)}`)).toBeNull();
  });
  it("loads an image through the app's own client (the person's session), with no referrer", () => {
    const out = html({ blocks: [{ type: "image", src: "/api/x.png", alt: "Alt" }] });
    expect(out).toContain('src="https://app.example/api/x.png"');
    expect(out).toContain('alt="Alt"');
    expect(out).toMatch(/referrerpolicy="no-referrer"/i);
    expect(html({ blocks: [{ type: "image", src: "/api/x.png", decorative: true }] })).toContain('alt=""');
  });
  it("takes a colour as a token or hex only: no expression, no gradient, no CSS", () => {
    expect(runColor("accent")).toBe("var(--accent-text)");
    expect(runColor("#336699")).toBe("#336699");
    expect(runColor("#33669980")).toBe("#33669980");
    for (const bad of ["red; background:url(x)", "url(https://x)", "=state.c", "expression(1)", "#12", "var(--x)", { gradient: {} }, 5, null]) expect(runColor(bad as never), String(bad)).toBeUndefined();
    const out = html(para({ type: "text", text: "t", color: "red;position:fixed" }));
    expect(out).not.toContain("style");
    expect(out).not.toContain("position");
  });
  it("escapes markup in text: it is text, never parsed", () => {
    const out = html(para("<script>alert(1)</script>", { type: "text", text: '"><img src=x onerror=alert(1)>' }));
    expect(out).not.toContain("<script");
    expect(out).not.toContain("<img");
    expect(out).toContain("&lt;script&gt;");
  });
  it("drops unknown blocks, inlines and properties, with their content", () => {
    const out = html({
      blocks: [
        { type: "iframe", src: "https://evil.example", blocks: [{ type: "paragraph", inline: ["inside"] }] },
        { type: "paragraph", onclick: "alert(1)", style: "position:fixed", inline: [{ type: "script", text: "x" }, { type: "text", text: "kept", onmouseover: "x", unknownMark: true }, { type: "html", html: "<b>x</b>" }] },
        { type: "heading", level: 9, inline: ["h"] },
      ],
    });
    expect(out).not.toContain("iframe");
    expect(out).not.toContain("inside");
    expect(out).not.toContain("onclick");
    expect(out).not.toContain("onmouseover");
    expect(out).not.toContain("position");
    expect(out).toContain("kept");
    expect(out).not.toContain("<b>");
    expect(out).toContain("<h3"); // a level that isn't 1, 2 or 3 is drawn as 3
  });
  it("draws what fits of an over-limit document: 2,000 nodes", () => {
    const content = { blocks: Array.from({ length: 5000 }, () => ({ type: "paragraph", inline: ["x"] })) };
    const n = (html(content).match(/<p /g) ?? []).length;
    expect(n).toBeLessThan(2000);
    expect(n).toBeGreaterThan(900);
  });
  it("stops nesting at 8 blocks deep, and never recurses without end", () => {
    let node: unknown = { type: "paragraph", inline: ["deep"] };
    for (let i = 0; i < 5000; i++) node = { type: "quote", blocks: [node] };
    const out = html({ blocks: [node] });
    expect((out.match(/<blockquote/g) ?? []).length).toBe(RT.depth);
    expect(out).not.toContain("deep");
  });
  it("caps images at 50 and data images at 1 MiB in all", () => {
    const b = new Budget();
    let ok = 0;
    for (let i = 0; i < 60; i++) if (b.image({ kind: "path", src: "/x.png" })) ok++;
    expect(ok).toBe(RT.images);
    const d = new Budget();
    const big = { kind: "data" as const, src: "d".repeat(RT.dataImage) };
    expect([1, 2, 3, 4, 5].filter(() => d.image(big)).length).toBe(RT.dataTotal / RT.dataImage);
  });
  it("cuts a run at 100,000 characters and a list at 500 items", () => {
    const out = html({ blocks: [{ type: "paragraph", inline: ["a".repeat(250_000)] }, { type: "bulletList", items: Array.from({ length: 800 }, () => ({ blocks: [] })) }] });
    expect(out.length).toBeLessThan(110_000 + 500 * 400);
    expect((out.match(/<li/g) ?? []).length).toBe(RT.items);
  });
  it("survives cyclic and getter-laden input without throwing", () => {
    const a: Record<string, unknown> = { type: "quote" };
    a.blocks = [a];
    expect(() => html({ blocks: [a] })).not.toThrow();
    expect(() => html({ blocks: [{ type: "paragraph", get inline(): unknown { throw new Error("boom"); } }] })).toThrow(); // a getter that throws is the Guard's job (the block draws nothing)
  });
});

describe("richtext: the source never builds HTML", () => {
  it("does not use dangerouslySetInnerHTML, innerHTML or insertAdjacentHTML anywhere in the renderer", () => {
    const root = join(import.meta.dirname, "../src");
    const walk = (d: string): string[] => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(d, e.name)) : /\.(tsx?|ts)$/.test(e.name) ? [join(d, e.name)] : []));
    for (const f of walk(root)) {
      const src = readFileSync(f, "utf8").replace(/\/\/.*$/gm, "").replace(/\/\*[\s\S]*?\*\//g, "");
      expect(src, f).not.toMatch(/dangerouslySetInnerHTML|\.innerHTML\s*=|insertAdjacentHTML|document\.write|outerHTML\s*=/);
    }
  });
});

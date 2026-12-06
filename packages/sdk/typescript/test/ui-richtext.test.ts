import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { htmlToRichText, markdownToRichText, safeColor, safeHref, validateDocument, type RichText } from "../src/ui/index.js";

// the conversion cases every SDK shares (packages/contracts/ui/richtext-vectors.json)
interface Case { name: string; from: "html" | "markdown"; input: string; proxy?: Record<string, string>; expect: RichText }
const v = JSON.parse(readFileSync(new URL("../../../contracts/ui/richtext-vectors.json", import.meta.url), "utf8")) as { cases: Case[] };

const convert = (c: Pick<Case, "from" | "input" | "proxy">) => {
  const opts = { proxyImage: (u: string) => c.proxy?.[u] ?? null };
  return c.from === "html" ? htmlToRichText(c.input, opts) : markdownToRichText(c.input, opts);
};
const accepted = (content: RichText) => validateDocument({ version: 1, body: { type: "richtext", content } });
const json = (x: unknown) => JSON.stringify(x);

describe("packages/contracts/ui/richtext-vectors.json", () => {
  for (const c of v.cases) {
    it(c.name, () => {
      const out = convert(c);
      expect(out).toEqual(c.expect);
      // whatever comes out, the schema and the validator accept it
      const r = accepted(out);
      expect(r.errors).toEqual([]);
      expect(r.warnings).toEqual([]);
    });
  }
});

describe("hostile input", () => {
  const dangerous = /<script|<iframe|javascript:|onerror|onclick|onload|expression\(|url\(|data:text|vbscript:|<style/i;
  it("never lets a script, a handler or a bad scheme into the result (HTML)", () => {
    const html = [
      '<script>alert(1)</script><img src=x onerror=alert(1)><a href="javascript:alert(1)" onclick="x()">a</a>',
      '<svg><script>alert(1)</script></svg><iframe src="javascript:alert(1)"></iframe><a href="&#x6A;avascript:alert(1)">b</a>',
      '<p style="background:url(javascript:alert(1))">c</p><a href="data:text/html;base64,PHNjcmlwdD4=">d</a><style>*{x:expression(alert(1))}</style>',
    ].join("");
    const out = json(htmlToRichText(html));
    expect(out).not.toMatch(dangerous);
    expect(out).not.toContain('"link"');
  });
  it("shows raw HTML in Markdown as text, not as markup", () => {
    const out = markdownToRichText('<script>alert(1)</script> [x](javascript:alert(1)) ![y](javascript:alert(1)) <img src=x onerror=alert(1)>');
    expect(json(out)).not.toContain('"link"');
    expect(json(out)).not.toContain('"image"');
    expect(accepted(out).errors).toEqual([]);
  });
  it("accepts links only to http, https and mailto, without credentials", () => {
    for (const bad of ["javascript:x", "JAVASCRIPT:x", " java\tscript:x", "data:text/html,x", "file:///etc/passwd", "ftp://x.example", "//x.example", "/x", "https://u:p@x.example", "https://", "https:x", "mailto:", "https://a\\@b", ""]) expect(safeHref(bad), bad).toBeNull();
    for (const good of ["https://example.com", "http://example.com/a?b#c", "mailto:a@example.com", "HTTPS://Example.com/x"]) expect(safeHref(good), good).not.toBeNull();
    expect(safeHref("HTTPS://Example.com/x")).toBe("https://Example.com/x");
  });
  it("reads only hex colours, and not the near-black and near-white ones", () => {
    expect(safeColor("#336699")).toBe("#336699");
    expect(safeColor("#369")).toBe("#336699");
    for (const bad of ["red", "rgb(1,2,3)", "url(x)", "expression(x)", "#12", "#GGGGGG", "#336699; background:red", "#000", "#FFFFFF", "#111111", "#F0F0F0"]) expect(safeColor(bad), bad).toBeNull();
  });
  it("survives huge nesting without recursion or a blow-up", () => {
    for (const html of ["<div>".repeat(200000) + "x", "<blockquote>".repeat(100000) + "x", "<ul><li>".repeat(100000) + "x", "<table><tr><td>".repeat(100000) + "x", "<b>".repeat(300000) + "x", "<a href='https://e.example'>".repeat(100000) + "x", "<span ".repeat(100000), "<p>".repeat(100000), "<!--".repeat(10000)]) {
      const t = Date.now();
      const out = htmlToRichText(html);
      expect(Date.now() - t).toBeLessThan(15000);
      expect(accepted(out).errors).toEqual([]);
    }
    for (const md of [">".repeat(100000), "- ".repeat(50000), "*a ".repeat(100000), "[".repeat(100000), "[a](".repeat(50000), "`".repeat(100000), "_".repeat(100001) + "x", "**".repeat(100000), "![](/a.png)".repeat(5000)]) {
      const t = Date.now();
      const out = markdownToRichText(md);
      expect(Date.now() - t).toBeLessThan(15000);
      expect(accepted(out).errors).toEqual([]);
    }
  }, 120_000); // eighteen huge inputs; a CI runner needs well over vitest's default 5 s for all of them
  it("caps the nodes, a huge input and each text", () => {
    const many = htmlToRichText("<p>x</p>".repeat(5000));
    expect(many.blocks.length).toBe(1000);
    expect(accepted(many).errors).toEqual([]);
    const big = htmlToRichText("<p>" + "word ".repeat(2_000_000) + "</p>");
    expect(accepted(big).errors).toEqual([]);
    const long = htmlToRichText("<p>" + "a".repeat(300000) + "</p>");
    expect(accepted(long).errors).toEqual([]);
    expect(htmlToRichText("<p>a</p><p>b</p>", { maxNodes: 2 }).blocks.length).toBe(1);
  });
  it("drops what it can't parse, and a tag cut off by the end", () => {
    expect(htmlToRichText("<p>a</p><img src='/a.png' alt=")).toEqual({ blocks: [{ type: "paragraph", inline: ["a"] }] });
    expect(htmlToRichText("")).toEqual({ blocks: [] });
    expect(markdownToRichText("")).toEqual({ blocks: [] });
  });
  it("refuses a result the validator would refuse, in a document", () => {
    const bad = { blocks: [{ type: "paragraph", inline: [{ type: "link", href: "javascript:alert(1)", inline: ["x"] }] }] };
    expect(accepted(bad as RichText).errors.length).toBeGreaterThan(0);
    expect(accepted({ blocks: [{ type: "image", src: "https://x.example/a.png", alt: "a" }] } as RichText).errors.length).toBeGreaterThan(0);
    expect(accepted({ blocks: [{ type: "image", src: "/a.png" }] } as RichText).errors.length).toBeGreaterThan(0);
    expect(accepted({ blocks: [{ type: "paragraph", inline: [{ type: "text", text: "x", color: "url(x)" }] }] } as unknown as RichText).errors.length).toBeGreaterThan(0);
    expect(accepted({ blocks: [{ type: "script" }] } as unknown as RichText).errors.length).toBeGreaterThan(0);
    // text that starts with = is text, not an expression
    expect(accepted({ blocks: [{ type: "paragraph", inline: ["=1 +"] }] }).errors).toEqual([]);
  });
});

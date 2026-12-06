import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as ui from "../src/ui/index.js";
import { RENDERER_CSP, rendererCsp, webRenderer } from "../src/ui/host.js";
import schema from "../src/ui/schema.json" with { type: "json" };

const { act, expr } = ui;

/** the builders' names for the blocks whose name is a keyword or taken */
const BUILDER: Record<string, string> = { if: "when", switch: "switchOn", document: "documentView" };

describe("builders", () => {
  const blocks = Object.keys((schema.$defs.node.properties.type as { enum: string[] }).enum.reduce((o, k) => ({ ...o, [k]: 1 }), {}));
  it("exist for every block of the schema", () => {
    for (const b of blocks) expect(typeof (ui as unknown as Record<string, unknown>)[BUILDER[b] ?? b], b).toBe("function");
  });
  it("make the revision 2 blocks and fills, and they validate", () => {
    const doc = ui.screen({
      state: { sort: { by: null }, page: 1 },
      body: ui.vstack([
        ui.timer({ since: "=data.t.start", running: true, format: "hms", a11y: { label: "Work" } }),
        ui.documentView({ src: "/api/x.pdf", kind: "pdf", title: "X", page: "page" }),
        ui.table({ id: "t", rows: expr("data.rows"), key: expr("item.id"), sort: "sort", columns: [{ id: "a", title: "A", value: "=item.a", sortable: true }] }),
        ui.richtext({ content: ui.htmlToRichText("<p>Hi <b>there</b></p>") }),
        ui.shape({ shape: "circle", fill: ui.linearGradient(90, [ui.stop("accent", 0), ui.stop("indigo", 1)]) }),
        ui.vstack([], { background: ui.radialGradient([ui.stop("red", 0), ui.stop("blue", 1)], { radius: 1 }) }),
      ]),
    });
    const v = ui.validateDocument(doc);
    expect(ui.formatProblems(v)).not.toContain("error");
    expect(ui.SPEC_REVISION).toBe(4);
  });
  it("exist for every action of the schema", () => {
    const kinds = (schema.$defs.action.properties.do as { enum: string[] }).enum;
    expect(Object.keys(act).sort()).toEqual([...kinds].sort());
  });

  it("make documents that validate", () => {
    const doc = ui.screen({
      title: "Bookmarks",
      largeTitle: true,
      state: { query: "", draft: { title: "" } },
      data: { links: { url: "/api/links", select: "shared", on: ["links"] } },
      search: { bind: "query", placeholder: "Search" },
      toolbar: [{ id: "add", label: "Add", icon: "add", action: act.navigate("/api/ui/links/new", "sheet") }],
      body: ui.when(
        expr("isEmpty(data.links)"),
        ui.empty({ icon: "link", title: "No links", button: { label: "Add one", action: act.navigate("/api/ui/links/new", "sheet") } }),
        ui.list([
          ui.section(
            [
              ui.repeat({
                items: expr("filter(data.links, l => contains(lower(l.title), lower(state.query)))"),
                key: expr("link.id"),
                as: "link",
                template: ui.row({
                  title: "=link.title",
                  subtitle: "=link.url",
                  accessory: "chevron",
                  a11y: { label: "=link.title" },
                  onTap: act.navigate("='/api/ui/links/' + link.id"),
                  swipe: [{ label: "Delete", icon: "trash", role: "destructive", action: act.confirm({ title: "Delete?", then: act.http({ method: "DELETE", path: "='/api/links/' + link.id", refresh: ["links"] }) }) }],
                }),
              }),
            ],
            { header: "Shared" },
          ),
        ]),
      ),
    });
    const v = ui.validate(doc);
    expect(v.errors).toEqual([]);
    expect(v.warnings).toEqual([]);
    expect(doc.version).toBe(1);
  });

  it("make a form, text, buttons and stacks", () => {
    const doc = ui.screen({
      title: "New",
      body: ui.vstack(
        [
          ui.text("Hello", { style: "title" }),
          ui.hstack([ui.icon("calendar", { color: "accent" }), ui.text("=state.x", { color: "ink2" }), ui.spacer()], { spacing: "sm" }),
          ui.form("add", [ui.field({ kind: "text", name: "title", label: "Title", required: true })], { submit: { label: "Add", action: [act.http({ path: "/api/x", body: { title: "=form.title" } }), act.back()] } }),
          ui.button("Share", act.share({ text: "hi" }), { style: "link" }),
          ui.progress({ value: 0.4, style: "bar" }),
        ],
        { padding: "lg" },
      ),
      state: { x: 1 },
    });
    expect(ui.validate(doc).errors).toEqual([]);
  });

  it("refuse an expression that doesn't parse, at once", () => {
    expect(() => expr("1 +")).toThrow(/doesn't parse/);
    expect(() => expr("nosuchhelper(1)")).toThrow(/no helper named/);
    expect(expr("state.a + 1")).toBe("=state.a + 1");
    expect(expr("=state.a")).toBe("=state.a");
  });

  it("act.set takes a path and a value, or a map", () => {
    expect(act.set("a.b", 1)).toEqual({ do: "set", state: "a.b", value: 1 });
    expect(act.set({ a: 1, b: "=x" })).toEqual({ do: "set", values: { a: 1, b: "=x" } });
  });
});

describe("validate, readably", () => {
  it("names the place and the fix", () => {
    const v = ui.validate({ version: 1, body: { type: "text", text: "x", colour: "red" } });
    expect(ui.formatProblems(v)).toContain("error /body/colour: isn't a property here (did you mean color?)");
    const w = ui.validate({ version: 1, body: { type: "text", text: "x", weight: "bolt" } });
    expect(ui.formatProblems(w)).toMatch(/\/body\/weight: .*\(did you mean bold\?\)/);
  });
  it("assertValid throws with every problem, and serve answers with the media type", async () => {
    expect(() => ui.assertValid({ version: 1, body: { type: "text" } })).toThrow(/needs text/);
    const ok = ui.serve(ui.screen({ body: ui.text("hi") }));
    expect(ok.headers.get("content-type")).toBe("application/vnd.ownwing.ui+json");
    expect(await ok.json()).toEqual({ version: 1, body: { type: "text", text: "hi" } });
    expect(() => ui.serve({ version: 1, body: { type: "nope" } } as never)).toThrow(ui.ScreenInvalid);
  });
});

describe("the web host", () => {
  const dir = mkdtempSync(join(tmpdir(), "ow-web-"));
  mkdirSync(join(dir, "assets"));
  writeFileSync(join(dir, "index.html"), "<!doctype html><title>x</title>");
  writeFileSync(join(dir, "assets", "a.js"), "export {}");
  writeFileSync(join(dir, "secret.txt"), "no");
  const web = webRenderer({ dir, entry: "/api/ui/home", app: { id: "notes", name: "Notes", color: "#8E5BE8" } });
  const get = (p: string, method = "GET") => web.handle(new Request(`https://notes.example.com${p}`, { method }), { person: { sub: "owner", name: "A", username: "a" }, locale: "fr", theme: "dark" });

  it("lets the page reach its basemap's host, and nothing else outside", () => {
    expect(rendererCsp({ mapStyle: "https://tiles.example.com/styles/liberty.json", connect: ["https://fonts.example.org/x", "javascript:alert(1)", "not a url"] })).toContain("connect-src 'self' https://tiles.example.com https://fonts.example.org;");
  });

  it("serves the page, its files and its config", async () => {
    const page = (await get("/"))!;
    expect(page.status).toBe(200);
    expect(page.headers.get("content-type")).toContain("text/html");
    expect(page.headers.get("cache-control")).toBe("no-store");
    // its own scripts and connections only, never framed by another site, no plugins, no other base
    expect(page.headers.get("content-security-policy")).toBe(RENDERER_CSP);
    expect(RENDERER_CSP).toContain("script-src 'self' 'wasm-unsafe-eval';");
    expect(RENDERER_CSP).toContain("connect-src 'self';");
    expect(RENDERER_CSP).toContain("frame-ancestors 'self'");
    expect(web.csp).toBe(RENDERER_CSP);
    expect(await page.text()).toContain("<title>x</title>");
    const js = (await get("/assets/a.js"))!;
    expect(js.headers.get("content-type")).toContain("javascript");
    expect(js.headers.get("cache-control")).toContain("immutable");
    const cfg = (await (await get("/__ow/config"))!.json()) as Record<string, unknown>;
    expect(cfg.accessory).toBeUndefined();
    expect(cfg).toMatchObject({ entry: "/api/ui/home", app: { id: "notes" }, person: { username: "a" }, locale: "fr", theme: "dark" });
  });
  it("passes the manifest's accessory on to the page (revision 3)", async () => {
    const withAcc = webRenderer({ dir, entry: "/api/ui/home", accessory: "/api/ui/accessory", app: { id: "notes", name: "Notes", color: "#8E5BE8" } });
    const cfg = (await (await withAcc.handle(new Request("https://notes.example.com/__ow/config")))!.json()) as Record<string, unknown>;
    expect(cfg.accessory).toBe("/api/ui/accessory");
  });
  it("answers nothing for what isn't its own, and never leaves its folder", async () => {
    expect(await get("/secret.txt")).toBeNull();
    expect(await get("/assets/../secret.txt")).toBeNull();
    expect(await get("/assets/%2e%2e/secret.txt")).toBeNull();
    expect(await get("/api/links")).toBeNull();
    expect(await get("/", "POST")).toBeNull();
  });
  it("says so when the renderer isn't built", async () => {
    const empty = webRenderer({ dir: join(dir, "nope"), entry: "/e", app: { id: "a", name: "A", color: "#000000" } });
    const r = (await empty.handle(new Request("https://x.example.com/")))!;
    expect(r.status).toBe(503);
  });
});

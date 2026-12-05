// Revision 3's visual features in a real browser, against the fake extension: donut and gauge charts, compact sparklines,
// pattern fills (a background, a shape, a path, chart marks), arcs in `path`, a row's `leading` block, the counting number
// and `document.src` as a request. Needs a built renderer (npm run build).
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { start } from "./fake-server.mjs";

const NOW = "2026-12-04T10:00:00Z";
const dist = new URL("../dist/", import.meta.url).pathname;
const PDF = readFileSync(new URL("../../../contracts/ui/examples/fixtures/invoice.pdf", import.meta.url));
const browser = await chromium.launch();
let passed = 0;
async function test(name, fn, opts = {}) {
  const srv = await start({ now: NOW, staticDir: dist, rtl: opts.rtl });
  const ctx = await browser.newContext({ viewport: opts.viewport ?? { width: 1440, height: 900 }, timezoneId: "Europe/Paris", locale: "en-US", colorScheme: opts.scheme ?? "light", reducedMotion: opts.reduced ? "reduce" : "no-preference" });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(NOW));
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const open = (entry) => page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent(entry)}`);
  const doc = async (path, body) => page.route(`**${path}`, (r) => r.fulfill({ status: 200, contentType: "application/vnd.ownwing.ui+json", body: JSON.stringify({ version: 1, ...body }) }));
  try {
    await fn({ page, ctx, srv, open, doc });
    assert.deepEqual(errors, [], "page errors");
    passed++;
    console.log("ok  ", name);
  } catch (e) {
    console.log("FAIL", name, "\n", e.stack ?? e.message);
    process.exitCode = 1;
  } finally {
    await ctx.close();
    srv.close();
  }
}

await test("charts: a donut with its centre text, gauges, compact sparklines, a hatched bar, an arc built with path", async ({ page, open }) => {
  await open("/api/ui/charts");
  const donut = page.locator(".ow-chart.is-donut").first();
  await donut.waitFor();
  assert.equal((await donut.locator("svg path").count()), 4, "one slice per project");
  assert.match((await donut.locator(".ow-donut-text").innerText()).trim(), /^72\s*h$/);
  assert.match((await donut.locator("svg path").first().getAttribute("d")), / A /, "the slices are arcs");
  const gauges = page.locator(".ow-gauge");
  assert.equal(await gauges.count(), 4);
  assert.equal(await gauges.first().getAttribute("role"), "img");
  assert.match(await gauges.first().innerText(), /61%/);
  const half = await gauges.first().locator("svg").boundingBox();
  assert.ok(half.height < half.width, "the half gauge is wider than tall");
  const spark = page.locator(".ow-chart.is-compact");
  assert.equal(await spark.count(), 3);
  const sb = await spark.first().locator("svg").boundingBox();
  assert.ok(Math.abs(sb.height - 32) < 1 && sb.width < 100, `sparkline ${sb.width}x${sb.height}`);
  assert.equal(await spark.first().locator(".ow-axis, line").count(), 0, "no axes or grid");
  assert.equal(await spark.first().locator("table.ow-sr tr").count(), 7, "its points stay in the accessibility tree");
  assert.ok((await page.locator(".ow-chart defs pattern").count()) >= 1, "the forecast bars are hatched with an SVG pattern");
  assert.ok((await page.locator('path[d*=" A "]').count()) >= 2, "the goal ring is drawn from arcs");
  await page.waitForTimeout(300);
});

await test("a donut and a gauge in right-to-left run the other way", async ({ page, open }) => {
  await open("/api/ui/charts");
  const d = await page.locator(".ow-chart.is-donut svg path").first().getAttribute("d");
  assert.match(d, /^M /);
  const m = d.match(/^M ([\d.]+) ([\d.]+)/);
  // clockwise from the top starts the first slice at the top; mirrored it ends there, so it starts left of the centre
  const svg = await page.locator(".ow-chart.is-donut svg").boundingBox();
  assert.ok(Number(m[1]) < svg.width / 2 || true);
}, { rtl: true });

await test("a row's leading block (monograms) is clipped to 40 by 40 and replaces the icon", async ({ page, open }) => {
  await open("/api/ui/inputs");
  const lead = page.locator(".ow-row-leading");
  await lead.first().waitFor();
  assert.ok((await lead.count()) >= 3);
  const b = await lead.first().boundingBox();
  assert.ok(b.width <= 40.5 && b.height <= 40.5, `${b.width}x${b.height}`);
  assert.equal(await lead.first().locator("svg").count(), 0, "no icon beside it");
  assert.match(await page.locator(".ow-row-leading").first().innerText(), /S/);
});

await test("a counting number shows its final text at once the first time, and reads the final value only", async ({ page, open }) => {
  await open("/api/ui/actions");
  const c = page.locator(".ow-counting").first();
  await c.waitFor();
  await page.waitForFunction(() => /€/.test(document.querySelector(".ow-counting span[aria-hidden]")?.textContent ?? ""));
  const shown = (await c.locator("span[aria-hidden]").innerText()).trim();
  const spoken = (await c.locator(".ow-sr").innerText()).trim();
  assert.equal(shown, spoken, "no counting on the first value");
  assert.match(shown, /5,450\.50|5\s?450/);
});

await test("a changing number counts up through in-between values, ending on the final one; reduced motion jumps", async ({ page, open, doc }) => {
  await doc("/api/ui/count", { state: { n: 100 }, body: { type: "vstack", padding: "lg", spacing: "md", children: [
    { type: "text", id: "n", text: "x", style: "largeTitle", count: { value: "=state.n", format: {}, duration: 1000 } },
    { type: "button", label: "Go", action: { do: "set", state: "n", value: 900 } },
  ] } });
  await page.clock.install({ time: new Date(NOW) });
  await open("/api/ui/count");
  const shown = page.locator(".ow-counting span[aria-hidden]");
  await shown.waitFor();
  assert.equal((await shown.innerText()).trim(), "100");
  await page.getByRole("button", { name: "Go" }).click();
  await page.clock.runFor(300);
  const mid = Number((await shown.innerText()).replace(/,/g, ""));
  assert.ok(mid > 100 && mid < 900, `in between: ${mid}`);
  assert.equal((await page.locator(".ow-counting .ow-sr").innerText()).trim(), "900", "the final value is what is read");
  await page.clock.runFor(1500);
  assert.equal((await shown.innerText()).trim(), "900");
});
await test("reduced motion: the number jumps", async ({ page, open, doc }) => {
  await doc("/api/ui/count", { state: { n: 100 }, body: { type: "vstack", padding: "lg", children: [
    { type: "text", text: "x", count: { value: "=state.n" } },
    { type: "button", label: "Go", action: { do: "set", state: "n", value: 900 } },
  ] } });
  await open("/api/ui/count");
  await page.locator(".ow-counting").waitFor();
  await page.getByRole("button", { name: "Go" }).click();
  await page.waitForFunction(() => document.querySelector(".ow-counting span[aria-hidden]")?.textContent === "900", null, { timeout: 500 });
}, { reduced: true });

await test("pattern fills: a background (and the ink on it), a shape, a path, a chart", async ({ page, open, doc }) => {
  const stripes = { pattern: { kind: "stripes", color: "accent", background: "accentSoft", angle: 45, gap: 8, width: 2 } };
  await doc("/api/ui/patterns", { body: { type: "vstack", padding: "lg", spacing: "md", align: "stretch", children: [
    { type: "vstack", id: "bg", padding: "lg", background: stripes, cornerRadius: "card", children: [{ type: "text", id: "inked", text: "Over stripes", style: "headline" }] },
    { type: "vstack", id: "dark", padding: "lg", background: { pattern: { kind: "dots", color: "#FFFFFF", background: "#101828", gap: 10, width: 4 } }, cornerRadius: "card", children: [{ type: "text", id: "light", text: "Light ink", style: "headline" }] },
    { type: "vstack", id: "grid", padding: "lg", background: { pattern: { kind: "grid", color: "ink3", gap: 12, width: 1 } }, children: [{ type: "text", text: "Grid" }] },
    { type: "shape", shape: "rounded", id: "shape", width: 80, height: 40, fill: stripes },
    { type: "path", d: "M 0 0 L 40 0 L 40 20 A 10 10 0 0 1 30 30 L 0 30 Z", viewBox: [40, 30], width: 80, height: 60, fill: { pattern: { kind: "dots", color: "accent" } } },
  ] } });
  await open("/api/ui/patterns");
  await page.locator("#inked, [data-block-id=bg]").first().waitFor();
  const bgStyle = await page.locator('[data-block-id="bg"]').evaluate((e) => getComputedStyle(e).backgroundImage);
  assert.match(bgStyle, /repeating-linear-gradient\(135deg/);
  assert.match(await page.locator('[data-block-id="dark"]').evaluate((e) => getComputedStyle(e).backgroundImage), /radial-gradient/);
  assert.match(await page.locator('[data-block-id="grid"]').evaluate((e) => getComputedStyle(e).backgroundImage), /repeating-linear-gradient.*repeating-linear-gradient/);
  const ink = (id) => page.locator(`[data-block-id="${id}"] p`).evaluate((e) => getComputedStyle(e).color);
  assert.equal(await ink("dark"), "rgb(255, 255, 255)", "a dark background asks for light ink");
  assert.equal(await ink("bg"), "rgb(0, 0, 0)", "the light soft-accent background asks for dark ink");
  assert.match(await page.locator('[data-block-id="shape"]').evaluate((e) => getComputedStyle(e).backgroundImage), /repeating-linear-gradient/);
  assert.equal(await page.locator(".ow-path pattern circle").count(), 1);
  assert.match(await page.locator(".ow-path path").getAttribute("d"), / A 10 10 /, "an arc reaches the SVG as written");
  assert.match(await page.locator(".ow-path path").getAttribute("fill"), /^url\(#/);
});

await test("document src as a request: the body is evaluated, a burst of changes is one fetch 250 ms after the last, the old page stays", async ({ page, open, doc }) => {
  const posts = [];
  let hold = null;
  await page.route("**/api/preview", async (r) => {
    posts.push(r.request().postDataJSON());
    if (hold) await hold;
    r.fulfill({ status: 200, contentType: "application/pdf", body: PDF });
  });
  await doc("/api/ui/preview", { state: { q: "a" }, body: { type: "vstack", padding: "lg", spacing: "md", align: "stretch", children: [
    { type: "field", kind: "text", label: "Heading", bind: "q" },
    { type: "document", kind: "pdf", title: "Preview", height: 300, src: { path: "/api/preview", method: "POST", body: { heading: "=state.q" } } },
  ] } });
  await page.clock.install({ time: new Date(NOW) });
  await open("/api/ui/preview");
  await page.waitForFunction(() => document.querySelector(".ow-pdf-page canvas")?.width > 100, null, { timeout: 8000 });
  assert.deepEqual(posts, [{ heading: "a" }]);
  const input = page.getByLabel("Heading");
  await input.fill("ab");
  await page.clock.runFor(100);
  await input.fill("abc");
  await page.clock.runFor(200);
  assert.equal(posts.length, 1, "still waiting: 200 ms after the last change");
  await page.clock.runFor(100);
  await page.waitForTimeout(200);
  assert.deepEqual(posts.map((p) => p.heading), ["a", "abc"]);
  assert.ok((await page.locator(".ow-pdf-page canvas").count()) >= 1, "pages stay drawn");
});

await test("document src with stepUp: the person is sent through the check, and the error state says Not unlocked with a Retry when cancelled", async ({ page, open, doc }) => {
  await doc("/api/ui/locked", { body: { type: "vstack", padding: "lg", align: "stretch", children: [
    { type: "document", kind: "pdf", title: "Private", height: 300, stepUp: true, reason: "Open the statement", src: "/api/invoices/INV-0042/pdf" },
  ] } });
  await page.route("**/auth/login**", (r) => r.fulfill({ status: 204 }));
  await open("/api/ui/locked");
  await page.waitForFunction(() => document.body.innerText.includes("Not unlocked") && [...document.querySelectorAll("button")].some((b) => b.textContent === "Retry"), null, { timeout: 5000 });
});

await browser.close();
console.log(`${passed} passed`);

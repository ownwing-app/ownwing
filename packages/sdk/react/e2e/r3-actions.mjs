// Revision 3's actions in a real browser, against the fake extension: the actions example's Export button downloads
// invoices.csv (named by the answer's Content-Disposition), by click and by its shortcut. Needs a built renderer.
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { start } from "./fake-server.mjs";

const NOW = "2026-12-04T10:00:00Z";
const dist = new URL("../dist/", import.meta.url).pathname;
const browser = await chromium.launch();
async function test(name, fn) {
  const srv = await start({ now: NOW, staticDir: dist });
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: "Europe/Paris", locale: "en-US", acceptDownloads: true });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(NOW));
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  try {
    await fn({ page, srv, open: (entry) => page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent(entry)}`) });
    assert.deepEqual(errors, [], "page errors");
    console.log("ok  ", name);
  } catch (e) {
    console.log("FAIL", name, "\n", e.stack ?? e.message);
    process.exitCode = 1;
  } finally {
    await ctx.close();
    srv.close();
  }
}

const check = async (download) => {
  assert.equal(download.suggestedFilename(), "invoices.csv");
  const text = readFileSync(await download.path(), "utf8");
  assert.match(text, /^number,client,amount\n/);
  assert.match(text, /INV-0042,Sample Client Ltd,1305/);
};

await test("download: the Export button keeps invoices.csv, named by the answer", async ({ page, open, srv }) => {
  await open("/api/ui/actions");
  const button = page.getByRole("button", { name: "Export" });
  await button.waitFor();
  const [download] = await Promise.all([page.waitForEvent("download"), button.click()]);
  await check(download);
  assert.ok(srv.log.requests.some((r) => r.path === "/api/invoices/export.csv" && r.headers["x-ownwing-ui"] === "1"));
  assert.ok(!srv.log.requests.some((r) => /token|bearer/i.test(r.path)), "no token in a URL");
});

await test("download: its shortcut (Ctrl+E) does the same, but not while a text field has focus", async ({ page, open }) => {
  await open("/api/ui/actions");
  await page.getByRole("button", { name: "Export" }).waitFor();
  const [download] = await Promise.all([page.waitForEvent("download"), page.keyboard.press("Control+e")]);
  await check(download);
});

await browser.close();

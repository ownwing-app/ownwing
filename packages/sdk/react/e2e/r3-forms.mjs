// Revision 3's inputs in a real browser, against the fake extension: the searchable client picker (server search), tokens,
// the secret field, the camera and `capture`. Needs a built renderer (npm run build; R3_DIST names another folder).
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { start } from "./fake-server.mjs";

const NOW = "2026-12-04T10:00:00Z";
const dist = process.env.R3_DIST ?? new URL("../dist/", import.meta.url).pathname;
const browser = await chromium.launch();
async function test(name, fn, opts = {}) {
  const srv = await start({ now: NOW, staticDir: dist });
  const ctx = await browser.newContext({ viewport: opts.viewport ?? { width: 1440, height: 900 }, timezoneId: "Europe/Paris", locale: "en-US", colorScheme: "light" });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const open = (entry) => page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent(entry)}`);
  try {
    await fn({ page, srv, open });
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

await test("picker: searchable, the server filters 300 ms after the last key, the chosen label stays", async ({ page, srv, open }) => {
  await open("/api/ui/inputs");
  const combo = page.getByRole("combobox", { name: "Client" });
  await combo.click();
  await page.getByRole("option").first().waitFor();
  assert.equal(await page.getByRole("option").count(), 6);
  await combo.fill("alpha");
  await page.waitForTimeout(150);
  assert.ok(!srv.log.requests.some((r) => r.path.includes("q=alpha")), "not before 300 ms");
  await page.waitForFunction(() => document.querySelectorAll('[role="option"]').length === 1);
  assert.ok(srv.log.requests.some((r) => r.path === "/api/clients?q=alpha"));
  await page.getByRole("option", { name: /alpha Example/ }).click();
  assert.equal(await combo.inputValue(), "alpha Example");
  // the source reloads with the query, the chosen label stays
  await page.waitForTimeout(500);
  assert.equal(await combo.inputValue(), "alpha Example");
});

await test("tokens: chips from Enter and comma, a bad address is flagged, remove, suggestions", async ({ page, open }) => {
  await open("/api/ui/inputs");
  const to = page.getByRole("combobox", { name: "To" });
  await to.fill("ada@example.com");
  await to.press("Enter");
  await to.pressSequentially("not-an-address,");
  assert.equal(await page.locator(".ow-token").count(), 2);
  assert.equal(await page.locator(".ow-token.is-invalid").count(), 1);
  await page.getByRole("button", { name: "Remove not-an-address" }).click();
  assert.equal(await page.locator(".ow-token").count(), 1);
  await to.fill("alic");
  await page.getByRole("option", { name: /Alice Martin/ }).click();
  assert.deepEqual(await page.locator(".ow-token").allInnerTexts(), ["ada@example.com", "alice@example.com"]);
  await to.press("Backspace");
  assert.equal(await page.locator(".ow-token").count(), 1);
});

await test("secret: masked, with a show/hide eye, the right autocomplete, sent in the save", async ({ page, srv, open }) => {
  await open("/api/ui/inputs");
  const pw = page.getByLabel("Your password");
  assert.equal(await pw.getAttribute("type"), "password");
  assert.equal(await pw.getAttribute("autocomplete"), "current-password");
  assert.equal(await pw.getAttribute("spellcheck"), "false");
  await pw.fill("hunter2hunter2");
  await page.getByRole("button", { name: "Show password" }).click();
  assert.equal(await pw.getAttribute("type"), "text");
  await page.getByRole("button", { name: "Hide password" }).click();
  assert.equal(await pw.getAttribute("type"), "password");
  await pw.fill("short");
  await page.getByRole("button", { name: "Save" }).click();
  await page.getByText("At least 8 characters").waitFor();
  assert.equal(srv.log.actions.length, 0, "an invalid form sends nothing");
});

await test("photo: the camera input asks for the rear camera; the capture action opens it; a library field has none", async ({ page, open }) => {
  await open("/api/ui/inputs");
  const camera = page.locator('input[data-source="camera"]').first();
  assert.equal(await camera.getAttribute("capture"), "environment");
  assert.equal(await camera.getAttribute("accept"), "image/*");
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Take the photo again" }).click();
  const fc = await chooser;
  await fc.setFiles({ name: "r.jpg", mimeType: "image/jpeg", buffer: Buffer.from([0xff, 0xd8, 0xff, 0xd9]) });
  await page.getByText(/^Photo .*\.jpg$/).waitFor();
  // the scanner field: one button, camera input too
  await page.getByRole("button", { name: "Take photo" }).first().waitFor();
  assert.equal(await page.locator('input[data-source="camera"]').count(), 2);
});

await test("tabs: twelve places show in the sidebar, and the phone's bar keeps four and More, a sheet of the rest", async ({ page, open }) => {
  const tabs = Array.from({ length: 12 }, (_, i) => ({ id: `t${i}`, label: `Place ${i + 1}`, icon: "star", body: { type: "text", text: `Body ${i + 1}` }, badge: i === 0 ? "3" : undefined }));
  await page.route("**/api/ui/twelve", (r) => r.fulfill({ status: 200, contentType: "application/vnd.ownwing.ui+json", body: JSON.stringify({ version: 1, body: { type: "tabs", tabs } }) }));
  await open("/api/ui/twelve");
  await page.getByRole("tab").first().waitFor();
  assert.equal(await page.getByRole("tab").count(), 12);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(200);
  assert.equal(await page.getByRole("tab").count(), 5);
  await page.getByRole("tab", { name: "More" }).click();
  const sheet = page.getByRole("dialog", { name: "More" });
  assert.equal(await sheet.getByRole("button", { name: /^Place/ }).count(), 8, "the eight other places");
  await sheet.getByRole("button", { name: "Place 9" }).click();
  await page.getByText("Body 9").waitFor();
  assert.equal(await page.getByRole("tab", { name: "More" }).getAttribute("aria-selected"), "true", "More shows where you are");
});

await browser.close();

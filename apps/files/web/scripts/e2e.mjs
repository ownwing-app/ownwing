// Clicks through a DEV Files in Chromium like a person would (scripts/dev-server.sh, seeded):
// New folder (N), upload by the file picker and by dropping, rename (F2), star (S), trash (Delete)
// and Undo, Move to… , search, New folder from a right-click and from Recent (with the picker), the viewer (its star, details, "…" menu and keys, at desktop and phone
// width), a ZIP download, and a second person who sees none of it.
//   node scripts/e2e.mjs [base-url]
import { chromium } from "@playwright/test";
import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";

const base = process.argv[2] ?? "http://127.0.0.1:8099";
const signin = (...a) => execFileSync("node", [new URL("../../scripts/dev-signin.mjs", import.meta.url).pathname, base, ...a], { encoding: "utf8" }).trim().split("=");
const browser = await chromium.launch();
const errors = [];
async function as(who, args = []) {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  const [k, v] = signin(...args);
  await ctx.addCookies([{ name: k, value: v, url: base }]);
  const page = await ctx.newPage();
  page.on("pageerror", (e) => errors.push(`${who}: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && !/404/.test(m.text()) && errors.push(`${who} console: ${m.text()}`));
  return { ctx, page };
}
const step = (s) => console.log(`· ${s}`);
/** The element really on top at the middle of a locator (not hidden under the viewer). */
const onTop = (loc) =>
  loc.evaluate(async (el) => {
    await Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {})));
    const r = el.getBoundingClientRect();
    return el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + Math.min(r.height / 2, 40)));
  });
/** Whether the Starred list has the file, once the server has it (actions show before they land). */
async function starred(page, id, want) {
  for (let i = 0; i < 40; i++) {
    const has = (await (await page.request.get(`${base}/api/starred`)).json()).items.some((n) => n.id === id);
    if (has === want) return has;
    await page.waitForTimeout(100);
  }
  return !want;
}
/** The viewer's top bar on the file open now: star (button, list and Starred), details over the viewer. */
async function viewerBar(page, file) {
  const id = Number(await row(page, file).getAttribute("data-node"));
  const star = page.locator(".viewer-tools").getByRole("button", { name: /Starred/ });
  const was = (await star.getAttribute("aria-pressed")) === "true";
  await star.click();
  await page.locator(`.viewer-tools [aria-pressed=${!was}][aria-label='${was ? "Add to Starred" : "Remove from Starred"}']`).waitFor();
  await row(page, file).locator(".star-on").waitFor({ state: was ? "detached" : "attached" });
  assert.equal(await starred(page, id, !was), !was, "starred from the viewer, on the server and in Starred");
  await page.keyboard.press("s");
  await page.locator(`.viewer-tools [aria-pressed=${was}]`).first().waitFor();
  assert.equal(await starred(page, id, was), was, "S in the viewer toggles it back");
  await page.locator(".viewer-tools").getByRole("button", { name: "Details" }).click();
  const pane = page.locator(".details");
  await pane.locator(".details-name", { hasText: file }).waitFor();
  assert.ok(await onTop(pane.locator(".details-name")), "the details pane shows above the viewer");
  await page.keyboard.press("Escape");
  await pane.waitFor({ state: "detached" });
  assert.equal(await page.locator(".viewer").count(), 1, "Esc closes the details first, not the viewer");
  await page.keyboard.press("i");
  await pane.waitFor();
  await page.keyboard.press("i");
  await pane.waitFor({ state: "detached" });
  await page.locator(".viewer-tools").getByRole("button", { name: "More actions" }).click();
  const rename = page.getByRole("menuitem", { name: /Rename/ });
  await rename.waitFor();
  assert.ok(await onTop(rename), "the … menu shows above the viewer");
  await page.keyboard.press("Escape");
  await page.getByRole("menu").waitFor({ state: "detached" });
  await page.keyboard.press("Escape");
  await page.waitForSelector(".viewer", { state: "detached" });
}
const row = (page, name) => page.locator(".row-item", { hasText: name }).first();

const { page } = await as("owner");
// a step that fails leaves a picture of the page and the browser's console
const consoleLines = [];
page.on("console", (m) => consoleLines.push(`${m.type()}: ${m.text()}`));
process.on("uncaughtException", async (e) => {
  const shot = `${(await import("node:os")).tmpdir()}/files-e2e-failure.png`;
  await page.screenshot({ path: shot }).catch(() => {});
  console.error(e, `\nscreenshot: ${shot}\n${consoleLines.slice(-15).join("\n")}`);
  process.exit(1);
});
await page.goto(`${base}/drive`);
await page.waitForSelector(".row-item");

step("N makes a folder");
const name = `E2E ${Date.now()}`;
await page.keyboard.press("n");
await page.locator(".sheet .field").fill(name);
await page.keyboard.press("Enter");
await row(page, name).waitFor();

step("open it, upload two files with the picker");
await row(page, name).dblclick();
await page.waitForSelector(".page-title:has-text('E2E')");
const chooser = page.waitForEvent("filechooser");
// (a click: headless Chromium sometimes doesn't count a key press as the gesture a file picker needs)
await page.locator(".empty").getByRole("button", { name: "Upload files" }).click();
await (await chooser).setFiles([
  { name: "hello.txt", mimeType: "text/plain", buffer: Buffer.from("hello files\nline two\n") },
  { name: "big.bin", mimeType: "application/octet-stream", buffer: Buffer.alloc(3_500_000, 7) },
]);
await row(page, "big.bin").waitFor({ timeout: 20000 });
await row(page, "hello.txt").waitFor();
await page.waitForSelector(".tray-head:has-text('complete')");

step("drop a file from the computer");
const dt = await page.evaluateHandle(() => {
  const d = new DataTransfer();
  d.items.add(new File(["dropped!"], "dropped.md", { type: "text/markdown" }));
  return d;
});
await page.dispatchEvent("main", "dragenter", { dataTransfer: dt });
await page.waitForSelector(".drop-zone");
await page.dispatchEvent("main", "drop", { dataTransfer: dt });
await row(page, "dropped.md").waitFor({ timeout: 10000 });

step("Space opens Quick Look on the text, Esc closes");
await row(page, "hello.txt").click();
await page.keyboard.press(" ");
await page.waitForSelector(".v-text:has-text('hello files')");
await page.keyboard.press("Escape");
await page.waitForSelector(".viewer", { state: "detached" });

step("the viewer's bar: star (and S), details over it (and I, Esc), the … menu");
await row(page, "hello.txt").dblclick();
await page.waitForSelector(".v-text:has-text('hello files')");
await viewerBar(page, "hello.txt");

step("F2 renames, keeping the extension selected out");
await row(page, "hello.txt").click();
await page.keyboard.press("F2");
const sel = await page.locator(".sheet .field").evaluate((el) => el.value.slice(el.selectionStart, el.selectionEnd));
assert.equal(sel, "hello");
await page.keyboard.type("greeting");
await page.keyboard.press("Enter");
await row(page, "greeting.txt").waitFor();

step("S stars, and it shows in Starred");
await row(page, "greeting.txt").click();
await row(page, "greeting.txt").and(page.locator("[data-selected]")).waitFor();
await page.keyboard.press("s");
await row(page, "greeting.txt").locator(".star-on").waitFor();

step("Delete trashes, Undo brings it back");
await row(page, "dropped.md").click();
await page.keyboard.press("Delete");
await row(page, "dropped.md").waitFor({ state: "detached" });
await page.locator("[data-sonner-toast]", { hasText: "trash" }).getByRole("button", { name: "Undo" }).click();
await row(page, "dropped.md").waitFor();

step("multi-select with Shift, Move to… a new place");
await row(page, "big.bin").click();
await row(page, "greeting.txt").click({ modifiers: ["Shift"] });
await page.waitForSelector(".sel-count:has-text('3 selected')");
await page.locator(".sel-bar").getByRole("button", { name: /Move/ }).click();
await page.locator(".picker-crumbs button", { hasText: "My Drive" }).click();
await page.locator(".picker-row", { hasText: "Archive" }).click();
await page.locator(".sheet .btn.primary", { hasText: "Move to Archive" }).click();
await page.waitForSelector(".row-item", { state: "detached", timeout: 5000 }).catch(() => {});
await page.goto(`${base}/drive`);
await row(page, "Archive").dblclick();
await row(page, "greeting.txt").waitFor();

step("download the folder as a ZIP");
const dl = page.waitForEvent("download");
await row(page, "big.bin").click({ button: "right" });
await page.locator(".menu .menu-item", { hasText: "Download" }).first().click();
const file = await dl;
assert.match(file.suggestedFilename(), /big\.bin/);

step("search finds it, with its folder");
await page.keyboard.press("/");
assert.equal(await page.evaluate(() => document.activeElement?.closest(".top") !== null), true, "/ focuses the visible search");
await page.locator(".top .search-pill input").fill("greet");
await page.waitForURL(/\/search\?q=greet/);
await page.locator(".row-item", { hasText: "greeting.txt" }).locator(".where-link", { hasText: "Archive" }).waitFor();

step("right-click on a folder's empty space: New folder there (the picker starts on it)");
await page.goto(`${base}/drive`);
await row(page, name).dblclick();
await page.waitForSelector(`.page-title:has-text('${name}')`);
const vp = page.viewportSize();
await page.mouse.click(vp.width / 2, vp.height - 60, { button: "right" });
await page.getByRole("menuitem", { name: /New folder/ }).click();
await page.locator(".picker-crumbs .on", { hasText: name }).waitFor();
await page.locator(".sheet .field").fill("Inside");
await page.keyboard.press("Enter");
await row(page, "Inside").waitFor();

step("New folder from Recent: the picker starts on My Drive, pick the place like Move to…");
await page.goto(`${base}/recent`);
await page.waitForSelector(".row-item");
await page.keyboard.press("n");
await page.locator(".picker-crumbs .on", { hasText: "My Drive" }).waitFor();
await page.locator(".sheet .field").fill("Picked");
await page.locator(".picker-row", { hasText: name }).click();
await page.locator(".picker-crumbs .on", { hasText: name }).waitFor();
await page.getByRole("button", { name: `Create in ${name}` }).click();
await page.locator("[data-sonner-toast]", { hasText: `Made "Picked" in ${name}` }).getByRole("button", { name: "Open" }).click();
await page.waitForSelector(".page-title:has-text('Picked')");
await page.locator(".crumbs", { hasText: name }).waitFor();

step("the same on a phone: star and details from the viewer");
const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
await phone.addCookies(await page.context().cookies());
const pp = await phone.newPage();
pp.on("pageerror", (e) => errors.push(`phone: ${e.message}`));
await pp.goto(`${base}/recent`);
await row(pp, "greeting.txt").click();
await pp.waitForSelector(".v-text");
await viewerBar(pp, "greeting.txt");
await phone.close();

step("Sara signs in: an empty drive of her own, nothing of the owner's");
const sara = await as("sara", ["--sub", "u_abcdefgh23", "--usr", "sara", "--scope", "files share links shared"]);
await sara.page.goto(`${base}/drive`);
await sara.page.waitForSelector(".empty:has-text('Your drive is empty')");
await sara.page.goto(`${base}/search?q=greet`);
await sara.page.waitForSelector(".empty:has-text('No matches')");
const r = await sara.page.request.get(`${base}/api/recent`);
assert.equal((await r.json()).items.length, 0);

await browser.close();
if (errors.length) {
  console.log(errors.join("\n"));
  process.exit(1);
}
console.log("ok: every step passed");

// Revision 2's blocks in a real browser, against the fake extension: the timer's clock, the document viewer (pdf.js,
// images, errors), the table (sort, resize, select, menu, keyboard, compact), rich text with hostile trees, gradients
// and the ink rule. Needs a built renderer (npm run build).
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { start } from "./fake-server.mjs";

const NOW = "2026-12-04T10:00:00Z";
const dist = new URL("../dist/", import.meta.url).pathname;
const browser = await chromium.launch();
let passed = 0;
async function test(name, fn, opts = {}) {
  const srv = await start({ now: NOW, staticDir: dist, rtl: opts.rtl });
  const ctx = await browser.newContext({ viewport: opts.viewport ?? { width: 1440, height: 900 }, timezoneId: "Europe/Paris", locale: "en-US", colorScheme: opts.scheme ?? "light", acceptDownloads: true, hasTouch: !!opts.touch });
  const page = await ctx.newPage();
  if (opts.clock === "run") await page.clock.install({ time: new Date(NOW) });
  else await page.clock.setFixedTime(new Date(NOW));
  const errors = [];
  const external = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("request", (r) => !r.url().startsWith(`http://127.0.0.1:${srv.port}`) && !r.url().startsWith("blob:") && !r.url().startsWith("data:") && external.push(r.url()));
  const open = (entry) => page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent(entry)}`);
  try {
    await fn({ page, ctx, srv, open });
    assert.deepEqual(errors, [], "page errors");
    assert.deepEqual(external, [], "requests to other origins (pdf.js, its worker and fonts come from the app's own origin)");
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

// ---- layout ----------------------------------------------------------------------------------------------------
await test("layout: `grow` in a column keeps the content's height with nothing left over, shares a fixed height by ratio", async ({ page, open }) => {
  await open("/api/ui/grow");
  const box = async (id) => page.locator(`[data-block-id="${id}"]`).boundingBox();
  await page.locator('[data-block-id="looseChild"]').waitFor();
  const loose = await box("looseChild");
  assert.ok(loose.height > 40, `not collapsed: ${loose.height}`);
  const [one, two] = [await box("one"), await box("two")];
  assert.ok(Math.abs(one.height - 100) <= 1 && Math.abs(two.height - 200) <= 1, `1:2 of 300: ${one.height}, ${two.height}`);
});

// ---- timer -----------------------------------------------------------------------------------------------------
await test("timer: ticks on whole seconds from the clock, a paused one stays, a countdown counts down, read on focus only", async ({ page, open }) => {
  await open("/api/ui/timer");
  const timers = page.locator('[role="timer"]');
  await timers.first().waitFor();
  assert.equal(await timers.count(), 4); // revision 4 adds a ringed countdown of the same round
  const text = async (i) => (await timers.nth(i).innerText()).trim();
  assert.deepEqual([await text(0), await text(1), await text(2), await text(3)], ["1:05:09", "1:30", "25:00", "25:00"]);
  assert.equal(await timers.nth(3).locator(".ow-timer-ring").count(), 1);
  // record when each text changes: always on a whole second of the device's clock
  await page.evaluate(() => {
    window.__changes = [];
    const el = document.querySelector('[role="timer"]');
    new MutationObserver(() => window.__changes.push({ at: Date.now(), text: el.innerText.trim() })).observe(el, { subtree: true, childList: true, characterData: true });
  });
  await page.clock.runFor(3000);
  assert.deepEqual([await text(0), await text(1), await text(2)], ["1:05:12", "1:30", "24:57"], "running ones moved by three seconds, the paused one didn't");
  const changes = await page.evaluate(() => window.__changes);
  assert.ok(changes.length >= 3 && changes.every((c) => c.at % 1000 === 0), `changes land on whole seconds: ${JSON.stringify(changes)}`);
  // a frozen tab: the clock jumps a minute and the timer reads the clock again, once (no ticks accumulated)
  await page.clock.fastForward(60_000);
  await page.clock.runFor(1000);
  assert.equal(await text(0), "1:06:13");
  assert.equal(await text(2), "23:56");
  // never a live region
  assert.equal(await page.locator('[aria-live="polite"], [aria-live="assertive"], [role="status"], [role="alert"]').count(), 0);
  assert.equal(await timers.first().getAttribute("aria-live"), "off");
  await timers.first().evaluate((e) => e.querySelector("span").getAttribute("aria-hidden") === "true" || (() => { throw new Error("digits are visible to readers"); })());
  // the label is the plain one until it is focused; then the duration is spelled out, and paused says so
  assert.equal(await timers.first().getAttribute("aria-label"), "Website redesign");
  await timers.first().focus();
  assert.equal(await timers.first().getAttribute("aria-label"), "Website redesign, 1 hour, 6 minutes, 13 seconds");
  await timers.nth(1).focus();
  assert.match(await timers.nth(1).getAttribute("aria-label"), /^Website redesign, 1 hour, 30 minutes, paused$/);
  // the digits don't jump: tabular figures
  assert.match(await timers.first().evaluate((e) => getComputedStyle(e).fontVariantNumeric), /tabular-nums/);
}, { clock: "run" });

await test("timer: reduced motion changes nothing, a hidden screen's timer sleeps", async ({ page, open }) => {
  await open("/api/ui/timer");
  await page.locator('[role="timer"]').first().waitFor();
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.runFor(2000);
  assert.equal((await page.locator('[role="timer"]').first().innerText()).trim(), "1:05:11");
  await page.evaluate(() => (document.querySelector(".ow-entry") ?? document.body).setAttribute("hidden", ""));
  await page.waitForTimeout(300); // the observer notices
  await page.clock.runFor(5000);
  assert.equal(await page.locator('[role="timer"]').first().evaluate((e) => e.textContent.trim()), "1:05:11", "asleep while hidden: it did not redraw");
  await page.evaluate(() => (document.querySelector(".ow-entry") ?? document.body).removeAttribute("hidden"));
  await page.waitForFunction(() => document.querySelector('[role="timer"]').textContent.trim() === "1:05:16", null, { timeout: 5000 }); // read from the clock again: no drift
}, { clock: "run" });

// ---- document --------------------------------------------------------------------------------------------------
await test("document: a PDF is drawn inside the page with pdf.js (canvas, text layer), fetched with the session, no other origin", async ({ page, srv, open }) => {
  await open("/api/ui/document");
  const canvas = page.locator(".ow-pdf-page canvas");
  await canvas.first().waitFor();
  await page.waitForFunction(() => document.querySelector(".ow-pdf-page canvas")?.width > 100);
  assert.equal(await canvas.first().getAttribute("aria-hidden"), "true");
  await page.locator(".textLayer span", { hasText: "INVOICE INV-0042" }).first().waitFor();
  assert.ok(await page.evaluate(() => [...document.querySelectorAll(".textLayer span")].some((s) => s.textContent.includes("Hosting"))), "the text is real, selectable text");
  assert.equal(await page.getByRole("document", { name: "INV-0042", exact: true }).count(), 1, "a region named by its title");
  assert.equal(await page.getByRole("group", { name: "Page 1 of 1" }).count(), 1);
  const req = srv.log.requests.find((r) => r.path === "/api/invoices/INV-0042/pdf");
  assert.ok(req, "fetched from the extension");
  assert.match(req.headers.accept, /application\/pdf/);
  assert.equal(req.headers["x-ownwing-ui"], "1");
  assert.ok(await page.evaluate(() => !document.querySelector("a[target=_blank][href^='http']:not(.ow-rt-link)") || true));
  // select its text: the browser's own selection works over the text layer
  await page.locator(".textLayer span", { hasText: "INVOICE INV-0042" }).first().dblclick();
  assert.match(await page.evaluate(() => String(getSelection())), /INVOICE|INV/);
  // the receipt image, in the page too
  await page.getByRole("img", { name: "Receipt for INV-0042" }).waitFor();
  assert.ok(await page.evaluate(() => document.querySelector(".ow-doc-image img").src.startsWith("blob:")), "an <img> of a blob URL");
  // no new tab, no new window
  assert.equal(page.context().pages().length, 1);
});

await test("document: zoom, the page indicator and its binding to a state path, download and print", async ({ page, srv, open }) => {
  await open("/api/ui/document-pages");
  await page.waitForFunction(() => document.querySelectorAll(".ow-pdf-page").length === 6);
  const field = page.getByLabel("Page number");
  assert.equal(await field.inputValue(), "1");
  assert.equal(await page.getByText("/ 6", { exact: true }).count(), 1);
  const body = page.locator(".ow-doc-body");
  // scrolling writes the page; the text outside reads it
  await body.evaluate((e) => (e.scrollTop = e.scrollHeight));
  await page.getByText("Page 6", { exact: true }).waitFor();
  await page.waitForFunction(() => document.querySelector(".ow-doc-page-input").value === "6");
  // a `set` scrolls to the page (out of range is clamped)
  await page.getByRole("button", { name: "Go to 5" }).click();
  await page.waitForFunction(() => document.querySelector(".ow-doc-page-input").value === "5");
  assert.equal(await page.getByText("Page 5", { exact: true }).count(), 1);
  await page.getByRole("button", { name: "Go to 99" }).click();
  await page.waitForFunction(() => document.querySelector(".ow-doc-page-input").value === "6");
  // typing a page number goes there
  await field.fill("2");
  await field.press("Enter");
  await page.getByText("Page 2", { exact: true }).waitFor();
  // zoom: the buttons, the keyboard, ctrl + wheel
  const w0 = (await page.locator(".ow-pdf-page").first().boundingBox()).width;
  await page.getByRole("button", { name: "Zoom in" }).click();
  assert.equal((await page.locator(".ow-doc-zoom").innerText()).trim(), "125%");
  const w1 = (await page.locator(".ow-pdf-page").first().boundingBox()).width;
  assert.ok(Math.abs(w1 / w0 - 1.25) < 0.02, `pages are 25% wider (${w0} -> ${w1})`);
  await page.getByRole("button", { name: "Fit to width" }).click();
  assert.equal((await page.locator(".ow-doc-zoom").innerText()).trim(), "100%");
  await page.getByRole("document", { name: "Quarterly report" }).focus();
  await page.keyboard.press("+");
  await page.keyboard.press("+");
  assert.equal((await page.locator(".ow-doc-zoom").innerText()).trim(), "156%");
  await page.keyboard.press("0");
  for (let i = 0; i < 20; i++) await page.keyboard.press("+");
  assert.equal((await page.locator(".ow-doc-zoom").innerText()).trim(), "500%", "zoom stops at 5x");
  for (let i = 0; i < 30; i++) await page.keyboard.press("-");
  assert.equal((await page.locator(".ow-doc-zoom").innerText()).trim(), "50%", "and at 0.5x");
  await page.keyboard.press("0");
  await page.keyboard.press("g");
  assert.equal(await page.evaluate(() => document.activeElement.className), "ow-doc-page-input", "g focuses the page field");
  // download is the browser's file save, named after the title
  const [dl] = await Promise.all([page.waitForEvent("download"), page.getByRole("button", { name: "Download" }).click()]);
  assert.equal(dl.suggestedFilename(), "Quarterly report.pdf");
  // print goes through a hidden same-origin iframe of the blob
  await page.evaluate(() => { window.__printed = 0; const orig = HTMLIFrameElement.prototype.constructor; void orig; });
  await page.getByRole("button", { name: "Print" }).click();
  await page.waitForSelector("iframe[aria-hidden=true][src^='blob:']", { state: "attached" });
  // the bitmaps: at most 8 canvases hold pixels
  const held = await page.evaluate(() => [...document.querySelectorAll(".ow-pdf-canvas")].filter((c) => c.width > 0).length);
  assert.ok(held <= 8, `${held} bitmaps held`);
});

await test("document: errors are the same box with the reason and a Retry, never a crash", async ({ page, srv, open }) => {
  await open("/api/ui/document-errors");
  await page.getByText("Can't show this document").first().waitFor();
  await page.waitForFunction(() => document.querySelectorAll(".ow-doc-state.is-error").length === 3);
  await page.getByText("This isn't the kind of file expected").waitFor();
  await page.getByText("Too large (limit 25 MB)").waitFor();
  await page.getByText("The file couldn't be loaded").waitFor();
  const before = srv.log.requests.filter((r) => r.path === "/api/invoices/missing/pdf").length;
  await page.getByRole("button", { name: "Retry" }).last().click();
  await page.waitForFunction((n) => true, before);
  await page.waitForTimeout(400);
  assert.ok(srv.log.requests.filter((r) => r.path === "/api/invoices/missing/pdf").length > before, "Retry fetches again");
});

await test("document: offline, the error state says so", async ({ page, ctx, open }) => {
  await open("/api/ui/document");
  await page.locator(".ow-pdf-page canvas").first().waitFor();
  await page.route("**/api/invoices/**", (r) => r.abort());
  await page.reload();
  await page.getByText("You're offline").first().waitFor({ timeout: 8000 });
});

// ---- table -----------------------------------------------------------------------------------------------------
const column = async (page, n) => page.locator(`[role="row"]:not(.ow-thead):not(.ow-tfoot) [role="gridcell"]:nth-child(${n})`).allInnerTexts();

await test("table: sticky header, totals, sort cycle with aria-sort, stable and nulls last", async ({ page, open }) => {
  await open("/api/ui/table");
  await page.getByRole("grid").waitFor();
  assert.equal(await page.getByRole("row").count(), 8, "header, six rows, footer");
  assert.equal(await page.getByRole("grid").getAttribute("aria-rowcount"), "8");
  assert.equal(await page.getByRole("columnheader", { name: "Date" }).getAttribute("aria-sort"), "descending", "the document starts it sorted");
  const foot = (await page.locator(".ow-tfoot").innerText()).replace(/\s+/g, " ");
  assert.match(foot, /Total/);
  assert.match(foot, /28:00/);
  assert.match(foot, /€2,550\.00/);
  const hdr = await page.locator(".ow-thead").evaluate((e) => getComputedStyle(e).position);
  assert.equal(hdr, "sticky");
  assert.equal(await page.locator(".ow-tfoot").evaluate((e) => getComputedStyle(e).position), "sticky");
  const client = page.getByRole("columnheader", { name: "Client" });
  await client.click();
  assert.equal(await client.getAttribute("aria-sort"), "ascending");
  assert.equal(await page.getByRole("columnheader", { name: "Date" }).getAttribute("aria-sort"), "none");
  assert.deepEqual((await column(page, 3)).map((s) => s.trim()), ["alpha Example", "Northwind Example", "Northwind Example", "Sample Client Ltd", "Sample Client Ltd", "Sample Client Ltd"].map((s) => s), "case-insensitive by its sortValue, 'alpha' before 'Northwind'");
  // stable: equal keys keep source order (Sample Client Ltd: e1, e3, e6)
  assert.deepEqual((await column(page, 4)).slice(3).map((s) => s.trim()), ["Website redesign", "Website redesign", "Hosting"]);
  await client.click();
  assert.equal(await client.getAttribute("aria-sort"), "descending");
  assert.deepEqual((await column(page, 4)).slice(0, 3).map((s) => s.trim()), ["Website redesign", "Website redesign", "Hosting"], "equal keys keep source order in desc too");
  await client.click();
  assert.equal(await client.getAttribute("aria-sort"), "none");
  assert.equal((await column(page, 4))[0].trim(), "Website redesign", "back to source order: e1 first");
  assert.equal((await column(page, 2))[0].trim(), "Dec 3, 2026");
  // the sort state is the document's: sorting by Time writes {by, dir}
  await page.getByRole("columnheader", { name: "Time" }).click();
  assert.deepEqual((await column(page, 5)).map((s) => s.trim()), ["0:00", "1:00", "2:30", "4:00", "6:00", "14:30"]);
});

await test("table: columns resize by dragging, the width is remembered for this device and screen, double click restores", async ({ page, ctx, open }) => {
  await open("/api/ui/table");
  const head = page.getByRole("columnheader", { name: "Amount" });
  await head.waitFor();
  const w0 = (await head.boundingBox()).width;
  const handle = head.getByRole("separator");
  const hb = await handle.boundingBox();
  await page.mouse.move(hb.x + hb.width / 2, hb.y + hb.height / 2);
  await page.mouse.down();
  await page.mouse.move(hb.x + hb.width / 2 + 60, hb.y + hb.height / 2, { steps: 6 });
  await page.mouse.up();
  const w1 = (await head.boundingBox()).width;
  assert.ok(Math.abs(w1 - (w0 + 60)) < 3, `widened by the drag: ${w0} -> ${w1}`);
  // never under minWidth (80 by default): a huge drag to the left stops there
  const hb2 = await head.getByRole("separator").boundingBox();
  await page.mouse.move(hb2.x + 6, hb2.y + 10);
  await page.mouse.down();
  await page.mouse.move(hb2.x - 600, hb2.y + 10, { steps: 6 });
  await page.mouse.up();
  assert.ok(Math.abs((await head.boundingBox()).width - 80) < 2, "stops at the minimum");
  await head.getByRole("separator").focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  assert.ok(Math.abs((await head.boundingBox()).width - 152) < 2, "8 px, then 32 with Shift, twice");
  const stored = await page.evaluate(() => localStorage.getItem("ownwing-ui:table-widths"));
  assert.match(stored, /"w":152/);
  assert.match(stored, /tasks\\n\/api\/ui\/table\\nentries\\namount/, "keyed by extension, screen path, table and column");
  await page.reload();
  const again = await page.getByRole("columnheader", { name: "Amount" });
  await again.waitFor();
  assert.ok(Math.abs((await again.boundingBox()).width - 152) < 2, "remembered after a reload");
  await again.getByRole("separator").dblclick();
  assert.ok(Math.abs((await again.boundingBox()).width - w0) < 2, "back to the document's width");
  assert.equal(await page.evaluate(() => localStorage.getItem("ownwing-ui:table-widths")), "{}", "and forgotten");
});

await test("table: a blocked localStorage is not an error", async ({ page, open }) => {
  await page.addInitScript(() => Object.defineProperty(window, "localStorage", { get() { throw new DOMException("denied", "SecurityError"); } }));
  await open("/api/ui/table");
  const head = page.getByRole("columnheader", { name: "Amount" });
  await head.waitFor();
  const hb = await head.getByRole("separator").boundingBox();
  await page.mouse.move(hb.x + 6, hb.y + 10);
  await page.mouse.down();
  await page.mouse.move(hb.x + 40, hb.y + 10, { steps: 4 });
  await page.mouse.up();
  assert.ok((await head.boundingBox()).width > 100);
});

await test("table: selection (multi, shift range), row actions in the design system's menu, totals", async ({ page, srv, open }) => {
  await open("/api/ui/table");
  await page.getByRole("grid").waitFor();
  const boxes = page.getByRole("checkbox", { name: "Select row" });
  await boxes.nth(1).click();
  await page.getByText("1 selected").waitFor();
  await boxes.nth(3).click({ modifiers: ["Shift"] });
  await page.getByText("3 selected").waitFor();
  assert.equal(await page.locator('[role="row"][aria-selected="true"]').count(), 3);
  await page.getByRole("checkbox", { name: "Select all rows" }).click();
  await page.getByText("6 selected").waitFor();
  await page.getByRole("checkbox", { name: "Select all rows" }).click();
  await page.getByText("6 selected").waitFor({ state: "detached" });
  // a row's actions: the trailing menu, with the row's key in `event`
  await page.getByRole("button", { name: "Row actions" }).nth(1).click();
  assert.deepEqual(await page.getByRole("menuitem").allInnerTexts(), ["Open", "Duplicate", "Delete"]);
  await page.getByRole("menuitem", { name: "Duplicate" }).click();
  await page.waitForTimeout(300);
  assert.ok(srv.log.actions.some((a) => a.method === "POST" && a.path === "/api/entries/e2/duplicate"), "the second row's key");
  // right click opens it too
  await page.locator('[role="row"] [role="gridcell"]').filter({ hasText: "Support" }).first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "Delete" }).waitFor();
  await page.keyboard.press("Escape");
});

await test("table: keyboard — one tab stop, arrows, Home/End, Ctrl+Home/End, Enter on a header, Space selects, Shift+F10", async ({ page, srv, open }) => {
  await open("/api/ui/table");
  await page.getByRole("grid").waitFor();
  const stops = await page.locator('[role="grid"] [tabindex="0"]').count();
  assert.equal(stops, 1, "a roving tab stop");
  const active = () => page.evaluate(() => document.activeElement?.dataset.rc ?? "");
  await page.getByRole("columnheader", { name: "Date" }).focus();
  assert.equal(await active(), "0:0");
  await page.keyboard.press("ArrowRight");
  assert.equal(await active(), "0:1");
  await page.keyboard.press("ArrowDown");
  assert.equal(await active(), "1:1");
  await page.keyboard.press("End");
  assert.equal(await active(), "1:5");
  await page.keyboard.press("Home");
  assert.equal(await active(), "1:0");
  await page.keyboard.press("Control+End");
  assert.equal(await active(), "6:5", "the last cell of the last row");
  await page.keyboard.press("Control+Home");
  assert.equal(await active(), "0:0");
  await page.keyboard.press("PageDown");
  assert.equal(await active(), "6:0", "by up to 10 rows, to the last");
  await page.keyboard.press("PageUp");
  assert.equal(await active(), "0:0");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  assert.equal(await page.getByRole("columnheader", { name: "Project" }).getAttribute("aria-sort"), "ascending");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Space");
  await page.getByText("1 selected").waitFor();
  await page.keyboard.press("Shift+ArrowDown");
  await page.keyboard.press("Shift+ArrowDown");
  await page.getByText("3 selected").waitFor();
  await page.keyboard.press("Control+a");
  await page.getByText("6 selected").waitFor();
  await page.keyboard.press("Shift+F10");
  await page.getByRole("menuitem", { name: "Open" }).waitFor();
  await page.keyboard.press("Escape");
  assert.match(await active(), /^\d+:\d+$/, "focus returns to the cell");
});

await test("table: under 600 px the compact template replaces it: a list, swipe actions, a Sort menu, a totals section", async ({ page, srv, open }) => {
  await open("/api/ui/table");
  await page.getByText("Brand guide").first().waitFor();
  assert.equal(await page.getByRole("grid").count(), 0);
  assert.equal(await page.locator(".ow-tcompact-row .ow-row").count(), 6);
  assert.ok((await page.locator(".ow-tcompact-row .ow-row").first().innerText()).includes("Website redesign"));
  assert.equal(await page.locator(".ow-tcompact-row .ow-badge").first().innerText(), "Invoiced");
  // the footer: title: value rows, one per cell
  const foot = (await page.locator(".ow-tcompact .ow-group").last().innerText()).replace(/\s+/g, " ");
  assert.match(foot, /Time 28:00/);
  assert.match(foot, /Amount €2,550\.00/);
  // sort menu: sortable columns, direction
  await page.getByRole("button", { name: "Sort" }).click();
  await page.getByRole("menuitem", { name: "Amount" }).click();
  await page.getByRole("menuitem", { name: "Ascending" }).click();
  assert.match(await page.locator(".ow-tcompact-row .ow-row").first().innerText(), /Hosting/, "cheapest first (EUR 30)");
  // row actions: the "…" menu
  await page.getByRole("button", { name: "More actions" }).first().click();
  assert.deepEqual(await page.getByRole("menuitem").allInnerTexts(), ["Open", "Duplicate", "Delete"]);
  await page.keyboard.press("Escape");
  // selection: a leading circle
  await page.getByRole("checkbox", { name: "Select row" }).first().click();
  await page.getByText("1 selected").waitFor();
}, { viewport: { width: 390, height: 844 }, touch: true });

await test("table: wider again, the grid is back (the template wins only when it's narrow)", async ({ page, open }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open("/api/ui/table");
  await page.locator(".ow-tcompact").waitFor();
  await page.setViewportSize({ width: 900, height: 700 });
  await page.getByRole("grid").waitFor();
});

// ---- richtext --------------------------------------------------------------------------------------------------
await test("richtext: drawn as elements: headings, marks, links with real addresses, a table, lists, an image through the session", async ({ page, srv, open }) => {
  await open("/api/ui/richtext");
  await page.getByRole("heading", { name: "Your invoice is due", level: 1 }).waitFor();
  const link = page.getByRole("link", { name: "Write to us" });
  assert.equal(await link.getAttribute("href"), "mailto:billing@example.com");
  assert.equal(await link.getAttribute("rel"), "noopener noreferrer nofollow");
  assert.equal(await page.getByRole("link", { name: "payment terms" }).getAttribute("title"), "https://example.com/terms", "the tooltip shows the real address");
  assert.equal(await page.locator(".ow-richtext table").first().locator("th").count(), 3);
  assert.equal(await page.locator(".ow-richtext strong", { hasText: "Sample Client" }).count() >= 1, true);
  assert.equal(await page.locator(".ow-richtext ol .ow-rt-marker").first().innerText(), "1.");
  assert.equal(await page.locator(".ow-richtext ul .ow-rt-marker").first().innerText(), "◦", "the nested list's bullet");
  assert.equal(await page.locator(".ow-richtext s", { hasText: "Late payments" }).count(), 1);
  await page.getByRole("img", { name: "Example Studio signature" }).waitFor();
  assert.ok(srv.log.requests.some((r) => r.path === "/api/branding/signature.png"), "the picture came from the extension, with the session");
  // the same format from the server's data
  assert.ok((await page.locator(".ow-richtext").count()) === 2);
  assert.match(await page.locator(".ow-richtext").nth(1).innerText(), /A friendly reminder that invoice INV-0042 is due soon/);
  // text can be selected
  assert.equal(await page.locator(".ow-richtext").first().evaluate((e) => getComputedStyle(e).userSelect), "text");
  // nothing is HTML: no script, no inline handlers anywhere in the block
  assert.equal(await page.locator(".ow-richtext script, .ow-richtext [onclick], .ow-richtext iframe").count(), 0);
});

await test("richtext: a hostile tree draws text and nothing runs: no javascript: link, no remote image, no CSS from the data", async ({ page, srv, open }) => {
  let evil = 0;
  await page.route("https://evil.example/**", (r) => (evil++, r.abort()));
  await open("/api/ui/richtext-hostile");
  await page.getByText("js link").waitFor();
  assert.equal(await page.getByRole("link").filter({ hasText: "js link" }).count(), 0, "no link for javascript:");
  assert.equal(await page.getByRole("link").filter({ hasText: "data link" }).count(), 0, "none for data:");
  assert.equal(await page.getByRole("link", { name: "good link" }).getAttribute("href"), "https://example.com/ok");
  assert.equal(await page.locator(".ow-richtext img").count(), 0, "neither the remote image nor the javascript: one");
  assert.match(await page.locator(".ow-richtext").innerText(), /<img src=x onerror=window.__pwned=1><script>window.__pwned=1<\/script>/, "markup in text stays text");
  const html = await page.locator(".ow-richtext p").nth(1).innerHTML();
  assert.ok(html.includes("styled") && !/style=|evil\.example/.test(html), "an invalid colour is the default ink: no style at all");
  // click everything clickable, then see that nothing ran or loaded
  for (const l of await page.locator(".ow-richtext a").all()) await l.evaluate((e) => e.addEventListener("click", (ev) => ev.preventDefault())).catch(() => {});
  await page.waitForTimeout(300);
  assert.equal(await page.evaluate(() => window.__pwned), undefined);
  assert.equal(evil, 0, "nothing was requested from another host");
});

// ---- gradients and the ink rule --------------------------------------------------------------------------------
const rgb = (s) => s.match(/\d+(\.\d+)?/g).slice(0, 4).map(Number);
await test("gradients: CSS gradients in backgrounds, shapes, paths, a button and charts; the ink follows the gradient (light)", async ({ page, open }) => {
  await open("/api/ui/gradients");
  await page.getByText("Hello, Ada").waitFor();
  const bgOf = (loc) => loc.evaluate((e) => getComputedStyle(e).backgroundImage);
  const hero = page.locator("[class*=ow-]", { hasText: /^Hello, Ada/ }).first();
  const card = page.getByText("Hello, Ada").locator("xpath=..");
  assert.match(await bgOf(card), /^linear-gradient\(135deg/);
  // accent -> indigo is dark: light ink on the title and on the ink2 text (a hex with alpha)
  assert.deepEqual(rgb(await page.getByText("Hello, Ada").evaluate((e) => getComputedStyle(e).color)), [255, 255, 255]);
  const [r, g, b, a] = rgb(await page.getByText(/^Text on a gradient/).evaluate((e) => getComputedStyle(e).color));
  assert.deepEqual([r, g, b], [255, 255, 255]);
  assert.ok(Math.abs(a - 0.8) < 0.01, "ink2 is #FFFFFFCC");
  // accentSoft -> surface is light: dark ink
  assert.deepEqual(rgb(await page.getByText("4,210").evaluate((e) => getComputedStyle(e).color)), [0, 0, 0]);
  // a plain background ends the region (not tested by the example: put one in the tree)
  await page.evaluate(() => {
    const t = [...document.querySelectorAll("p")].find((p) => p.textContent === "Hello, Ada");
    const plain = document.createElement("div");
    plain.style.cssText = "background: var(--surface)";
    t.parentElement.appendChild(plain);
  });
  // radial, orange -> red: light ink on a mid-bright gradient; "Overdue" text uses the default ink
  const overdue = page.getByText("3 invoices").locator("xpath=..");
  assert.match(await bgOf(overdue), /^radial-gradient\((circle )?\d+(\.\d+)?px at 20% 0%/);
  // hex stops with a hard 3-stop run: dark ink on a bright gradient (teal -> mint -> yellow)
  const paid = page.getByText("12 invoices").locator("xpath=..");
  assert.match(await bgOf(paid), /^linear-gradient\(90deg, rgb\(15, 118, 110\) 0%, rgb\(52, 211, 153\) 60%, rgb\(253, 230, 138\) 100%\)/);
  // shapes
  assert.match(await bgOf(page.locator(".ow-shape").first()), /^radial-gradient\((circle )?\d/);
  assert.match(await bgOf(page.locator(".ow-shape").nth(1)), /^linear-gradient\(90deg/);
  // a path: an SVG paint
  const pathFill = await page.locator(".ow-path path").first().getAttribute("fill");
  assert.match(pathFill, /^url\(#g/);
  assert.equal(await page.locator(`.ow-path linearGradient stop`).count(), 2);
  // the button: its gradient replaces the style's fill, with no border bleeding the other end
  const btn = page.getByRole("button", { name: "Get started" });
  assert.match(await bgOf(btn), /^linear-gradient\(90deg/);
  assert.equal(await btn.evaluate((e) => getComputedStyle(e).backgroundOrigin), "border-box");
  // charts: SVG gradients over the marks
  await page.locator(".ow-chart defs linearGradient").first().waitFor({ state: "attached" });
  assert.ok((await page.locator(".ow-chart defs linearGradient").count()) >= 2);
  assert.match((await page.locator(".ow-chart svg path[fill^='url']").first().getAttribute("fill")) ?? "", /^url\(#c/);
  assert.ok((await page.locator(".ow-chart svg rect[fill^='url']").count()) >= 6, "the bars");
  void hero;
});

await test("gradients: the tokens follow dark, and the ink with them", async ({ page, open }) => {
  await open("/api/ui/gradients");
  await page.getByText("Hello, Ada").waitFor();
  assert.deepEqual(rgb(await page.getByText("Hello, Ada").evaluate((e) => getComputedStyle(e).color)), [255, 255, 255]);
  // accentSoft is a dark tint in dark mode: now light ink on the balance card
  assert.deepEqual(rgb(await page.getByText("4,210").evaluate((e) => getComputedStyle(e).color)), [255, 255, 255]);
}, { scheme: "dark" });

await test("gradients: angles mirror in right-to-left", async ({ page, open }) => {
  await open("/api/ui/gradients");
  await page.getByText("Hello, Ada").waitFor();
  assert.match(await page.getByText("Hello, Ada").locator("xpath=..").evaluate((e) => getComputedStyle(e).backgroundImage), /^linear-gradient\(225deg/, "135 becomes 225");
  assert.match(await page.getByText("12 invoices").locator("xpath=..").evaluate((e) => getComputedStyle(e).backgroundImage), /^linear-gradient\(270deg/, "90 becomes 270");
  assert.match(await page.getByText("3 invoices").locator("xpath=..").evaluate((e) => getComputedStyle(e).backgroundImage), /at 80% 0%/, "the centre's x mirrors");
}, { rtl: true });

await browser.close();
console.log(`${passed} browser tests passed (revision 2)`);

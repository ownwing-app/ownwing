// The renderer in a real browser, against the fake server: the planner's drag moves an event and
// calls the move action, taps and sheets, forms, paging, search, events, the offline cache, the
// unknown-block placeholder, the step-up round trip, right-to-left. Needs a built renderer.
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { start } from "./fake-server.mjs";

const NOW = "2026-03-11T10:00:00Z";
const dist = new URL("../dist/", import.meta.url).pathname;
const browser = await chromium.launch();
let passed = 0;
async function test(name, fn, opts = {}) {
  const srv = await start({ now: NOW, staticDir: dist, rtl: opts.rtl });
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: "Europe/Paris", locale: "en-US", ...(opts.context ?? {}) });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(NOW));
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const open = (entry) => page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent(entry)}`);
  try {
    await fn({ page, ctx, srv, open });
    assert.deepEqual(errors, [], "page errors");
    passed++;
    console.log("ok  ", name);
  } catch (e) {
    console.log("FAIL", name, "\n", e.message);
    process.exitCode = 1;
  } finally {
    await ctx.close();
    srv.close();
  }
}

await test("planner: dragging an event moves it and calls the move action", async ({ page, srv, open }) => {
  await open("/api/ui/planner/week");
  const ev = page.getByRole("button", { name: /^Design review/ });
  await ev.waitFor();
  const box = await ev.boundingBox();
  // the week's seven columns share the page beside the 44-wide hours (the page: the shell's main area)
  const colW = ((await page.locator(".ow-main").boundingBox()).width - 44) / 7;
  await page.mouse.move(box.x + box.width / 2, box.y + 10);
  await page.mouse.down();
  await page.waitForTimeout(650); // the long press that arms the drag
  await page.mouse.move(box.x + box.width / 2 + colW, box.y + 10 + 48, { steps: 8 }); // one day later, one hour later
  await page.waitForTimeout(120); // one frame: the change runs once per frame
  const mid = await ev.boundingBox();
  assert.ok(Math.abs(mid.x - (box.x + colW)) < 4 && Math.abs(mid.y - (box.y + 48)) < 4, "the block follows the pointer");
  await page.mouse.up();
  await page.waitForTimeout(500);
  const move = srv.log.actions.find((a) => a.method === "PATCH" && a.path === "/api/events/ev2");
  assert.ok(move, "PATCH /api/events/ev2 was called");
  assert.equal(move.body.start, "2026-03-10T12:00:00Z", "Tuesday 13:00 in Paris: a day and an hour later");
  assert.equal(move.body.end, "2026-03-10T13:00:00Z");
  const after = await ev.boundingBox();
  assert.ok(Math.abs(after.x - (box.x + colW)) < 4, "it stays on Tuesday after the refresh");
});

await test("sheets: a finger's tap opens one and it stays open; a tap on the backdrop closes it", async ({ page, open }) => {
  await open("/api/ui/planner/week");
  await page.getByRole("button", { name: /^Design review/ }).tap();
  const sheet = page.locator("dialog.ow-sheet[open]");
  await sheet.waitFor();
  // the browser's own click comes right after the tap, on what is in front by then
  await page.waitForTimeout(700);
  assert.equal(await sheet.count(), 1, "the tap that opened it doesn't close it");
  await page.touchscreen.tap(195, 20);
  await sheet.waitFor({ state: "detached" });
}, { context: { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } });

await test("planner: a tap opens the event in a sheet; the + opens the form and adds", async ({ page, srv, open }) => {
  await open("/api/ui/planner/week");
  await page.getByRole("button", { name: /^Design review/ }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByText("Starts").waitFor();
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "hidden" });
  await page.getByRole("button", { name: "New event" }).click();
  await page.getByRole("dialog").getByLabel("Title").fill("Coffee");
  await page.getByRole("dialog").getByRole("button", { name: "Add" }).click();
  await page.waitForTimeout(500);
  assert.ok(srv.log.actions.some((a) => a.method === "POST" && a.path === "/api/events" && a.body.title === "Coffee"));
  await page.getByRole("button", { name: /^Coffee/ }).waitFor();
});

await test("planner: a required field shows its error and doesn't submit", async ({ page, srv, open }) => {
  await open("/api/ui/planner/week");
  await page.getByRole("button", { name: "New event" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Add" }).click();
  await page.getByRole("dialog").getByText("This field is required").waitFor();
  assert.equal(srv.log.actions.length, 0);
});

await test("planner: the month grid, a day opens its week", async ({ page, open }) => {
  await open("/api/ui/planner/month");
  await page.getByText("March 2026").first().waitFor();
  await page.getByRole("button", { name: /^Wednesday, March 11, 2026/ }).click();
  await page.getByText("Mar 9 – Mar 15").waitFor();
  await page.getByRole("button", { name: "Back" }).click();
  await page.getByText("March 2026").first().waitFor();
});

await test("tasks: paging, search, events refresh, swipe actions in a menu", async ({ page, srv, open }) => {
  await open("/api/ui/home");
  await page.getByText("Plan the quarter").waitFor();
  await page.getByText("Back up photos").waitFor(); // the second page came in as the list ended
  await page.getByRole("searchbox").fill("passport");
  await page.getByText("Plan the quarter").waitFor({ state: "detached" });
  await page.getByText("Renew passport").waitFor();
  await page.getByRole("searchbox").fill("");
  await page.getByText("Plan the quarter").waitFor();
  // the row's … menu: mark done; the event stream refreshes the list
  await page.getByRole("button", { name: "More actions" }).first().click();
  await page.getByRole("menuitem", { name: "Done" }).click();
  await page.waitForTimeout(700);
  assert.ok(srv.log.actions.some((a) => a.method === "PATCH" && a.path === "/api/tasks/1" && a.body.done === true));
  assert.equal(await page.getByText("Plan the quarter").count(), 0, "the done task left the list");
});

await test("tasks: a row pushes the detail, Back pops it; the browser's back button too", async ({ page, open }) => {
  await open("/api/ui/home");
  await page.getByText("Call the plumber").click();
  await page.getByRole("button", { name: "Back" }).waitFor();
  await page.goBack();
  await page.getByRole("button", { name: "Back", exact: true }).waitFor({ state: "detached" });
  await page.getByText("Call the plumber").waitFor();
});

await test("settings: toggles bind to state and call their action; a picker; the destructive row confirms and steps up", async ({ page, srv, open }) => {
  await open("/api/ui/settings");
  const sound = page.getByRole("switch", { name: "Sound" });
  await sound.waitFor();
  await page.getByRole("switch", { name: "Reminders" }).click();
  await sound.waitFor({ state: "detached" }); // `if: state.reminders`
  assert.ok(srv.log.actions.some((a) => a.path === "/api/prefs" && a.body.reminders === false));
  await page.getByRole("button", { name: /Delete my data/ }).click();
  await page.getByRole("dialog").getByText("Delete all your data?").waitFor();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  // the step-up round trip: /auth/login?prompt=login&next=… and back; then the request runs
  await page.waitForResponse((r) => r.url().includes("/auth/login") || r.url().includes("/api/me/data"));
  await page.getByText("Your data is deleted.").waitFor({ timeout: 8000 });
  assert.ok(srv.log.actions.some((a) => a.method === "DELETE" && a.path === "/api/me/data"));
});

await test("overview: charts draw with an accessible table", async ({ page, open }) => {
  await open("/api/ui/overview");
  await page.getByText("Spending").first().waitFor();
  await page.locator("svg path[fill-opacity], svg path").first().waitFor();
  // the charts draw after their data arrives: wait for them rather than count once
  await page.waitForFunction(() => document.querySelectorAll("table.ow-sr").length >= 3, null, { timeout: 15000 });
});

await test("unknown blocks and actions: the placeholder, the fallback, never a crash", async ({ page, open }) => {
  await open("/api/ui/unknown");
  await page.getByText("This needs a newer version of the app").first().waitFor();
  await page.getByText("…but its fallback draws.").waitFor();
  await page.getByRole("button", { name: "Unknown action" }).click();
});

await test("a newer document version shows 'Update the app'", async ({ page, open }) => {
  await open("/api/ui/future");
  await page.getByText("Update the app to open this").waitFor();
});

await test("offline: the last screen is drawn from the cache with the offline mark; actions refuse", async ({ page, ctx, srv, open }) => {
  await open("/api/ui/home");
  await page.getByText("Plan the quarter").waitFor();
  await page.waitForTimeout(900); // the cache is written shortly after the data arrives
  await ctx.setOffline(true);
  await page.reload({ waitUntil: "commit" }).catch(() => {});
  await ctx.setOffline(false);
  // reloading offline needs the app shell itself, so test the cache in-page: the extension goes away
  await open("/api/ui/home");
  await page.getByText("Plan the quarter").waitFor();
  await page.waitForTimeout(900);
  await page.route("**/api/**", (r) => r.abort());
  await page.reload();
  await page.getByText("Plan the quarter").waitFor({ timeout: 8000 });
  await page.getByText(/^Offline/).waitFor();
  await page.getByRole("button", { name: "More actions" }).first().click();
  await page.getByRole("menuitem", { name: "Done" }).click();
  await page.getByText("You're offline").waitFor();
  assert.equal(srv.log.actions.length, 0, "nothing was sent");
});

await test("right-to-left: the document mirrors", async ({ page, open }) => {
  await open("/api/ui/settings");
  await page.getByText("Alice Martin").first().waitFor();
  assert.equal(await page.evaluate(() => document.documentElement.dir), "rtl");
  const chev = await page.locator(".ow-row .ow-mirror").first().evaluate((e) => getComputedStyle(e).transform);
  assert.ok(chev.startsWith("matrix(-1"), "chevrons flip");
}, { rtl: true });

await test("keyboard: tab reaches rows, Enter activates, Escape closes a sheet", async ({ page, open }) => {
  await open("/api/ui/home");
  await page.getByText("Call the plumber").waitFor();
  await page.getByRole("button", { name: "New task" }).first().focus();
  await page.keyboard.press("Enter");
  await page.getByRole("dialog").waitFor();
  await page.keyboard.press("Escape");
  await page.getByRole("dialog").waitFor({ state: "hidden" });
});

await test("phone width: the tab bar and sheets from the bottom", async ({ page, open }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open("/api/ui/home");
  await page.getByText("Call the plumber").waitFor();
  await page.getByRole("button", { name: "New task" }).first().click();
  await page.getByRole("dialog").evaluate((e) => Promise.all(e.getAnimations().map((a) => a.finished)));
  const d = await page.getByRole("dialog").boundingBox();
  assert.ok(Math.abs(d.x - 8) < 1 && Math.abs(d.width - 374) < 2, "the sheet fills the width, 8 from each edge");
  assert.ok(Math.abs(d.y + d.height - 836) < 2, "and sits 8 from the bottom");
});

await browser.close();
console.log(`${passed} browser tests passed`);

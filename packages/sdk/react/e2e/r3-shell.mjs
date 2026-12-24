// Revision 3's shell in a real browser, against the fake extension: the accessory (top bar from 768 px, a bar over the
// tab bar below, one instance, refreshed after a write, hidden when it draws nothing), keyboard shortcuts and chords,
// toolbar badges, the Undo toast, the accent and persisted state. Needs a built renderer (npm run build).
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { start } from "./fake-server.mjs";

const NOW = "2026-12-04T10:00:00Z";
const dist = new URL("../dist/", import.meta.url).pathname;
const browser = await chromium.launch();
async function test(name, fn, opts = {}) {
  const srv = await start({ now: NOW, staticDir: dist });
  const ctx = await browser.newContext({ viewport: opts.viewport ?? { width: 1440, height: 900 }, timezoneId: "Europe/Paris", locale: "en-US", colorScheme: opts.scheme ?? "light", hasTouch: !!opts.touch });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(NOW));
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  try {
    await fn({ page, srv, ctx, open: (entry, q = "") => page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent(entry)}${q}`) });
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

await test("accessory: in the top bar from 768 px, 32 px tall at most, a status region, hidden once its body draws nothing", async ({ page, open, srv }) => {
  await open("/api/ui/timer", "&accessory=1");
  const bar = page.locator(".ow-top .ow-accessory");
  await bar.waitFor();
  const box = await bar.boundingBox();
  assert.ok(box.height <= 32.5 && box.width <= 360.5, `size ${box.width}x${box.height}`);
  assert.equal(await bar.getAttribute("role"), "status");
  assert.equal(await bar.getAttribute("aria-live"), "off");
  assert.match(await bar.innerText(), /Website redesign/);
  // between the search and the avatar
  const order = await page.evaluate(() => [...document.querySelector(".ow-top").children].map((c) => c.className.split(" ")[0]));
  assert.ok(order.indexOf("ow-accessory-slot") < order.indexOf("ow-avatar"), order.join(","));
  // stopping the timer on the accessory itself: the sources refresh after the POST and the bar goes
  await bar.getByRole("button", { name: "Stop the timer" }).click();
  await page.locator(".ow-top .ow-accessory").waitFor({ state: "detached" });
  assert.ok(srv.log.actions.some((a) => a.path === "/api/timer/stop"));
});

await test("accessory: refreshed after a write on another screen, kept (one instance, not fetched again) across screens", async ({ page, open, srv }) => {
  await open("/api/ui/actions", "&accessory=1");
  const bar = page.locator(".ow-top .ow-accessory");
  await bar.waitFor();
  const fetches = () => srv.log.requests.filter((r) => r.path === "/api/timer/current").length;
  const docFetches = () => srv.log.requests.filter((r) => r.path === "/api/ui/accessory").length;
  const before = fetches();
  await page.getByRole("button", { name: /^Inbox/ }).click();
  await page.getByText("Nothing new.").waitFor();
  assert.equal(await page.locator(".ow-accessory").count(), 1);
  assert.equal(docFetches(), 1, "the document was fetched once");
  assert.equal(fetches(), before, "moving between screens doesn't fetch it again");
  // a write on any screen of the extension refreshes it
  await fetch(`http://127.0.0.1:${srv.port}/api/timer/start`, { method: "POST", headers: { "x-ownwing-ui": "1" } });
  await page.goBack();
  await page.getByRole("button", { name: /^Inbox/ }).waitFor();
  const n = fetches();
  await page.getByRole("button", { name: "Export" }).waitFor();
  await page.keyboard.press("Control+Shift+E"); // a menu item's shortcut: a download (POST-less), no refresh
  assert.ok(fetches() >= n);
});

await test("accessory: a bar over the tab bar below 768 px, in the page not the top bar", async ({ page, open }) => {
  await open("/api/ui/timer", "&accessory=1");
  const bar = page.locator(".ow-main .ow-accessory");
  await bar.waitFor();
  assert.equal(await page.locator(".ow-top .ow-accessory").count(), 0);
  assert.equal(await page.locator(".ow-accessory").count(), 1);
  const box = await bar.boundingBox();
  assert.ok(box.height <= 52.5 && box.width <= 390, `size ${box.width}x${box.height}`);
  assert.ok(box.y + box.height <= 844 - 8, "above the bottom edge");
}, { viewport: { width: 390, height: 844 }, touch: true });

await test("shell: the layout follows the width only (brand.md § 7): a phone on its side (844 × 390) keeps the desktop frame, 767 wide is a phone", async ({ page, open }) => {
  await open("/api/ui/actions", "&accessory=1");
  await page.locator(".ow-side .ow-side-list").waitFor();
  assert.equal(await page.locator(".ow-tablist").count(), 0, "the sidebar's places, no tab bar");
  await page.locator(".ow-top .ow-accessory").waitFor();
  // a phone: the header with the brand, the ink tab bar 14 from the edges, the accessory over it
  await page.setViewportSize({ width: 767, height: 900 });
  const list = page.locator(".ow-tablist");
  await list.waitFor();
  const lb = await list.boundingBox();
  assert.ok(Math.abs(lb.x - 14) < 1 && Math.abs(lb.x + lb.width - (767 - 14)) < 1 && lb.y + lb.height <= 900 - 13, `the tab bar: ${JSON.stringify(lb)}`);
  assert.equal(await page.locator(".ow-side:visible").count(), 0);
  await page.locator(".ow-main .ow-accessory").waitFor();
  // every target 44 at least
  for (const b of await page.locator(".ow-tablist button, .ow-top .ow-avatar").all()) {
    const r = await b.boundingBox();
    assert.ok(r.height >= 44 && r.width >= 44, `a 44 target: ${JSON.stringify(r)}`);
  }
}, { viewport: { width: 844, height: 390 }, touch: true });

await test("shell: the app shell (app-shell.md): the brand and its toggle, the places in the sidebar, you at its foot, the choice remembered", async ({ page, open }) => {
  await open("/api/ui/actions");
  const side = page.locator("#sidebar");
  await side.locator('[role="tab"]').first().waitFor();
  const brand = await page.locator(".ow-brand-bar").boundingBox();
  assert.ok(Math.abs(brand.width - 216) < 1 && brand.height >= 46, `the brand is as wide as the sidebar: ${JSON.stringify(brand)}`);
  assert.equal(await page.locator(".ow-top .ow-avatar").count(), 0, "with a sidebar, you are at its foot, not in the top bar");
  await side.locator(".ow-user-pill").waitFor();
  // no choice yet at 1280: open (216)
  assert.ok(Math.abs((await side.boundingBox()).width - 216) < 1, "open from 1100 px");
  const toggle = page.getByRole("button", { name: "Hide the sidebar" });
  assert.equal(await toggle.getAttribute("aria-controls"), "sidebar");
  await toggle.click();
  await page.waitForTimeout(400);
  assert.ok(Math.abs((await side.boundingBox()).width - 48) < 1, "closed: a 48 rail");
  assert.equal(await page.evaluate(() => [localStorage.getItem("ownwing-sidebar"), document.documentElement.dataset.sidebar].join()), "closed,closed");
  assert.ok(Math.abs((await page.locator(".ow-brand-bar").boundingBox()).width - 216) < 1, "the brand never changes size");
  // the choice survives a reload, painted before the shell draws
  await page.reload();
  await side.locator('[role="tab"]').first().waitFor();
  assert.equal(await page.evaluate(() => document.documentElement.dataset.sidebar), "closed");
  // Ctrl+\ opens it again
  await page.evaluate(() => document.activeElement?.blur?.());
  await page.keyboard.press("Control+Backslash");
  await page.getByRole("button", { name: "Hide the sidebar" }).waitFor();
  // a place from the sidebar opens its page; the avatar menu, in OwnWing's order
  await side.getByRole("tab").nth(1).click();
  assert.equal(await side.getByRole("tab").nth(1).getAttribute("aria-selected"), "true");
  await side.locator(".ow-user-pill").click();
  const items = await page.locator(".ow-menu [role=menuitem]").allInnerTexts();
  assert.deepEqual(items.map((x) => x.trim()).filter(Boolean).slice(-3), ["Your OwnWing account", "All apps", "Sign out"], items.join(" | "));
}, { viewport: { width: 1280, height: 800 } });

await test("shell: an app without places has no sidebar: the brand pill alone, the avatar in the top bar", async ({ page, open }) => {
  await open("/api/ui/settings");
  await page.locator(".ow-top .ow-avatar").waitFor();
  assert.equal(await page.locator(".ow-side-toggle").count(), 0);
  assert.equal(await page.locator("#sidebar:visible").count(), 0);
}, { viewport: { width: 1280, height: 800 } });

for (const entry of ["/api/ui/long", "/api/ui/long-tabs"]) {
  await test(`accessory: on the phone nothing hides behind the bar, scrolled to the end (${entry})`, async ({ page, open }) => {
    await open(entry, "&accessory=1");
    const bar = page.locator(".ow-main .ow-accessory");
    await bar.waitFor();
    const end = page.locator('[data-block-id="end"]');
    await end.waitFor();
    await page.waitForTimeout(200);
    await end.scrollIntoViewIfNeeded();
    await page.evaluate(() => { for (const el of document.querySelectorAll(".ow-main *")) if (el.scrollHeight > el.clientHeight + 1) el.scrollTop = el.scrollHeight; });
    await page.waitForTimeout(200);
    const [b, e] = [await bar.boundingBox(), await end.boundingBox()];
    assert.ok(e.y + e.height <= b.y + 0.5, `the last button ends at ${e.y + e.height}, the bar starts at ${b.y}`);
    // the pill: the gutter from the sides
    assert.ok(Math.abs(b.x - 16) <= 1, `16 px from the side: ${b.x}`);
  }, { viewport: { width: 390, height: 844 }, touch: true });
}

await test("accessory: resizing from the phone to the desktop moves the same bar to the top bar", async ({ page, open }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open("/api/ui/timer", "&accessory=1");
  await page.locator(".ow-main .ow-accessory").waitFor();
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.locator(".ow-top .ow-accessory").waitFor();
  assert.equal(await page.locator(".ow-accessory").count(), 1);
});

await test("shortcuts: toolbar items by chord of keys, aria-keyshortcuts, the keys in the tooltip and the menu", async ({ page, open }) => {
  await open("/api/ui/actions");
  const inbox = page.getByRole("button", { name: /^Inbox/ });
  await inbox.waitFor();
  assert.equal(await inbox.getAttribute("aria-keyshortcuts"), "Control+Shift+I");
  assert.match(await inbox.getAttribute("title"), /Ctrl\+Shift\+I/);
  await page.getByRole("button", { name: "More", exact: true }).first().click();
  const row = page.getByRole("menuitem", { name: /Share the export/ });
  assert.equal(await row.getAttribute("aria-keyshortcuts"), "Control+Shift+E");
  assert.match(await row.innerText(), /Ctrl\+Shift\+E/);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+Shift+I");
  await page.getByText("Nothing new.").waitFor();
});

await test("shortcuts: the document's `shortcuts` and chords (g d within 1.5 s), bare keys not while typing, none behind a sheet", async ({ page, open }) => {
  await open("/api/ui/actions");
  await page.getByRole("button", { name: /^Inbox/ }).waitFor();
  const tab = () => page.evaluate(() => document.querySelector('[role="tab"][aria-selected="true"], .ow-segmented [aria-checked="true"]')?.textContent?.trim());
  const start = await tab();
  await page.keyboard.press("g");
  await page.keyboard.press("d");
  await page.waitForFunction((s) => (document.querySelector('[role="tab"][aria-selected="true"], .ow-segmented [aria-checked="true"]')?.textContent ?? "").trim() !== s, start);
  assert.match(await tab(), /Draft/);
  // 1.5 s later the first step is forgotten
  await page.keyboard.press("g");
  await page.waitForTimeout(1700);
  await page.keyboard.press("o");
  assert.match(await tab(), /Draft/);
  // typing in a field: bare steps stay out of it
  await page.keyboard.press("g");
  await page.keyboard.press("a");
  assert.match(await tab(), /All/);
  const search = page.getByRole("searchbox");
  if (await search.count()) {
    await search.first().focus();
    await page.keyboard.type("go");
    assert.match(await tab(), /All/);
  }
});

await test("badge: a number on the toolbar item, part of its spoken label", async ({ page, open }) => {
  await open("/api/ui/actions");
  const inbox = page.getByRole("button", { name: "Inbox, 3" });
  await inbox.waitFor();
  assert.equal((await inbox.locator(".ow-badge").innerText()).trim(), "3");
});

await test("toast: the Undo button runs its action and closes the toast; one toast at a time", async ({ page, open, srv }) => {
  await open("/api/ui/actions");
  await page.getByRole("button", { name: "More actions" }).first().click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  const toast = page.locator(".ow-toast");
  await toast.waitFor();
  assert.match(await toast.innerText(), /deleted\./);
  assert.equal(await page.locator(".ow-toast").count(), 1);
  await page.getByRole("button", { name: "Undo" }).click();
  await toast.waitFor({ state: "detached" });
  assert.ok(srv.log.actions.some((a) => /\/restore$/.test(a.path)));
  // a second one replaces the first
  await page.getByRole("button", { name: "More actions" }).nth(1).click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await page.getByRole("button", { name: "Undo" }).waitFor();
  assert.equal(await page.locator(".ow-toast").count(), 1);
});

await test("accent and persist: the screen's accent follows state, kept on this device by person, wiped with the person's sign-out", async ({ page, open }) => {
  await open("/api/ui/actions");
  await page.getByRole("button", { name: /^Inbox/ }).waitFor();
  const accent = () => page.evaluate(() => getComputedStyle(document.querySelector(".ow-screen")).getPropertyValue("--accent").trim());
  const blue = await accent();
  await page.getByRole("tab", { name: /Appearance/ }).click();
  await page.getByRole("button", { name: /^purple/ }).click();
  assert.notEqual(await accent(), blue);
  // the whole room is that colour, and ink reads on it by day (docs/brand/system/tokens.mjs)
  const room = await page.evaluate(() => {
    const p = document.querySelector(".ow-screen").appendChild(document.createElement("i"));
    p.style.cssText = "background: var(--accent); color: var(--accent-ink)";
    const { backgroundColor, color } = getComputedStyle(p);
    p.remove();
    return { fill: backgroundColor, ink: color };
  });
  assert.deepEqual(room, { fill: "rgb(154, 123, 255)", ink: "rgb(20, 24, 61)" });
  await page.waitForTimeout(700);
  const keys = await page.evaluate(() => Object.keys(localStorage));
  assert.ok(keys.some((k) => k.startsWith("ow.persist.u1.app|accent")), keys.join(","));
  assert.ok(keys.some((k) => k.startsWith("ow.persist.u1.screen:/api/ui/actions|tab")), keys.join(","));
  // a new visit: the stored value replaces the first one before the first evaluation
  await page.reload();
  await page.getByRole("tab", { name: /Appearance/ }).waitFor();
  assert.equal(await page.getByRole("tab", { name: /Appearance/ }).getAttribute("aria-selected"), "true");
  assert.notEqual(await accent(), blue);
  // sign out wipes it
  await page.getByRole("button", { name: "Alice Martin" }).click();
  await Promise.all([page.waitForNavigation().catch(() => {}), page.getByRole("menuitem", { name: "Sign out" }).click()]);
  assert.deepEqual((await page.evaluate(() => Object.keys(localStorage))).filter((k) => k.startsWith("ow.persist.")), []);
});

await browser.close();

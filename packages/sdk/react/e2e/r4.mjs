// Revision 4 in a real browser, against the fake extension: ambient screens (full viewport over the shell, true black in
// dark, the orientation branches, the ring, the wake lock, Close after a mouse move, Escape, dimming that swallows the
// waking key, shortcuts), env.notifications and `allowNotifications`, the live activity (the tab's title, a write and an
// event fetching it again, an alert as a toast in front and as a service-worker notification when hidden).
// Needs a built renderer (npm run build). `node e2e/r4.mjs <dir>` also writes the ambient screenshots there.
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { start } from "./fake-server.mjs";

const NOW = "2026-12-06T10:00:00Z";
const dist = new URL("../dist/", import.meta.url).pathname;
const shots = process.argv[2] ?? null;
const browser = await chromium.launch();

// the page's own hooks: the wake lock and notifications are recorded, and the page can be told it is hidden. Headless
// Chromium denies notifications whatever the context grants, so with `perm` the Notifications API is a stand-in that
// starts at that permission and records whether it was asked from a tap (transient activation).
const HOOKS = ({ perm }) => {
  window.__wake = 0;
  window.__shown = [];
  window.__hidden = false;
  Object.defineProperty(Document.prototype, "visibilityState", { get: () => (window.__hidden ? "hidden" : "visible"), configurable: true });
  const sentinel = () => ({ released: false, release() { this.released = true; return Promise.resolve(); } });
  Object.defineProperty(navigator, "wakeLock", { value: { request: () => (window.__wake++, Promise.resolve(sentinel())) }, configurable: true });
  if (window.ServiceWorkerRegistration) ServiceWorkerRegistration.prototype.showNotification = function (title, o) { window.__shown.push({ title, ...o, scope: this.scope }); return Promise.resolve(); };
  if (perm) {
    window.__asked = [];
    class N {
      static permission = perm;
      static requestPermission() {
        window.__asked.push({ activation: navigator.userActivation.isActive });
        N.permission = "granted";
        return Promise.resolve(N.permission);
      }
      constructor(title, o) { window.__shown.push({ plain: true, title, ...o }); }
      close() {}
    }
    Object.defineProperty(window, "Notification", { value: N, configurable: true, writable: true });
  }
};

async function test(name, fn, opts = {}) {
  const srv = await start({ now: NOW, staticDir: dist });
  const ctx = await browser.newContext({ viewport: opts.viewport ?? { width: 1440, height: 900 }, timezoneId: "Europe/Paris", locale: "en-US", colorScheme: opts.scheme ?? "light", hasTouch: !!opts.touch });
  const page = await ctx.newPage();
  await page.addInitScript(HOOKS, { perm: opts.perm ?? null });
  if (opts.install) await page.clock.install({ time: new Date(NOW) });
  else await page.clock.setFixedTime(new Date(NOW));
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

const bg = (page) => page.locator(".ow-ambient").evaluate((el) => getComputedStyle(el).backgroundColor);

for (const scheme of ["light", "dark"]) {
  await test(`ambient (${scheme}): navigate fullScreen fills the viewport with no chrome, the ring counts, Close after a mouse move, Escape closes`, async ({ page, open }) => {
    await open("/api/ui/focus");
    await page.getByRole("button", { name: "Open the clock" }).click();
    const amb = page.locator(".ow-ambient");
    await amb.waitFor();
    const box = await amb.boundingBox();
    assert.deepEqual([box.x, box.y, box.width, box.height], [0, 0, 1440, 900]);
    assert.equal(await page.locator(".ow-fullscreen .ow-nav").count(), 0, "no navigation bar");
    assert.equal(await page.locator(".ow-fullscreen .ow-search").count(), 0);
    // dark by default, true black, whatever the app's appearance (README § 2.3)
    assert.equal(await bg(page), "rgb(0, 0, 0)", "true black");
    assert.equal(await page.locator(".ow-timer-digits").first().evaluate((e) => getComputedStyle(e).color), "rgb(243, 245, 255)", "its words in the night's ink, whatever the page's");
    assert.equal(await amb.getAttribute("data-scheme"), "dark");
    // 1440 × 900 is landscape: the landscape branch, its ring full at the start of the round
    await page.locator('[data-block-id="clockLandscape"]').waitFor();
    assert.match(await page.locator('[data-block-id="clockLandscape"]').innerText(), /25:00/);
    assert.equal(await page.locator(".ow-timer-ring").getAttribute("data-fraction"), "1.0000");
    assert.equal(await page.locator(".ow-timer-arc").count(), 1);
    // the title is kept for screen readers; the wake lock was taken
    assert.equal(await page.locator(".ow-ambient h1.ow-sr").innerText(), "Focus clock");
    assert.ok((await page.evaluate(() => window.__wake)) >= 1, "wake lock");
    // Close shows after a mouse move, then goes
    const close = page.locator(".ow-ambient").getByRole("button", { name: "Close" });
    assert.equal(await page.locator(".ow-ambient[data-chrome]").count(), 0);
    await page.mouse.move(700, 400);
    await page.mouse.move(720, 420);
    await page.locator(".ow-ambient[data-chrome]").waitFor();
    const cb = await close.boundingBox();
    assert.ok(cb.x > 1300 && cb.y < 80, `Close at the top trailing corner: ${cb.x},${cb.y}`);
    // the sun beside Close switches this full screen to light: nothing else changes, and it stays light next time
    const page0 = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
    await page.locator(".ow-ambient").getByRole("button", { name: "Light" }).click();
    assert.equal(await amb.getAttribute("data-scheme"), "light");
    assert.notEqual(await bg(page), "rgb(0, 0, 0)");
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), page0, "the app's own appearance is untouched");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme ?? null), null, "no theme forced on the page");
    await page.locator(".ow-ambient:not([data-chrome])").waitFor({ timeout: 4500 });
    // Escape closes it
    await page.keyboard.press("Escape");
    await page.locator(".ow-ambient").waitFor({ state: "detached" });
    await page.getByRole("button", { name: "Open the clock" }).click();
    assert.equal(await page.locator(".ow-ambient").getAttribute("data-scheme"), "light", "remembered on this device");
    await page.mouse.move(700, 400);
    await page.mouse.move(720, 420);
    await page.locator(".ow-ambient").getByRole("button", { name: "Dark" }).click();
    assert.equal(await bg(page), "rgb(0, 0, 0)");
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Open the clock" }).waitFor();
  }, { scheme });
}

await test("ambient: Close closes it; the browser's full screen only from its button", async ({ page, open }) => {
  await open("/api/ui/focus");
  await page.getByRole("button", { name: "Open the clock" }).click();
  await page.locator(".ow-ambient").waitFor();
  assert.equal(await page.evaluate(() => !!document.fullscreenElement), false, "never automatic");
  await page.mouse.move(600, 300);
  await page.mouse.move(610, 310);
  await page.locator(".ow-ambient").getByRole("button", { name: "Close" }).click();
  await page.locator(".ow-ambient").waitFor({ state: "detached" });
});

for (const [label, viewport, id, other] of [["landscape 844×390", { width: 844, height: 390 }, "clockLandscape", "clockPortrait"], ["portrait 390×844", { width: 390, height: 844 }, "clockPortrait", "clockLandscape"]]) {
  await test(`ambient as the first screen, ${label}: the shell's frame is hidden, env.orientation picks the branch, the digits fit`, async ({ page, open }) => {
    await open("/api/ui/ambient");
    await page.locator(`[data-block-id="${id}"]`).waitFor();
    assert.equal(await page.locator(`[data-block-id="${other}"]`).count(), 0);
    const box = await page.locator(".ow-ambient").boundingBox();
    assert.deepEqual([box.width, box.height], [viewport.width, viewport.height]);
    // nothing of the shell shows: the top-left corner is the ambient's
    assert.ok(await page.evaluate(() => !!document.elementFromPoint(4, 4)?.closest(".ow-ambient")));
    // no Close on the first screen (nothing to go back to)
    assert.equal(await page.locator(".ow-ambient").getByRole("button", { name: "Close" }).count(), 0);
    // the ring is square and inside the viewport; the digits stay inside the ring
    const t = await page.locator(`[data-block-id="${id}"]`).boundingBox();
    assert.ok(Math.abs(t.width - t.height) < 1.5, `square: ${t.width}x${t.height}`);
    assert.ok(t.x >= 0 && t.y >= 0 && t.x + t.width <= viewport.width + 1 && t.y + t.height <= viewport.height + 1, JSON.stringify(t));
    const d = await page.locator(`[data-block-id="${id}"] .ow-timer-digits`).boundingBox();
    assert.ok(d.width < t.width - 20, `digits ${d.width} in ring ${t.width}`);
  }, { viewport, scheme: "dark" });
}

await test("ambient: dims after `dim` seconds; the waking key and click reach no block; shortcuts still run", async ({ page, open }) => {
  await open("/api/ui/ambient-keys");
  const count = page.locator('[data-block-id="count"]');
  await count.waitFor();
  await page.keyboard.press("n");
  await page.waitForFunction(() => document.querySelector('[data-block-id="count"]')?.textContent === "Count 1");
  await page.clock.fastForward(11000);
  await page.locator(".ow-ambient[data-dimmed]").waitFor();
  assert.equal(await page.locator(".ow-ambient-body").evaluate((el) => el.style.opacity), "0.35");
  await page.keyboard.press("n"); // only wakes
  await page.locator(".ow-ambient:not([data-dimmed])").waitFor();
  assert.equal(await count.innerText(), "Count 1");
  await page.keyboard.press("n");
  await page.waitForFunction(() => document.querySelector('[data-block-id="count"]')?.textContent === "Count 2");
  await page.clock.fastForward(11000);
  await page.locator(".ow-ambient[data-dimmed]").waitFor();
  await page.getByRole("button", { name: "Add" }).click(); // only wakes
  await page.locator(".ow-ambient:not([data-dimmed])").waitFor();
  assert.equal(await count.innerText(), "Count 2");
  await page.getByRole("button", { name: "Add" }).click();
  await page.waitForFunction(() => document.querySelector('[data-block-id="count"]')?.textContent === "Count 3");
}, { install: true });

await test("env: height and orientation from the screen's body, notifications; allowNotifications asks from the tap", async ({ page, open }) => {
  await open("/api/ui/focus");
  await page.getByText(/^Orientation: landscape \d+x\d+$/).waitFor();
  const [w, h] = (await page.locator('[data-block-id="size"]').innerText()).match(/(\d+)x(\d+)/).slice(1).map(Number);
  const body = await page.locator(".ow-body").boundingBox();
  assert.ok(Math.abs(w - body.width) <= 1 && Math.abs(h - body.height) <= 1, `env ${w}x${h} vs body ${body.width}x${body.height}`);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByText(/^Orientation: portrait \d+x\d+$/).waitFor();
  await page.getByText("Notifications: default").waitFor();
  await page.getByRole("button", { name: "Allow notifications" }).click();
  await page.getByText("Notifications: granted").waitFor();
  await page.getByText("Asked: true").waitFor();
  assert.deepEqual(await page.evaluate(() => window.__asked), [{ activation: true }], "asked once, from the tap");
  // already decided: not asked again
  await page.getByRole("button", { name: "Allow notifications" }).click();
  await page.waitForTimeout(200);
  assert.equal(await page.evaluate(() => window.__asked.length), 1);
}, { perm: "default" });

await test("live: the tab's title shows the counter, Paused after a write, the screen's title once the activity ends (an event)", async ({ page, open, srv }) => {
  await open("/api/ui/focus", "&live=1");
  await page.waitForFunction(() => document.title === "25:00 · Focus");
  await page.getByRole("button", { name: "Pause" }).click();
  await page.waitForFunction(() => document.title === "Paused · Focus");
  // the activity ends on the server; the event on the screen's stream makes the page fetch it again
  await page.evaluate(() => fetch("/api/live/skip", { method: "POST", headers: { "X-OwnWing-UI": "1" } }));
  await page.waitForFunction(() => document.title === "Pomodoro");
  assert.ok(srv.log.requests.filter((r) => r.path === "/api/ui/live").length >= 3);
});

await test("live: an alert while the page is in front is a toast with the first control", async ({ page, open, srv }) => {
  await fetch(`http://127.0.0.1:${srv.port}/api/live/config`, { method: "POST", headers: { "X-OwnWing-UI": "1", "Content-Type": "application/json" }, body: JSON.stringify({ alertIn: 1500 }) });
  await open("/api/ui/focus", "&live=1");
  const toast = page.locator(".ow-toast", { hasText: "Focus done — Time for a short break." });
  await toast.waitFor({ timeout: 5000 });
  await toast.getByRole("button", { name: "Pause" }).click();
  await page.waitForFunction(() => document.title === "Paused · Focus");
  assert.ok(srv.log.actions.some((a) => a.path === "/api/live/pause"));
});

await test("live: the alert's toast shows, and its button works, over a full-screen ambient screen", async ({ page, open, srv }) => {
  await fetch(`http://127.0.0.1:${srv.port}/api/live/config`, { method: "POST", headers: { "X-OwnWing-UI": "1", "Content-Type": "application/json" }, body: JSON.stringify({ alertIn: 2500 }) });
  await open("/api/ui/focus", "&live=1");
  await page.getByRole("button", { name: "Open the clock" }).click();
  await page.locator(".ow-ambient").waitFor();
  const toast = page.locator(".ow-toast", { hasText: "Focus done" });
  await toast.waitFor({ timeout: 6000 });
  // in front of the presentation: what is drawn at the toast's centre is the toast
  const b = await toast.boundingBox();
  assert.ok(await page.evaluate(([x, y]) => !!document.elementFromPoint(x, y)?.closest(".ow-toast"), [b.x + b.width / 2, b.y + b.height / 2]), "the toast is in front");
  await toast.getByRole("button", { name: "Pause" }).click();
  await page.waitForFunction(() => document.title === "Paused · Focus");
  // the ambient screen closed, the toasts are back in the shell
  await page.keyboard.press("Escape");
  await page.locator(".ow-ambient").waitFor({ state: "detached" });
  assert.equal(await page.locator(".ow-shell > .ow-toasts").count(), 1);
});

await test("live: an alert while the page is hidden is a notification through the service worker, with the controls", async ({ page, open, srv }) => {
  await fetch(`http://127.0.0.1:${srv.port}/api/live/config`, { method: "POST", headers: { "X-OwnWing-UI": "1", "Content-Type": "application/json" }, body: JSON.stringify({ alertIn: 2500 }) });
  await open("/api/ui/focus", "&live=1");
  await page.waitForFunction(() => document.title === "25:00 · Focus");
  await page.evaluate(() => (window.__hidden = true));
  await page.waitForFunction(() => window.__shown.length > 0, null, { timeout: 8000 });
  const n = await page.evaluate(() => window.__shown[0]);
  assert.equal(n.title, "Focus done");
  assert.equal(n.body, "Time for a short break.");
  assert.equal(n.tag, "live-end-1");
  assert.equal(n.silent, false);
  assert.deepEqual(n.actions, [{ action: "pause", title: "Pause" }, { action: "skip", title: "Skip" }]);
  assert.equal(n.data.open, "/api/ui/ambient");
  assert.ok(n.scope.endsWith("/__ow/"), n.scope);
  assert.equal(await page.locator(".ow-toast").count(), 0);
  const reg = await page.evaluate(async () => (await navigator.serviceWorker.getRegistration("/__ow/"))?.active?.scriptURL ?? null);
  assert.match(reg, /\/__ow\/sw\.js$/);
}, { perm: "granted" });

await test("live: without permission no notification is shown", async ({ page, open, srv }) => {
  await fetch(`http://127.0.0.1:${srv.port}/api/live/config`, { method: "POST", headers: { "X-OwnWing-UI": "1", "Content-Type": "application/json" }, body: JSON.stringify({ alertIn: 1200 }) });
  await open("/api/ui/focus", "&live=1");
  await page.waitForFunction(() => document.title === "25:00 · Focus");
  await page.evaluate(() => (window.__hidden = true));
  await page.waitForTimeout(2200);
  assert.equal(await page.evaluate(() => window.__shown.length), 0);
}, { perm: "denied" });

// ---- screenshots ----------------------------------------------------------------------------------
if (shots) {
  mkdirSync(shots, { recursive: true });
  const srv = await start({ now: NOW, staticDir: dist });
  for (const [name, viewport, scheme] of [
    ["ambient-light", { width: 1440, height: 900 }, "light"],
    ["ambient-dark", { width: 1440, height: 900 }, "dark"],
    ["ambient-portrait", { width: 390, height: 844 }, "dark"],
    ["ambient-landscape", { width: 844, height: 390 }, "dark"],
    ["ambient-portrait-light", { width: 390, height: 844 }, "light"],
    ["ambient-landscape-light", { width: 844, height: 390 }, "light"],
  ]) {
    const ctx = await browser.newContext({ viewport, deviceScaleFactor: 2, timezoneId: "Europe/Paris", locale: "en-US", colorScheme: scheme });
    const page = await ctx.newPage();
    await page.addInitScript(HOOKS, { perm: null });
    // a minute in: the ring has moved, the burn-in shift is at its first step
    await page.clock.setFixedTime(new Date(Date.parse(NOW) + 6 * 60000 + 25000));
    await page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent("/api/ui/ambient")}`);
    await page.locator(".ow-timer-ring").waitFor();
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${shots}/${name}.png` });
    await ctx.close();
    console.log("shot", `${shots}/${name}.png`);
  }
  srv.close();
}

await browser.close();

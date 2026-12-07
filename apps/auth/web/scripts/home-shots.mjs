// Home drawn on the contract's fixtures, no OwnWing needed: the built page (`npm run build`)
// served from dist/, every /api/* answered from packages/contracts/auth/ (search.json, hub.json) and a
// made-up person (the phones' screenshots draw the same data: Alice, Monday 2026-12-07 9:00 UTC, the
// six apps and Pomodoro). Screenshots at 375, 768 and 1280 px, light and dark, then the search's results,
// and the arriving entrance frozen at 0, 200, 400, 700, 1000 and 1500 ms (web-entrance-<ms>.png).
// Home's bell carries the unread count of packages/contracts/notifications/list.json; the inbox
// (web-<width>-<scheme>-notifications.png, its times moved to that morning and the day before, the
// banner shown) and Settings › Notifications (…-notification-settings.png, settings.json) too.
// Fails on console errors.
//   node scripts/home-shots.mjs <out-dir>
import { chromium } from "@playwright/test";
import { createServer } from "node:http";
import { mkdirSync, readFileSync, existsSync } from "node:fs";
import { extname, join } from "node:path";

const out = process.argv[2];
if (!out) throw new Error("usage: node scripts/home-shots.mjs <out-dir>");
mkdirSync(out, { recursive: true });
const dist = new URL("../dist/", import.meta.url).pathname;
const contracts = new URL("../../../../packages/contracts/auth/", import.meta.url).pathname;
// Pomodoro's own icon, as OwnWing serves it at /icons/ext/pomodoro.svg
const pomodoroIcon = readFileSync(new URL("../../../../extensions/pomodoro/icon.svg", import.meta.url).pathname, "utf8");
if (!existsSync(join(dist, "index.html"))) throw new Error("build the page first: npm run build");
const fixture = (name) => JSON.parse(readFileSync(join(contracts, name), "utf8"));
const notes = (name) => JSON.parse(readFileSync(new URL(`../../../../packages/contracts/notifications/${name}`, import.meta.url).pathname, "utf8"));
// the list's times, moved to the screenshots' morning (Monday 9:00 UTC): three this morning, OwnWing's the day before
const NOW = Date.UTC(2026, 11, 7, 9, 0);
const AGO = [12, 48, 130, 27 * 60].map((m) => NOW - m * 60_000);
const notifications = () => {
  const list = notes("list.json");
  list.data.items.forEach((n, i) => (n.time = AGO[i] ?? AGO.at(-1)));
  return list;
};

const app = (id, name, color, core = true) => ({ id, name, url: `https://${id}.example.com`, core, detail: "", color });
const me = {
  ok: true,
  data: {
    signedIn: true, authTime: 1792940000, amr: "passkey", hasPasskeys: true, admin: true, theme: "system", locale: "en", mfa: false,
    user: { sub: "owner", username: "alice", name: "Alice Martin", kind: "admin" },
    // the same apps, in the same order, as the iPhone's and Android's screenshots
    apps: [app("photos", "Photos", "#F4CE23"), app("files", "Files", "#5B6CFF"), app("notes", "Notes", "#BF4E0A"), app("calendar", "Calendar", "#C8282E"), app("reminders", "Reminders", "#008474"), app("contacts", "Contacts", "#5B6983"), app("pomodoro", "Pomodoro", "#EE5596", false)],
    sites: [],
  },
};

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".png": "image/png", ".json": "application/json" };
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  let file = join(dist, path);
  if (!file.startsWith(dist) || !existsSync(file) || path.endsWith("/")) file = join(dist, "index.html");
  res.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
  res.end(readFileSync(file));
}).listen(0, "127.0.0.1");
await new Promise((r) => server.once("listening", r));
const base = `http://127.0.0.1:${server.address().port}`;

const answer = (route) => {
  const url = new URL(route.request().url());
  const json = (body) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(body) });
  if (url.pathname === "/api/me") return json(me);
  if (url.pathname === "/api/hub") return json(fixture("hub.json"));
  if (url.pathname === "/api/notifications") {
    const list = notifications();
    // the badge's question (`limit=0`) and the poller's (`since`) get the counts only
    if (url.searchParams.get("limit") === "0" || url.searchParams.has("since") || url.searchParams.has("before")) list.data = { ...list.data, items: [], next: null };
    return json(list);
  }
  if (url.pathname === "/api/notifications/settings") return json(notes("settings.json"));
  if (url.pathname === "/api/search") {
    // no pictures: like the phones' screenshots, each hit shows its app's mark
    const answer = fixture("search.json");
    for (const g of answer.data.groups) for (const it of g.items) delete it.thumb;
    return json(answer);
  }
  return route.fulfill({ status: 404, contentType: "application/json", body: JSON.stringify({ ok: false, error: "not here" }) });
};

const browser = await chromium.launch();
const problems = [];
for (const scheme of ["light", "dark"]) {
  for (const width of [375, 768, 1280]) {
    const mobile = width < 768;
    const ctx = await browser.newContext({ viewport: { width, height: mobile ? 1320 : 1440 }, colorScheme: scheme, isMobile: mobile, hasTouch: mobile, deviceScaleFactor: 2, locale: "en-US", timezoneId: "UTC" });
    // 9:00 on a weekday morning, so the greeting and the date never change between runs
    await ctx.addInitScript(() => {
      const fixed = new Date("2026-12-07T09:00:00").getTime();
      const Real = Date;
      globalThis.Date = class extends Real {
        constructor(...a) { super(...(a.length ? a : [fixed])); }
        static now() { return fixed; }
      };
      // a browser that hasn't been asked yet, so the inbox shows its banner
      if ("Notification" in globalThis) Object.defineProperty(Notification, "permission", { get: () => "default" });
    });
    const page = await ctx.newPage();
    await page.route("**/api/**", answer);
    await page.route("**/icons/ext/**", (route) => (route.request().url().endsWith("/pomodoro.svg") ? route.fulfill({ status: 200, contentType: "image/svg+xml", body: pomodoroIcon }) : route.fulfill({ status: 404, body: "" })));
    // an extension with no icon (Sample Notes in settings.json) is drawn as its letter: its 404 is expected
    page.on("console", (m) => m.type() === "error" && !m.location().url?.includes("/icons/ext/") && problems.push(`${width}/${scheme} console: ${m.text()} ${m.location().url ?? ""}`));
    page.on("pageerror", (e) => problems.push(`${width}/${scheme} page error: ${e.message}`));
    await page.goto(`${base}/`);
    await page.waitForSelector(".home-next");
    // the entrance (references/home.md § Arriving), frozen at moments of its timeline: the phone width, light
    if (width === 375 && scheme === "light") {
      for (const at of [0, 200, 400, 700, 1000, 1500]) {
        await page.evaluate((t) => document.getAnimations().forEach((a) => { a.pause(); a.currentTime = t; }), at);
        await page.screenshot({ path: `${out}/web-entrance-${at}.png` });
      }
    }
    // the screenshots show it finished (and Today's counts counted up)
    const settle = () => page.evaluate(() => document.getAnimations().forEach((a) => a.finish()));
    await settle();
    await page.waitForTimeout(1600);
    await page.screenshot({ path: `${out}/web-${width}-${scheme}.png` });
    await page.fill(".home-search input", "lease");
    await page.waitForSelector(".home-result .cells");
    await settle();
    await page.screenshot({ path: `${out}/web-${width}-${scheme}-search.png` });
    // the inbox and Settings › Notifications, through the page's own links
    await page.fill(".home-search input", "");
    await page.click(".home-bell");
    await page.waitForSelector(".notif-day");
    await settle();
    await page.screenshot({ path: `${out}/web-${width}-${scheme}-notifications.png`, fullPage: true });
    await page.goto(`${base}/general/notifications`);
    await page.waitForSelector(".switch[aria-label='Photos']");
    await settle();
    await page.screenshot({ path: `${out}/web-${width}-${scheme}-notification-settings.png`, fullPage: true });
    await ctx.close();
  }
}
await browser.close();
server.close();
if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`screenshots in ${out}`);

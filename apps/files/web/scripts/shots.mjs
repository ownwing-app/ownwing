// Screenshots of a DEV Files (scripts/dev-server.sh + seed-demo.mjs) in Chromium: light and dark,
// desktop and phone width. Also fails on console errors and failed requests.
//   node scripts/shots.mjs <out-dir> [base-url]
import { chromium } from "@playwright/test";
import { execFileSync } from "node:child_process";

const [out, baseArg] = process.argv.slice(2);
const base = baseArg ?? "http://127.0.0.1:8099";
const cookie = execFileSync("node", [new URL("../../scripts/dev-signin.mjs", import.meta.url).pathname, base], { encoding: "utf8" }).trim().split("=");
const browser = await chromium.launch();
const problems = [];
for (const scheme of ["light", "dark"]) {
  for (const [label, viewport, mobile] of [["desktop", { width: 1440, height: 900 }, false], ["phone", { width: 390, height: 844 }, true]]) {
    const ctx = await browser.newContext({ viewport, colorScheme: scheme, isMobile: mobile, hasTouch: mobile, deviceScaleFactor: mobile ? 2 : 1 });
    await ctx.addCookies([{ name: cookie[0], value: cookie[1], url: base }]);
    const page = await ctx.newPage();
    page.on("console", (m) => m.type() === "error" && problems.push(`${label}/${scheme} console: ${m.text()}`));
    page.on("pageerror", (e) => problems.push(`${label}/${scheme} page error: ${e.message}`));
    page.on("response", (r) => r.status() >= 400 && r.status() !== 404 && problems.push(`${label}/${scheme} ${r.status()} ${r.url()}`));
    const shot = async (name) => {
      await page.waitForTimeout(700);
      await page.screenshot({ path: `${out}/${label}-${scheme}-${name}.png` });
    };
    await page.goto(`${base}/`);
    await page.waitForSelector(".hello-title");
    await shot("home");
    await page.goto(`${base}/drive`);
    await page.waitForSelector(".row-item");
    await shot("drive-list");
    await page.getByText("Photos 2026").first().dblclick().catch(() => {});
    if (mobile) await page.getByText("Photos 2026").first().click();
    await page.waitForSelector('[data-node]');
    await page.evaluate(() => localStorage.setItem("files-view", "grid"));
    await page.reload();
    await page.waitForSelector(".card-item");
    await shot("photos-grid");
    await page.locator(".card-item").first().dblclick();
    if (mobile) await page.locator(".card-item").first().click();
    await page.waitForSelector(".viewer .v-img");
    await shot("viewer");
    await page.keyboard.press("Escape");
    await page.evaluate(() => localStorage.setItem("files-view", "list"));
    await page.goto(`${base}/search?q=lease`);
    await page.waitForSelector(".row-item");
    await shot("search");
    const lease = page.locator(".row-item", { hasText: "Lease" }).first();
    await (mobile ? lease.click() : lease.dblclick());
    await page.waitForSelector(".viewer .pdf-page");
    await page.waitForTimeout(800);
    const painted = await page.locator(".pdf-page").first().evaluate((c) => {
      const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
      for (let i = 0; i < d.length; i += 4) if (d[i] < 128) return true;
      return false;
    });
    if (!painted) problems.push(`${label}/${scheme}: the PDF page is blank`);
    await shot("pdf");
    await page.keyboard.press("Escape");
    await page.goto(`${base}/settings`);
    await page.waitForSelector(".meter");
    await shot("settings");
    // the avatar menu: Settings, Keyboard shortcuts, Your OwnWing account, Sign out
    await page.locator(mobile ? ".mobile-top .avatar-btn" : ".user-pill").click();
    await page.waitForSelector(".menu-item");
    await shot("account-menu");
    await page.keyboard.press("Escape");
    await ctx.close();
  }
}
await browser.close();
if (problems.length) {
  console.log(problems.join("\n"));
  process.exit(1);
}
console.log("ok");

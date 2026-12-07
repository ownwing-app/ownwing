// Screenshots of sharing (P2) on a DEV Files with some sharing made (made-up folders): Shared with
// me, a shared folder, the family space, the share sheet, Links and a link's page, at desktop and
// phone width. Fails on console errors and failed requests.
//   node scripts/shots-sharing.mjs <out-dir> [base-url] [link-token]
import { chromium } from "@playwright/test";
import { execFileSync } from "node:child_process";

const [out, baseArg, token] = process.argv.slice(2);
const base = baseArg ?? "http://127.0.0.1:8099";
const signin = (...a) => execFileSync("node", [new URL("../../scripts/dev-signin.mjs", import.meta.url).pathname, base, ...a], { encoding: "utf8" }).trim().split("=");
const sara = signin("--sub", "u_abcdefgh23", "--usr", "sara", "--kind", "member");
const alex = signin("--kind", "admin");
const browser = await chromium.launch();
const problems = [];
for (const [label, viewport, mobile] of [["desktop", { width: 1440, height: 900 }, false], ["phone", { width: 390, height: 844 }, true]]) {
  for (const [who, cookie] of [["sara", sara], ["alex", alex]]) {
    const ctx = await browser.newContext({ viewport, isMobile: mobile, hasTouch: mobile, deviceScaleFactor: mobile ? 2 : 1 });
    await ctx.addCookies([{ name: cookie[0], value: cookie[1], url: base }]);
    const page = await ctx.newPage();
    page.on("console", (m) => m.type() === "error" && problems.push(`${label}/${who} console: ${m.text()}`));
    page.on("pageerror", (e) => problems.push(`${label}/${who} page error: ${e.message}`));
    page.on("response", (r) => r.status() >= 400 && r.status() !== 404 && problems.push(`${label}/${who} ${r.status()} ${r.url()}`));
    const shot = async (name) => {
      await page.waitForTimeout(700);
      await page.screenshot({ path: `${out}/${label}-${who}-${name}.png` });
    };
    if (who === "sara") {
      await page.goto(`${base}/shared`);
      await page.waitForSelector(".shared-row");
      await shot("shared");
      await page.locator(".shared-open").first().click();
      await page.waitForSelector(".shared-page .shared-row");
      await shot("shared-folder");
      await page.goto(`${base}/family`);
      await page.waitForSelector(".shared-page");
      await shot("family");
    } else {
      await page.goto(`${base}/drive`);
      await page.waitForSelector(".row-item");
      await page.locator(".row-item").first().click({ button: "right" });
      await page.getByText("Share…").click();
      await page.waitForSelector(".share-list");
      await shot("share-sheet");
      await page.keyboard.press("Escape");
      await page.goto(`${base}/links`);
      await page.waitForSelector(".shared-row");
      await shot("links");
      if (token) {
        await page.goto(`${base}/s/${token}`);
        await page.waitForSelector(".public-card");
        await shot("public");
      }
    }
    await ctx.close();
  }
}
await browser.close();
if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`screenshots in ${out}`);

// Screenshots of the running app at desktop and phone sizes (light/dark), signed in.
// Usage: BASE=http://127.0.0.1:8097 node scripts/shot.mjs /path ...   -> .impeccable/review/
// Signs in with a dev OwnWing token (scripts/dev-signin.mjs; test and review servers only).
import { chromium } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
const BASE = process.env.BASE ?? "http://127.0.0.1:8097";
const OUT = process.env.OUT ?? new URL("../.impeccable/review/", import.meta.url).pathname;
mkdirSync(OUT, { recursive: true });
const paths = process.argv.slice(2).length ? process.argv.slice(2) : ["/"];
const themes = (process.env.THEMES ?? "light").split(",");
const [cookieName, cookieValue] = execFileSync(process.execPath, [new URL("dev-signin.mjs", import.meta.url).pathname, BASE], { encoding: "utf8" }).trim().split("=");
const browser = await chromium.launch();
for (const theme of themes) {
  for (const [label, viewport, mobile] of [["desktop", { width: 1440, height: 900 }, false], ["mobile", { width: 390, height: 844 }, true]]) {
    const ctx = await browser.newContext({ viewport, deviceScaleFactor: 2, isMobile: mobile, hasTouch: mobile, colorScheme: theme });
    await ctx.addCookies([{ name: cookieName, value: cookieValue, url: BASE }]);
    const page = await ctx.newPage();
    page.on("console", (m) => { if (m.type() === "error") console.log("console:", m.text()); });
    page.on("pageerror", (e) => console.log("pageerror:", e.message));
    for (const p of paths) {
      await page.goto(BASE + p, { waitUntil: "networkidle" });
      await page.waitForTimeout(Number(process.env.WAIT ?? 1200));
      if (process.env.CLICK) {
        await page.click(process.env.CLICK);
        await page.waitForTimeout(1200);
      }
      const name = `${p.replace(/[^a-z0-9]+/gi, "_") || "root"}${process.env.SUFFIX ?? ""}-${label}-${theme}.png`;
      await page.screenshot({ path: OUT + name, fullPage: process.env.FULL === "1" });
      console.log(OUT + name);
    }
    await ctx.close();
  }
}
await browser.close();

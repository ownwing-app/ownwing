import { chromium } from "@playwright/test";
const b = await chromium.launch();
for (const [vp, mobile, theme, tag] of [[{ width: 1440, height: 900 }, false, "light", "d"], [{ width: 390, height: 844 }, true, "dark", "m"]]) {
  const ctx = await b.newContext({ viewport: vp, deviceScaleFactor: 2, isMobile: mobile, hasTouch: mobile, colorScheme: theme });
  const p = await ctx.newPage();
  p.on("pageerror", (e) => console.log("pageerror:", e.message));
  p.on("console", (m) => { if (m.type() === "error") console.log("console:", m.text().slice(0, 160)); });
  await p.goto("http://127.0.0.1:8098/");
  if (await p.locator('input[type="password"]').count()) { await p.fill('input[type="password"]', "review-password-1"); await p.click('button:has-text("Open")'); }
  await p.waitForSelector(".tile"); await p.waitForTimeout(2500);
  await p.screenshot({ path: process.env.OUT + "mem-lib-" + tag + ".png" });
  if (mobile) await p.click('.tab[aria-label="Memories"]'); else await p.click('.nav-item:has-text("Memories")');
  await p.waitForTimeout(3000);
  await p.screenshot({ path: process.env.OUT + "mem-" + tag + ".png" });
  await p.evaluate(() => scrollTo(0, 900)); await p.waitForTimeout(1500);
  await p.screenshot({ path: process.env.OUT + "mem-" + tag + "-2.png" });
  await p.evaluate(() => scrollTo(0, 1900)); await p.waitForTimeout(1500);
  await p.screenshot({ path: process.env.OUT + "mem-" + tag + "-3.png" });
  if (!mobile) { await p.click(".shelf-trips .mem-card >> nth=0"); await p.waitForTimeout(2000); await p.screenshot({ path: process.env.OUT + "mem-open-" + tag + ".png" }); }
  await ctx.close();
}
await b.close();

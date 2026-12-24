#!/usr/bin/env node
// Step 2 (web) of a listing's pictures: the listing's web shots, drawn by the built web renderer from the
// recording (serve.mjs --replay: no extension running), light and dark, at 1440 × 900 (2× pixels), the clock
// standing where the answers were recorded.
//
//   node tools/scripts/app-listing/web.mjs <extension folder> <work folder>     → <work>/raw/web-<n>-<theme>.png
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { LOCALE, SERVE, freePort, playwright, readExtension, start } from "./lib.mjs";

const [dir, work] = process.argv.slice(2);
if (!dir || !work) {
  console.error("usage: web.mjs <extension folder> <work folder>");
  process.exit(2);
}
const { ext } = readExtension(dir);
const rec = JSON.parse(readFileSync(join(work, "recording.json"), "utf8"));
mkdirSync(join(work, "raw"), { recursive: true });
const port = await freePort();
const replay = start("node", [SERVE, "--manifest", join(ext, "ownwing-extension.json"), "--replay", join(work, "recording.json"), "--port", String(port)]);
try {
  await replay.waitFor(/Replay of/);
  const { chromium } = playwright();
  const browser = await chromium.launch();
  const problems = [];
  for (const theme of ["light", "dark"]) {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, colorScheme: theme, timezoneId: rec.timeZone, locale: rec.locale ?? LOCALE });
    await ctx.clock.setFixedTime(new Date(rec.now)); // one clock for every page of the context
    // four pages at a time
    const queue = rec.shots.filter((s) => s.platform === "web");
    const take = async () => {
      const shot = queue.shift();
      if (!shot) return;
      const page = await ctx.newPage();
      page.on("pageerror", (e) => problems.push(`${shot.screen}: ${e.message}`));
      await page.goto(`http://127.0.0.1:${port}/?entry=${encodeURIComponent(shot.screen)}`);
      await page.waitForSelector(".ow-body *, .ow-ambient *", { timeout: 15_000 });
      await page.waitForTimeout(1200); // counting numbers and charts settle
      const out = join(work, "raw", `web-${shot.n}-${theme}.png`);
      await page.screenshot({ path: out });
      console.log(out);
      await page.close();
      await take();
    };
    await Promise.all(Array.from({ length: 4 }, take));
    await ctx.close();
  }
  await browser.close();
  if (problems.length) throw new Error(problems.join("\n"));
} finally {
  replay.kill();
}

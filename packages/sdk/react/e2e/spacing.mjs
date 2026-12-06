// The spacing audit's pictures (docs/screenshots/spacing/): screens with a segmented control, groups, cards
// and a title with a tagline, at 375 and 1280 px, light and dark. Needs a built renderer (npm run build).
//   node e2e/spacing.mjs <out dir> <before|after>
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";
import { start } from "./fake-server.mjs";

const out = process.argv[2] ?? new URL("../../../../docs/screenshots/spacing/", import.meta.url).pathname;
const tag = process.argv[3] ?? "after";
mkdirSync(out, { recursive: true });
const srv = await start({ now: "2026-03-11T10:00:00Z", staticDir: new URL("../dist/", import.meta.url).pathname });
const srv3 = await start({ now: "2026-12-04T10:00:00Z", staticDir: new URL("../dist/", import.meta.url).pathname });
const browser = await chromium.launch();
const SCREENS = [["overview", "/api/ui/overview", srv], ["settings", "/api/ui/settings", srv], ["fitness-today", "/api/ui/fitness/today", srv], ["inputs", "/api/ui/inputs", srv3]];
for (const theme of ["light", "dark"]) {
  for (const width of [375, 1280]) {
    const ctx = await browser.newContext({ viewport: { width, height: width === 375 ? 812 : 800 }, colorScheme: theme, deviceScaleFactor: 2, timezoneId: "Europe/Paris", locale: "en-US", hasTouch: width === 375 });
    for (const [name, entry, s] of SCREENS) {
      const page = await ctx.newPage();
      await page.goto(`http://127.0.0.1:${s.port}/?entry=${encodeURIComponent(entry)}`);
      await page.waitForSelector(".ow-body *", { timeout: 8000 });
      await page.waitForTimeout(900);
      await page.screenshot({ path: `${out}/web-renderer-${name}-${theme}-${width}-${tag}.png` });
      await page.close();
    }
    await ctx.close();
  }
}
await browser.close();
srv.close?.(); srv3.close?.();
process.exit(0);

// Renders each N-*.html to N-*.png: 1270x760 (from a 2x render) and N-*@2x.png (2540x1520).
// node render.mjs  (Playwright from any project that has it; the shots are in shots/)
import { chromium } from "playwright";
import fs from "node:fs"; import path from "node:path"; import { fileURLToPath } from "node:url";
const dir = path.dirname(fileURLToPath(import.meta.url));
const b = await chromium.launch();
const page = await b.newPage({ viewport: { width: 1270, height: 760 }, deviceScaleFactor: 2 });
for (const f of fs.readdirSync(dir).filter((f) => /^\d-.*\.html$/.test(f)).sort()) {
  await page.goto("file://" + path.join(dir, f)); await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(400);
  await page.screenshot({ path: path.join(dir, f.replace(".html", "@2x.png")) });
  console.log(f);
}
await b.close();

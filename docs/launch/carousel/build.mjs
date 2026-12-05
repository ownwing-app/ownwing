// Renders index.html beside this file to docs/launch/linkedin-carousel.pdf (7 pages, 1080×1350),
// and a PNG per slide into a folder you name, to check them by eye.
//   PW=<a node_modules/playwright> node docs/launch/carousel/build.mjs [<png folder>]
// The fonts come from docs/site's node_modules (npm ci there first).
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";

const here = path.dirname(fileURLToPath(import.meta.url));
const { chromium } = createRequire(import.meta.url)(process.env.PW ?? "playwright");
const pngs = process.argv[2];

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1080, height: 1350 } });
await page.goto(`file://${path.join(here, "index.html")}`, { waitUntil: "networkidle" });
await page.evaluate(() => document.fonts.ready);
await page.pdf({ path: path.join(here, "..", "linkedin-carousel.pdf"), width: "1080px", height: "1350px", printBackground: true });
if (pngs) {
  const slides = await page.$$("section.slide");
  for (const [i, s] of slides.entries()) await s.screenshot({ path: path.join(pngs, `slide-${i + 1}.png`) });
}
await browser.close();
console.log("docs/launch/linkedin-carousel.pdf");

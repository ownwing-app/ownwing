#!/usr/bin/env node
// Step 1 of a listing's pictures: the extension's own answers, recorded once on its demo data.
//
//   node tools/scripts/app-listing/record.mjs <extension folder> <work folder>
//
// It starts the extension (built already) on throwaway folders seeded with its demo data, signed in through the
// web preview (packages/sdk/react/preview/serve.mjs --record), opens every screen the listing shows at a phone's and
// a desktop's width so the renderer asks for everything those screens read, then stops it all. What it keeps,
// <work>/recording.json, is every JSON answer and picture by address plus the listing's shots and the moment it was made: the
// web (serve.mjs --replay), the iPhone (the listing/<n> route) and Android (ListingShotsTest) draw from it with no server.
//
// How the extension starts and gets its demo data: the listing's `record` (`start`, `demo`: shell commands run in its
// folder), by default `node dist/server.js` and, when it has one, `node scripts/demo-data.mjs "$OWNWING_STORE_USERS"
// preview` (the preview signs in as `preview`). They get PORT, OWNWING_ID_ISSUER, OWNWING_ID_PUBLIC_KEY,
// OWNWING_STORE_DATA, OWNWING_STORE_USERS, and <ID>_DATA, <ID>_USERS (the generator's names).
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { LOCALE, SERVE, TIME_ZONE, freePort, playwright, readExtension, run, start, until } from "./lib.mjs";

const [dir, work] = process.argv.slice(2);
if (!dir || !work) {
  console.error("usage: record.mjs <extension folder> <work folder>");
  process.exit(2);
}
const { ext, manifest, listing } = readExtension(dir);
mkdirSync(work, { recursive: true });
const file = join(work, "recording.json");
rmSync(file, { force: true });

const prefix = manifest.id.toUpperCase().replace(/-/g, "_");
const data = mkdtempSync(join(tmpdir(), "ow-store-data-"));
const users = mkdtempSync(join(tmpdir(), "ow-store-users-"));
const extPort = await freePort();
const previewPort = await freePort();
const procs = [];
const stop = () => procs.forEach((p) => p.kill());
process.on("exit", () => {
  stop();
  rmSync(data, { recursive: true, force: true });
  rmSync(users, { recursive: true, force: true });
});

try {
  const preview = start("node", [SERVE, "--manifest", join(ext, "ownwing-extension.json"), "--target", `http://127.0.0.1:${extPort}`, "--port", String(previewPort), "--record", file]);
  procs.push(preview);
  const [, issuer] = await preview.waitFor(/OWNWING_ID_ISSUER=(\S+)/);
  const [, key] = await preview.waitFor(/OWNWING_ID_PUBLIC_KEY=(\S+)/);
  const env = {
    ...process.env,
    PORT: String(extPort),
    OWNWING_ID_ISSUER: issuer,
    OWNWING_ID_PUBLIC_KEY: key,
    OWNWING_STORE_DATA: data,
    OWNWING_STORE_USERS: users,
    [`${prefix}_DATA`]: data,
    [`${prefix}_USERS`]: users,
  };
  const demo = listing.record?.demo ?? (existsSync(join(ext, "scripts/demo-data.mjs")) ? 'node scripts/demo-data.mjs "$OWNWING_STORE_USERS" preview' : null);
  if (demo) await run(demo, { cwd: ext, env });
  const server = start("sh", ["-c", listing.record?.start ?? "node dist/server.js"], { cwd: ext, env });
  procs.push(server);
  try {
    await until(async () => (await fetch(`http://127.0.0.1:${extPort}/`, { redirect: "manual" })).status > 0);
  } catch {
    throw new Error(`the extension didn't answer on port ${extPort}:\n${server.output().slice(-2000)}`);
  }

  const { chromium } = playwright();
  const browser = await chromium.launch();
  const sizes = [
    { viewport: { width: 1440, height: 900 } },
    { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true },
  ];
  for (const size of sizes) {
    const ctx = await browser.newContext({ ...size, timezoneId: TIME_ZONE, locale: LOCALE });
    // four pages at a time; each screen once
    const queue = [...new Set(listing.screenshots.map((s) => s.screen))];
    const take = async () => {
      const screen = queue.shift();
      if (!screen) return;
      const page = await ctx.newPage();
      await page.goto(`http://127.0.0.1:${previewPort}/?entry=${encodeURIComponent(screen)}`);
      await page.waitForSelector(".ow-body *, .ow-ambient *", { timeout: 30_000 });
      await page.waitForTimeout(2500); // every source answered (the event stream never goes idle)
      // every picture too, those below the fold included: a phone's screen may show more of the page
      await page.evaluate(() => Promise.all([...document.images].map((i) => ((i.loading = "eager"), i.decode().catch(() => {})))));
      await page.close();
      await take();
    };
    await Promise.all(Array.from({ length: 4 }, take));
    await ctx.close();
  }
  // the app's logo as the phones get it from a server (`/api/apps`' `mark`): a PNG of the manifest's icon
  const logo = await browser.newPage({ viewport: { width: 192, height: 192 } });
  const svg = readFileSync(join(ext, "icon.svg")).toString("base64");
  await logo.setContent(`<style>body{margin:0}img{display:block;width:192px;height:192px}</style><img src="data:image/svg+xml;base64,${svg}">`);
  const mark = (await logo.screenshot({ omitBackground: true })).toString("base64");
  await browser.close();

  if (!existsSync(file)) throw new Error("nothing was recorded: did the screens load? (the preview's output)\n" + preview.output().slice(-2000));
  const rec = JSON.parse(readFileSync(file, "utf8"));
  const missing = listing.screenshots.filter((s) => !rec.routes[s.screen]).map((s) => s.screen);
  if (missing.length) throw new Error(`not answered: ${missing.join(", ")} (the extension's log)\n${server.output().slice(-2000)}`);
  rec.timeZone = TIME_ZONE;
  rec.locale = LOCALE;
  rec.app.mark = mark;
  rec.person = { sub: "owner", name: "Alice Martin", username: "alice" }; // who the pictures show signed in (fictional)
  rec.shots = listing.screenshots.map((s, i) => ({ n: i + 1, platform: s.platform, screen: s.screen }));
  writeFileSync(file, JSON.stringify(rec) + "\n");
  console.log(`recorded ${Object.keys(rec.routes).length} answers for ${rec.shots.length} pictures: ${file}`);
} finally {
  stop();
}

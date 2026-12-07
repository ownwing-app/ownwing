#!/usr/bin/env node
// Step 3 of a Store listing's pictures: the feature graphic and the captioned screenshots, composed in HTML and CSS
// (the raw shots in device frames on OwnWing's canvas, the headline in Geist, the app's mark and colour) and
// photographed by Playwright, light and dark, as WebP into the extension's store/ folder; then the listing's
// `generated` block (the pictures and the digest of what they were made from).
//
//   node tools/scripts/store-listing/compose.mjs <extension folder> <work folder>
//
// Reads <work>/raw/<platform>-<n>-<theme>.png (web.mjs, the iPhone's store/<n> route, Android's StoreShotsTest).
// Sizes: the feature graphic 1024 × 500 (Google Play's), phone pictures 1080 × 1920, web pictures 1920 × 1200.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { pathToFileURL } from "node:url";
import { RENDERER, REPO, playwright, readExtension } from "./lib.mjs";

const [dir, work] = process.argv.slice(2);
if (!dir || !work) {
  console.error("usage: compose.mjs <extension folder> <work folder>");
  process.exit(2);
}
const { ext, manifest, listing } = readExtension(dir);
const accent = manifest.launcher?.color ?? "#1068F0";
const icon = join(ext, manifest.launcher?.icon ?? "icon.svg");
const fonts = join(RENDERER, "node_modules/@fontsource-variable/geist/files");
const font = existsSync(fonts) ? readdirSync(fonts).find((f) => /latin-wght-normal\.woff2$/.test(f)) : null;
if (!font) throw new Error(`Geist isn't installed: npm ci in ${relative(REPO, RENDERER)}`);
const SIZES = { feature: [1024, 500], web: [1920, 1200], iphone: [1080, 1920], android: [1080, 1920] };
const PLATFORM_NAMES = { web: "Web", iphone: "iPhone", android: "Android" };

const raw = (platform, n, theme) => {
  const f = join(work, "raw", `${platform}-${n}-${theme}.png`);
  if (!existsSync(f)) throw new Error(`${relative(REPO, f)} is missing: draw the ${PLATFORM_NAMES[platform]} shots first (make.sh)`);
  return pathToFileURL(f).href;
};
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// OwnWing's tokens (ownwing-design references/brand.md § 3), light and dark
const TOKENS = {
  light: { canvas: "oklch(0.925 0.004 300)", surface: "oklch(0.996 0.001 300)", surface2: "oklch(0.955 0.003 300)", line: "oklch(0.915 0.004 300)", ink: "oklch(0.2 0.006 285)", ink2: "oklch(0.44 0.006 285)", ink3: "oklch(0.54 0.006 285)", disc: 16, shadow: "0 48px 96px -40px oklch(0.25 0.03 285 / 0.45)" },
  dark: { canvas: "oklch(0.13 0.004 285)", surface: "oklch(0.205 0.005 285)", surface2: "oklch(0.245 0.005 285)", line: "oklch(0.285 0.006 285)", ink: "oklch(0.965 0.003 285)", ink2: "oklch(0.8 0.004 285)", ink3: "oklch(0.68 0.005 285)", disc: 24, shadow: "0 48px 96px -40px oklch(0 0 0 / 0.7)" },
};

function page(theme, [w, h], body) {
  const t = TOKENS[theme];
  return `<!doctype html><meta charset="utf-8"><style>
@font-face { font-family: Geist; src: url("${pathToFileURL(join(fonts, font)).href}") format("woff2"); font-weight: 100 900; }
:root { --canvas: ${t.canvas}; --surface: ${t.surface}; --surface-2: ${t.surface2}; --line: ${t.line}; --ink: ${t.ink}; --ink-2: ${t.ink2}; --ink-3: ${t.ink3}; --accent: ${accent}; --shadow: ${t.shadow}; color-scheme: ${theme}; }
* { box-sizing: border-box; margin: 0; }
html, body { width: ${w}px; height: ${h}px; overflow: hidden; }
body { position: relative; background: var(--canvas); color: var(--ink); font-family: Geist, sans-serif; font-optical-sizing: auto; -webkit-font-smoothing: antialiased; }
.disc { position: absolute; border-radius: 50%; background: color-mix(in oklch, var(--accent) ${t.disc}%, transparent); }
.brand { display: flex; align-items: center; gap: 0.5em; font-weight: 650; letter-spacing: -0.03em; line-height: 1; }
.brand img { width: 1.9em; height: 1.9em; }
h1 { font-weight: 650; letter-spacing: -0.035em; line-height: 1.04; text-wrap: balance; }
p { color: var(--ink-2); line-height: 1.35; text-wrap: pretty; letter-spacing: -0.01em; }
.device { position: absolute; background: #0d0d11; box-shadow: var(--shadow), 0 0 0 1.5px oklch(0.4 0.005 285 / 0.6); }
.device > img { display: block; width: 100%; }
.island, .camera { position: absolute; left: 50%; transform: translateX(-50%); background: #000; border-radius: 999px; }
.window { position: absolute; background: var(--surface); border-radius: 20px; overflow: hidden; box-shadow: var(--shadow), 0 0 0 1px var(--line); }
.bar { height: 60px; display: flex; align-items: center; padding: 0 22px; gap: 10px; border-bottom: 1px solid var(--line); }
.bar i { width: 13px; height: 13px; border-radius: 50%; background: var(--ink-3); opacity: 0.35; }
.address { margin-inline: auto; transform: translateX(-30px); width: 440px; height: 36px; border-radius: 999px; background: var(--surface-2); color: var(--ink-3); font-size: 16px; display: grid; place-items: center; letter-spacing: -0.01em; }
.window > img { display: block; width: 100%; }
</style><body>${body}</body>`;
}

// a phone of width w (px) with its top-left at (x, y); the picture bleeds off the slide's bottom
function phone(platform, src, x, y, w) {
  const ios = platform === "iphone";
  const bezel = Math.round(w * (ios ? 0.03 : 0.022));
  const radius = Math.round(w * (ios ? 0.145 : 0.1));
  const inner = w - 2 * bezel;
  const cut = ios
    ? `<span class="island" style="top:${bezel + inner * 0.027}px;width:${inner * 0.313}px;height:${inner * 0.092}px"></span>`
    : `<span class="camera" style="top:${bezel + inner * 0.024}px;width:${inner * 0.034}px;height:${inner * 0.034}px"></span>`;
  return `<div class="device" style="left:${x}px;top:${y}px;width:${w}px;padding:${bezel}px;border-radius:${radius}px"><img src="${src}" style="border-radius:${radius - bezel}px">${cut}</div>`;
}

function browserWindow(src, x, y, w) {
  const host = `${manifest.host ?? manifest.id}.example.com`;
  return `<div class="window" style="left:${x}px;top:${y}px;width:${w}px"><div class="bar"><i></i><i></i><i></i><span class="address">${esc(host)}</span></div><img src="${src}"></div>`;
}

function brand(size) {
  return `<div class="brand" style="font-size:${size}px"><img src="${pathToFileURL(icon).href}" alt=""><span>${esc(manifest.name)}</span></div>`;
}

function slide(shot, n, theme) {
  const src = raw(shot.platform, n, theme);
  const [w, h] = SIZES[shot.platform];
  if (shot.platform === "web") {
    return page(theme, [w, h], `
      <div class="disc" style="width:1500px;height:1500px;left:${w / 2 - 750}px;top:330px"></div>
      <div style="position:absolute;inset:84px 0 auto;display:grid;justify-items:center;gap:26px;text-align:center;padding:0 160px">
        ${brand(30)}
        <h1 style="font-size:72px;max-width:1400px">${esc(shot.headline)}</h1>
        ${shot.caption ? `<p style="font-size:30px;max-width:1200px">${esc(shot.caption)}</p>` : ""}
      </div>
      ${browserWindow(src, 140, shot.caption ? 430 : 370, w - 280)}`);
  }
  return page(theme, [w, h], `
    <div class="disc" style="width:1240px;height:1240px;left:${w / 2 - 620}px;top:700px"></div>
    <div style="position:absolute;inset:104px 84px auto;display:grid;gap:30px">
      ${brand(34)}
      <h1 style="font-size:88px">${esc(shot.headline)}</h1>
      ${shot.caption ? `<p style="font-size:36px">${esc(shot.caption)}</p>` : ""}
    </div>
    ${phone(shot.platform, src, (w - 760) / 2, shot.caption ? 720 : 640, 760)}`);
}

function feature(theme) {
  const [w, h] = SIZES.feature;
  const shots = listing.screenshots.map((s, i) => ({ ...s, n: i + 1 }));
  const hero = shots.find((s) => s.platform === "iphone") ?? shots.find((s) => s.platform === "android") ?? shots[0];
  const platforms = [...new Set(shots.map((s) => s.platform))].sort((a, b) => Object.keys(PLATFORM_NAMES).indexOf(a) - Object.keys(PLATFORM_NAMES).indexOf(b));
  const device = hero.platform === "web" ? browserWindow(raw("web", hero.n, theme), 560, 70, 620) : phone(hero.platform, raw(hero.platform, hero.n, theme), 690, 52, 250);
  return page(theme, [w, h], `
    <div class="disc" style="width:560px;height:560px;left:540px;top:90px"></div>
    <div style="position:absolute;left:64px;top:0;bottom:0;width:560px;display:grid;align-content:center;gap:22px">
      ${brand(34)}
      <h1 style="font-size:46px">${esc(listing.feature.headline)}</h1>
      <p style="font-size:19px;color:var(--ink-3)">${platforms.map((p) => PLATFORM_NAMES[p]).join(" · ")}</p>
    </div>
    ${device}`);
}

const { chromium } = playwright();
const browser = await chromium.launch();
const out = join(ext, "store");
mkdirSync(out, { recursive: true });
mkdirSync(join(work, "compose"), { recursive: true });
const written = new Set();
async function shoot(name, [w, h], html) {
  const f = join(work, "compose", `${name}.html`);
  writeFileSync(f, html);
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 1 });
  const pg = await ctx.newPage();
  await pg.goto(pathToFileURL(f).href);
  await pg.evaluate(() => Promise.all([document.fonts.ready, ...[...document.images].map((i) => i.decode())]));
  const png = await pg.screenshot();
  const webp = await pg.evaluate(async (b64) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const c = document.createElement("canvas");
    c.width = img.naturalWidth;
    c.height = img.naturalHeight;
    c.getContext("2d").drawImage(img, 0, 0);
    return c.toDataURL("image/webp", 0.86).split(",")[1];
  }, png.toString("base64"));
  await ctx.close();
  writeFileSync(join(out, `${name}.webp`), Buffer.from(webp, "base64"));
  written.add(`${name}.webp`);
  console.log(join(out, `${name}.webp`));
}

try {
  for (const theme of ["light", "dark"]) {
    await shoot(`feature-${theme}`, SIZES.feature, feature(theme));
    for (const [i, shot] of listing.screenshots.entries()) await shoot(`shot-${i + 1}-${theme}`, SIZES[shot.platform], slide(shot, i + 1, theme));
  }
} finally {
  await browser.close();
}
// pictures of an earlier listing that this one no longer names go
for (const f of readdirSync(out)) if (f.endsWith(".webp") && !written.has(f)) rmSync(join(out, f));

const digest = execFileSync("python3", [join(REPO, "tools/scripts/store-listing/listing.py"), "digest", ext], { encoding: "utf8" }).trim();
listing.generated = {
  digest,
  feature: { light: "store/feature-light.webp", dark: "store/feature-dark.webp" },
  screenshots: listing.screenshots.map((s, i) => ({ light: `store/shot-${i + 1}-light.webp`, dark: `store/shot-${i + 1}-dark.webp`, width: SIZES[s.platform][0], height: SIZES[s.platform][1] })),
};
writeFileSync(join(ext, "store/listing.json"), JSON.stringify(listing, null, 2) + "\n");
console.log(`store/listing.json: ${listing.screenshots.length} pictures and the feature graphic, light and dark`);

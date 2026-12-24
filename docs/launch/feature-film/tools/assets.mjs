#!/usr/bin/env node
// Brings the film's logo, fonts and phone screens in from where they are made (git-ignored copies) and measures its
// sentences letter by letter, so a line stays centred while it is typed: node tools/assets.mjs
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "../../../brand/system/browser.mjs";
const film = fileURLToPath(new URL("..", import.meta.url)), launch = film + "../", brand = film + "../../brand/";
const copy = (from, to) => { mkdirSync(film + to.replace(/[^/]+$/, ""), { recursive: true }); cpSync(from, film + to); };
copy(`${brand}ownwing-logo.svg`, "assets/brand/ownwing-logo.svg");
for (const f of ["gabarito", "geist", "geist-mono"]) copy(`${launch}gallery/fonts/${f}-latin-wght-normal.woff2`, `assets/fonts/${f}.woff2`);
cpSync(film + "screens", film + "assets/shots", { recursive: true });
copy(`${launch}gallery/shots/and-calendar.webp`, "assets/shots/calendar-android.webp");
for (const id of ["pomodoro"]) copy(`${film}../../../extensions/${id}/icon.svg`, `assets/brand/${id}.svg`);

// how wide each line is after every letter, at 100 px
const title = ["Where do your photos live?", "On ", "somebody else’s", "your own", " computer.", "Every ", "photo", "file", "device"], text = ["Move the design review to Friday", "Build me a focus timer", "Done. Friday at 10:00"];
const face = (n, f) => `@font-face{font-family:${n};src:url(data:font/woff2;base64,${readFileSync(`${film}assets/fonts/${f}.woff2`).toString("base64")});font-weight:100 900}`;
const b = await chromium.launch({ ...(process.env.CHROME ? { executablePath: process.env.CHROME } : {}) }), p = await b.newPage();
await p.setContent(`<style>${face("G", "gabarito")}${face("S", "geist")}span{white-space:pre;position:absolute}.g{font:800 100px/1 G;letter-spacing:-.035em}.s{font:600 100px/1 S;letter-spacing:-.03em}</style>${title.map((w) => `<span class="g">${w}</span>`).join("")}${text.map((w) => `<span class="s">${w}</span>`).join("")}`);
await p.evaluate(() => document.fonts.ready);
const wide = await p.evaluate(() => [...document.querySelectorAll("span")].map((s) => { const r = document.createRange(), t = s.firstChild, x = s.getBoundingClientRect().left; return [...Array(t.length + 1).keys()].map((n) => { if (!n) return 0; r.setStart(t, 0); r.setEnd(t, n); return +(r.getBoundingClientRect().right - x).toFixed(1); }); }));
await b.close();
writeFileSync(film + "assets/js/words.js", `// written by tools/assets.mjs: each line's width at 100 px after 0, 1, 2… letters\nwindow.WIDE = ${JSON.stringify(Object.fromEntries([...title, ...text].map((w, i) => [w, wide[i]])))};\n`);
console.log("logo, fonts, screens and line widths are in assets/");

#!/usr/bin/env node
// Brings the film's drawings, fonts and screens in from where they are made (git-ignored copies) and measures the
// sentences, so the tile can sit in the middle of them: node tools/assets.mjs
// Pomodoro's and one community app's pictures come from their listings' raw screens (tools/scripts/app-listing/make.sh):
//   POMODORO=<raw folder> COMMUNITY=<raw folder>, by default the first listing drawn on this machine that isn't Pomodoro's
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { fileURLToPath } from "node:url";
import { chromium } from "../../../brand/system/browser.mjs";
const film = fileURLToPath(new URL("..", import.meta.url)), launch = film + "../", brand = film + "../../brand/";
const store = homedir() + "/.cache/ownwing-agent/store/";
const pomodoro = process.env.POMODORO ?? store + "pomodoro/raw";
const community = process.env.COMMUNITY ?? store + readdirSync(store).find((d) => d !== "pomodoro" && existsSync(`${store}${d}/raw/web-1-light.png`)) + "/raw";
const copy = (from, to) => { mkdirSync(film + to.replace(/[^/]+$/, ""), { recursive: true }); cpSync(from, film + to); };
copy(brand + "flock/flock.js", "assets/brand/flock.js");
for (const f of ["ownwing-logo", "ownwing-logo-dark"]) copy(`${brand}${f}.svg`, `assets/brand/${f}.svg`);
for (const f of ["gabarito", "geist", "geist-mono"]) copy(`${launch}gallery/fonts/${f}-latin-wght-normal.woff2`, `assets/fonts/${f}.woff2`);
for (const f of ["web-home", "web-photos", "web-files", "web-calendar", "ios-photos", "ios-calendar", "and-calendar"]) copy(`${launch}gallery/shots/${f}.webp`, `assets/shots/${f}.webp`);
for (const [f, to] of [["web-2-light", "pomodoro-web"], ["iphone-1-light", "pomodoro-ios"], ["android-3-light", "pomodoro-and"]]) copy(`${pomodoro}/${f}.png`, `assets/shots/${to}.png`);
copy(`${community}/web-1-light.png`, "assets/shots/community-web.png");

// how wide each word is, at 100 px
const words = ["Your", "photos", "files", "plans", "in someone else’s", "cloud", "Every", "photo", "file", "reminder", "note", "contact", "plan", "Missing an", "app?"];
const font = readFileSync(film + "assets/fonts/gabarito.woff2").toString("base64");
const b = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : {}), p = await b.newPage();
await p.setContent(`<style>@font-face{font-family:G;src:url(data:font/woff2;base64,${font});font-weight:400 900}span{font:800 100px/1 G;letter-spacing:-.035em;white-space:pre;position:absolute}</style>${words.map((w) => `<span>${w}</span>`).join("")}`);
await p.evaluate(() => document.fonts.ready);
const wide = await p.evaluate(() => [...document.querySelectorAll("span")].map((s) => +s.getBoundingClientRect().width.toFixed(1)));
await b.close();
writeFileSync(film + "assets/js/words.js", `// written by tools/assets.mjs: each word's width at 100 px\nwindow.WIDE = ${JSON.stringify(Object.fromEntries(words.map((w, i) => [w, wide[i]])))};\n`);
console.log("drawings, fonts, screens and word widths are in assets/");

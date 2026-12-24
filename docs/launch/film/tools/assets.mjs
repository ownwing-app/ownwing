#!/usr/bin/env node
// Brings the film's drawings, logo, fonts and screens in from where they are made (git-ignored copies: a
// composition can only read files inside its own folder). Run it before a check or a render:
//   node tools/assets.mjs [folder with Pomodoro's listing pictures: web-2-light.png, iphone-1-light.png, android-3-light.png]
import { cpSync, existsSync, mkdirSync } from "node:fs";
import { homedir } from "node:os";
import { fileURLToPath } from "node:url";
const film = fileURLToPath(new URL("..", import.meta.url)), launch = film + "../", brand = film + "../../brand/";
const pomodoro = process.argv[2] ?? homedir() + "/.cache/ownwing-agent/store/pomodoro/raw";
const copy = (from, to) => { mkdirSync(film + to.replace(/[^/]+$/, ""), { recursive: true }); cpSync(from, film + to); };
copy(brand + "flock/flock.js", "assets/brand/flock.js");
for (const f of ["ownwing-logo.svg", "ownwing-mark.svg"]) copy(brand + f, "assets/brand/" + f);
for (const f of ["gabarito", "geist", "geist-mono"]) copy(`${launch}gallery/fonts/${f}-latin-wght-normal.woff2`, `assets/fonts/${f}.woff2`);
for (const f of ["web-home", "web-photos", "web-files", "web-calendar", "web-notes", "ios-hub", "ios-photos", "ios-calendar", "ios-notes", "and-hub", "and-contacts", "and-files"]) copy(`${launch}gallery/shots/${f}.webp`, `assets/shots/${f}.webp`);
for (const [f, to] of [["web-2-light", "pomodoro-web"], ["iphone-1-light", "pomodoro-ios"], ["android-3-light", "pomodoro-and"]]) {
  if (!existsSync(`${pomodoro}/${f}.png`)) throw new Error(`${pomodoro}/${f}.png is missing: tools/scripts/app-listing/make.sh extensions/pomodoro draws it`);
  copy(`${pomodoro}/${f}.png`, `assets/shots/${to}.png`);
}
console.log("drawings, logo, fonts and screens are in assets/");

#!/usr/bin/env node
// Lays the six parts on the placed narration: reads assets/js/plan.js (mix_master.py), writes each part's start and
// length into it as PLAN.parts, and the hosts in index.html. Run it after every mix.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
const root = fileURLToPath(new URL("..", import.meta.url));
const file = root + "assets/js/plan.js", src = readFileSync(file, "utf8");
const plan = JSON.parse(src.match(/window\.PLAN = (\{.*\});/s)[1]);
// a part starts a little before its first line, so its join is done when the voice begins; it stays under the next one's join (Rent: until the key has lit the page)
const LEAD = { rent: 0, key: 0.75, rooms: 0.55, home: 0.75, build: 0.75, end: 0.75 }, FIRST = { rent: "a1", key: "b1", rooms: "c1", home: "d1", build: "e1", end: "f1" }, JOIN = 1.1;
const r = (v) => Math.round(v * 30) / 30, ids = Object.keys(FIRST);
const at = ids.map((id) => (id === "rent" ? 0 : r(plan.vo[FIRST[id]].at - LEAD[id])));
plan.parts = Object.fromEntries(ids.map((id, i) => [id, { at: at[i], len: r((i === 0 ? plan.vo.b1.words.find(([w]) => /^key/.test(w))[1] + 0.9 : i < ids.length - 1 ? at[i + 1] + JOIN : plan.total) - at[i]) }]));
writeFileSync(file, `window.PLAN = ${JSON.stringify(plan)};\n`);
const T = plan.total, f = (v) => +v.toFixed(3);
const hosts = ids.map((id, i) => `      <div id="part-${id}" class="clip" style="z-index:${i + 1}" data-composition-id="${id}" data-composition-src="compositions/${id}.html" data-start="${f(plan.parts[id].at)}" data-duration="${f(plan.parts[id].len)}" data-track-index="${1 + (i % 2)}" data-track-kind="graphics" data-width="1920" data-height="1080"></div>`)
  .concat(["vo", "bed", "sfx"].map((a, i) => `      <audio id="${a}" class="clip" src="assets/audio/${a}.wav" data-start="0" data-duration="${T}" data-track-index="${3 + i}" data-volume="1"></audio>`));
let html = readFileSync(root + "index.html", "utf8");
html = html.replace(/(<!-- hosts:start[^>]*-->)[\s\S]*?( *<!-- hosts:end -->)/, (_, a, b) => `${a}\n${hosts.join("\n")}\n${b}`).replace(/(id="root"[^>]*data-duration=")[^"]*/, `$1${T}`);
writeFileSync(root + "index.html", html);
console.log(ids.map((id) => `${id} ${plan.parts[id].at.toFixed(2)}+${plan.parts[id].len.toFixed(2)}`).join("  "), " total", T);

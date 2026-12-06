#!/usr/bin/env node
// Pomodoro's screens and the data they read, as JSON files, for renderers' still pictures (Android's Paparazzi
// test `PomodoroShotsTest` reads them from clients/android/app/src/test/resources/pomodoro/).
//
//   node scripts/screens-fixtures.mjs <server URL> <session> <out dir>
//
// Start a dev server on the demo data first (scripts/demo-data.mjs, AGENTS.md § See it) and give it a session (a
// device token traded at /api/auth/phone, as `./ownwing ext preview` does). The answers are in English, the days
// in Europe/Paris; `state.json`'s `now` is the moment they were read: a picture's clock stands there.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [base, session, out] = process.argv.slice(2);
if (!base || !session || !out) {
  console.error("usage: node scripts/screens-fixtures.mjs <server URL> <session> <out dir>");
  process.exit(2);
}
const FILES = {
  "home.json": "/api/ui/home", // on its Timer tab: a picture of another tab sets `state.tab` (`?tab=` does the same)
  "idle.json": "/api/ui/idle",
  "accessory.json": "/api/ui/accessory",
  "state.json": "/api/state?tz=Europe/Paris",
  "stats.json": "/api/stats?tz=Europe/Paris",
};
mkdirSync(out, { recursive: true });
for (const [file, path] of Object.entries(FILES)) {
  const r = await fetch(new URL(path, base), { headers: { Authorization: `Bearer ${session}`, "Accept-Language": "en", "X-OwnWing-Time-Zone": "Europe/Paris" } });
  if (!r.ok) throw new Error(`${path}: ${r.status} ${await r.text()}`);
  writeFileSync(join(out, file), JSON.stringify(await r.json(), null, 2) + "\n");
  console.log(join(out, file));
}

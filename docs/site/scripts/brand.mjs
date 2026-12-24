// The logos, the birds and their drawing code come from docs/brand/, the one source: copied here before
// every dev and build, never edited or committed in this folder.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";

const brand = new URL("../../brand/", import.meta.url);
const pub = new URL("../public/", import.meta.url);
mkdirSync(new URL("marks/", pub), { recursive: true });
mkdirSync(new URL("flock/", pub), { recursive: true });
copyFileSync(new URL("ownwing-mark.svg", brand), new URL("favicon.svg", pub));
for (const app of ["photos", "files", "calendar", "reminders", "contacts", "notes"]) {
  copyFileSync(new URL(`${app}-mark.svg`, brand), new URL(`marks/${app}.svg`, pub));
}
// Pomodoro, the example extension that ships with OwnWing, keeps its icon in its own folder
copyFileSync(new URL("../../../extensions/pomodoro/icon.svg", import.meta.url), new URL("marks/pomodoro.svg", pub));
for (const bird of ["owen-think", "tap", "nest"]) {
  copyFileSync(new URL(`../../../apps/auth/web/public/flock/${bird}.svg`, import.meta.url), new URL(`flock/${bird}.svg`, pub));
}
writeFileSync(new URL("../src/scripts/flock.js", import.meta.url), `${readFileSync(new URL("flock/flock.js", brand), "utf8")}\nexport default Flock;\n`);

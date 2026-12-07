// The marks come from docs/brand/, the one source (ownwing-icons): copied into public/ before every
// dev and build, never edited or committed here.
import { copyFileSync, mkdirSync } from "node:fs";

const brand = new URL("../../brand/", import.meta.url);
const pub = new URL("../public/", import.meta.url);
mkdirSync(new URL("marks/", pub), { recursive: true });
copyFileSync(new URL("ownwing-mark.svg", brand), new URL("favicon.svg", pub));
for (const app of ["photos", "files", "calendar", "reminders", "contacts", "notes"]) {
  copyFileSync(new URL(`${app}-mark.svg`, brand), new URL(`marks/${app}.svg`, pub));
}
// Pomodoro, the example extension that ships with OwnWing, keeps its icon in its own folder
copyFileSync(new URL("../../../extensions/pomodoro/icon.svg", import.meta.url), new URL("marks/pomodoro.svg", pub));

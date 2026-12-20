// Screenshots of the example apps (tasks, settings, overview, the planner, the diet and gym app) through the fake
// server, light and dark, at 1440 and 390 px, plus the planner's drag and a few states. Needs a
// built renderer (npm run build). Writes to shots/ (or the folder given as the first argument).
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";
import { start } from "./fake-server.mjs";

const out = process.argv[2] ?? new URL("../shots/", import.meta.url).pathname;
mkdirSync(out, { recursive: true });
const NOW = "2026-03-11T10:00:00Z";
const srv = await start({ now: NOW, staticDir: new URL("../dist/", import.meta.url).pathname });
const browser = await chromium.launch();
const SIZES = { "1440": { width: 1440, height: 900 }, "390": { width: 390, height: 844 } };
const SCREENS = [
  ["tasks", "/api/ui/home"],
  ["task", "/api/ui/tasks/1"],
  ["task-new", "/api/ui/tasks/new"],
  ["settings", "/api/ui/settings"],
  ["overview", "/api/ui/overview"],
  ["planner-month", "/api/ui/planner/month"],
  ["planner-week", "/api/ui/planner/week"],
  ["fitness-today", "/api/ui/fitness/today"],
  ["fitness-plan", "/api/ui/fitness/plan"],
  ["fitness-progress", "/api/ui/fitness/progress"],
];
// revision 2's examples: their data is dated 2026-12-04, so they get that day's clock
const NOW2 = "2026-12-04T10:00:00Z";
const srv2 = await start({ now: NOW2, staticDir: new URL("../dist/", import.meta.url).pathname });
const SCREENS2 = [
  ["timer", "/api/ui/timer"],
  ["document", "/api/ui/document"],
  ["table", "/api/ui/table"],
  ["richtext", "/api/ui/richtext"],
  ["gradients", "/api/ui/gradients"],
];
// revision 3's examples (the accessory shows in the timer's own screen: its top bar from 768 px, a bar over the page below)
const SCREENS3 = [
  ["accessory", "/api/ui/timer"],
  ["inputs", "/api/ui/inputs"],
  ["charts", "/api/ui/charts"],
  ["actions", "/api/ui/actions"],
  // revision 5: no camera in the shots, so the scanner's "Use the camera" plate
  ["scanner", "/api/ui/scanner"],
];
const problems = [];
for (const theme of ["light", "dark"]) {
  for (const [sizeName, size] of Object.entries(SIZES)) {
    const ctx = await browser.newContext({ viewport: size, colorScheme: theme, deviceScaleFactor: 1, timezoneId: "Europe/Paris", locale: "en-US", hasTouch: sizeName === "390" });
    for (const [name, entry, rev2] of [...SCREENS, ...SCREENS2.map((x) => [...x, true]), ...SCREENS3.map((x) => [...x, true])]) {
      const page = await ctx.newPage();
      await page.clock.setFixedTime(new Date(rev2 ? NOW2 : NOW));
      page.on("pageerror", (e) => problems.push(`${name}: ${e.message}`));
      page.on("console", (m) => m.type() === "error" && problems.push(`${name}: console ${m.text()}`));
      await page.goto(`http://127.0.0.1:${(rev2 ? srv2 : srv).port}/?entry=${encodeURIComponent(entry)}${name === "accessory" ? "&accessory=1" : ""}`);
      await page.waitForSelector(".ow-body *", { timeout: 8000 });
      if (name === "document") await page.waitForFunction(() => document.querySelector(".ow-pdf-page canvas")?.width > 100 && document.querySelector(".ow-doc-image img")?.complete && document.querySelectorAll(".textLayer span").length > 0, null, { timeout: 8000 });
      if (name === "gradients") await page.locator(".ow-chart defs linearGradient").first().waitFor({ state: "attached" });
      if (name === "accessory") await page.locator(".ow-accessory").first().waitFor();
      if (name === "charts") await page.locator(".ow-chart svg").first().waitFor();
      await page.waitForTimeout(name === "charts" ? 1000 : 700); // a counting number settles in 600 ms
      await page.screenshot({ path: `${out}/${name}-${theme}-${sizeName}.png` });
      await page.close();
    }
    await ctx.close();
  }
}

// states: the planner mid-drag (light, 1440) and its "New event" sheet (dark, 390)
{
  const ctx = await browser.newContext({ viewport: SIZES["1440"], colorScheme: "light", timezoneId: "Europe/Paris", locale: "en-US" });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(NOW));
  await page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent("/api/ui/planner/week")}`);
  const ev = page.getByRole("button", { name: /^Design review/ });
  await ev.waitFor();
  const b = await ev.boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + 10);
  await page.mouse.down();
  await page.waitForTimeout(650);
  await page.mouse.move(b.x + b.width / 2 + 196 * 2, b.y + 10 + 96, { steps: 8 });
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${out}/planner-week-dragging-light-1440.png` });
  await page.mouse.up();
  await ctx.close();
  const phone = await browser.newContext({ viewport: SIZES["390"], colorScheme: "dark", timezoneId: "Europe/Paris", locale: "en-US", hasTouch: true });
  const p2 = await phone.newPage();
  await p2.clock.setFixedTime(new Date(NOW));
  await p2.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent("/api/ui/planner/week")}`);
  await p2.getByRole("button", { name: "New event" }).click();
  await p2.getByRole("dialog").getByLabel("Title").waitFor();
  await p2.waitForTimeout(500);
  await p2.screenshot({ path: `${out}/planner-week-new-event-dark-390.png` });
  await p2.close();
  // the day's workout on the phone, one set ticked (dark, 390), and the fitness plan mid-drag (light, 1440)
  const p3 = await phone.newPage();
  await p3.clock.setFixedTime(new Date(NOW));
  await p3.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent("/api/ui/fitness/today")}`);
  await p3.getByRole("button", { name: /^Overhead press, set 2/ }).click();
  await p3.getByRole("button", { name: /^Overhead press, set 2.*, done/ }).scrollIntoViewIfNeeded();
  await p3.waitForTimeout(500);
  await p3.screenshot({ path: `${out}/fitness-today-workout-dark-390.png` });
  await phone.close();
  const wide = await browser.newContext({ viewport: SIZES["1440"], colorScheme: "light", timezoneId: "Europe/Paris", locale: "en-US" });
  const p4 = await wide.newPage();
  await p4.clock.setFixedTime(new Date(NOW));
  await p4.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent("/api/ui/fitness/plan")}`);
  const w = p4.getByRole("button", { name: /^Push day, Wednesday/ });
  await w.waitFor();
  const wb = await w.boundingBox();
  await p4.mouse.move(wb.x + wb.width / 2, wb.y + 20);
  await p4.mouse.down();
  await p4.waitForTimeout(650);
  await p4.mouse.move(wb.x + wb.width / 2 + 150 * 2, wb.y + 20 + 30, { steps: 8 });
  await p4.waitForTimeout(250);
  await p4.screenshot({ path: `${out}/fitness-plan-dragging-light-1440.png` });
  await p4.mouse.up();
  await wide.close();
}
// revision 2 states: the table with rows selected and a row's menu (light, 1440), the document viewer zoomed on the
// report (dark, 390), and the table's compact list with its Sort menu (dark, 390)
{
  const ctx = await browser.newContext({ viewport: SIZES["1440"], colorScheme: "light", timezoneId: "Europe/Paris", locale: "en-US" });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(NOW2));
  await page.goto(`http://127.0.0.1:${srv2.port}/?entry=${encodeURIComponent("/api/ui/table")}`);
  await page.getByRole("grid").waitFor();
  await page.getByRole("checkbox", { name: "Select row" }).nth(1).click();
  await page.getByRole("checkbox", { name: "Select row" }).nth(2).click();
  await page.getByRole("columnheader", { name: "Amount" }).click();
  await page.getByRole("button", { name: "Row actions" }).nth(3).click();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}/table-selected-menu-light-1440.png` });
  await ctx.close();
  const phone = await browser.newContext({ viewport: SIZES["390"], colorScheme: "dark", timezoneId: "Europe/Paris", locale: "en-US", hasTouch: true });
  const p2 = await phone.newPage();
  await p2.clock.setFixedTime(new Date(NOW2));
  await p2.goto(`http://127.0.0.1:${srv2.port}/?entry=${encodeURIComponent("/api/ui/document-pages")}`);
  await p2.waitForFunction(() => document.querySelector(".ow-pdf-page canvas")?.width > 100 && document.querySelectorAll(".textLayer span").length > 0);
  await p2.getByRole("button", { name: "Zoom in" }).click();
  await p2.waitForTimeout(800);
  await p2.screenshot({ path: `${out}/document-zoomed-dark-390.png` });
  const p3 = await phone.newPage();
  await p3.clock.setFixedTime(new Date(NOW2));
  await p3.goto(`http://127.0.0.1:${srv2.port}/?entry=${encodeURIComponent("/api/ui/table")}`);
  await p3.getByRole("button", { name: "Sort" }).click();
  await p3.getByRole("menuitem", { name: "Amount" }).click();
  await p3.waitForTimeout(400);
  await p3.screenshot({ path: `${out}/table-sort-menu-dark-390.png` });
  await phone.close();
}
// revision 3 states: the Undo toast and a menu row's shortcut (light, 1440), the searchable picker and the tokens
// field (dark, 390), the Appearance tab with its accent changed (light, 1440)
{
  const ctx = await browser.newContext({ viewport: SIZES["1440"], colorScheme: "light", timezoneId: "Europe/Paris", locale: "en-US" });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(NOW2));
  await page.goto(`http://127.0.0.1:${srv2.port}/?entry=${encodeURIComponent("/api/ui/actions")}`);
  await page.getByRole("button", { name: "More actions" }).first().click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await page.locator(".ow-toast").waitFor();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}/actions-undo-toast-light-1440.png` });
  await page.getByRole("button", { name: "More", exact: true }).first().click();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}/actions-menu-shortcuts-light-1440.png` });
  await page.keyboard.press("Escape");
  await page.getByRole("tab", { name: /Appearance/ }).click();
  await page.getByRole("button", { name: /^purple/ }).click();
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${out}/actions-appearance-light-1440.png` });
  await ctx.close();
  const phone = await browser.newContext({ viewport: SIZES["390"], colorScheme: "dark", timezoneId: "Europe/Paris", locale: "en-US", hasTouch: true });
  const p2 = await phone.newPage();
  await p2.clock.setFixedTime(new Date(NOW2));
  await p2.goto(`http://127.0.0.1:${srv2.port}/?entry=${encodeURIComponent("/api/ui/inputs")}`);
  const picker = p2.getByRole("combobox").first();
  await picker.waitFor();
  await picker.click();
  await p2.waitForTimeout(500);
  await p2.screenshot({ path: `${out}/inputs-picker-dark-390.png` });
  await phone.close();
}
await browser.close();
srv.close();
srv2.close();
if (problems.length) console.log("page problems:\n" + [...new Set(problems)].join("\n"));
console.log("shots in", out);

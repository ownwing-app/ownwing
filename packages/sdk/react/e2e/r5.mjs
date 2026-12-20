// Revision 5 in a real browser (packages/contracts/ui/README.md § 4.13): the scanner against Chromium's fake camera,
// which films an EAN-13 drawn here (Linux Chromium has no BarcodeDetector, so zxing-wasm reads it). Needs a built
// renderer (npm run build; R5_DIST names another folder). `node e2e/r5.mjs <dir>` also writes screenshots there.
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { start } from "./fake-server.mjs";

const NOW = "2026-12-20T10:00:00Z";
const dist = process.env.R5_DIST ?? new URL("../dist/", import.meta.url).pathname;
const shots = process.argv[2];
const CODE = "4006381333931";

/** An EAN-13's 95 modules (1 = a bar), quiet zones not included. */
function ean13(code) {
  const L = ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"];
  const R = L.map((c) => [...c].map((b) => (b === "1" ? "0" : "1")).join(""));
  const G = R.map((c) => [...c].reverse().join(""));
  const parity = ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"][Number(code[0])];
  let bits = "101";
  for (let i = 1; i <= 6; i++) bits += (parity[i - 1] === "L" ? L : G)[Number(code[i])];
  bits += "01010";
  for (let i = 7; i <= 12; i++) bits += R[Number(code[i])];
  return bits + "101";
}

/** One frame of YUV 4:2:0 video (Y4M) with the barcode black on white in the middle. */
function y4m(code, w = 640, h = 480, module = 4) {
  const bits = ean13(code);
  const Y = Buffer.alloc(w * h, 235);
  const x0 = Math.floor((w - bits.length * module) / 2);
  for (let y = 140; y < 340; y++) for (let i = 0; i < bits.length; i++) if (bits[i] === "1") Y.fill(16, y * w + x0 + i * module, y * w + x0 + (i + 1) * module);
  const C = Buffer.alloc((w / 2) * (h / 2) * 2, 128);
  return Buffer.concat([Buffer.from(`YUV4MPEG2 W${w} H${h} F30:1 Ip A1:1 C420jpeg\nFRAME\n`), Y, C]);
}

const dir = mkdtempSync(join(tmpdir(), "ow-r5-"));
const video = join(dir, "barcode.y4m");
writeFileSync(video, y4m(CODE));
assert.ok(readdirSync(new URL("../dist/assets/", import.meta.url)).some((f) => f.endsWith(".wasm")), "zxing's .wasm is in the build's assets");

const browser = await chromium.launch({ args: ["--use-fake-device-for-media-stream", `--use-file-for-fake-video-capture=${video}`, "--use-fake-ui-for-media-stream"] });
async function test(name, fn, opts = {}) {
  const srv = await start({ now: NOW, staticDir: dist });
  const ctx = await browser.newContext({ viewport: opts.viewport ?? { width: 390, height: 844 }, timezoneId: "Europe/Paris", locale: "en-US", colorScheme: opts.scheme ?? "light", permissions: opts.camera === false ? [] : ["camera"] });
  if (opts.init) await ctx.addInitScript(opts.init);
  const page = await ctx.newPage();
  const errors = [];
  const hosts = new Set();
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("request", (r) => hosts.add(new URL(r.url()).host));
  const open = (entry) => page.goto(`http://127.0.0.1:${srv.port}/?entry=${encodeURIComponent(entry)}`);
  try {
    await fn({ page, srv, open });
    assert.deepEqual(errors, [], "page errors");
    assert.deepEqual([...hosts].filter((h) => h !== `127.0.0.1:${srv.port}`), [], "every request stays on the renderer's host (no CDN for the wasm)");
    console.log("ok  ", name);
  } catch (e) {
    console.log("FAIL", name, "\n", e.stack ?? e.message);
    process.exitCode = 1;
  } finally {
    await ctx.close();
    srv.close();
  }
}

const title = (page) => page.locator(".ow-row").first().innerText();

await test("reads the barcode in front of the camera once: bind, onScan's format, paused, announced", async ({ page, open }) => {
  await open("/api/ui/scanner");
  await page.locator("video.ow-scanner-video").waitFor();
  await page.waitForFunction((code) => document.body.innerText.includes(code), CODE, { timeout: 15000 });
  assert.match(await title(page), /4006381333931[\s\S]*EAN13/);
  assert.equal(await page.locator('.ow-scanner [role="status"]').innerText(), `Scanned ${CODE}`);
  assert.equal(await page.locator(".ow-scanner-frame.is-paused").count(), 1, "paused once a code is read");
  assert.equal(await page.getByRole("group", { name: /Barcode scanner, Point the camera at a barcode/ }).count(), 1);
  if (shots) await page.screenshot({ path: `${shots}/scanner-read-light-390.png` });
  // "Scan another" while the same code is still in front of the camera: not reported again
  await page.getByRole("button", { name: "Scan another" }).click();
  await page.waitForTimeout(1200);
  assert.match(await title(page), /Nothing yet/);
});

await test("Add sends the code read and the quantity", async ({ page, open, srv }) => {
  await open("/api/ui/scanner");
  await page.waitForFunction((code) => document.body.innerText.includes(code), CODE, { timeout: 15000 });
  await page.getByRole("button", { name: "Add" }).click();
  await page.getByText("Added").waitFor();
  assert.deepEqual(srv.log.actions.find((a) => a.path === "/api/items")?.body, { code: CODE, quantity: 1 });
});

await test("the camera stops while another screen covers it, and starts again", async ({ page, open }) => {
  const live = () => page.evaluate(() => [...document.querySelectorAll("video")].some((v) => v.srcObject?.getVideoTracks?.().some((t) => t.readyState === "live")));
  await open("/api/ui/scanner-push");
  await page.waitForFunction(() => [...document.querySelectorAll("video")].some((v) => v.srcObject?.active), null, { timeout: 10000 });
  await page.getByRole("button", { name: "Open lists" }).click();
  await page.getByText("Home").first().waitFor();
  await page.waitForTimeout(300);
  assert.equal(await live(), false, "no live camera under the pushed screen");
  await page.goBack().catch(() => {});
  if (await page.getByRole("button", { name: "Open lists" }).isHidden()) await page.getByRole("button", { name: /Back/ }).first().click();
  await page.waitForFunction(() => [...document.querySelectorAll("video")].some((v) => v.srcObject?.active), null, { timeout: 10000 });
});

await test("before the person allows the camera: a plate with Use the camera", async ({ page, open }) => {
  await open("/api/ui/scanner");
  const btn = page.getByRole("button", { name: "Use the camera" });
  await btn.waitFor();
  assert.equal(await page.locator(".ow-scanner-plate").count(), 1);
  if (shots) await page.screenshot({ path: `${shots}/scanner-prompt-light-390.png` });
}, { camera: false, init: () => {
  const query = navigator.permissions.query.bind(navigator.permissions);
  navigator.permissions.query = async (d) => (d.name === "camera" ? Object.assign(new EventTarget(), { state: "prompt" }) : query(d));
} });

await test("no camera at all: the fallback, a typed code fills the same state", async ({ page, open }) => {
  await open("/api/ui/scanner");
  const field = page.getByLabel("Barcode number");
  await field.waitFor();
  assert.equal(await page.locator(".ow-scanner").count(), 0);
  await field.fill("96385074");
  await field.blur();
  await page.waitForFunction(() => document.body.innerText.includes("96385074") && !document.body.innerText.includes("Nothing yet"));
  if (shots) await page.screenshot({ path: `${shots}/scanner-fallback-dark-390.png` });
}, { init: () => Object.defineProperty(navigator, "mediaDevices", { value: undefined }), scheme: "dark" });

await browser.close();

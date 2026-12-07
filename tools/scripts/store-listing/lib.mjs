// Shared by the Store listing's scripts (tools/scripts/store-listing/): the repo, Playwright from the web renderer's
// own dependencies, processes, free ports, the extension's manifest and listing.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createServer } from "node:net";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
export const RENDERER = join(REPO, "packages/sdk/react");
export const SERVE = join(RENDERER, "preview/serve.mjs");
// one clock and language for every picture: the recording is made in them, and every renderer draws in them
export const TIME_ZONE = "Europe/Paris";
export const LOCALE = "en-US";

export function playwright() {
  return createRequire(join(RENDERER, "package.json"))("playwright");
}

export function readExtension(dir) {
  const ext = resolve(dir);
  const manifest = JSON.parse(readFileSync(join(ext, "ownwing-extension.json"), "utf8"));
  const listing = JSON.parse(readFileSync(join(ext, "store/listing.json"), "utf8"));
  return { ext, manifest, listing };
}

export function freePort() {
  return new Promise((ok, fail) => {
    const s = createServer();
    s.on("error", fail);
    s.listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => ok(port));
    });
  });
}

// a child process; `lines` collects its output, `waitFor(re)` resolves with the first match in it
export function start(cmd, args, opts = {}) {
  const p = spawn(cmd, args, { stdio: ["ignore", "pipe", "pipe"], ...opts });
  let out = "";
  const waiters = [];
  const feed = (d) => {
    out += d;
    for (const w of [...waiters]) {
      const m = out.match(w.re);
      if (m) {
        waiters.splice(waiters.indexOf(w), 1);
        w.ok(m);
      }
    }
  };
  p.stdout.on("data", feed);
  p.stderr.on("data", feed);
  p.waitFor = (re, ms = 30_000) =>
    new Promise((ok, fail) => {
      const m = out.match(re);
      if (m) return ok(m);
      const w = { re, ok };
      waiters.push(w);
      setTimeout(() => fail(new Error(`${cmd} ${args.join(" ")}: no ${re} after ${ms} ms:\n${out.slice(-2000)}`)), ms).unref();
    });
  p.output = () => out;
  return p;
}

export function run(cmd, opts) {
  return new Promise((ok, fail) => {
    const p = spawn("sh", ["-c", cmd], { stdio: "inherit", ...opts });
    p.on("exit", (code) => (code === 0 ? ok() : fail(new Error(`${cmd}: exit ${code}`))));
  });
}

export async function until(fn, ms = 30_000) {
  const end = Date.now() + ms;
  for (;;) {
    try {
      if (await fn()) return;
    } catch {}
    if (Date.now() > end) throw new Error("timed out");
    await new Promise((r) => setTimeout(r, 250));
  }
}

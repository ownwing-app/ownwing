#!/usr/bin/env node
// Fills a DEV Files (scripts/dev-server.sh) with a folder tree and the files of a local folder of
// made-up files, through the real API (sign-in, folders, chunked uploads with digests, stars).
// Never run against a real Files: it signs in with the dev key.
//   node scripts/seed-demo.mjs <folder-of-demo-files> [base-url]
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";

const [dir, baseArg] = process.argv.slice(2);
const base = (baseArg ?? "http://127.0.0.1:8099").replace(/\/$/, "");
const cookie = execFileSync("node", [new URL("./dev-signin.mjs", import.meta.url).pathname, base], { encoding: "utf8" }).trim();
const h = { cookie, "x-files": "1" };
const call = async (method, path, body) => {
  const r = await fetch(base + path, { method, headers: { ...h, "content-type": "application/json" }, body: body && JSON.stringify(body) });
  const j = await r.json();
  if (!r.ok) throw new Error(`${method} ${path}: ${j.error}`);
  return j;
};
const folder = async (name, parent = 1, extra = {}) => (await call("POST", "/api/nodes", { parent, name, keep: true, ...extra })).node.id;
async function upload(file, parent) {
  const data = readFileSync(join(dir, file));
  const up = await call("POST", "/api/uploads", { parent, name: file, size: data.length, mtime: Date.now() - Math.floor(Math.random() * 40) * 86400000 });
  let last;
  for (let n = 0; n < up.chunks; n++) {
    const part = data.subarray(n * up.chunk, (n + 1) * up.chunk);
    const r = await fetch(`${base}/api/uploads/${up.id}/${n}`, { method: "PUT", headers: { ...h, "content-digest": `sha-256=:${createHash("sha256").update(part).digest("base64")}:` }, body: part });
    last = await r.json();
  }
  return last.node;
}
const docs = await folder("Documents");
const taxes = await folder("Taxes 2026", docs);
const photos = await folder("Photos 2026");
const projects = await folder("Projects");
await folder("Archive");
await call("PATCH", `/api/nodes/${taxes}`, { color: "green", emoji: "🧾" });
await call("PATCH", `/api/nodes/${projects}`, { color: "iris" });
for (const f of readdirSync(dir)) {
  const to = /^IMG_|\.mp4$/.test(f) ? photos : /\.(pdf|csv)$/.test(f) ? taxes : /\.(rs|md)$/.test(f) ? projects : 1;
  const n = await upload(f, to);
  if (/Lease|Notes/.test(f)) await call("PATCH", `/api/nodes/${n.id}`, { starred: true });
  console.log(`${f} → ${n.name}`);
}
await call("PATCH", `/api/nodes/${photos}`, { starred: true });

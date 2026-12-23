#!/usr/bin/env node
// `./ownwing ext preview <id>`: the web renderer (the built packages/sdk/react) served against an extension's
// own dev server, so an author sees the screens its `ui.entry` describes while they build them.
//
//   node preview/serve.mjs --manifest <ownwing-extension.json> [--target http://127.0.0.1:3000] [--port 8788]
//                          [--record <recording.json>] [--replay <recording.json>]
//
// It signs in for you, the way the iPhone does: a throwaway Ed25519 key (derived from a fixed seed,
// so it is the same on every run and trusted by nothing but your own dev server) signs a five-minute
// device token, `POST <target>/api/auth/phone` trades it for a session, and every request the page
// makes to /api/… or /auth/… goes to <target> with that session as its bearer. Start your extension
// with the two variables this prints; it needs nothing else (no OwnWing, no browser cookies).
//
// --record keeps every JSON answer and picture a GET under /api/ was given (screens, the data they read, the
// images they show, those as base64) in a recording file, at the address the page asked for; --replay answers from such a file with no extension running
// (writes answer {}, the event stream stays open and quiet). The listing's pictures are drawn this
// way on the web, the iPhone and Android from one recording (tools/scripts/app-listing/).
import { createServer, request as httpRequest } from "node:http";
import { request as httpsRequest } from "node:https";
import { createPrivateKey, createPublicKey, randomBytes, sign } from "node:crypto";
import { readFileSync, existsSync, statSync, writeFileSync } from "node:fs";
import { dirname, extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const args = Object.fromEntries(process.argv.slice(2).reduce((a, x, i, all) => (x.startsWith("--") ? [...a, [x.slice(2), all[i + 1]]] : a), []));
const manifestPath = args.manifest ? resolve(args.manifest) : null;
if (!manifestPath || !existsSync(manifestPath)) {
  console.error("usage: serve.mjs --manifest <ownwing-extension.json> [--target URL] [--port N] [--dist DIR]");
  process.exit(2);
}
const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
const extDir = dirname(manifestPath);
const target = new URL(args.target ?? "http://127.0.0.1:3000");
const port = Number(args.port ?? 8788);
const dist = resolve(args.dist ?? join(here, "..", "dist"));
const recordTo = args.record ? resolve(args.record) : null;
const replayFrom = args.replay ? resolve(args.replay) : null;
const recording = replayFrom
  ? JSON.parse(readFileSync(replayFrom, "utf8"))
  : { version: 1, app: null, entry: null, accessory: null, now: Date.now(), timeZone: null, routes: {} };
const ISSUER = "https://ownwing.ownwing.localhost";
if (!manifest.ui?.entry) {
  console.error(`${manifest.id ?? manifestPath} has no "ui": {"entry": "/api/ui/..."} in its manifest: nothing to preview.`);
  process.exit(2);
}

// --- the throwaway key: PKCS#8 around a seed that is public on purpose (dev only) ---------------------
const seed = Buffer.from("ownwing ext preview: dev key only", "utf8").subarray(0, 32);
const key = createPrivateKey({ key: Buffer.concat([Buffer.from("302e020100300506032b657004220420", "hex"), seed]), format: "der", type: "pkcs8" });
const publicKey = createPublicKey(key).export({ format: "jwk" }).x;
const b64 = (v) => Buffer.from(JSON.stringify(v)).toString("base64url");
function deviceToken() {
  const now = Math.floor(Date.now() / 1000);
  const roles = Object.keys(manifest.auth?.roles ?? { view: "" });
  const input = `${b64({ alg: "EdDSA", typ: "JWT", kid: "preview" })}.${b64({
    iss: ISSUER, sub: "owner", aud: manifest.id, iat: now, exp: now + 120, jti: randomBytes(16).toString("base64url"), auth_time: now,
    amr: ["device"], scope: roles.join(" "), usr: "preview", name: "Preview Author", kind: "admin",
  })}`;
  return `${input}.${sign(null, Buffer.from(input, "ascii"), key).toString("base64url")}`;
}

let session = null;
const send = (u, opts, body) =>
  new Promise((ok, fail) => {
    const r = (u.protocol === "https:" ? httpsRequest : httpRequest)(u, opts, (res) => {
      const chunks = [];
      res.on("data", (c) => chunks.push(c));
      res.on("end", () => ok({ status: res.statusCode, body: Buffer.concat(chunks).toString() }));
    });
    r.on("error", fail);
    r.end(body);
  });
async function signIn() {
  const body = JSON.stringify({ token: deviceToken(), deviceName: "ownwing ext preview" });
  const r = await send(new URL("/api/auth/phone", target), { method: "POST", headers: { "Content-Type": "application/json", "Content-Length": Buffer.byteLength(body) } }, body);
  const j = JSON.parse(r.body || "{}");
  if (r.status !== 200 || typeof j.session !== "string") throw new Error(`sign-in refused (${r.status}): ${j.error ?? r.body.slice(0, 120)}. Is ${manifest.id} running with OWNWING_ID_PUBLIC_KEY set to the key above?`);
  session = j.session;
}

const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".json": "application/json", ".wasm": "application/wasm" };
const config = () => ({
  entry: manifest.ui.entry,
  accessory: manifest.ui.accessory,
  live: manifest.ui.live,
  // it posts notifications: the frame's Notifications place, read from its /api/notifications relay
  notifications: manifest.notifications ? true : undefined,
  app: { id: manifest.id, name: manifest.name ?? manifest.id, color: manifest.launcher?.color ?? "#1068F0", languages: manifest.languages },
  // a replay shows the recording's person (the listing's pictures: a fictional one)
  person: (replayFrom && recording.person) || { sub: "owner", name: "Preview Author", username: "preview" },
});

// a recorded answer: the exact address, else the first one on the same path (another query)
function recorded(url) {
  const r = recording.routes ?? {};
  if (r[url]) return r[url];
  const path = url.split("?")[0];
  const k = Object.keys(r).find((k) => k.split("?")[0] === path);
  return k ? r[k] : null;
}

function replay(req, res) {
  if ((req.headers.accept ?? "").includes("text/event-stream")) {
    res.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-cache" });
    return res.write(": replay\n\n");
  }
  if (req.method !== "GET") {
    res.writeHead(200, { "Content-Type": "application/json" });
    return res.end("{}");
  }
  const hit = recorded(req.url);
  if (hit?.base64) {
    res.writeHead(200, { "Content-Type": hit.type });
    return res.end(Buffer.from(hit.base64, "base64"));
  }
  res.writeHead(hit ? 200 : 404, { "Content-Type": hit?.type ?? "application/json" });
  res.end(JSON.stringify(hit ? hit.body : { error: `not in the recording: ${req.url}` }));
}

function keep(req, status, headers, body) {
  const type = String(headers["content-type"] ?? "");
  if (req.method !== "GET" || status !== 200 || !/json|^image\//.test(type) || !new URL(req.url, "http://x").pathname.startsWith("/api/")) return;
  try {
    const kind = type.split(";")[0];
    recording.routes[req.url] = kind.startsWith("image/") ? { type: kind, base64: body.toString("base64") } : { type: kind, body: JSON.parse(body.toString("utf8")) };
  } catch {
    return;
  }
  Object.assign(recording, {
    app: config().app,
    entry: manifest.ui.entry,
    accessory: manifest.ui.accessory ?? null,
    timeZone: req.headers["x-ownwing-time-zone"] ?? recording.timeZone,
  });
  writeFileSync(recordTo, JSON.stringify(recording) + "\n");
}

async function proxy(req, res) {
  const chunks = [];
  for await (const c of req) chunks.push(c);
  const body = Buffer.concat(chunks);
  for (let attempt = 0; attempt < 2; attempt++) {
    if (!session) await signIn();
    const headers = { ...req.headers, host: target.host, authorization: `Bearer ${session}` };
    delete headers.cookie;
    delete headers.origin;
    await new Promise((done) => {
      const up = (target.protocol === "https:" ? httpsRequest : httpRequest)(new URL(req.url, target), { method: req.method, headers }, (r) => {
        if (r.statusCode === 401 && attempt === 0) {
          r.resume();
          session = null; // the session ended: sign in again, once
          return done("retry");
        }
        res.writeHead(r.statusCode, r.headers);
        const got = [];
        if (recordTo) r.on("data", (c) => got.push(c));
        // kept before the answer ends (this listener runs before pipe's): whoever saw the answer finds it recorded
        r.on("end", () => {
          if (recordTo) keep(req, r.statusCode, r.headers, Buffer.concat(got));
          done("ok");
        });
        r.pipe(res);
        res.on("close", () => r.destroy());
      });
      up.on("error", (e) => {
        res.writeHead(502, { "Content-Type": "application/json" });
        res.end(JSON.stringify({ error: `can't reach ${target.origin}: ${e.message}` }));
        done("ok");
      });
      up.end(body);
    }).then((state) => (state === "retry" ? null : (attempt = 2)));
  }
}

createServer(async (req, res) => {
  const p = new URL(req.url, "http://x").pathname;
  try {
    if (p === "/__ow/config") {
      res.writeHead(200, { "Content-Type": "application/json" });
      return res.end(JSON.stringify(config()));
    }
    // the renderer's service worker: the live activity's alerts and their controls (README § 2.2)
    if (p === "/__ow/sw.js" && existsSync(join(dist, "sw.js"))) {
      res.writeHead(200, { "Content-Type": "text/javascript", "Cache-Control": "no-cache" });
      return res.end(readFileSync(join(dist, "sw.js")));
    }
    if (p === "/icon.svg" && manifest.launcher?.icon && existsSync(join(extDir, manifest.launcher.icon))) {
      res.writeHead(200, { "Content-Type": "image/svg+xml" });
      return res.end(readFileSync(join(extDir, manifest.launcher.icon)));
    }
    if (replayFrom && (p.startsWith("/api/") || p.startsWith("/auth/"))) return replay(req, res);
    if (p.startsWith("/api/") || p.startsWith("/auth/")) return await proxy(req, res);
    let f = join(dist, normalize(p === "/" ? "/index.html" : p).replace(/^(\.\.[/\\])+/, ""));
    if (!existsSync(f) || statSync(f).isDirectory()) f = join(dist, "index.html");
    if (!existsSync(f)) {
      res.writeHead(503, { "Content-Type": "text/plain; charset=utf-8" });
      return res.end(`The renderer isn't built yet: run npm run build in packages/sdk/react (looked in ${dist}).\n`);
    }
    // read before answering: a failed read must not follow a sent status line
    const body = readFileSync(f);
    res.writeHead(200, { "Content-Type": TYPES[extname(f)] ?? "application/octet-stream" });
    res.end(body);
  } catch (e) {
    res.writeHead(502, { "Content-Type": "application/json" });
    res.end(JSON.stringify({ error: e.message }));
  }
}).listen(port, "127.0.0.1", () => {
  if (replayFrom) {
    console.log(`\nReplay of ${manifest.name ?? manifest.id}: http://127.0.0.1:${port}/   (answers from ${replayFrom}, recorded ${new Date(recording.now).toISOString()})`);
    return;
  }
  if (recordTo) console.log(`Recording every JSON answer and picture to ${recordTo}`);
  console.log(`\nPreview of ${manifest.name ?? manifest.id}: http://127.0.0.1:${port}/   (entry ${manifest.ui.entry}; ?entry=/api/ui/other opens another screen, ?theme=dark)`);
  console.log(`Extension dev server: ${target.origin}`);
  console.log(`\nStart your extension with:\n  OWNWING_ID_ISSUER=${ISSUER} OWNWING_ID_PUBLIC_KEY=${publicKey}\n(that key signs the preview's sign-in; it is the same on every run and trusted by nothing else)\n`);
});

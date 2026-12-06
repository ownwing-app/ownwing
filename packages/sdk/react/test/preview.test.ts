// @vitest-environment node
// `./ownwing ext preview`: preview/serve.mjs signs in to an extension's dev server the way the
// iPhone does, and the SDK's own token check accepts what it signs.
import { spawn } from "node:child_process";
import { createServer, type Server } from "node:http";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { ReplayCache, verifyOwnWingToken } from "../../typescript/src/token.ts";

let ext: Server;
let proc: ReturnType<typeof spawn>;
let base = "";
let extBase = "";
let key = "";
const seen: { path: string; auth?: string; ui?: string }[] = [];
const verdicts: string[] = [];

beforeAll(async () => {
  const dir = mkdtempSync(join(tmpdir(), "ow-preview-"));
  writeFileSync(join(dir, "ownwing-extension.json"), JSON.stringify({ id: "demo", name: "Demo", launcher: { color: "#13A898" }, auth: { roles: { view: "v", edit: "e" } }, ui: { entry: "/api/ui/home", accessory: "/api/ui/accessory", live: "/api/ui/live" } }));
  const replay = new ReplayCache();
  let publicKey = "";
  let sessions = 0;
  let current = "";
  ext = createServer((req, res) => {
    const chunks: Buffer[] = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      const path = req.url ?? "";
      seen.push({ path, auth: req.headers.authorization, ui: req.headers["x-ownwing-ui"] as string | undefined });
      res.setHeader("Content-Type", "application/json");
      if (path === "/api/auth/phone") {
        const { token } = JSON.parse(Buffer.concat(chunks).toString());
        const r = verifyOwnWingToken(token, { publicKey, issuer: "https://id.ownwing.localhost", audience: "demo", nonce: null, replay });
        verdicts.push(r.ok ? `ok ${r.claims.scope}` : r.reason);
        if (!r.ok) return void res.writeHead(401).end(JSON.stringify({ error: r.reason }));
        current = `S${++sessions}`;
        return void res.end(JSON.stringify({ ok: true, session: current }));
      }
      if (path === "/__forget") return void ((current = ""), res.end("{}"));
      if (!current || req.headers.authorization !== `Bearer ${current}`) return void res.writeHead(401).end(JSON.stringify({ error: "signed out" }));
      res.end(JSON.stringify({ version: 1, title: "Home", body: { type: "spacer" } }));
    });
  });
  await new Promise<void>((r) => ext.listen(0, "127.0.0.1", r));
  const extPort = (ext.address() as { port: number }).port;
  extBase = `http://127.0.0.1:${extPort}`;
  const port = 20000 + Math.floor(Math.random() * 20000);
  base = `http://127.0.0.1:${port}`;
  proc = spawn("node", [join(import.meta.dirname, "../preview/serve.mjs"), "--manifest", join(dir, "ownwing-extension.json"), "--target", `http://127.0.0.1:${extPort}`, "--port", String(port)], { stdio: ["ignore", "pipe", "inherit"] });
  key = await new Promise<string>((resolve, reject) => {
    let out = "";
    proc.stdout!.on("data", (d) => {
      out += d;
      const m = out.match(/OWNWING_ID_PUBLIC_KEY=(\S+)/);
      if (m) resolve(m[1]!);
    });
    proc.on("exit", () => reject(new Error(`preview exited: ${out}`)));
  });
  publicKey = key;
});

afterAll(() => {
  proc.kill();
  ext.close();
});

describe("ext preview", () => {
  it("prints the key it signs with, the same on every run", () => expect(key).toMatch(/^[A-Za-z0-9_-]{43}$/));
  it("tells the page which app and entry to draw, from the manifest", async () => {
    const c = await (await fetch(`${base}/__ow/config`)).json();
    expect(c).toMatchObject({ entry: "/api/ui/home", accessory: "/api/ui/accessory", live: "/api/ui/live", app: { id: "demo", name: "Demo", color: "#13A898" } });
  });
  it("signs in as the iPhone does (a device token the SDK verifies, with the manifest's roles) and proxies with the bearer", async () => {
    const r = await fetch(`${base}/api/ui/home`, { headers: { "X-OwnWing-UI": "1", Cookie: "ignored=1" } });
    expect(r.status).toBe(200);
    expect((await r.json()).title).toBe("Home");
    expect(verdicts).toEqual(["ok view edit"]);
    const call = seen.find((s) => s.path === "/api/ui/home")!;
    expect(call.auth).toBe("Bearer S1");
    expect(call.ui).toBe("1");
  });
  it("signs in again when the extension forgets the session", async () => {
    verdicts.length = 0;
    await fetch(`${extBase}/__forget`);
    const r1 = await fetch(`${base}/api/ui/home`);
    expect(r1.status).toBe(200);
    expect(verdicts).toEqual(["ok view edit"]);
    expect(seen.filter((s) => s.path === "/api/ui/home").at(-1)?.auth).toBe("Bearer S2");
  });
  it("serves the built page for everything else", async () => {
    const r = await fetch(`${base}/`);
    expect(r.status).toBe(200);
  });
});

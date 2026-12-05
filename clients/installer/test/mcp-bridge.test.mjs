import assert from "node:assert/strict";
import { mkdtempSync, statSync } from "node:fs";
import http from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { Bridge, TokenStore, accessToken, discover, parseSse, pkce, resolveUrl } from "../bin/mcp-bridge.mjs";
import { createHash } from "node:crypto";

const listen = (handler) =>
  new Promise((ok) => {
    const s = http.createServer(handler);
    s.listen(0, "127.0.0.1", () => ok({ s, url: `http://127.0.0.1:${s.address().port}` }));
  });
const body = (req) => new Promise((ok) => { let b = ""; req.on("data", (c) => (b += c)); req.on("end", () => ok(b)); });

test("PKCE: the challenge is the S256 of the verifier", () => {
  const { verifier, challenge } = pkce();
  assert.equal(challenge, createHash("sha256").update(verifier).digest("base64url"));
  assert.ok(verifier.length >= 43);
});

test("server-sent events are cut into their data, keeping a half event for later", () => {
  const a = parseSse('event: message\ndata: {"a":1}\n\ndata: {"b"');
  assert.deepEqual(a.events, ['{"a":1}']);
  assert.equal(a.rest, 'data: {"b"');
  assert.deepEqual(parseSse(a.rest + ":2}\r\n\r\n").events, ['{"b":2}']);
});

test("the gateway's address: a flag, the environment, or OwnWing's .env", () => {
  assert.equal(resolveUrl({ url: "https://mcp.example.com/" }, { env: {} }), "https://mcp.example.com/mcp");
  assert.equal(resolveUrl({}, { env: { OWNWING_MCP_URL: "https://m.example.com/mcp" } }), "https://m.example.com/mcp");
  const env = (text) => ({ env: {}, cwd: "/x", home: "/h", read: (f) => (f === "/x/.env" ? text : null) });
  assert.equal(resolveUrl({}, env("OWNWING_DOMAIN=home.example.com\nOWNWING_HTTPS_PORT=443\n")), "https://mcp.home.example.com/mcp");
  assert.equal(resolveUrl({}, env("OWNWING_DOMAIN=ownwing.localhost\nOWNWING_HTTPS_PORT=8443\n")), "https://mcp.ownwing.localhost:8443/mcp");
  assert.equal(resolveUrl({}, env("OWNWING_DOMAIN=a.test\nOWNWING_HOST_MCP=agents.a.test\n")), "https://agents.a.test/mcp");
  assert.equal(resolveUrl({}, { env: {}, cwd: "/y", home: "/h", read: () => null }), null);
});

test("tokens are kept in a file only this user can read", () => {
  const dir = mkdtempSync(join(tmpdir(), "ownwing-mcp-"));
  const store = new TokenStore({ name: "mcp.example.com", dir, keychain: false });
  assert.equal(store.load(), null);
  store.save({ access_token: "a", refresh_token: "r" });
  assert.equal(statSync(store.file).mode & 0o777, 0o600);
  assert.equal(store.load().refresh_token, "r");
  store.clear();
  assert.equal(store.load(), null);
});

// a fake gateway (401 challenge, an MCP endpoint) and a fake OwnWing ID (metadata, registration, authorize, token)
async function fakes() {
  const seen = { registered: null, token: [], mcp: [] };
  const id = await listen(async (req, res) => {
    const u = new URL(req.url, id.url);
    const send = (o, status = 200) => res.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(o));
    if (u.pathname === "/.well-known/oauth-authorization-server") return send({ authorization_endpoint: `${id.url}/authorize`, token_endpoint: `${id.url}/token`, registration_endpoint: `${id.url}/register` });
    if (u.pathname === "/register") { seen.registered = JSON.parse(await body(req)); return send({ client_id: "agent-1" }, 201); }
    if (u.pathname === "/authorize") {
      // the person approves: the browser goes back to the loopback address with a code
      const back = new URL(u.searchParams.get("redirect_uri"));
      back.searchParams.set("code", "the-code");
      back.searchParams.set("state", u.searchParams.get("state"));
      seen.authorize = Object.fromEntries(u.searchParams);
      return res.writeHead(302, { location: back.toString() }).end();
    }
    if (u.pathname === "/token") {
      const p = Object.fromEntries(new URLSearchParams(await body(req)));
      seen.token.push(p);
      return send({ access_token: `at-${seen.token.length}`, refresh_token: `rt-${seen.token.length}`, expires_in: p.grant_type === "authorization_code" ? 30 : 600 });
    }
    res.writeHead(404).end();
  });
  const gw = await listen(async (req, res) => {
    if (req.url === "/.well-known/oauth-protected-resource") return res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify({ resource: gw.url, authorization_servers: [id.url] }));
    const msg = JSON.parse((await body(req)) || "null");
    seen.mcp.push({ auth: req.headers.authorization, session: req.headers["mcp-session-id"], msg });
    if (!/^Bearer at-/.test(req.headers.authorization || "")) return res.writeHead(401, { "www-authenticate": `Bearer resource_metadata="${gw.url}/.well-known/oauth-protected-resource"` }).end();
    if (msg.method === "notifications/initialized") return res.writeHead(202).end();
    if (msg.method === "tools/list") return res.writeHead(200, { "content-type": "text/event-stream" }).end(`data: {"jsonrpc":"2.0","method":"notifications/message","params":{}}\n\ndata: ${JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { tools: [] } })}\n\n`);
    res.writeHead(200, { "content-type": "application/json", "mcp-session-id": "s-1" }).end(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { protocolVersion: "2025-11-25" } }));
  });
  return { id, gw, seen, close: () => { id.s.close(); gw.s.close(); } };
}

test("discovery, dynamic registration and the code flow with PKCE, then the tokens carry every call", async () => {
  const f = await fakes();
  const dir = mkdtempSync(join(tmpdir(), "ownwing-mcp-"));
  const store = new TokenStore({ name: "t", dir, keychain: false });
  const meta = await discover(`${f.gw.url}/mcp`);
  assert.equal(meta.token_endpoint, `${f.id.url}/token`);

  // the "browser": follows the authorize address to the loopback callback
  const open = (url) => fetch(url).catch(() => {});
  const out = [];
  const bridge = new Bridge({ url: `${f.gw.url}/mcp`, token: ({ force }) => accessToken({ gatewayUrl: `${f.gw.url}/mcp`, store, force, open, log: () => {} }), write: (m) => out.push(m), log: () => {} });

  await bridge.handle(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: {} }));
  assert.deepEqual(f.seen.registered.redirect_uris.length, 1);
  assert.match(f.seen.registered.redirect_uris[0], /^http:\/\/127\.0\.0\.1:\d+\/callback$/);
  assert.equal(f.seen.registered.token_endpoint_auth_method, "none");
  assert.equal(f.seen.authorize.code_challenge_method, "S256");
  assert.equal(f.seen.authorize.resource, f.gw.url);
  assert.equal(f.seen.authorize.scope, "mcp");
  // the code was traded with the verifier whose S256 is the challenge
  const t = f.seen.token[0];
  assert.equal(createHash("sha256").update(t.code_verifier).digest("base64url"), f.seen.authorize.code_challenge);
  assert.equal(out[0].result.protocolVersion, "2025-11-25");
  assert.equal(bridge.session, "s-1");

  // the notification gets no answer; the SSE answer's messages are all passed on, in order
  await bridge.handle(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }));
  await bridge.handle(JSON.stringify({ jsonrpc: "2.0", id: 2, method: "tools/list" }));
  assert.equal(out.length, 3);
  assert.deepEqual(out[2], { jsonrpc: "2.0", id: 2, result: { tools: [] } });
  const last = f.seen.mcp.at(-1);
  assert.equal(last.session, "s-1");

  // the first token lives 30 s: inside the minute left, the next call refreshes it (rotating the refresh token)
  assert.equal(f.seen.token.length, 2);
  assert.equal(f.seen.token[1].grant_type, "refresh_token");
  assert.equal(f.seen.token[1].refresh_token, "rt-1");
  assert.equal(store.load().refresh_token, "rt-2");
  f.close();
});

test("a gateway that does not answer becomes a JSON-RPC error for the request, not a crash", async () => {
  const out = [];
  const bridge = new Bridge({ url: "http://127.0.0.1:1/mcp", token: async () => "x", write: (m) => out.push(m), log: () => {} });
  await bridge.handle(JSON.stringify({ jsonrpc: "2.0", id: 7, method: "tools/list" }));
  assert.equal(out[0].id, 7);
  assert.match(out[0].error.message, /not reachable/);
});

// npx ownwing mcp: a stdio MCP server for clients that can't speak remote MCP. It signs in to
// OwnWing with the OAuth flow MCP asks for (protected-resource metadata, dynamic client
// registration, authorization code + PKCE on a loopback address, or OwnWing's code page when the
// browser runs on another computer: `--login` over SSH prints an address, the page shows a code, the
// person pastes it here), keeps the tokens in the OS
// keychain (macOS `security`, Linux `secret-tool`) or else a 0600 file, and forwards every
// JSON-RPC message to the gateway at https://mcp.<domain>/mcp (tools/agent/design/mcp.md, docs/mcp.md).
// stdout is the MCP channel: everything meant for a person goes to stderr.
// No dependencies: Node's own modules and its global fetch.
import { spawn, spawnSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import http from "node:http";
import { homedir, hostname } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { createInterface as createPrompt } from "node:readline/promises";

const SCOPE = "mcp";
const KEYCHAIN = "ownwing-mcp";

export function pkce() {
  const verifier = randomBytes(32).toString("base64url");
  return { verifier, challenge: createHash("sha256").update(verifier).digest("base64url") };
}

/** The `data:` payloads of the complete server-sent events in `text`, and what is left over. */
export function parseSse(text) {
  const parts = text.split(/\r?\n\r?\n/);
  const rest = parts.pop();
  const events = [];
  for (const p of parts) {
    const data = p.split(/\r?\n/).filter((l) => l.startsWith("data:")).map((l) => l.slice(5).replace(/^ /, ""));
    if (data.length) events.push(data.join("\n"));
  }
  return { events, rest };
}

/** `https://mcp.<domain>[:port]/mcp`: --url, OWNWING_MCP_URL, else the OwnWing checkout's .env. */
export function resolveUrl(o, { env = process.env, read = (f) => (existsSync(f) ? readFileSync(f, "utf8") : null), cwd = process.cwd(), home = homedir() } = {}) {
  const explicit = o.url || env.OWNWING_MCP_URL;
  if (explicit) {
    const u = explicit.replace(/\/+$/, "");
    return /^https?:\/\/[^/]+\/./.test(u) ? u : `${u}/mcp`;
  }
  for (const dir of [cwd, join(home, "ownwing")]) {
    const text = read(join(dir, ".env"));
    if (text === null) continue;
    const v = Object.fromEntries(text.split("\n").map((l) => l.match(/^([A-Z_][A-Z0-9_]*)=(.*)$/)).filter(Boolean).map((m) => [m[1], m[2].trim()]));
    const host = (v.OWNWING_HOST_MCP || "").replace(/^https?:\/\//, "") || (v.OWNWING_DOMAIN ? `mcp.${v.OWNWING_DOMAIN}` : "");
    if (!host) continue;
    const port = v.OWNWING_HTTPS_PORT && v.OWNWING_HTTPS_PORT !== "443" && !host.includes(":") ? `:${v.OWNWING_HTTPS_PORT}` : "";
    return `https://${host}${port}/mcp`;
  }
  return null;
}

// ------------------------------------------------------------------------------------ tokens

function which(bin) {
  return spawnSync(process.platform === "win32" ? "where" : "which", [bin], { stdio: "ignore" }).status === 0;
}

/** Tokens for one gateway: the OS keychain when there is one, else a file only this user reads. */
export class TokenStore {
  constructor({ name, dir = join(process.env.XDG_CONFIG_HOME || join(homedir(), ".config"), "ownwing"), keychain = true }) {
    this.name = name;
    this.file = join(dir, `mcp-${name.replace(/[^a-z0-9.-]/gi, "_")}.json`);
    this.dir = dir;
    this.keychain = keychain ? (process.platform === "darwin" ? "security" : process.platform === "linux" && which("secret-tool") ? "secret-tool" : null) : null;
  }
  load() {
    if (this.keychain === "security") {
      const r = spawnSync("security", ["find-generic-password", "-s", KEYCHAIN, "-a", this.name, "-w"], { encoding: "utf8" });
      if (r.status === 0) return JSON.parse(r.stdout);
    } else if (this.keychain === "secret-tool") {
      const r = spawnSync("secret-tool", ["lookup", "service", KEYCHAIN, "account", this.name], { encoding: "utf8" });
      if (r.status === 0 && r.stdout) return JSON.parse(r.stdout);
    }
    try {
      return JSON.parse(readFileSync(this.file, "utf8"));
    } catch {
      return null;
    }
  }
  save(tokens) {
    const json = JSON.stringify(tokens);
    if (this.keychain === "security") {
      if (spawnSync("security", ["add-generic-password", "-U", "-s", KEYCHAIN, "-a", this.name, "-w", json], { stdio: "ignore" }).status === 0) return "keychain";
    } else if (this.keychain === "secret-tool") {
      if (spawnSync("secret-tool", ["store", `--label=OwnWing MCP (${this.name})`, "service", KEYCHAIN, "account", this.name], { input: json, stdio: ["pipe", "ignore", "ignore"] }).status === 0) return "keychain";
    }
    mkdirSync(this.dir, { recursive: true, mode: 0o700 });
    // whole or not at all: another bridge may be reading it
    const part = `${this.file}.${process.pid}.part`;
    writeFileSync(part, json, { mode: 0o600 });
    chmodSync(part, 0o600);
    renameSync(part, this.file);
    return this.file;
  }
  /**
   * One bridge at a time: every agent session on this machine runs its own bridge on this one sign-in,
   * and a refresh token works once (OwnWing takes a second use for theft and signs the agent out).
   * A lock whose holder died is taken over after `staleMs`.
   */
  async locked(run, { staleMs = 45_000 } = {}) {
    const lock = `${this.file}.lock`;
    mkdirSync(this.dir, { recursive: true, mode: 0o700 });
    for (;;) {
      try {
        mkdirSync(lock);
        break;
      } catch (e) {
        if (e.code !== "EEXIST") throw e;
      }
      try {
        if (Date.now() - statSync(lock).mtimeMs > staleMs) {
          const gone = `${lock}.${process.pid}`;
          renameSync(lock, gone); // only one of those waiting can
          rmSync(gone, { recursive: true, force: true });
          continue;
        }
      } catch (e) {
        if (e.code !== "ENOENT") throw e;
        continue;
      }
      await new Promise((f) => setTimeout(f, 50 + Math.random() * 100));
    }
    try {
      return await run();
    } finally {
      rmSync(lock, { recursive: true, force: true });
    }
  }
  clear() {
    if (this.keychain === "security") spawnSync("security", ["delete-generic-password", "-s", KEYCHAIN, "-a", this.name], { stdio: "ignore" });
    if (this.keychain === "secret-tool") spawnSync("secret-tool", ["clear", "service", KEYCHAIN, "account", this.name], { stdio: "ignore" });
    rmSync(this.file, { force: true });
  }
}

// ------------------------------------------------------------------------------------ OAuth

async function json(fetchFn, url, init) {
  const r = await fetchFn(url, init);
  if (!r.ok) throw Object.assign(new Error(`${url}: ${r.status} ${(await r.text()).slice(0, 200)}`), { status: r.status });
  return r.json();
}

/** The gateway's resource metadata, then OwnWing's authorization server metadata. */
export async function discover(gatewayUrl, fetchFn = fetch) {
  const origin = new URL(gatewayUrl).origin;
  const resource = await json(fetchFn, `${origin}/.well-known/oauth-protected-resource`);
  const issuer = resource.authorization_servers?.[0];
  if (!issuer) throw new Error("the gateway names no authorization server");
  let meta;
  for (const p of ["/.well-known/oauth-authorization-server", "/.well-known/openid-configuration"]) {
    try {
      meta = await json(fetchFn, issuer.replace(/\/$/, "") + p);
      break;
    } catch {}
  }
  if (!meta) throw new Error(`${issuer} publishes no authorization server metadata`);
  if (!meta.registration_endpoint) throw new Error(`${issuer} does not take dynamic client registration`);
  return { resource: resource.resource || origin, ...meta };
}

/** Whether a browser can open on this machine: not over SSH, and on Linux a display to draw on. */
export function localBrowser(env = process.env, platform = process.platform) {
  if (env.SSH_CONNECTION || env.SSH_CLIENT || env.SSH_TTY) return false;
  if (platform === "darwin" || platform === "win32") return true;
  return Boolean(env.DISPLAY || env.WAYLAND_DISPLAY);
}

/** `<code>#<state>` as OwnWing's code page shows it: the code, if the state is this sign-in's. */
export function pastedCode(text, state) {
  const [code, from] = String(text).trim().split("#");
  return code && from === state ? code : null;
}

/** An error the agent shows as it is (not "the gateway is not reachable"). */
const signInError = (message) => Object.assign(new Error(message), { signIn: true });

function openBrowser(url) {
  const [cmd, args] = process.platform === "darwin" ? ["open", [url]] : process.platform === "win32" ? ["cmd", ["/c", "start", "", url.replace(/&/g, "^&")]] : ["xdg-open", [url]];
  try {
    spawn(cmd, args, { stdio: "ignore", detached: true }).on("error", () => {}).unref();
  } catch {}
}

/**
 * Signs in: registers this client, sends the person to OwnWing, takes the code on a loopback port.
 * With `paste` (a terminal: `--login`), it also registers OwnWing's code page (`<issuer>/agent/code`)
 * and prints the address that ends there, for a browser on another computer: the page shows
 * `<code>#<state>` and the person pastes it here. Whichever comes first wins. Without a terminal and
 * without a browser here (an agent started it over SSH), it says to run `--login`.
 */
export async function login({ gatewayUrl, fetchFn = fetch, open = openBrowser, log = (s) => console.error(s), timeoutMs = 600_000, browser = localBrowser(), paste = null }) {
  if (!browser && !paste) throw signInError("Not signed in to OwnWing, and no browser can open on this machine. In a terminal here, run: npx ownwing mcp --login");
  const meta = await discover(gatewayUrl, fetchFn);
  const { verifier, challenge } = pkce();
  const state = randomBytes(16).toString("base64url");
  const server = http.createServer();
  await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
  const redirect = `http://127.0.0.1:${server.address().port}/callback`;
  const codePage = `${(meta.issuer || new URL(meta.authorization_endpoint).origin).replace(/\/+$/, "")}/agent/code`;
  const prompt = paste ? createPrompt({ input: paste.input, output: paste.output, terminal: false }) : null;
  const stop = new AbortController();
  try {
    const client = await json(fetchFn, meta.registration_endpoint, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        client_name: `OwnWing MCP bridge (${hostname()})`,
        redirect_uris: paste ? [redirect, codePage] : [redirect],
        grant_types: ["authorization_code", "refresh_token"],
        response_types: ["code"],
        token_endpoint_auth_method: "none",
        scope: SCOPE,
      }),
    });
    const code = new Promise((ok, fail) => {
      const t = setTimeout(() => fail(new Error(`no sign-in within ${Math.round(timeoutMs / 60_000)} minutes`)), timeoutMs);
      stop.signal.addEventListener("abort", () => clearTimeout(t));
      server.on("request", (req, res) => {
        const u = new URL(req.url, redirect);
        if (u.pathname !== "/callback") return res.writeHead(404).end();
        const done = (status, text) => res.writeHead(status, { "content-type": "text/plain; charset=utf-8" }).end(text);
        if (u.searchParams.get("state") !== state) return done(400, "This sign-in is not the one the bridge started.");
        if (u.searchParams.get("error")) {
          done(200, "OwnWing did not sign the agent in. You can close this tab.");
          clearTimeout(t);
          return fail(new Error(`OwnWing refused: ${u.searchParams.get("error_description") || u.searchParams.get("error")}`));
        }
        done(200, "Signed in. You can close this tab and go back to your agent.");
        clearTimeout(t);
        ok({ code: u.searchParams.get("code"), redirect });
      });
    });
    code.catch(() => {});
    const authUrl = (to) => {
      const auth = new URL(meta.authorization_endpoint);
      for (const [k, v] of Object.entries({ response_type: "code", client_id: client.client_id, redirect_uri: to, scope: SCOPE, state, code_challenge: challenge, code_challenge_method: "S256", resource: meta.resource })) auth.searchParams.set(k, v);
      return auth.toString();
    };
    const ways = [code];
    if (prompt) {
      log(browser
        ? `Your browser opens to sign in to OwnWing. If it doesn't, or it runs on another device, open this address and paste the code it shows:\n\n  ${authUrl(codePage)}\n`
        : `Open this address in a browser on any device to sign in to OwnWing, then paste the code it shows:\n\n  ${authUrl(codePage)}\n`);
      ways.push((async () => {
        for (;;) {
          const answer = await prompt.question("Code: ", { signal: stop.signal });
          const pasted = pastedCode(answer, state);
          if (pasted) return { code: pasted, redirect: codePage };
          log("That isn't this sign-in's code: paste the whole line the page shows (it has a # in it).");
        }
      })());
    } else {
      log(`Sign in to OwnWing to let this agent in: ${authUrl(redirect)}`);
    }
    if (browser) open(authUrl(redirect));
    const got = await Promise.race(ways);
    stop.abort();
    const tokens = await tokenRequest(fetchFn, meta, { grant_type: "authorization_code", code: got.code, redirect_uri: got.redirect, code_verifier: verifier, client_id: client.client_id, resource: meta.resource });
    return { client_id: client.client_id, token_endpoint: meta.token_endpoint, resource: meta.resource, ...tokens };
  } finally {
    stop.abort();
    prompt?.close();
    server.close();
  }
}

async function tokenRequest(fetchFn, meta, params) {
  const t = await json(fetchFn, meta.token_endpoint, { method: "POST", headers: { "content-type": "application/x-www-form-urlencoded", accept: "application/json" }, body: new URLSearchParams(params), signal: AbortSignal.timeout(30_000) });
  return { access_token: t.access_token, refresh_token: t.refresh_token, expires_at: Math.floor(Date.now() / 1000) + (t.expires_in || 600) };
}

/**
 * A token that is good for at least a minute: refreshed (the refresh token rotates), else a new sign-in.
 * `rejected`: the token the gateway just refused; another bridge may already have saved a newer one.
 */
export async function accessToken({ gatewayUrl, store, fetchFn = fetch, force = false, rejected = null, ...rest }) {
  const good = (x) => x?.access_token && x.expires_at - 60 > Date.now() / 1000 && (!force || (rejected !== null && x.access_token !== rejected));
  let t = store.load();
  if (good(t)) return t.access_token;
  if (t?.refresh_token) {
    const renewed = await store.locked(async () => {
      t = store.load(); // what the bridge before this one saved
      if (good(t)) return t.access_token;
      if (!t?.refresh_token) return null;
      try {
        const r = await tokenRequest(fetchFn, t, { grant_type: "refresh_token", refresh_token: t.refresh_token, client_id: t.client_id, resource: t.resource });
        store.save({ ...t, ...r, refresh_token: r.refresh_token || t.refresh_token });
        return r.access_token;
      } catch (e) {
        if (!(e.status >= 400 && e.status < 500 && e.status !== 429)) throw e; // OwnWing is away: the sign-in may still be good
        console.error(`The saved sign-in is no longer good (${e.message.split("\n")[0]}): signing in again.`);
        return null;
      }
    });
    if (renewed) return renewed;
  }
  t = await login({ gatewayUrl, fetchFn, ...rest });
  store.save(t);
  return t.access_token;
}

// ------------------------------------------------------------------------------------ the bridge

/** One JSON-RPC message in, the gateway's answer(s) out, as the streamable HTTP transport says. */
export class Bridge {
  constructor({ url, token, fetchFn = fetch, write, log = (s) => console.error(s) }) {
    this.url = url;
    this.token = token; // async ({force, rejected}) => access token
    this.fetch = fetchFn;
    this.write = write;
    this.log = log;
    this.session = null;
    this.version = null;
    this.init = null; // the client's own initialize, sent again when the gateway forgets the session
    this.reopening = null;
    this.abort = new AbortController();
  }

  headers(bearer) {
    const h = { "content-type": "application/json", accept: "application/json, text/event-stream", authorization: `Bearer ${bearer}` };
    if (this.session) h["mcp-session-id"] = this.session;
    if (this.version) h["mcp-protocol-version"] = this.version;
    return h;
  }

  fail(msg, text) {
    if (msg && msg.id !== undefined && msg.method) this.write({ jsonrpc: "2.0", id: msg.id, error: { code: -32000, message: text } });
    else this.log(`ownwing mcp: ${text}`);
  }

  async handle(line) {
    let msg;
    try {
      msg = JSON.parse(line);
    } catch {
      return this.log("ownwing mcp: ignored a line that is not JSON");
    }
    if (msg.method === "initialize") this.init = msg;
    let r;
    try {
      const used = this.session;
      r = await this.send(msg);
      // 404 with a session: the gateway closed it (idle, or restarted); the transport says to start another
      if (r.status === 404 && used && msg.method !== "initialize" && (await this.reopen(used))) r = await this.send(msg);
    } catch (e) {
      return this.fail(msg, e.signIn ? e.message : `the OwnWing gateway is not reachable: ${e.message}`);
    }
    const sid = r.headers.get("mcp-session-id");
    if (sid) this.session = sid;
    if (r.status === 202 || r.status === 204) return;
    if (!r.ok && !(r.headers.get("content-type") || "").includes("json")) return this.fail(msg, `the OwnWing gateway answered ${r.status}`);
    const type = r.headers.get("content-type") || "";
    if (type.includes("text/event-stream")) await this.stream(r, msg);
    else this.emit(await r.json(), msg);
  }

  async send(msg) {
    const bearer = await this.token({});
    const r = await this.post(msg, bearer);
    return r.status === 401 ? this.post(msg, await this.token({ force: true, rejected: bearer })) : r;
  }

  /** A new session in place of `old`, once however many calls found it gone; the client never notices. */
  reopen(old) {
    if (this.reopening) return this.reopening;
    if (this.session !== old) return Promise.resolve(!!this.session);
    if (!this.init) return Promise.resolve(false);
    this.reopening ??= (async () => {
      this.session = null;
      const r = await this.send({ ...this.init, id: "ownwing-reopen" });
      const sid = r.headers.get("mcp-session-id");
      await r.text();
      if (!r.ok || !sid) return false;
      this.session = sid;
      await (await this.send({ jsonrpc: "2.0", method: "notifications/initialized" })).text();
      // the apps may have changed meanwhile (one added, a grant edited)
      this.write({ jsonrpc: "2.0", method: "notifications/tools/list_changed" });
      return true;
    })().finally(() => (this.reopening = null));
    return this.reopening;
  }

  post(msg, bearer) {
    return this.fetch(this.url, { method: "POST", headers: this.headers(bearer), body: JSON.stringify(msg), signal: this.abort.signal });
  }

  emit(body, request) {
    for (const m of Array.isArray(body) ? body : [body]) {
      if (m?.result?.protocolVersion && request?.method === "initialize") this.version = m.result.protocolVersion;
      this.write(m);
    }
  }

  async stream(r, request) {
    const decoder = new TextDecoder();
    let buf = "";
    for await (const chunk of r.body) {
      buf += decoder.decode(chunk, { stream: true });
      const { events, rest } = parseSse(buf);
      buf = rest;
      for (const e of events) {
        try {
          this.emit(JSON.parse(e), request);
        } catch {}
      }
    }
  }

  /** The server's own messages (list changes, resource updates) once a session exists; best effort. */
  async listen() {
    while (!this.abort.signal.aborted) {
      if (!this.session) {
        await new Promise((ok) => setTimeout(ok, 500));
        continue;
      }
      try {
        const bearer = await this.token({});
        const r = await this.fetch(this.url, { method: "GET", headers: { ...this.headers(bearer), accept: "text/event-stream" }, signal: this.abort.signal });
        if (r.status === 405) return;
        if (r.ok && r.body) await this.stream(r, null);
      } catch {}
      await new Promise((ok) => setTimeout(ok, 2000));
    }
  }
}

export async function runMcp(o) {
  const gatewayUrl = resolveUrl(o);
  if (!gatewayUrl) {
    console.error("ownwing mcp: where is the gateway? --url https://mcp.<domain>/mcp, or run it in OwnWing's folder (it reads .env).");
    process.exit(1);
  }
  const store = new TokenStore({ name: new URL(gatewayUrl).host });
  if (o.logout) {
    store.clear();
    console.error(`Signed out of ${gatewayUrl} on this machine. Revoke the agent for good in OwnWing › Connected agents.`);
    return;
  }
  const token = ({ force, rejected } = {}) => accessToken({ gatewayUrl, store, force, rejected });
  if (o.login) {
    // a terminal: the code page too, for a browser on another computer
    const paste = process.stdin.isTTY ? { input: process.stdin, output: process.stderr } : null;
    await accessToken({ gatewayUrl, store, force: true, paste });
    console.error(`Signed in to ${gatewayUrl}.`);
    return;
  }
  const bridge = new Bridge({ url: gatewayUrl, token, write: (m) => process.stdout.write(`${JSON.stringify(m)}\n`) });
  const pending = new Set();
  const rl = createInterface({ input: process.stdin });
  rl.on("line", (line) => {
    if (!line.trim()) return;
    const p = bridge.handle(line).finally(() => pending.delete(p));
    pending.add(p);
  });
  bridge.listen();
  await new Promise((ok) => rl.on("close", ok));
  await Promise.allSettled([...pending]);
  bridge.abort.abort();
}

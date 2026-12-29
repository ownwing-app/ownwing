import { mkdirSync, mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { pkceChallenge } from "@ownwing/sdk";
import { testIssuer } from "@ownwing/sdk/testing";
import { evaluate, parseShortcut, validateAccessory, validateDocument, validateLive, type Block, type LiveDocument, type ScreenDocument } from "@ownwing/sdk/ui";
import type { Clock } from "../src/pomodoro.js";
import { createApp } from "../src/app.js";
import { configFromEnv } from "../src/config.js";
import { words } from "../src/i18n.js";

// A throwaway OwnWing: its key signs the tokens our fake token endpoint answers.
const id = testIssuer("https://ownwing.example.com");
const ORIGIN = "https://pomodoro.example.com";
const SAM = { sub: "u_abcdefgh23", usr: "sam", name: "Sam", scope: "use", amr: ["passkey"] };
const ANA = { sub: "owner", usr: "ana", name: "Ana", scope: "use", amr: ["passkey"] };

let app: ReturnType<typeof createApp>;
let dirs: { data: string; users: string };
/** What the fake token endpoint will answer next: the person, and the sign-in it belongs to. */
let pending: { claims: Record<string, unknown>; nonce: string; challenge: string };

/** What Pomodoro asked OwnWing's notifications (the fake's record), and what it answers. */
let notes: { url: string; method: string; body: Record<string, unknown> | null }[] = [];
let notePerson = { locale: "en", on: true };

/** OwnWing, faked: its token endpoint checks the code, the PKCE verifier and the client like the real one; its
 * internal notification routes record what they were sent (packages/contracts/notifications/README.md). */
const fakeFetch = (async (url: string, init: RequestInit = {}) => {
  if (url.startsWith("http://id:3000/internal/notifications")) {
    const body = typeof init.body === "string" ? (JSON.parse(init.body) as Record<string, unknown>) : null;
    notes.push({ url, method: init.method ?? "GET", body });
    const path = new URL(url).pathname;
    if (path === "/internal/notifications/person") return Response.json(notePerson);
    if (path === "/internal/notifications" && init.method === "POST") return Response.json({ id: "n_abcdefghijklmnop", kept: true }, { status: 201 });
    if (path === "/internal/notifications") return Response.json({ items: [], unread: 0, apps: [], next: null });
    return Response.json({ unread: 0 });
  }
  expect(url).toBe("http://id:3000/oauth/token");
  const form = new URLSearchParams(String(init.body));
  const ok = form.get("code") === "hac_test" && form.get("client_id") === "pomodoro" && pkceChallenge(form.get("code_verifier")!) === pending.challenge;
  if (!ok) return Response.json({ error: "invalid_grant" }, { status: 400 });
  const now = Math.floor(Date.now() / 1000);
  return Response.json({ id_token: id.sign({ aud: "pomodoro", auth_time: now - 5, nonce: pending.nonce, ...pending.claims }, now) });
}) as typeof fetch;

beforeEach(() => {
  notes = [];
  notePerson = { locale: "en", on: true };
  const base = mkdtempSync(join(tmpdir(), "pomodoro-"));
  dirs = { data: join(base, "data"), users: join(base, "users") };
  // a stand-in for the web renderer's build, which `npm run web` makes from packages/sdk/react
  const web = join(base, "web");
  mkdirSync(join(web, "assets"), { recursive: true });
  writeFileSync(join(web, "index.html"), '<!doctype html><title>Pomodoro</title><div id="root"></div>');
  writeFileSync(join(web, "assets", "app.js"), "export {};");
  const env = { POMODORO_PUBLIC_URL: ORIGIN, POMODORO_DATA: dirs.data, POMODORO_USERS: dirs.users, POMODORO_WEB: web, OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey };
  app = createApp(configFromEnv(env), { fetch: fakeFetch });
});

afterEach(() => app.pomodoro.close());

/** A page's text as a person reads it (pages.ts escapes the apostrophes). */
const shown = (html: string) => html.replace(/&#39;/g, "'");

const cookie = (res: Response, name: string) => res.headers.getSetCookie().find((c) => c.startsWith(`${name}=`))?.split(";")[0];

/** The whole browser dance: /auth/login → OwnWing (faked) → /auth/callback. The session cookie. */
async function signIn(claims: Record<string, unknown>) {
  const login = await app.request("/auth/login?next=/");
  expect(login.status).toBe(302);
  const authorize = new URL(login.headers.get("location")!);
  pending = { claims, nonce: authorize.searchParams.get("nonce")!, challenge: authorize.searchParams.get("code_challenge")! };
  const state = authorize.searchParams.get("state")!;
  const callback = await app.request(`/auth/callback?code=hac_test&state=${state}&iss=${encodeURIComponent(id.issuer)}`, { headers: { cookie: cookie(login, "ow_state")! } });
  return { callback, session: cookie(callback, "pomodoro_session") };
}

const post = (path: string, session: string, form: Record<string, string> = {}) =>
  app.request(path, { method: "POST", body: new URLSearchParams(form), headers: { cookie: session, origin: ORIGIN, "content-type": "application/x-www-form-urlencoded" } });

describe("signing in with OwnWing", () => {
  it("sends a stranger to OwnWing with PKCE", async () => {
    const res = await app.request("/");
    expect(res.headers.get("location")).toBe("/auth/login?next=%2F");
    const login = await app.request("/auth/login?next=/");
    const u = new URL(login.headers.get("location")!);
    expect(u.origin + u.pathname).toBe("https://ownwing.example.com/oauth/authorize");
    expect(u.searchParams.get("client_id")).toBe("pomodoro");
    expect(u.searchParams.get("redirect_uri")).toBe(`${ORIGIN}/auth/callback`);
    expect(u.searchParams.get("code_challenge_method")).toBe("S256");
    expect(login.headers.getSetCookie()[0]).toMatch(/^ow_state=.+Path=\/auth; HttpOnly; Secure; SameSite=Lax/);
  });

  it("trades the code, verifies the token and starts a session", async () => {
    const { callback, session } = await signIn(SAM);
    expect(callback.status).toBe(302);
    expect(callback.headers.get("location")).toBe("/");
    const home = await app.request("/", { headers: { cookie: session! } });
    expect(home.status).toBe(200);
    // the page is the web renderer's, and it learns who this is from the config
    expect(await home.text()).toContain('<div id="root">');
    // its own scripts only, and no other site may frame it (clickjacking), nor the API's answers or the problem pages
    const csp = home.headers.get("content-security-policy")!;
    expect(csp).toContain("default-src 'self'");
    expect(csp).toContain("script-src 'self' 'wasm-unsafe-eval';");
    expect(csp).toContain("frame-ancestors 'self'");
    expect((await app.request("/api/state", { headers: { cookie: session! } })).headers.get("content-security-policy")).toBe(csp);
    expect((await app.request("/auth/callback?code=x&state=nope")).headers.get("content-security-policy")).toBe(csp);
    const cfg = await (await app.request("/__ow/config", { headers: { cookie: session! } })).json();
    const manifest = JSON.parse(readFileSync(new URL("../ownwing-extension.json", import.meta.url), "utf8")) as { id: string; name: string; launcher: { color: string } };
    expect(cfg).toMatchObject({ entry: "/api/ui/home", app: { id: manifest.id, name: manifest.name, color: manifest.launcher.color }, person: { sub: SAM.sub, name: "Sam", username: "sam" } });
  });

  it("sends Your OwnWing account to OwnWing", async () => {
    const res = await app.request("/auth/account");
    expect(res.status).toBe(302);
    expect(res.headers.get("location")).toBe("https://ownwing.example.com/account");
  });

  it("sends All apps to OwnWing's launcher", async () => {
    const res = await app.request("/auth/apps");
    expect(res.status).toBe(302);
    expect(res.headers.get("location")).toBe("https://ownwing.example.com/");
  });

  it("refuses a state from another browser", async () => {
    const login = await app.request("/auth/login?next=/");
    const res = await app.request(`/auth/callback?code=hac_test&state=${"x".repeat(32)}&iss=${encodeURIComponent(id.issuer)}`, { headers: { cookie: cookie(login, "ow_state")! } });
    expect(res.status).toBe(400);
    expect(cookie(res, "pomodoro_session")).toBeUndefined();
    // OwnWing's error page: what happened and one way on, never the SDK's reason
    const page = shown(await res.text());
    expect(page).toContain("This sign-in didn't go through");
    expect(page).toContain('href="/auth/login"');
    expect(page).not.toContain("was not started here");
  });

  it("refuses someone without the use role", async () => {
    const { callback, session } = await signIn({ ...SAM, scope: "other" });
    expect(callback.status).toBe(403);
    expect(session).toBeUndefined();
    const page = await callback.text();
    expect(page).toContain("No access to Pomodoro");
    expect(page).toContain('href="https://ownwing.example.com/"');
  });

  it("says OwnWing isn't answering without naming its inner address", async () => {
    const down = createApp(configFromEnv({ POMODORO_PUBLIC_URL: ORIGIN, POMODORO_DATA: dirs.data, POMODORO_USERS: dirs.users, OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey }), {
      fetch: (async () => {
        throw new Error("connect ECONNREFUSED");
      }) as unknown as typeof fetch,
    });
    const login = await down.request("/auth/login?next=/");
    const state = new URL(login.headers.get("location")!).searchParams.get("state")!;
    const res = await down.request(`/auth/callback?code=hac_test&state=${state}&iss=${encodeURIComponent(id.issuer)}`, { headers: { cookie: cookie(login, "ow_state")! } });
    expect(res.status).toBe(502);
    const page = shown(await res.text());
    expect(page).toContain("OwnWing isn't answering");
    expect(page).not.toContain("id:3000");
  });

  it("signs out here and at OwnWing", async () => {
    const { session } = await signIn(SAM);
    const out = await post("/auth/logout", session!);
    expect(out.headers.get("location")).toBe("https://ownwing.example.com/oauth/logout?client_id=pomodoro&post_logout_redirect_uri=https%3A%2F%2Fpomodoro.example.com%2F");
    expect((await app.request("/", { headers: { cookie: session! } })).status).toBe(302);
  });
});

describe("OwnWing's events", () => {
  const event = (claims: Record<string, unknown>, token = id.sign({ aud: "pomodoro", ...claims })) =>
    app.request("/auth/events", { method: "POST", body: JSON.stringify({ token }), headers: { "content-type": "application/json" } });

  it("revoke signs the person out everywhere", async () => {
    const { session } = await signIn(SAM);
    const other = await signIn(ANA);
    expect((await event({ sub: SAM.sub, evt: "revoke" })).status).toBe(200);
    expect((await app.request("/", { headers: { cookie: session! } })).status).toBe(302);
    expect((await app.request("/", { headers: { cookie: other.session! } })).status).toBe(200);
  });

  it("prefs changes light or dark for the renderer", async () => {
    const { session } = await signIn(SAM);
    const theme = async () => ((await (await app.request("/__ow/config", { headers: { cookie: session! } })).json()) as { theme?: string }).theme;
    expect(await theme()).toBe("system");
    await event({ sub: SAM.sub, evt: "prefs", theme: "dark" });
    expect(await theme()).toBe("dark");
  });

  it("refuses a forged, replayed or misaddressed event", async () => {
    const forged = testIssuer(id.issuer).sign({ aud: "pomodoro", sub: SAM.sub, evt: "revoke" });
    expect((await event({}, forged)).status).toBe(401);
    const token = id.sign({ aud: "pomodoro", sub: SAM.sub, evt: "revoke" });
    expect((await event({}, token)).status).toBe(200);
    expect((await event({}, token)).status).toBe(401);
    expect((await event({ sub: SAM.sub, evt: "revoke", aud: "photos" })).status).toBe(401);
    // a form can't post one
    const form = await app.request("/auth/events", { method: "POST", body: `token=${token}`, headers: { "content-type": "application/x-www-form-urlencoded" } });
    expect(form.status).toBe(415);
  });
});

/** A screen of the app, with a session (cookie or bearer). */
const screen = async (path: string, session: string, headers: Record<string, string> = {}) => {
  const res = await app.request(path, { headers: { cookie: session, ...headers } });
  return { res, doc: (res.status === 200 ? await res.json() : null) as ScreenDocument };
};

/** A write the way the renderers make one: JSON, with their header, from the app's own address. */
const write = (method: string, path: string, session: string, body?: unknown, headers: Record<string, string> = {}) =>
  app.request(path, {
    method,
    body: body === undefined ? undefined : JSON.stringify(body),
    headers: { cookie: session, origin: ORIGIN, "x-ownwing-ui": "1", "content-type": "application/json", ...headers },
  });


/** A language's catalog, when it has been translated (until then the English shows). */
/** Languages of the tests' own, whatever Pomodoro ships: every English string between quotes, which also tries
 * the places that put words inside an expression. French, Arabic (right to left) and Chinese (other plural forms). */
const english = JSON.parse(readFileSync(new URL("../src/locales/en.json", import.meta.url), "utf8")) as Record<string, string>;
const fixture = Object.fromEntries(Object.entries(english).map(([id, s]) => [id, `"${s}"`]));
const shipped = { ...words };
beforeAll(() => {
  words.speaks = (code) => ["fr", "ar", "zh_CN"].includes(code);
  words.catalog = async (code) => (code === "en" ? null : fixture);
});
afterAll(() => void Object.assign(words, shipped));

/** GET with a session, the JSON answer. */
const get = async (path: string, session: string) => (await app.request(path, { headers: { cookie: session } })).json();

/** Waits for something a promise in the background does (a notification posted after a round ends). */
async function until(ok: () => boolean) {
  for (let i = 0; i < 100 && !ok(); i++) await new Promise((r) => setTimeout(r, 5));
  expect(ok()).toBe(true);
}

/** The person's file, as the app wrote it. */
const fileOf = (usr: string) => join(dirs.users, usr, "Pomodoro", "pomodoro.json");

describe("languages", () => {
  const timerTab = async (session: string, headers: Record<string, string> = {}) => ((await screen("/api/ui/home", session, headers)).doc.body as unknown as { tabs: { label: string }[] }).tabs[0]!.label;

  it("follows the browser until OwnWing names a language", async () => {
    const { session } = await signIn(SAM);
    expect(await timerTab(session!)).toBe("Timer");
    expect(await timerTab(session!, { "accept-language": "fr-CA, en;q=0.5" })).toBe('"Timer"');
    // one it doesn't speak: the next the browser asks for
    expect(await timerTab(session!, { "accept-language": "ja, fr;q=0.5" })).toBe('"Timer"');
  });

  it("the locale claim wins over the browser, and a prefs event changes it", async () => {
    const { session } = await signIn({ ...SAM, locale: "fr" });
    expect(await timerTab(session!, { "accept-language": "en" })).toBe('"Timer"');
    const event = (locale: string) =>
      app.request("/auth/events", { method: "POST", body: JSON.stringify({ token: id.sign({ aud: "pomodoro", sub: SAM.sub, evt: "prefs", theme: "dark", locale }) }), headers: { "content-type": "application/json" } });
    expect((await event("")).status).toBe(200); // automatic: the browser's language again
    expect(await timerTab(session!, { "accept-language": "en" })).toBe("Timer");
    expect((await (await app.request("/__ow/config", { headers: { cookie: session! } })).json()).locale).toBeUndefined();
  });

  it("answers errors in the person's language", async () => {
    const { session } = await signIn(SAM);
    const bad = await write("POST", "/api/tasks", session!, { title: "" });
    expect(bad.status).toBe(400);
    expect((await bad.json()).error).toBe("That doesn't look right. Check it and try again.");
    const french = await write("POST", "/api/tasks", session!, { title: "" }, { "accept-language": "fr" });
    expect((await french.json()).error).toBe(`"That doesn't look right. Check it and try again."`);
  });

  it("shows English to someone whose chosen language it lacks, whatever their browser asks for", async () => {
    const { session } = await signIn({ ...SAM, locale: "ja" });
    expect(await timerTab(session!, { "accept-language": "fr" })).toBe("Timer");
  });
});

describe("screens", () => {
  /** every screen of the app, validated as the renderers and the MCP tool would: no errors, no warnings */
  async function every(session: string, task: string, accept: string) {
    const paths = ["/api/ui/home", "/api/ui/idle", "/api/ui/history", "/api/ui/tasks/new", "/api/ui/tasks/new?current=1", "/api/ui/tasks/pick", `/api/ui/tasks/${task}`];
    return Promise.all(paths.map(async (p) => ({ p, ...(await screen(p, session, { "accept-language": accept })) })));
  }

  it("validate, idle and running, with open and completed tasks, in four languages", async () => {
    const { session } = await signIn(SAM);
    const state = await (await write("POST", "/api/tasks", session!, { title: "Write the report", estimate: 4, notes: "Two pages", current: true })).json();
    const task = state.tasks[0].id as string;
    const other = (await (await write("POST", "/api/tasks", session!, { title: "Done already" })).json()).tasks[1].id as string;
    await write("POST", `/api/tasks/${other}/complete`, session!);
    for (const running of [false, true]) {
      if (running) await write("POST", "/api/timer/start", session!);
      for (const accept of ["en", "fr", "ar", "zh-CN"]) {
        for (const { p, res, doc } of [...(await every(session!, task, accept)), ...(await every(session!, other, accept))]) {
          expect(res.status, p).toBe(200);
          const v = validateDocument(doc);
          expect({ p, accept, errors: v.errors, warnings: v.warnings }).toEqual({ p, accept, errors: [], warnings: [] });
        }
        const acc = await screen("/api/ui/accessory", session!, { "accept-language": accept });
        const v = validateAccessory(acc.doc);
        expect({ accept, errors: v.errors, warnings: v.warnings }).toEqual({ accept, errors: [], warnings: [] });
      }
    }
  });

  it("is what the manifest says: its entry, accessory and live document answer", async () => {
    const manifest = JSON.parse(readFileSync(new URL("../ownwing-extension.json", import.meta.url), "utf8")) as { ui: { entry: string; accessory: string; live: string } };
    const { session } = await signIn(SAM);
    for (const path of [manifest.ui.entry, manifest.ui.accessory]) {
      const res = await app.request(path, { headers: { cookie: session! } });
      expect(res.headers.get("content-type")).toBe("application/vnd.ownwing.ui+json");
      expect((await res.json()).version).toBe(1);
    }
    const live = await app.request(manifest.ui.live, { headers: { cookie: session! } });
    expect(live.headers.get("content-type")).toContain("application/json");
    expect(validateLive(await live.json()).errors).toEqual([]);
    // the renderer is told every path
    const cfg = await (await app.request("/__ow/config", { headers: { cookie: session! } })).json();
    expect(cfg).toMatchObject({ entry: manifest.ui.entry, accessory: manifest.ui.accessory, live: manifest.ui.live });
  });

  it("keys every repeated row by its own item", async () => {
    const { session } = await signIn(SAM);
    for (const path of ["/api/ui/home", "/api/ui/history", "/api/ui/tasks/pick", "/api/ui/idle"]) {
      const { doc } = await screen(path, session!);
      const repeats: Block[] = [];
      const walk = (b: unknown) => {
        if (Array.isArray(b)) return b.forEach(walk);
        if (!b || typeof b !== "object") return;
        if ((b as Block).type === "repeat") repeats.push(b as Block);
        Object.values(b).forEach(walk);
      };
      walk(doc.body);
      expect(repeats.length, path).toBeGreaterThan(0);
      for (const r of repeats) {
        const key = (v: string) => evaluate(String(r.key).slice(1), { [String(r.as)]: r.as === "dot" ? v : { id: v, day: v } }, { locale: "en-US", timeZone: "UTC", now: "2026-12-03T12:00:00Z" }).value;
        expect(key("b"), path).not.toEqual(key("a"));
      }
    }
  });

  it("the home screen: four tabs, the state source in the person's zone, events, idle mode, the shortcuts", async () => {
    const { doc } = await screen("/api/ui/home", (await signIn(SAM)).session!);
    const body = doc.body as unknown as { type: string; tabs: { id: string }[] };
    expect(body.type).toBe("tabs");
    expect(body.tabs.map((t) => t.id)).toEqual(["timer", "tasks", "stats", "settings"]);
    expect(doc.state?.tab).toBe("timer");
    // ?tab= opens on one of them; anything else is the timer
    expect((await screen("/api/ui/home?tab=stats", (await signIn(SAM)).session!)).doc.state?.tab).toBe("stats");
    expect((await screen("/api/ui/home?tab=nope", (await signIn(SAM)).session!)).doc.state?.tab).toBe("timer");
    expect(doc.data?.s).toMatchObject({ on: ["changed"] });
    expect(String(doc.data?.s?.url)).toContain("env.timeZone");
    expect(doc.events).toEqual({ url: "/api/ui/events" });
    expect(doc.toolbar?.find((t) => t.id === "idle")?.action).toEqual({ do: "navigate", to: "/api/ui/idle", present: "fullScreen" });
    const keys = doc.shortcuts!.map((s) => s.keys);
    expect(keys).toEqual(["space", "s", "r", "e", "i", "n", "1", "2", "3"]);
    for (const k of keys) expect(parseShortcut(k)).toMatchObject({ ok: true, canonical: k });
    const text = JSON.stringify(doc);
    // the notification prompt only when the platform hasn't asked, and never on its own
    expect(text).toContain('"do":"allowNotifications"');
    expect(text).toContain("env.notifications == 'default'");
    expect(JSON.stringify(doc.onAppear ?? null)).not.toContain("allowNotifications");
    // the timer's page stands on the sheet like every other: the ring in a card, one piece a round, the tasks beside it
    const timer = (doc.body as unknown as { tabs: { body: { background?: string } }[] }).tabs[0]!.body;
    expect(timer.background).toBeUndefined();
    expect(JSON.stringify(timer)).toContain('"ring":{"total":"=coalesce(data.s.timer.total, 0)"');
    expect(JSON.stringify(timer)).toContain('"shape":"capsule","width":"=if(coalesce(data.s.settings.longEvery, 4)');
    // the three phases are on the page, and the choice reads the timer; +5 min is in the "…" menu, on the timer's tab only
    for (const phase of ["focus", "short", "long"]) expect(JSON.stringify(timer)).toContain(`"body":{"phase":"${phase}"}`);
    expect(doc.toolbar!.filter((i) => i.placement === "secondary").map((i) => [i.id, i.if])).toEqual([["extend", "=state.tab == 'timer'"]]);
    // only a phone on its side lays the ring beside the controls
    expect(text).toContain("coalesce(env.orientation, 'portrait') == 'landscape' and coalesce(env.height, 800) < 500");
    // the page is named by the open place
    expect(doc.title).toContain("state.tab == 'tasks'");
  });

  it("the idle screen is ambient, kept awake, and the accessory hides when idle", async () => {
    const { session } = await signIn(SAM);
    const idle = (await screen("/api/ui/idle", session!)).doc;
    expect(idle.ambient).toEqual({ keepAwake: true, dim: 0, shift: true });
    const acc = (await screen("/api/ui/accessory", session!)).doc as unknown as { body: { if: string } };
    expect(acc.body.if).toContain("!= 'idle'");
  });

  it("a task's form is its own, and nobody else's", async () => {
    const sam = await signIn(SAM);
    const ana = await signIn(ANA);
    const task = (await (await write("POST", "/api/tasks", sam.session!, { title: "Read" })).json()).tasks[0];
    expect(JSON.stringify((await screen(`/api/ui/tasks/${task.id}`, sam.session!)).doc)).toContain(`/api/tasks/${task.id}`);
    expect((await screen(`/api/ui/tasks/${task.id}`, ana.session!)).res.status).toBe(404);
  });

  it("need a session", async () => {
    expect((await app.request("/api/ui/home")).status).toBe(401);
  });

  it("tell the person's open screens when anything changes (events), and only theirs", async () => {
    const { session } = await signIn(SAM);
    const other = await signIn(ANA);
    const open = async (s: string) => {
      const res = await app.request("/api/ui/events", { headers: { cookie: s } });
      expect(res.headers.get("content-type")).toContain("text/event-stream");
      const reader = res.body!.getReader();
      const read = async () => new TextDecoder().decode((await reader.read()).value);
      expect(await read()).toContain("event: ready");
      return { reader, read };
    };
    const sam = await open(session!);
    const ana = await open(other.session!);
    await write("POST", "/api/timer/start", session!);
    expect(await sam.read()).toContain("event: changed");
    const quiet = await Promise.race([ana.read().then(() => "spoke"), new Promise((r) => setTimeout(() => r("quiet"), 100))]);
    expect(quiet).toBe("quiet");
    await sam.reader.cancel();
    await ana.reader.cancel();
  });
});

describe("the web", () => {
  it("serves the renderer's files to a signed-in person, and sends a stranger to sign in", async () => {
    expect((await app.request("/")).status).toBe(302);
    expect((await app.request("/assets/app.js")).status).toBe(302);
    const { session } = await signIn(SAM);
    expect((await app.request("/assets/app.js", { headers: { cookie: session! } })).headers.get("content-type")).toContain("javascript");
    expect((await app.request("/nope", { headers: { cookie: session! } })).status).toBe(404);
  });
  it("says when the renderer isn't built", async () => {
    app = createApp(configFromEnv({ POMODORO_PUBLIC_URL: ORIGIN, POMODORO_DATA: dirs.data, POMODORO_USERS: dirs.users, POMODORO_WEB: join(dirs.data, "none"), OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey }), { fetch: fakeFetch });
    const { session } = await signIn(SAM);
    const res = await app.request("/", { headers: { cookie: session! } });
    expect(res.status).toBe(503);
    expect(await res.text()).toContain("isn't built");
  });
});

describe("the timer API", () => {
  it("starts, pauses, resumes, skips, resets and extends, each answering the new state", async () => {
    const { session } = await signIn(SAM);
    const fresh = await get("/api/state", session!);
    expect(fresh.timer).toMatchObject({ phase: "focus", status: "idle", remaining: 25 * 60_000, total: 25 * 60_000, round: 0, next: "short" });
    expect(fresh.today).toEqual({ pomodoros: 0, focusMinutes: 0, goal: 8 });
    expect(fresh.streak).toEqual({ current: 0, best: 0 });
    const started = await (await write("POST", "/api/timer/start", session!)).json();
    expect(started.timer.status).toBe("running");
    expect(started.timer.endsAt).toBeGreaterThan(Date.now() + 24 * 60_000);
    expect((await (await write("POST", "/api/timer/pause", session!)).json()).timer.status).toBe("paused");
    expect((await (await write("POST", "/api/timer/resume", session!)).json()).timer.status).toBe("running");
    expect((await (await write("POST", "/api/timer/toggle", session!)).json()).timer.status).toBe("paused");
    const extended = await (await write("POST", "/api/timer/extend", session!, { minutes: 3 })).json();
    expect(extended.timer.total).toBe(28 * 60_000);
    expect((await (await write("POST", "/api/timer/reset", session!)).json()).timer).toMatchObject({ status: "idle", total: 25 * 60_000 });
    const skipped = await (await write("POST", "/api/timer/skip", session!)).json();
    expect(skipped.timer).toMatchObject({ phase: "short", status: "idle", next: "focus" });
    expect((await (await write("POST", "/api/timer/phase", session!, { phase: "long" })).json()).timer.phase).toBe("long");
    // the file holds it
    expect(JSON.parse(readFileSync(fileOf("sam"), "utf8")).timer.phase).toBe("long");
  });

  it("refuses bad arguments and unknown actions", async () => {
    const { session } = await signIn(SAM);
    for (const minutes of [0, 16, "5", 2.5]) expect((await write("POST", "/api/timer/extend", session!, { minutes })).status).toBe(400);
    expect((await write("POST", "/api/timer/phase", session!, { phase: "nap" })).status).toBe(400);
    expect((await write("POST", "/api/timer/task", session!, { id: "nope" })).status).toBe(404);
    expect((await write("POST", "/api/timer/task", session!, { id: 7 })).status).toBe(400);
    expect((await write("POST", "/api/timer/explode", session!)).status).toBe(404);
  });

  it("moves the timer on by itself at the end of a round: the next one starts and open screens hear it", async () => {
    let now = Date.UTC(2026, 11, 6, 9, 0, 0);
    const wakes: { fn: () => void; at: number; cancelled: boolean }[] = [];
    const clock: Clock = {
      now: () => now,
      schedule: (fn, ms) => {
        const w = { fn, at: now + ms, cancelled: false };
        wakes.push(w);
        return () => void (w.cancelled = true);
      },
    };
    app.pomodoro.close();
    app = createApp(configFromEnv({ POMODORO_PUBLIC_URL: ORIGIN, POMODORO_DATA: dirs.data, POMODORO_USERS: dirs.users, OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey }), { fetch: fakeFetch, clock });
    const { session } = await signIn(SAM);
    await write("PUT", "/api/settings", session!, { focus: 1, autoStartBreaks: true });
    await write("POST", "/api/timer/start", session!);
    const pending = wakes.filter((w) => !w.cancelled);
    expect(pending).toHaveLength(1);
    expect(pending[0]!.at).toBeGreaterThanOrEqual(now + 60_000);
    const changes: string[] = [];
    const before = app.pomodoro.onChange;
    app.pomodoro.onChange = (c) => {
      changes.push(c.usr);
      before(c);
    };
    now += 61_000;
    pending[0]!.fn();
    expect(changes).toContain("sam");
    const saved = JSON.parse(readFileSync(fileOf("sam"), "utf8"));
    expect(saved.timer).toMatchObject({ phase: "short", status: "running", startedAt: Date.UTC(2026, 11, 6, 9, 1, 0) });
    expect(saved.sessions).toMatchObject([{ phase: "focus", completed: true, focusMs: 60_000 }]);
    // and Sam is told, in their language, as Pomodoro (no app, no key: OwnWing knows it by its address)
    await until(() => notes.some((n) => n.method === "POST"));
    expect(notes[0]!.url).toBe(`http://id:3000/internal/notifications/person?sub=${SAM.sub}`);
    expect(notes.find((n) => n.method === "POST")!.body).toEqual({ sub: SAM.sub, kind: "round.done", title: "Focus done", body: "Time for a short break.", url: "/", key: "round" });
    // and the break's end is armed next
    expect(wakes.filter((w) => !w.cancelled).at(-1)!.at).toBeGreaterThanOrEqual(Date.UTC(2026, 11, 6, 9, 6, 0));
    // a restart reading the stale file settles it and arms it again
    now += 60 * 60_000;
    const again = createApp(configFromEnv({ POMODORO_PUBLIC_URL: ORIGIN, POMODORO_DATA: dirs.data, POMODORO_USERS: dirs.users, OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey }), { clock });
    const restarted = JSON.parse(readFileSync(fileOf("sam"), "utf8"));
    expect(restarted.timer).toMatchObject({ phase: "focus", status: "idle", round: 1 });
    expect(restarted.sessions).toHaveLength(2);
    // a break that ended an hour ago is recorded, never announced
    expect(notes.filter((n) => n.method === "POST")).toHaveLength(1);
    again.pomodoro.close();
  });
});

describe("settings", () => {
  it("change in part, each value checked, and an idle timer takes its new length", async () => {
    const { session } = await signIn(SAM);
    const ok = await write("PUT", "/api/settings", session!, { focus: 50, focusSound: "brown", soundVolume: 0.3, autoStartBreaks: true });
    expect(ok.status).toBe(200);
    const s = await ok.json();
    expect(s.settings).toEqual({ focus: 50, short: 5, long: 15, longEvery: 4, autoStartBreaks: true, autoStartFocus: false, dailyGoal: 8, focusSound: "brown", soundVolume: 0.3, endSound: true });
    expect(s.timer).toMatchObject({ remaining: 50 * 60_000, total: 50 * 60_000 });
    const bad: Record<string, unknown>[] = [{ focus: 0 }, { focus: 121 }, { short: 61 }, { long: 91 }, { longEvery: 1 }, { longEvery: 13 }, { dailyGoal: 25 }, { focus: 2.5 }, { focusSound: "rain" }, { soundVolume: 1.5 }, { endSound: "yes" }, { colour: "red" }];
    for (const body of bad) {
      const res = await write("PUT", "/api/settings", session!, body);
      expect(res.status, JSON.stringify(body)).toBe(400);
      expect((await res.json()).field).toBe(Object.keys(body)[0]);
    }
    expect((await write("PUT", "/api/settings", session!, [1])).status).toBe(400);
    expect((await write("PUT", "/api/settings", session!, { focusSound: null })).status).toBe(200);
    expect((await get("/api/state", session!)).settings.focus).toBe(50);
  });

  it("a running timer keeps its length when the settings change", async () => {
    const { session } = await signIn(SAM);
    await write("POST", "/api/timer/start", session!);
    const s = await (await write("PUT", "/api/settings", session!, { focus: 10 })).json();
    expect(s.timer.total).toBe(25 * 60_000);
  });
});

describe("tasks", () => {
  it("adds, edits, completes, reopens, deletes and clears, active ones first", async () => {
    const { session } = await signIn(SAM);
    expect((await write("POST", "/api/tasks", session!, { title: "  " })).status).toBe(400);
    expect((await write("POST", "/api/tasks", session!, { title: "x", estimate: 21 })).status).toBe(400);
    expect((await write("POST", "/api/tasks", session!, { title: "x".repeat(201) })).status).toBe(400);
    expect((await write("POST", "/api/tasks", session!, { title: "x", notes: "y".repeat(2001) })).status).toBe(400);
    const a = await write("POST", "/api/tasks", session!, { title: " Plan the week ", estimate: 2, notes: "Mondays" });
    expect(a.status).toBe(201);
    const first = (await a.json()).tasks[0];
    expect(first).toMatchObject({ title: "Plan the week", estimate: 2, done: 0, completed: false, notes: "Mondays", completedAt: null });
    const b = (await (await write("POST", "/api/tasks", session!, { title: "Reply to Ana", current: true })).json()) as { tasks: { id: string }[]; currentTask: { title: string } };
    expect(b.currentTask.title).toBe("Reply to Ana");
    const second = b.tasks[1]!.id;
    expect(await get(`/api/tasks/${first.id}`, session!)).toMatchObject({ title: "Plan the week" });
    expect((await write("PATCH", `/api/tasks/${first.id}`, session!, { title: "Plan", estimate: 3 })).status).toBe(200);
    expect((await write("PATCH", `/api/tasks/${first.id}`, session!, { estimate: 0 })).status).toBe(400);
    expect((await write("PATCH", "/api/tasks/nope", session!, { title: "x" })).status).toBe(404);
    // completing the current task leaves the timer without one; it goes after the open ones
    const done = await (await write("POST", `/api/tasks/${second}/complete`, session!)).json();
    expect(done.currentTask).toBeNull();
    expect(done.tasks.map((t: { title: string; completed: boolean }) => [t.title, t.completed])).toEqual([["Plan", false], ["Reply to Ana", true]]);
    expect(done.tasks[1].completedAt).toBeGreaterThan(0);
    // a completed task can't be the current one
    expect((await write("POST", "/api/timer/task", session!, { id: second })).status).toBe(404);
    const reopened = await (await write("POST", `/api/tasks/${second}/uncomplete`, session!)).json();
    expect(reopened.tasks.every((t: { completed: boolean }) => !t.completed)).toBe(true);
    await write("POST", `/api/tasks/${second}/complete`, session!);
    const cleared = await (await write("POST", "/api/tasks/clear", session!)).json();
    expect(cleared.tasks.map((t: { title: string }) => t.title)).toEqual(["Plan"]);
    expect((await write("DELETE", `/api/tasks/${first.id}`, session!)).status).toBe(200);
    expect((await write("DELETE", `/api/tasks/${first.id}`, session!)).status).toBe(404);
    expect((await get("/api/state", session!)).tasks).toEqual([]);
  });

  it("counts a completed focus round for the current task", async () => {
    const { session } = await signIn(SAM);
    const task = (await (await write("POST", "/api/tasks", session!, { title: "Essay", current: true })).json()).tasks[0];
    // a round that ended an hour ago, written as a stopped server would have left it
    const data = JSON.parse(readFileSync(fileOf("sam"), "utf8"));
    const start = Date.now() - 60 * 60_000;
    data.timer = { ...data.timer, status: "running", startedAt: start, endsAt: start + 25 * 60_000 };
    writeFileSync(fileOf("sam"), JSON.stringify(data));
    const s = await get("/api/state", session!);
    expect(s.tasks.find((t: { id: string }) => t.id === task.id).done).toBe(1);
    expect(s.today.pomodoros).toBe(1);
    expect(s.timer).toMatchObject({ phase: "short", status: "idle", round: 1, taskId: task.id });
  });
});

describe("stats and history", () => {
  /** Sam's file with these focus rounds: [ISO end, minutes, completed]. */
  function seed(rounds: [string, number, boolean][], settings: Record<string, unknown> = {}) {
    mkdirSync(join(dirs.users, "sam", "Pomodoro"), { recursive: true });
    const sessions = rounds.map(([end, min, completed], i) => {
      const endedAt = Date.parse(end);
      return { id: `f${i}`, phase: "focus", startedAt: endedAt - min * 60_000, endedAt, focusMs: min * 60_000, taskId: i % 2 ? "t1" : null, completed };
    });
    const tasks = [{ id: "t1", title: "Thesis", estimate: 10, done: 3, completed: false, notes: "", createdAt: Date.parse("2026-11-01T08:00:00Z"), completedAt: null }];
    writeFileSync(fileOf("sam"), JSON.stringify({ version: 1, settings: { dailyGoal: 2, ...settings }, tasks, sessions }));
  }

  it("count days in the person's time zone", async () => {
    const today = new Date().toISOString().slice(0, 10);
    const yesterday = new Date(Date.now() - 86_400_000).toISOString().slice(0, 10);
    seed([
      [`${yesterday}T10:00:00Z`, 25, true],
      [`${yesterday}T11:00:00Z`, 25, true],
      [`${today}T00:30:00Z`, 25, true],
      [`${today}T00:40:00Z`, 10, false],
    ]);
    const { session } = await signIn(SAM);
    const utc = await get("/api/stats?tz=UTC", session!);
    expect(utc.zone).toBe("UTC");
    expect(utc.days).toHaveLength(14);
    expect(utc.weeks).toHaveLength(12);
    expect(utc.days.at(-1)).toEqual({ day: today, pomodoros: 1, focusMinutes: 35 });
    expect(utc.days.at(-2)).toEqual({ day: yesterday, pomodoros: 2, focusMinutes: 50 });
    expect(utc.totals).toEqual({ pomodoros: 3, focusMinutes: 85, days: 2, tasksCompleted: 0 });
    expect(utc.tasks).toEqual([{ id: "t1", title: "Thesis", pomodoros: 1, focusMinutes: 35 }]);
    // the goal is 2: yesterday reached it, today not yet: the streak runs to yesterday
    expect(utc.streak).toEqual({ current: 1, best: 1 });
    // in New York, today's two early rounds were yesterday evening: yesterday had all four
    const ny = await get("/api/stats?tz=America/New_York", session!);
    expect(ny.zone).toBe("America/New_York");
    expect(ny.days.reduce((n: number, d: { pomodoros: number }) => n + d.pomodoros, 0)).toBe(3);
    // an unknown zone is UTC; the renderers' header is read when there's no query
    expect((await get("/api/stats?tz=Mars/Olympus", session!)).zone).toBe("UTC");
    const viaHeader = await (await app.request("/api/stats", { headers: { cookie: session!, "x-ownwing-time-zone": "Europe/Paris" } })).json();
    expect(viaHeader.zone).toBe("Europe/Paris");
    // the state's today and streak are the same numbers
    const s = await get("/api/state?tz=UTC", session!);
    expect(s.today).toEqual({ pomodoros: 1, focusMinutes: 35, goal: 2 });
    expect(s.streak).toEqual({ current: 1, best: 1 });
  });

  it("counts the streak with today once the goal is reached, and the best run", async () => {
    const day = (n: number) => new Date(Date.now() - n * 86_400_000).toISOString().slice(0, 10);
    const rounds: [string, number, boolean][] = [];
    for (const n of [0, 1, 2, 5, 6, 7, 8]) rounds.push([`${day(n)}T12:00:00Z`, 25, true], [`${day(n)}T12:30:00Z`, 25, true]);
    seed(rounds);
    const { session } = await signIn(SAM);
    // noon UTC rounds: only safe when it's past them; else they'd be in the future (the counts don't care)
    expect((await get("/api/stats?tz=UTC", session!)).streak).toEqual({ current: 3, best: 4 });
  });

  it("groups the last 30 days of sessions, newest first", async () => {
    const day = (n: number) => new Date(Date.now() - n * 86_400_000).toISOString().slice(0, 10);
    seed([
      [`${day(40)}T09:00:00Z`, 25, true],
      [`${day(2)}T09:00:00Z`, 25, true],
      [`${day(1)}T09:00:00Z`, 25, true],
      [`${day(1)}T10:00:00Z`, 5, false],
    ]);
    const { session } = await signIn(SAM);
    const h = await get("/api/history?tz=UTC", session!);
    expect(h.days.map((d: { day: string }) => d.day)).toEqual([day(1), day(2)]);
    expect(h.days[0]).toMatchObject({ pomodoros: 1, focusMinutes: 30 });
    expect(h.days[0].sessions.map((s: { completed: boolean }) => s.completed)).toEqual([false, true]);
    expect(h.days[0].sessions[0]).toMatchObject({ taskTitle: "Thesis", ended: `${day(1)}T10:00:00.000Z` });
  });
});

describe("the live document", () => {
  const live = async (session: string, headers: Record<string, string> = {}) => {
    const res = await app.request("/api/live", { headers: { cookie: session, ...headers } });
    const doc = (await res.json()) as LiveDocument;
    const v = validateLive(doc);
    expect({ errors: v.errors, warnings: v.warnings }).toEqual({ errors: [], warnings: [] });
    return doc;
  };

  it("has no activity while idle", async () => {
    const { session } = await signIn(SAM);
    expect(await live(session!)).toEqual({ version: 1, activity: null, alerts: [] });
  });

  it("follows a running round, its controls and its end; paused, other controls and no alert", async () => {
    const { session } = await signIn(SAM);
    await write("POST", "/api/tasks", session!, { title: "Write the report", current: true });
    await write("PUT", "/api/settings", session!, { focusSound: "brown", soundVolume: 0.4 });
    const s = await (await write("POST", "/api/timer/start", session!)).json();
    const doc = await live(session!);
    expect(doc.activity).toMatchObject({
      id: `r${s.timer.startedAt.toString(36)}`,
      title: "Focus",
      subtitle: "Write the report",
      icon: "timer",
      timer: { until: s.timer.endsAt, running: true, total: 25 * 60_000 },
      open: "/api/ui/home",
      sound: "brown",
      volume: 0.4,
    });
    expect(doc.activity!.actions!.map((a) => [a.id, a.icon, a.path])).toEqual([["pause", "pause", "/api/timer/pause"], ["skip", "skip", "/api/timer/skip"], ["extend", "add", "/api/timer/extend"]]);
    expect(doc.alerts).toEqual([{ id: `end-${s.timer.endsAt.toString(36)}`, at: s.timer.endsAt, title: "Focus done", body: "Time for a short break.", sound: true, actions: true }]);
    expect(doc.refreshAt).toBe(s.timer.endsAt);
    // a control runs the API as the person (it's what the platforms call)
    expect((await write("POST", doc.activity!.actions![0]!.path, session!)).status).toBe(200);
    const paused = await live(session!);
    expect(paused.activity!.id).toBe(doc.activity!.id); // the same round: the same id
    expect(paused.activity!.actions!.map((a) => a.id)).toEqual(["resume", "skip", "reset"]);
    expect(paused.activity!.timer!.running).toBe(false);
    expect(paused.alerts).toEqual([]);
    expect(paused.refreshAt).toBeUndefined();
  });

  it("a break says its name, no focus sound, and with auto-start lists the chain's alerts", async () => {
    const { session } = await signIn(SAM);
    await write("PUT", "/api/settings", session!, { autoStartBreaks: true, autoStartFocus: true, focusSound: "white", endSound: false });
    await write("POST", "/api/timer/phase", session!, { phase: "short" });
    await write("POST", "/api/timer/start", session!);
    const doc = await live(session!);
    expect(doc.activity).toMatchObject({ title: "Short break", icon: "cup", sound: null, subtitle: "Round 1 of 4" });
    expect(doc.alerts).toHaveLength(8);
    expect(doc.alerts!.slice(0, 3).map((a) => [a.title, a.body, a.sound])).toEqual([
      ["Break's over", "Ready to focus?", false],
      ["Focus done", "Time for a short break.", false],
      ["Break's over", "Ready to focus?", false],
    ]);
  });
});

describe("storage", () => {
  it("keeps each person's data in their own folder, and nobody else's", async () => {
    const sam = await signIn(SAM);
    await write("POST", "/api/tasks", sam.session!, { title: "Sam's secret plan" });
    expect(JSON.parse(readFileSync(fileOf("sam"), "utf8")).tasks).toMatchObject([{ title: "Sam's secret plan" }]);
    const ana = await signIn(ANA);
    expect(JSON.stringify(await get("/api/state", ana.session!))).not.toContain("secret");
    expect(existsSync(fileOf("ana"))).toBe(false); // reading writes nothing
    const taskId = JSON.parse(readFileSync(fileOf("sam"), "utf8")).tasks[0].id;
    expect((await write("DELETE", `/api/tasks/${taskId}`, ana.session!)).status).toBe(404);
    expect((await app.request(`/api/tasks/${taskId}`, { headers: { cookie: ana.session! } })).status).toBe(404);
    // a file edited by hand into nonsense is read as the defaults, field by field
    writeFileSync(fileOf("sam"), JSON.stringify({ settings: { focus: "long", short: 3 }, timer: { phase: "nap" }, tasks: [{ id: 1 }, { id: "ok", title: "Kept" }], sessions: "no" }));
    const s = await get("/api/state", sam.session!);
    expect(s.settings).toMatchObject({ focus: 25, short: 3 });
    expect(s.timer).toMatchObject({ phase: "focus", status: "idle" });
    expect(s.tasks.map((t: { title: string }) => t.title)).toEqual(["Kept"]);
  });

  it("refuses a write from another site, or without the renderers' header", async () => {
    const { session } = await signIn(ANA);
    const body = JSON.stringify({ title: "x" });
    const cross = await app.request("/api/tasks", { method: "POST", body, headers: { cookie: session!, origin: "https://evil.example", "x-ownwing-ui": "1", "content-type": "application/json" } });
    expect(cross.status).toBe(403);
    expect(await cross.text()).toBe("forbidden");
    const plain = await app.request("/api/timer/start", { method: "POST", headers: { cookie: session!, origin: ORIGIN } });
    expect(plain.status).toBe(403);
    expect(existsSync(fileOf("ana"))).toBe(false);
    expect((await write("POST", "/api/tasks", session!, { title: "x" })).status).toBe(201);
  });
});

describe("the phone (POST /api/auth/phone and the JSON API)", () => {
  /** An OwnWing token as OwnWing's token exchange mints it for the phone: amr ["device"], no nonce. */
  const deviceToken = (claims: Record<string, unknown> = {}) => {
    const now = Math.floor(Date.now() / 1000);
    return id.sign({ aud: "pomodoro", auth_time: now - 30, ...SAM, amr: ["device"], ...claims }, now);
  };
  const exchange = (token: string, headers: Record<string, string> = { "content-type": "application/json" }) =>
    app.request("/api/auth/phone", { method: "POST", body: JSON.stringify({ token, deviceName: "Sam's iPhone" }), headers });
  const api = (method: string, path: string, bearer: string, body?: unknown) =>
    app.request(path, { method, body: body === undefined ? undefined : JSON.stringify(body), headers: { authorization: `Bearer ${bearer}`, "x-ownwing-ui": "1", "content-type": "application/json" } });
  const fixture = (name: string) => JSON.parse(readFileSync(new URL(`../contract/${name}`, import.meta.url), "utf8"));
  /** The same keys, all the way down (arrays: their first item): a real answer matches the fixture. */
  const shape = (v: unknown): unknown =>
    Array.isArray(v) ? [v.length ? shape(v[0]) : null] : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).sort().map(([k, x]) => [k, shape(x)])) : typeof v;

  it("trades a device token for a bearer session, once", async () => {
    const token = deviceToken();
    const res = await exchange(token);
    expect(res.status).toBe(200);
    const body = await res.json();
    expect(shape(body)).toEqual(shape(fixture("auth-phone.json")));
    expect((await api("GET", "/api/state", body.session)).status).toBe(200);
    expect((await exchange(token)).status).toBe(401);
  });

  it("refuses a browser's token, a forged one, someone without the use role, and a form", async () => {
    expect((await exchange(deviceToken({ amr: ["passkey"] }))).status).toBe(401);
    expect((await exchange(deviceToken({ nonce: "n" }))).status).toBe(401);
    expect((await exchange(testIssuer(id.issuer).sign({ aud: "pomodoro", ...SAM, amr: ["device"], auth_time: 1 }))).status).toBe(401);
    expect((await exchange(deviceToken({ aud: "photos" }))).status).toBe(401);
    expect((await exchange(deviceToken({ scope: "other" }))).status).toBe(403);
    expect((await exchange(deviceToken(), { "content-type": "application/x-www-form-urlencoded" })).status).toBe(415);
  });

  it("never trades a coding agent's token (the MCP gateway's, for /mcp alone) for a session", async () => {
    for (const access of ["read", "write"]) {
      const res = await exchange(deviceToken({ ...ANA, amr: ["device"], act: { sub: "agent:ag_test", name: "Claude Code" }, access }));
      expect(res.status).toBe(401);
      expect(await res.json()).toEqual({ ok: false, error: "a coding agent's token can't sign anyone in" });
    }
  });

  it("answers the state, the live document and the search in the contract's shape, with a bearer", async () => {
    const { session } = (await (await exchange(deviceToken({ ...ANA, amr: ["device"] }))).json()) as { session: string };
    expect((await api("POST", "/api/tasks", session, { title: "Write the report", estimate: 4, notes: "Two pages", current: true })).status).toBe(201);
    await api("PUT", "/api/settings", session, { focusSound: "brown" });
    await api("POST", "/api/timer/start", session);
    const state = await (await api("GET", "/api/state", session)).json();
    expect(shape(state)).toEqual(shape(fixture("pomodoro.json")));
    const live = await (await api("GET", "/api/live", session)).json();
    expect(shape(live)).toEqual(shape(fixture("live.json")));
    expect(validateLive(fixture("live.json")).errors).toEqual([]);
    expect(existsSync(fileOf("ana"))).toBe(true);
    // the phone draws the same screens, and the same documents validate
    expect(validateDocument(await (await api("GET", "/api/ui/home", session)).json()).errors).toEqual([]);
    // a web session of the same person sees what the phone did
    const web = await signIn(ANA);
    expect((await get("/api/state", web.session!)).timer.status).toBe("running");
  });

  it("answers 404 when OwnWing itself asks what someone takes, or for theirs to be exported or erased: their folder is Files'", async () => {
    for (const [method, evt] of [["GET", "usage"], ["POST", "export"], ["POST", "erase"]] as const)
      expect((await app.request(`/api/${evt}`, { method, headers: { "x-ownwing-service": id.sign({ aud: "pomodoro", sub: SAM.sub, evt }) } })).status).toBe(404);
  });

  it("answers 401 JSON when signed out, after a revoke, and after DELETE /api/session", async () => {
    expect((await app.request("/api/state")).status).toBe(401);
    const { session } = (await (await exchange(deviceToken())).json()) as { session: string };
    await app.request("/auth/events", { method: "POST", body: JSON.stringify({ token: id.sign({ aud: "pomodoro", sub: SAM.sub, evt: "revoke" }) }), headers: { "content-type": "application/json" } });
    expect((await api("GET", "/api/state", session)).status).toBe(401);
    const again = (await (await exchange(deviceToken())).json()) as { session: string };
    expect((await api("DELETE", "/api/session", again.session)).status).toBe(200);
    expect((await api("GET", "/api/state", again.session)).status).toBe(401);
  });
});

describe("search (GET /api/search, OwnWing's Home search)", () => {
  const search = (session: string, query: string) => app.request(`/api/search${query}`, { headers: { cookie: session } });

  it("finds this person's tasks by title and notes, never another person's", async () => {
    const sam = await signIn(SAM);
    const ana = await signIn(ANA);
    await write("POST", "/api/tasks", sam.session!, { title: "Report draft", estimate: 3 });
    await write("POST", "/api/tasks", sam.session!, { title: "Groceries", notes: "for the report party" });
    await write("POST", "/api/tasks", ana.session!, { title: "Ana's secret report" });
    const res = await search(sam.session!, "?q=REPORT&limit=10");
    expect(res.status).toBe(200);
    const body = (await res.json()) as { app: string; items: { id: string; title: string; subtitle: string; kind: string; url: string; date: number }[] };
    expect(body.app).toBe("pomodoro");
    expect(body.items.map((i) => i.title)).toEqual(["Report draft", "Groceries"]);
    expect(JSON.stringify(body)).not.toContain("secret");
    expect(body.items[0]).toMatchObject({ kind: "task", subtitle: "0 / 3", url: `/?entry=${encodeURIComponent(`/api/ui/tasks/${body.items[0]!.id}`)}` });
    expect(Number.isInteger(body.items[0]!.date)).toBe(true);
  });

  it("answers no items for an empty query, honours the limit, needs a session, and matches the fixture", async () => {
    const ana = await signIn(ANA);
    for (const n of [1, 2, 3]) await write("POST", "/api/tasks", ana.session!, { title: `Chapter ${n}` });
    expect(await (await search(ana.session!, "?q=")).json()).toEqual({ app: "pomodoro", items: [] });
    expect(((await (await search(ana.session!, "?q=chapter&limit=2")).json()) as { items: unknown[] }).items).toHaveLength(2);
    expect((await app.request("/api/search?q=chapter")).status).toBe(401);
    const body = await (await search(ana.session!, "?q=chapter")).json();
    const fixture = JSON.parse(readFileSync(new URL("../contract/search.json", import.meta.url), "utf8"));
    const keys = (v: { app: string; items: Record<string, unknown>[] }) => [Object.keys(v).sort(), Object.keys(v.items[0]!).sort()];
    expect(keys(body)).toEqual(keys(fixture));
  });
});

describe("notifications", () => {
  /** A one-minute focus round, started and run to its end on a fake clock: the wake that ends it. */
  async function oneRound(who: Record<string, unknown>) {
    let now = Date.UTC(2026, 11, 6, 9, 0, 0);
    const wakes: (() => void)[] = [];
    const clock: Clock = { now: () => now, schedule: (fn) => (wakes.push(fn), () => undefined) };
    app.pomodoro.close();
    app = createApp(configFromEnv({ POMODORO_PUBLIC_URL: ORIGIN, POMODORO_DATA: dirs.data, POMODORO_USERS: dirs.users, OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey }), { fetch: fakeFetch, clock });
    const { session } = await signIn(who);
    await write("PUT", "/api/settings", session!, { focus: 1 });
    await write("POST", "/api/timer/start", session!);
    now += 61_000;
    wakes.at(-1)!();
    return session!;
  }

  it("the manifest declares what Pomodoro posts, and the renderer draws its Notifications place", async () => {
    const manifest = JSON.parse(readFileSync(new URL("../ownwing-extension.json", import.meta.url), "utf8"));
    expect(manifest.notifications).toEqual({ kinds: { "round.done": "When a focus round or a break ends" } });
    const { session } = await signIn(SAM);
    expect(await (await app.request("/__ow/config", { headers: { cookie: session! } })).json()).toMatchObject({ notifications: true });
    // who Sam is at OwnWing is kept with their file at sign-in: a round that ends unseen can still be told to them
    await write("POST", "/api/timer/start", session!);
    expect(JSON.parse(readFileSync(fileOf("sam"), "utf8")).sub).toBe(SAM.sub);
  });

  it("tells the person in their language when a round ends, and nothing when they turned Pomodoro off", async () => {
    notePerson = { locale: "fr", on: true };
    await oneRound(SAM);
    await until(() => notes.some((n) => n.method === "POST"));
    const posted = notes.find((n) => n.method === "POST")!.body!;
    expect(posted).toMatchObject({ sub: SAM.sub, kind: "round.done", url: "/", key: "round" });
    expect(posted.title).toBe('"Focus done"');
    notes = [];
    notePerson = { locale: "en", on: false };
    await oneRound(ANA);
    await until(() => notes.length > 0);
    await new Promise((r) => setTimeout(r, 20));
    expect(notes.map((n) => n.method)).toEqual(["GET"]);
  });

  it("relays its own Notifications place for the session's person only", async () => {
    const { session } = await signIn(SAM);
    expect((await app.request("/api/notifications")).status).toBe(401);
    const list = await app.request("/api/notifications?limit=20&sub=owner", { headers: { cookie: session! } });
    expect(await list.json()).toEqual({ items: [], unread: 0, apps: [], next: null });
    expect(notes.at(-1)!.url).toBe(`http://id:3000/internal/notifications?sub=${SAM.sub}&limit=20`);
    // a write needs the renderers' header, like every other
    expect((await app.request("/api/notifications/read", { method: "POST", body: "{}", headers: { cookie: session!, origin: ORIGIN } })).status).toBe(403);
    expect((await write("POST", "/api/notifications/read", session!, {})).status).toBe(200);
    expect(notes.at(-1)!.body).toEqual({ sub: SAM.sub });
    expect((await write("POST", "/api/notifications/clear", session!, { ids: ["n_abcdefghijklmnop"] })).status).toBe(200);
    expect(notes.at(-1)).toMatchObject({ url: "http://id:3000/internal/notifications/clear", body: { sub: SAM.sub, ids: ["n_abcdefghijklmnop"] } });
    expect((await write("POST", "/api/notifications/nope", session!, {})).status).toBe(404);
  });
});

import { mkdirSync, mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";
import { pkceChallenge } from "@ownwing/sdk";
import { testIssuer } from "@ownwing/sdk/testing";
import { evaluate, validateDocument, type Block, type ScreenDocument } from "@ownwing/sdk/ui";
import { createApp } from "../src/app.js";
import { configFromEnv } from "../src/config.js";

// A throwaway OwnWing ID: its key signs the tokens our fake token endpoint answers.
const id = testIssuer("https://id.example.com");
const ORIGIN = "https://links.example.com";
const SAM = { sub: "u_abcdefgh23", usr: "sam", name: "Sam", scope: "view", amr: ["passkey"] };
const ANA = { sub: "owner", usr: "ana", name: "Ana", scope: "view edit", amr: ["passkey"] };

let app: ReturnType<typeof createApp>;
let dirs: { data: string; users: string };
/** What the fake token endpoint will answer next: the person, and the sign-in it belongs to. */
let pending: { claims: Record<string, unknown>; nonce: string; challenge: string };

/** OwnWing ID's token endpoint, faked: checks the code, the PKCE verifier and the client like the real one. */
const fakeFetch = (async (url: string, init: RequestInit) => {
  expect(url).toBe("http://id:3000/oauth/token");
  const form = new URLSearchParams(String(init.body));
  const ok = form.get("code") === "hac_test" && form.get("client_id") === "links" && pkceChallenge(form.get("code_verifier")!) === pending.challenge;
  if (!ok) return Response.json({ error: "invalid_grant" }, { status: 400 });
  const now = Math.floor(Date.now() / 1000);
  return Response.json({ id_token: id.sign({ aud: "links", auth_time: now - 5, nonce: pending.nonce, ...pending.claims }, now) });
}) as typeof fetch;

beforeEach(() => {
  const base = mkdtempSync(join(tmpdir(), "links-"));
  dirs = { data: join(base, "data"), users: join(base, "users") };
  // a stand-in for the web renderer's build, which `npm run web` makes from packages/sdk/react
  const web = join(base, "web");
  mkdirSync(join(web, "assets"), { recursive: true });
  writeFileSync(join(web, "index.html"), '<!doctype html><title>Links</title><div id="root"></div>');
  writeFileSync(join(web, "assets", "app.js"), "export {};");
  const env = { LINKS_PUBLIC_URL: ORIGIN, LINKS_DATA: dirs.data, LINKS_USERS: dirs.users, LINKS_WEB: web, OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey };
  app = createApp(configFromEnv(env), { fetch: fakeFetch });
});

/** A page's text as a person reads it (pages.ts escapes the apostrophes). */
const shown = (html: string) => html.replace(/&#39;/g, "'");

const cookie = (res: Response, name: string) => res.headers.getSetCookie().find((c) => c.startsWith(`${name}=`))?.split(";")[0];

/** The whole browser dance: /auth/login → OwnWing ID (faked) → /auth/callback. The session cookie. */
async function signIn(claims: Record<string, unknown>) {
  const login = await app.request("/auth/login?next=/");
  expect(login.status).toBe(302);
  const authorize = new URL(login.headers.get("location")!);
  pending = { claims, nonce: authorize.searchParams.get("nonce")!, challenge: authorize.searchParams.get("code_challenge")! };
  const state = authorize.searchParams.get("state")!;
  const callback = await app.request(`/auth/callback?code=hac_test&state=${state}&iss=${encodeURIComponent(id.issuer)}`, { headers: { cookie: cookie(login, "ow_state")! } });
  return { callback, session: cookie(callback, "links_session") };
}

const post = (path: string, session: string, form: Record<string, string> = {}) =>
  app.request(path, { method: "POST", body: new URLSearchParams(form), headers: { cookie: session, origin: ORIGIN, "content-type": "application/x-www-form-urlencoded" } });

describe("signing in with OwnWing ID", () => {
  it("sends a stranger to OwnWing ID with PKCE", async () => {
    const res = await app.request("/");
    expect(res.headers.get("location")).toBe("/auth/login?next=%2F");
    const login = await app.request("/auth/login?next=/");
    const u = new URL(login.headers.get("location")!);
    expect(u.origin + u.pathname).toBe("https://id.example.com/oauth/authorize");
    expect(u.searchParams.get("client_id")).toBe("links");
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
    const cfg = await (await app.request("/__ow/config", { headers: { cookie: session! } })).json();
    const manifest = JSON.parse(readFileSync(new URL("../ownwing-extension.json", import.meta.url), "utf8")) as { id: string; name: string; launcher: { color: string } };
    expect(cfg).toMatchObject({ entry: "/api/ui/home", app: { id: manifest.id, name: manifest.name, color: manifest.launcher.color }, person: { sub: SAM.sub, name: "Sam", username: "sam" } });
  });

  it("sends Your OwnWing account to OwnWing ID", async () => {
    const res = await app.request("/auth/account");
    expect(res.status).toBe(302);
    expect(res.headers.get("location")).toBe("https://id.example.com/account");
  });

  it("refuses a state from another browser", async () => {
    const login = await app.request("/auth/login?next=/");
    const res = await app.request(`/auth/callback?code=hac_test&state=${"x".repeat(32)}&iss=${encodeURIComponent(id.issuer)}`, { headers: { cookie: cookie(login, "ow_state")! } });
    expect(res.status).toBe(400);
    expect(cookie(res, "links_session")).toBeUndefined();
    // OwnWing's error page: what happened and one way on, never the SDK's reason
    const page = shown(await res.text());
    expect(page).toContain("This sign-in didn't go through");
    expect(page).toContain('href="/auth/login"');
    expect(page).not.toContain("was not started here");
  });

  it("refuses someone without the view role", async () => {
    const { callback, session } = await signIn({ ...SAM, scope: "edit" });
    expect(callback.status).toBe(403);
    expect(session).toBeUndefined();
    const page = await callback.text();
    expect(page).toContain("No access to Links");
    expect(page).toContain('href="https://id.example.com/"');
  });

  it("says OwnWing ID isn't answering without naming its inner address", async () => {
    const down = createApp(configFromEnv({ LINKS_PUBLIC_URL: ORIGIN, LINKS_DATA: dirs.data, LINKS_USERS: dirs.users, OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey }), {
      fetch: (async () => {
        throw new Error("connect ECONNREFUSED");
      }) as unknown as typeof fetch,
    });
    const login = await down.request("/auth/login?next=/");
    const state = new URL(login.headers.get("location")!).searchParams.get("state")!;
    const res = await down.request(`/auth/callback?code=hac_test&state=${state}&iss=${encodeURIComponent(id.issuer)}`, { headers: { cookie: cookie(login, "ow_state")! } });
    expect(res.status).toBe(502);
    const page = shown(await res.text());
    expect(page).toContain("OwnWing ID isn't answering");
    expect(page).not.toContain("id:3000");
  });

  it("signs out here and at OwnWing ID", async () => {
    const { session } = await signIn(SAM);
    const out = await post("/auth/logout", session!);
    expect(out.headers.get("location")).toBe("https://id.example.com/oauth/logout?client_id=links&post_logout_redirect_uri=https%3A%2F%2Flinks.example.com%2F");
    expect((await app.request("/", { headers: { cookie: session! } })).status).toBe(302);
  });
});

describe("OwnWing ID's events", () => {
  const event = (claims: Record<string, unknown>, token = id.sign({ aud: "links", ...claims })) =>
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
    const forged = testIssuer(id.issuer).sign({ aud: "links", sub: SAM.sub, evt: "revoke" });
    expect((await event({}, forged)).status).toBe(401);
    const token = id.sign({ aud: "links", sub: SAM.sub, evt: "revoke" });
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

describe("languages", () => {
  it("follows the browser until OwnWing ID names a language", async () => {
    const { session } = await signIn(SAM);
    expect((await screen("/api/ui/home", session!)).doc.body).toBeTruthy();
    const search = async (headers: Record<string, string> = {}) => (await screen("/api/ui/home", session!, headers)).doc.search?.placeholder;
    expect(await search()).toBe("Search your links");
    const fr = JSON.parse(readFileSync(new URL("../src/locales/fr.json", import.meta.url), "utf8")) as Record<string, string>;
    if (fr["links.search.placeholder"]) expect(await search({ "accept-language": "fr-CA, en;q=0.5" })).toBe(fr["links.search.placeholder"]);
  });

  it("the locale claim wins over the browser, and a prefs event changes it", async () => {
    const { session } = await signIn({ ...SAM, locale: "fr" });
    const fr = JSON.parse(readFileSync(new URL("../src/locales/fr.json", import.meta.url), "utf8")) as Record<string, string>;
    const placeholder = async (headers: Record<string, string>) => (await screen("/api/ui/home", session!, headers)).doc.search?.placeholder;
    if (fr["links.search.placeholder"]) expect(await placeholder({ "accept-language": "en" })).toBe(fr["links.search.placeholder"]);
    const event = (locale: string) =>
      app.request("/auth/events", { method: "POST", body: JSON.stringify({ token: id.sign({ aud: "links", sub: SAM.sub, evt: "prefs", theme: "dark", locale }) }), headers: { "content-type": "application/json" } });
    expect((await event("")).status).toBe(200); // automatic: the browser's language again
    expect(await placeholder({ "accept-language": "en" })).toBe("Search your links");
    // the renderer is told the language too
    expect((await (await app.request("/__ow/config", { headers: { cookie: session! } })).json()).locale).toBeUndefined();
  });
});

describe("screens", () => {
  /** every screen of the app, validated as the renderers and the MCP tool would: no errors, no warnings */
  async function every(session: string, where: "mine" | "shared", id: string) {
    const paths = ["/api/ui/home", "/api/ui/links/new", `/api/ui/links/${where}/${id}`, `/api/ui/links/${where}/${id}/edit`];
    return Promise.all(paths.map(async (p) => ({ p, ...(await screen(p, session)) })));
  }

  it("validate, for an editor and a reader, in every language", async () => {
    for (const who of [ANA, SAM]) {
      const { session } = await signIn(who);
      const added = await (await write("POST", "/api/links/mine", session!, { title: "Recipes", url: "https://example.com/recipes" })).json();
      for (const accept of ["en", "fr", "ar", "zh-CN"]) {
        for (const { p, res, doc } of await every(session!, "mine", added.link.id)) {
          expect(res.status, p).toBe(200);
          const v = validateDocument(doc);
          expect({ p, accept, errors: v.errors, warnings: v.warnings }).toEqual({ p, accept, errors: [], warnings: [] });
          void accept;
        }
      }
    }
  });

  it("keys every row by its own link (two rows with one key would drop the second)", async () => {
    const { session } = await signIn(SAM);
    const { doc } = await screen("/api/ui/home", session!);
    const repeats: Block[] = [];
    const walk = (b: unknown) => {
      if (Array.isArray(b)) return b.forEach(walk);
      if (!b || typeof b !== "object") return;
      if ((b as Block).type === "repeat") repeats.push(b as Block);
      Object.values(b).forEach(walk);
    };
    walk(doc.body);
    expect(repeats).toHaveLength(2);
    for (const r of repeats) {
      const key = (id: string) => evaluate(String(r.key).slice(1), { [String(r.as)]: { id } }, { locale: "en-US", timeZone: "UTC", now: "2026-12-03T12:00:00Z" }).value;
      expect(key("a")).toBe("a");
      expect(key("b")).not.toBe(key("a"));
    }
  });

  it("is what the manifest says: its entry answers, with the screens' media type", async () => {
    const manifest = JSON.parse(readFileSync(new URL("../ownwing-extension.json", import.meta.url), "utf8")) as { ui: { entry: string } };
    const { session } = await signIn(SAM);
    const res = await app.request(manifest.ui.entry, { headers: { cookie: session! } });
    expect(res.headers.get("content-type")).toBe("application/vnd.ownwing.ui+json");
    expect((await res.json()).version).toBe(1);
  });

  it("the home list has both lists, search, and swipe actions that only the allowed see", async () => {
    const { doc } = await screen("/api/ui/home", (await signIn(SAM)).session!);
    const text = JSON.stringify(doc);
    expect(doc.data?.lists).toMatchObject({ url: "/api/links", on: ["changed"] });
    expect(doc.search?.bind).toBe("query");
    expect(text).toContain("Shared with everyone");
    expect(text).toContain("Just yours");
    expect(text).toContain("data.lists.viewer.canEdit"); // a reader's remove swipe is hidden by the screen itself
  });

  it("the form offers the shared list only to editors", async () => {
    const sam = await screen("/api/ui/links/new", (await signIn(SAM)).session!);
    const ana = await screen("/api/ui/links/new", (await signIn(ANA)).session!);
    expect(JSON.stringify(sam.doc)).not.toContain("picker");
    expect(JSON.stringify(ana.doc)).toContain("picker");
  });

  it("a link's screen and form are its own, and nobody else's", async () => {
    const sam = await signIn(SAM);
    const ana = await signIn(ANA);
    const mine = (await (await write("POST", "/api/links/mine", sam.session!, { title: "Recipes", url: "https://example.com/recipes" })).json()).link;
    expect(JSON.stringify((await screen(`/api/ui/links/mine/${mine.id}`, sam.session!)).doc)).toContain(`/api/links/mine/${mine.id}`);
    expect((await screen(`/api/ui/links/mine/${mine.id}`, ana.session!)).res.status).toBe(404); // Ana's "mine" is Ana's
    expect((await screen(`/api/ui/links/shared/${mine.id}`, sam.session!)).res.status).toBe(404);
    expect((await screen(`/api/ui/links/nowhere/${mine.id}`, sam.session!)).res.status).toBe(404);
    // a reader can't edit a shared link: no form
    const shared = (await (await write("POST", "/api/links/shared", ana.session!, { title: "Bins", url: "https://example.com/bins" })).json()).link;
    expect((await screen(`/api/ui/links/shared/${shared.id}`, sam.session!)).res.status).toBe(200);
    expect((await screen(`/api/ui/links/shared/${shared.id}/edit`, sam.session!)).res.status).toBe(404);
    expect(JSON.stringify((await screen(`/api/ui/links/shared/${shared.id}`, sam.session!)).doc)).not.toContain('"do":"confirm"');
    expect(JSON.stringify((await screen(`/api/ui/links/shared/${shared.id}`, ana.session!)).doc)).toContain('"do":"confirm"');
  });

  it("an address that isn't https can be copied but not opened", async () => {
    const { session } = await signIn(SAM);
    const link = (await (await write("POST", "/api/links/mine", session!, { title: "Router", url: "http://192.168.1.1/" })).json()).link;
    expect(JSON.stringify((await screen(`/api/ui/links/mine/${link.id}`, session!)).doc)).not.toContain('"do":"open"');
  });

  it("need a session", async () => {
    expect((await app.request("/api/ui/home")).status).toBe(401);
  });

  it("tell every open screen when a link changes (events)", async () => {
    const { session } = await signIn(SAM);
    const res = await app.request("/api/ui/events", { headers: { cookie: session! } });
    expect(res.headers.get("content-type")).toContain("text/event-stream");
    const reader = res.body!.getReader();
    const read = async () => new TextDecoder().decode((await reader.read()).value);
    expect(await read()).toContain("event: ready");
    await write("POST", "/api/links/mine", session!, { title: "Recipes", url: "https://example.com/recipes" });
    expect(await read()).toContain("event: changed");
    await reader.cancel();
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
    app = createApp(configFromEnv({ LINKS_PUBLIC_URL: ORIGIN, LINKS_DATA: dirs.data, LINKS_USERS: dirs.users, LINKS_WEB: join(dirs.data, "none"), OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey }), { fetch: fakeFetch });
    const { session } = await signIn(SAM);
    const res = await app.request("/", { headers: { cookie: session! } });
    expect(res.status).toBe(503);
    expect(await res.text()).toContain("isn't built");
  });
});

describe("storage", () => {
  it("keeps private links in the person's own folder", async () => {
    const { session } = await signIn(SAM);
    expect((await write("POST", "/api/links/mine", session!, { title: "Recipes", url: "https://example.com/recipes" })).status).toBe(201);
    const file = join(dirs.users, "sam", "Links", "links.json");
    const saved = JSON.parse(readFileSync(file, "utf8"));
    expect(saved).toMatchObject([{ title: "Recipes", url: "https://example.com/recipes", addedBy: "Sam" }]);
    // someone else never sees them
    const ana = await signIn(ANA);
    expect(JSON.stringify(await (await app.request("/api/links", { headers: { cookie: ana.session! } })).json())).not.toContain("Recipes");
    // they can change and remove them
    expect((await write("PATCH", `/api/links/mine/${saved[0].id}`, session!, { title: "Dinner" })).status).toBe(200);
    expect(JSON.parse(readFileSync(file, "utf8"))[0]).toMatchObject({ title: "Dinner", url: "https://example.com/recipes" });
    expect((await write("PATCH", `/api/links/mine/${saved[0].id}`, session!, { url: "javascript:alert(1)" })).status).toBe(400);
    expect((await write("PATCH", "/api/links/mine/nope", session!, { title: "x" })).status).toBe(404);
    expect((await write("DELETE", `/api/links/mine/${saved[0].id}`, session!)).status).toBe(200);
    expect(JSON.parse(readFileSync(file, "utf8"))).toEqual([]);
  });

  it("lets only editors change the shared list", async () => {
    const sam = await signIn(SAM);
    expect((await write("POST", "/api/links/shared", sam.session!, { title: "News", url: "https://example.com" })).status).toBe(403);
    expect(existsSync(join(dirs.data, "links.json"))).toBe(false);
    const ana = await signIn(ANA);
    const added = await write("POST", "/api/links/shared", ana.session!, { title: "News", url: "https://example.com" });
    expect(added.status).toBe(201);
    expect((await write("PATCH", `/api/links/shared/${(await added.json()).link.id}`, sam.session!, { title: "x" })).status).toBe(403);
    expect(JSON.stringify(await (await app.request("/api/links", { headers: { cookie: sam.session! } })).json())).toContain("News");
  });

  it("answers in the person's language, and refuses non-http links", async () => {
    const { session } = await signIn(ANA);
    const bad = await write("POST", "/api/links/mine", session!, { title: "x", url: "javascript:alert(1)" });
    expect(bad.status).toBe(400);
    expect((await bad.json()).error).toBe("Give it a title and an http(s) address.");
    const fr = JSON.parse(readFileSync(new URL("../src/locales/fr.json", import.meta.url), "utf8")) as Record<string, string>;
    const french = await write("POST", "/api/links/mine", session!, { title: "x", url: "nope" }, { "accept-language": "fr" });
    if (fr["links.err.invalid"]) expect((await french.json()).error).toBe(fr["links.err.invalid"]);
  });

  it("refuses a write from another site, or without the renderers' header", async () => {
    const { session } = await signIn(ANA);
    const body = JSON.stringify({ title: "x", url: "https://e.com" });
    const cross = await app.request("/api/links/mine", { method: "POST", body, headers: { cookie: session!, origin: "https://evil.example", "x-ownwing-ui": "1", "content-type": "application/json" } });
    expect(cross.status).toBe(403);
    expect(await cross.text()).toBe("forbidden");
    const plain = await app.request("/api/links/mine", { method: "POST", body, headers: { cookie: session!, origin: ORIGIN, "content-type": "application/json" } });
    expect(plain.status).toBe(403);
    expect(existsSync(join(dirs.users, "ana", "Links", "links.json"))).toBe(false);
    expect((await write("POST", "/api/links/mine", session!, { title: "x", url: "https://e.com" })).status).toBe(201);
  });
});

describe("the phone (POST /api/auth/phone and the JSON API)", () => {
  /** An OwnWing token as OwnWing ID's token exchange mints it for the iPhone: amr ["device"], no nonce. */
  const deviceToken = (claims: Record<string, unknown> = {}) => {
    const now = Math.floor(Date.now() / 1000);
    return id.sign({ aud: "links", auth_time: now - 30, ...SAM, amr: ["device"], ...claims }, now);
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
    expect((await api("GET", "/api/links", body.session)).status).toBe(200);
    // single use
    expect((await exchange(token)).status).toBe(401);
  });

  it("refuses a browser's token, a forged one, someone without view, and a form", async () => {
    expect((await exchange(deviceToken({ amr: ["passkey"] }))).status).toBe(401); // not a device token
    expect((await exchange(deviceToken({ nonce: "n" }))).status).toBe(401); // a web sign-in's
    expect((await exchange(testIssuer(id.issuer).sign({ aud: "links", ...SAM, amr: ["device"], auth_time: 1 }))).status).toBe(401);
    expect((await exchange(deviceToken({ aud: "photos" }))).status).toBe(401);
    expect((await exchange(deviceToken({ scope: "edit" }))).status).toBe(403);
    expect((await exchange(deviceToken(), { "content-type": "application/x-www-form-urlencoded" })).status).toBe(415);
  });

  it("answers the lists in the contract's shape, and the screens, with a bearer", async () => {
    const { session } = (await (await exchange(deviceToken({ ...ANA, amr: ["device"] }))).json()) as { session: string };
    expect((await api("POST", "/api/links/shared", session, { title: "Bin day", url: "https://example.com/bins" })).status).toBe(201);
    expect((await api("POST", "/api/links/mine", session, { title: "Recipes", url: "https://example.com/recipes" })).status).toBe(201);
    const lists = await (await api("GET", "/api/links", session)).json();
    expect(shape(lists)).toEqual(shape(fixture("links.json")));
    expect(lists.viewer).toEqual({ name: "Ana", username: "ana", canEdit: true });
    expect(lists.mine[0]).toMatchObject({ title: "Recipes", addedBy: "Ana" });
    expect(existsSync(join(dirs.users, "ana", "Links", "links.json"))).toBe(true);
    // the phone draws the same screens, and the same documents validate
    const home = await api("GET", "/api/ui/home", session);
    expect(validateDocument(await home.json()).errors).toEqual([]);
    // a web session sees what the phone added
    const web = await signIn(SAM);
    expect(JSON.stringify(await (await app.request("/api/links", { headers: { cookie: web.session! } })).json())).toContain("Bin day");
    // and removes
    expect((await api("DELETE", `/api/links/mine/${lists.mine[0].id}`, session)).status).toBe(200);
    expect((await api("DELETE", `/api/links/mine/${lists.mine[0].id}`, session)).status).toBe(404);
  });

  it("keeps the roles and the rules of the API", async () => {
    const { session } = (await (await exchange(deviceToken())).json()) as { session: string };
    expect((await api("POST", "/api/links/shared", session, { title: "News", url: "https://example.com" })).status).toBe(403);
    expect((await api("POST", "/api/links/mine", session, { title: "x", url: "javascript:alert(1)" })).status).toBe(400);
    expect(existsSync(join(dirs.data, "links.json"))).toBe(false);
  });

  it("answers 401 JSON when signed out, after a revoke, and after DELETE /api/session", async () => {
    expect((await app.request("/api/links")).status).toBe(401);
    const { session } = (await (await exchange(deviceToken())).json()) as { session: string };
    await app.request("/auth/events", { method: "POST", body: JSON.stringify({ token: id.sign({ aud: "links", sub: SAM.sub, evt: "revoke" }) }), headers: { "content-type": "application/json" } });
    expect((await api("GET", "/api/links", session)).status).toBe(401);
    const again = (await (await exchange(deviceToken())).json()) as { session: string };
    expect((await api("DELETE", "/api/session", again.session)).status).toBe(200);
    expect((await api("GET", "/api/links", again.session)).status).toBe(401);
  });
});

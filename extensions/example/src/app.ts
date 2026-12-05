import { readFileSync } from "node:fs";
import { Hono, type Context } from "hono";
import { deleteCookie, getCookie, setCookie } from "hono/cookie";
import { streamSSE } from "hono/streaming";
import { ReplayCache, SignIn, STATE_COOKIE, eventAction, hasScope, ownwingLocale, ownwingTheme, safeNext, verifyOwnWingEvent, verifyOwnWingToken } from "@ownwing/sdk";
import type { Translator } from "@ownwing/sdk/i18n";
import { serve } from "@ownwing/sdk/ui";
import { webRenderer } from "@ownwing/sdk/ui/host";
import type { Config } from "./config.js";
import { translatorFor } from "./i18n.js";
import { problemPage, type Problem } from "./pages.js";
import { homeScreen, linkForm, linkScreen, type Where } from "./screens.js";
import { SESSION_COOKIE, SESSION_SECONDS, Sessions, type Session } from "./sessions.js";
import { createLinksMcp } from "./mcp.js";
import { Storage, cleanUrl, type Link } from "./storage.js";

/** The launcher icon (manifest `launcher.icon`), served at /icon.svg too. */
const ICON = readFileSync(new URL("../icon.svg", import.meta.url), "utf8");

/** Links, as a Hono app. `deps.fetch` lets the tests stand in for OwnWing ID's token endpoint. */
export function createApp(config: Config, deps: { fetch?: typeof fetch } = {}) {
  const replay = new ReplayCache(); // spent token ids: sign-ins and events alike are single use
  const signIn = new SignIn({ ...config.signIn, replay, fetch: deps.fetch });
  const sessions = new Sessions();
  const storage = new Storage(config.dataDir, config.usersDir);
  const mcp = createLinksMcp(config, storage);
  // a change tells the agents watching it (MCP) and every open screen (`events`: /api/ui/events)
  const watchers = new Set<() => void>();
  storage.onChange = (change) => {
    mcp.notify(change);
    for (const w of watchers) w();
  };
  // the web renderer (the SDK's prebuilt one, `LINKS_WEB`): Links serves it at its root and has no web code of its own
  const web = webRenderer({ dir: config.webDir, entry: config.uiEntry, accessory: config.uiAccessory, app: config.app });
  const secure = config.publicUrl.startsWith("https://");
  const origin = new URL(config.publicUrl).origin;
  const app = new Hono<{ Variables: { session: Session } }>();

  if (!signIn.ready) console.warn("[links] OWNWING_ID_PUBLIC_KEY is not set: every sign-in is refused until it is");

  app.get("/healthz", (c) => c.text("ok"));
  app.get("/icon.svg", (c) => c.body(ICON, 200, { "Content-Type": "image/svg+xml", "Cache-Control": "public, max-age=3600" }));

  // ───── MCP: coding agents, through OwnWing's MCP gateway (src/mcp.ts; manifest `mcp`). Its own token check, no session.

  app.all(config.mcpPath, (c) => mcp.handle(c.req.raw));

  // ───── 1. Sign-in: OpenID Connect, code + PKCE, with OwnWing ID (the SDK does the protocol)

  // Where a person goes when Links can't let them in: OwnWing ID, which lists their apps.
  const ownwing = `${config.signIn.url}/`;

  /** The words for this request: the person's language (the session's, from OwnWing ID), else the
   * browser's (src/i18n.ts; the ownwing-i18n skill). */
  const tr = (c: Context, locale?: string | null) => translatorFor(locale, c.req.header("accept-language"));

  app.get("/auth/login", async (c) => {
    if (!signIn.ready) {
      const t = await tr(c);
      return c.html(problemPage(t, notSetUp(t)), 500);
    }
    const prompt = c.req.query("prompt") === "login" ? "login" : undefined;
    const { url, cookie } = signIn.begin(safeNext(c.req.query("next")), { prompt });
    setCookie(c, STATE_COOKIE.name, cookie, { path: STATE_COOKIE.path, httpOnly: true, secure, sameSite: "Lax", maxAge: STATE_COOKIE.maxAge });
    return c.redirect(url, 302);
  });

  app.get("/auth/callback", async (c) => {
    const pending = getCookie(c, STATE_COOKIE.name);
    deleteCookie(c, STATE_COOKIE.name, { path: STATE_COOKIE.path, secure });
    const r = await signIn.finish({ code: c.req.query("code"), state: c.req.query("state"), iss: c.req.query("iss"), error: c.req.query("error") }, pending);
    if (!r.ok) {
      if (r.relogin) return c.redirect(r.relogin, 302);
      console.warn(`[links] sign-in refused: ${r.reason}`);
      // the reason is for the log (it can name OwnWing ID's inner address); the person gets a page
      const t = await tr(c);
      return c.html(problemPage(t, r.status === 403 ? noAccess(t, ownwing) : refused(t, r.status)), r.status);
    }
    const { claims } = r;
    // 2. Roles: the token's `scope` holds this person's roles here (the manifest's `auth.roles`)
    if (!hasScope(claims, "view") || !claims.usr) {
      const t = await tr(c, ownwingLocale(claims.locale));
      return c.html(problemPage(t, noAccess(t, ownwing)), 403);
    }
    const id = sessions.start({
      sub: claims.sub, usr: claims.usr, name: claims.name ?? claims.usr, roles: claims.scope.split(" "),
      theme: ownwingTheme(claims.theme) ?? "system", locale: ownwingLocale(claims.locale) ?? null,
    });
    setCookie(c, SESSION_COOKIE, id, { path: "/", httpOnly: true, secure, sameSite: "Lax", maxAge: SESSION_SECONDS });
    return c.redirect(r.next, 302);
  });

  /** "Your OwnWing account" (the renderer's avatar menu): OwnWing ID's own pages, through our address. */
  app.get("/auth/account", (c) => c.redirect(`${config.signIn.url}/account`, 302));
  app.post("/auth/logout", async (c) => {
    if (!sameOrigin(c)) return forbidden(c);
    sessions.end(getCookie(c, SESSION_COOKIE));
    deleteCookie(c, SESSION_COOKIE, { path: "/", secure });
    return c.redirect(signIn.logoutUrl(), 303); // out of OwnWing ID too, then back here
  });

  // ───── 3. Events: OwnWing ID tells us, server to server, when someone is signed out or changes light/dark or language

  app.post("/auth/events", async (c) => {
    // JSON only: a form on another site can't post here without a preflight
    if (!c.req.header("content-type")?.startsWith("application/json")) return c.json({ ok: false, error: "JSON only" }, 415);
    const body = (await c.req.json().catch(() => null)) as { token?: unknown } | null;
    if (!signIn.ready || typeof body?.token !== "string") return c.json({ ok: false, error: "no token" }, 400);
    const { publicKey, issuer, clientId } = config.signIn;
    const r = verifyOwnWingEvent(body.token, { publicKey: publicKey!, issuer, audience: clientId, replay });
    if (!r.ok) return c.json({ ok: false, error: r.reason }, 401);
    const action = eventAction(r.event);
    if (action.kind === "revoke") sessions.endAll(action.sub);
    if (action.kind === "prefs") sessions.setPrefs(action.sub, action.theme, action.locale);
    return c.json({ ok: true }); // an event we don't know is verified, then ignored
  });

  // ───── The phone's sign-in: OwnWing's iPhone app trades a five-minute OwnWing token for a session

  app.post("/api/auth/phone", async (c) => {
    if (!c.req.header("content-type")?.startsWith("application/json")) return c.json({ ok: false, error: "JSON only" }, 415);
    const body = (await c.req.json().catch(() => null)) as { token?: unknown; deviceName?: unknown } | null;
    if (!signIn.ready || typeof body?.token !== "string") return c.json({ ok: false, error: "no token" }, 400);
    const { publicKey, issuer, clientId } = config.signIn;
    // the phone's kind of token: no nonce, amr ["device"] (packages/contracts/auth/README.md § OwnWing token)
    const r = verifyOwnWingToken(body.token, { publicKey: publicKey!, issuer, audience: clientId, nonce: null, replay });
    if (!r.ok) return c.json({ ok: false, error: r.reason }, 401);
    const { claims } = r;
    if (!hasScope(claims, "view") || !claims.usr) return c.json({ ok: false, error: "no access" }, 403);
    const device = typeof body.deviceName === "string" ? body.deviceName.trim().slice(0, 80) : "";
    const id = sessions.start({
      sub: claims.sub, usr: claims.usr, name: claims.name ?? claims.usr, roles: claims.scope.split(" "),
      theme: ownwingTheme(claims.theme) ?? "system", locale: ownwingLocale(claims.locale) ?? null, device: device || null,
    });
    // a bearer for the app (it keeps it in the keychain): the same kind of session a browser keeps in its cookie
    return c.json({ ok: true, session: id, expiresIn: SESSION_SECONDS });
  });

  // ───── The app itself: everything below needs a session

  app.use("*", async (c, next) => {
    // a browser's cookie, or the phone's bearer (from /api/auth/phone)
    const bearer = bearerOf(c);
    const s = sessions.get(bearer ?? getCookie(c, SESSION_COOKIE));
    if (!s) {
      if (c.req.path.startsWith("/api/")) return c.json({ ok: false, error: "signed out" }, 401);
      return c.redirect(`/auth/login?next=${encodeURIComponent(c.req.method === "GET" ? c.req.path : "/")}`, 302);
    }
    // a write comes with the renderers' header (a form on another site can't send it), and a browser's from our own address
    // only (another site can't send the phone's bearer)
    if (c.req.method !== "GET" && (c.req.header("x-ownwing-ui") !== "1" || (!bearer && !sameOrigin(c)))) return forbidden(c);
    c.set("session", s);
    await next();
  });

  // ───── The JSON API: what the screens and the iPhone module read (contract/links.json), on the same storage

  app.get("/api/links", (c) => c.json(listsOf(c.get("session"))));

  app.get("/api/links/:where/:id", async (c) => {
    const found = find(c.get("session"), c.req.param("where"), c.req.param("id"));
    return found ? c.json(found.link) : c.json({ ok: false, error: await said(c, "links.err.missing", "No such link.") }, 404);
  });

  app.post("/api/links/:where", async (c) => {
    const s = c.get("session");
    const list = whichList(c.req.param("where"), s);
    if (!list) return c.json({ ok: false, error: await said(c, "links.denied.short", "Only editors can change the shared links.") }, 403);
    const body = (await c.req.json().catch(() => null)) as { title?: unknown; url?: unknown } | null;
    const url = cleanUrl(body?.url);
    const title = typeof body?.title === "string" ? body.title.trim().slice(0, 200) : "";
    if (!url || !title) return c.json({ ok: false, error: await said(c, "links.err.invalid", "Give it a title and an http(s) address.") }, 400);
    return c.json({ ok: true, link: storage.add(list, { title, url, addedBy: s.name }) }, 201);
  });

  app.patch("/api/links/:where/:id", async (c) => {
    const s = c.get("session");
    const list = whichList(c.req.param("where"), s);
    if (!list) return c.json({ ok: false, error: await said(c, "links.denied.short", "Only editors can change the shared links.") }, 403);
    const body = (await c.req.json().catch(() => null)) as { title?: unknown; url?: unknown } | null;
    const patch: { title?: string; url?: string } = {};
    if (body?.title !== undefined) {
      if (typeof body.title !== "string" || !body.title.trim()) return c.json({ ok: false, error: await said(c, "links.err.invalid", "Give it a title and an http(s) address.") }, 400);
      patch.title = body.title.trim().slice(0, 200);
    }
    if (body?.url !== undefined) {
      const url = cleanUrl(body.url);
      if (!url) return c.json({ ok: false, error: await said(c, "links.err.invalid", "Give it a title and an http(s) address.") }, 400);
      patch.url = url;
    }
    const link = storage.update(list, c.req.param("id"), patch);
    return link ? c.json({ ok: true, link }) : c.json({ ok: false, error: await said(c, "links.err.missing", "No such link.") }, 404);
  });

  app.delete("/api/links/:where/:id", async (c) => {
    const s = c.get("session");
    const list = whichList(c.req.param("where"), s);
    if (!list) return c.json({ ok: false, error: await said(c, "links.denied.short", "Only editors can change the shared links.") }, 403);
    return storage.remove(list, c.req.param("id")) ? c.json({ ok: true }) : c.json({ ok: false, error: await said(c, "links.err.missing", "No such link.") }, 404);
  });

  /** The phone signing out of this app: its session ends (OwnWing ID's own sign-out is the app's). */
  app.delete("/api/session", (c) => {
    sessions.end(bearerOf(c) ?? getCookie(c, SESSION_COOKIE));
    return c.json({ ok: true });
  });

  /** Both lists and who is asking (GET /api/links, the shape in contract/links.json). */
  function listsOf(s: Session): { viewer: { name: string; username: string; canEdit: boolean }; shared: Link[]; mine: Link[] } {
    return { viewer: { name: s.name, username: s.usr, canEdit: s.roles.includes("edit") }, shared: storage.read("shared"), mine: storage.read({ usr: s.usr }) };
  }

  /** A link of one of this person's lists. */
  function find(s: Session, where: string, id: string): { where: Where; link: Link } | null {
    if (where !== "shared" && where !== "mine") return null;
    const link = storage.read(where === "mine" ? { usr: s.usr } : "shared").find((l) => l.id === id);
    return link ? { where, link } : null;
  }

  // ───── The screens (src/screens.ts): documents the web, iPhone and Android renderers draw; the manifest's `ui.entry` is the first

  /** The words for this request, then a screen the SDK checks before it leaves (an invalid one is a bug here: 500, with the problems in the log). */
  const screenOf = async (c: Context, make: (t: Translator, s: Session) => Response | null) => {
    const s = c.get("session");
    const t = await tr(c, s.locale);
    return make(t, s) ?? c.json({ ok: false, error: t.t("links.err.missing", "No such link.") }, 404);
  };

  app.get("/api/ui/home", (c) => screenOf(c, (t) => serve(homeScreen(t))));

  app.get("/api/ui/links/new", (c) => screenOf(c, (t, s) => serve(linkForm(t, { canEdit: s.roles.includes("edit") }))));

  app.get("/api/ui/links/:where/:id", (c) =>
    screenOf(c, (t, s) => {
      const f = find(s, c.req.param("where"), c.req.param("id"));
      return f ? serve(linkScreen(t, f.where, f.link, f.where === "mine" || s.roles.includes("edit"))) : null;
    }),
  );

  app.get("/api/ui/links/:where/:id/edit", (c) =>
    screenOf(c, (t, s) => {
      const f = find(s, c.req.param("where"), c.req.param("id"));
      return f && (f.where === "mine" || s.roles.includes("edit")) ? serve(linkForm(t, { canEdit: s.roles.includes("edit") }, f)) : null;
    }),
  );

  /** Server-sent events: `changed` whenever any link changes, so every open screen reads again (the screens' `events`). */
  app.get("/api/ui/events", (c) =>
    streamSSE(c, async (stream) => {
      let wake: (() => void) | null = null;
      let changed = false;
      const poke = () => {
        changed = true;
        wake?.();
      };
      watchers.add(poke);
      stream.onAbort(() => void watchers.delete(poke));
      await stream.writeSSE({ event: "ready", data: "" });
      try {
        while (!stream.aborted) {
          if (!changed) await Promise.race([new Promise<void>((r) => (wake = r)), new Promise<void>((r) => setTimeout(r, 25_000))]);
          wake = null;
          if (changed) {
            changed = false;
            await stream.writeSSE({ event: "changed", data: "" });
          } else await stream.write(": keep-alive\n\n");
        }
      } finally {
        watchers.delete(poke);
      }
    }),
  );

  // ───── The web: the renderer's page at the root (a person is signed in: the middleware above), its files, its config

  app.get("*", async (c) => {
    const s = c.get("session");
    const r = await web.handle(c.req.raw, { person: { sub: s.sub, name: s.name, username: s.usr }, locale: s.locale, theme: s.theme });
    return r ?? c.notFound();
  });

  /** "shared" (editors only) or "mine"; null when not allowed. */
  function whichList(where: string, s: Session): "shared" | { usr: string } | null {
    if (where === "mine") return { usr: s.usr };
    if (where === "shared" && s.roles.includes("edit")) return "shared";
    return null;
  }

  /** A write that didn't come from the renderers (or from another site): plain text. */
  function forbidden(c: Context) {
    return c.text("forbidden", 403);
  }

  /** The person's words for one message (the API's errors are shown as they are: the renderers toast them). */
  async function said(c: Context, id: string, english: string) {
    return (await tr(c, c.get("session")?.locale)).t(id, english);
  }

  /** A write from our own address (the Origin header), never from another site. */
  function sameOrigin(c: Context) {
    return c.req.header("origin") === origin;
  }

  /** The phone's session, sent as `Authorization: Bearer <session>`. */
  function bearerOf(c: Context) {
    return c.req.header("authorization")?.match(/^Bearer ([A-Za-z0-9_-]{20,})$/)?.[1];
  }

  return app;
}

// ───── What a person sees when something can't go on (pages.ts, OwnWing's error page), in their language

const notSetUp = (t: Translator): Problem => ({
  symbol: "failed",
  title: t.t("links.setup.title", "Sign-in isn't set up"),
  text: t.t("links.setup.text", "Links isn't connected to OwnWing ID yet. Whoever runs it can finish the setup."),
  action: t.t("links.try_again", "Try again"),
  href: "/auth/login",
});

/** A sign-in OwnWing ID or the checks refused, by the SDK's status (403 is `noAccess`). */
function refused(t: Translator, status: 400 | 401 | 500 | 502): Problem {
  const again = t.t("links.try_again", "Try again");
  if (status === 400)
    return {
      symbol: "expired",
      title: t.t("links.refused.stale.title", "This sign-in didn't go through"),
      text: t.t("links.refused.stale.text", "It took too long, it was started in another tab, or its answer didn't check out. Start again from here."),
      action: t.t("links.sign_in_again", "Sign in again"),
      href: "/auth/login",
    };
  if (status === 401)
    return {
      symbol: "failed",
      title: t.t("links.refused.bad.title", "Sign-in wasn't accepted"),
      text: t.t("links.refused.bad.text", "OwnWing ID's answer couldn't be verified, or it was already used. Try again."),
      action: again,
      href: "/auth/login",
    };
  if (status === 502)
    return {
      symbol: "offline",
      title: t.t("links.refused.offline.title", "OwnWing ID isn't answering"),
      text: t.t("links.refused.offline.text", "Links couldn't reach it to finish signing you in. Try again in a moment."),
      action: again,
      href: "/auth/login",
    };
  return notSetUp(t);
}

const noAccess = (t: Translator, ownwing: string): Problem => ({
  symbol: "locked",
  title: t.t("links.access.title", "No access to Links"),
  text: t.t("links.access.text", "Your OwnWing account doesn't include Links yet. Ask whoever runs OwnWing to give it to you."),
  action: t.t("links.back_to_ownwing", "Back to OwnWing"),
  href: ownwing,
});

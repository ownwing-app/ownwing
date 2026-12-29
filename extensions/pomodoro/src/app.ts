import { readFileSync } from "node:fs";
import { Hono, type Context } from "hono";
import { deleteCookie, getCookie, setCookie } from "hono/cookie";
import { streamSSE } from "hono/streaming";
import { ReplayCache, SignIn, STATE_COOKIE, eventAction, hasScope, ownwingLocale, ownwingTheme, safeNext, verifyOwnWingEvent, verifyOwnWingToken } from "@ownwing/sdk";
import type { Translator } from "@ownwing/sdk/i18n";
import { notificationsRoutes, notifier } from "@ownwing/sdk/notify";
import { rank, searchAnswer, searchQuery } from "@ownwing/sdk/search";
import { serve, serveLive } from "@ownwing/sdk/ui";
import { webRenderer } from "@ownwing/sdk/ui/host";
import type { Config } from "./config.js";
import { translatorFor } from "./i18n.js";
import { liveDocument } from "./live.js";
import { createPomodoroMcp } from "./mcp.js";
import { roundDone } from "./notify.js";
import { problemPage, type Problem } from "./pages.js";
import { Pomodoro, PomodoroError, checkSettings, checkTask, type Clock } from "./pomodoro.js";
import { TABS, accessoryScreen, historyScreen, homeScreen, idleScreen, taskForm, taskPicker } from "./screens.js";
import { SESSION_COOKIE, SESSION_SECONDS, Sessions, type Session } from "./sessions.js";
import { history, stats, zoneOf } from "./stats.js";
import { Storage } from "./storage.js";
import { PHASES, type Op, type Phase } from "./timer.js";

/** The launcher icon (manifest `launcher.icon`), served at /icon.svg too. */
const ICON = readFileSync(new URL("../icon.svg", import.meta.url), "utf8");

/** The role every action here needs (the manifest's `auth.roles`). */
const ROLE = "use";

/**
 * Pomodoro, as a Hono app. `deps.fetch` lets the tests stand in for OwnWing (its token endpoint and
 * its notifications), `deps.clock` for the time and the timer's wake-ups.
 */
export function createApp(config: Config, deps: { fetch?: typeof fetch; clock?: Clock } = {}) {
  const replay = new ReplayCache(); // spent token ids: sign-ins and events alike are single use
  const signIn = new SignIn({ ...config.signIn, replay, fetch: deps.fetch });
  const sessions = new Sessions();
  const storage = new Storage(config.usersDir);
  const pomodoro = new Pomodoro(storage, undefined, deps.clock);
  const mcp = createPomodoroMcp(config, pomodoro);
  // a change tells the agents watching it (MCP) and every open screen of that person (`events`: /api/ui/events)
  const watchers = new Map<string, Set<() => void>>();
  pomodoro.onChange = (change) => {
    mcp.notify(change);
    for (const w of watchers.get(change.usr) ?? []) w();
  };
  // OwnWing's notifications (packages/contracts/notifications/README.md; the manifest's `notifications.kinds`): a round
  // or a break that ran to its end is told to its person, in their language, server to server with no key (OwnWing
  // knows Pomodoro by its address); their Notifications place reads through `/api/notifications` below
  const notify = notifier({ ownwing: config.ownwingInternal, fetch: deps.fetch });
  const relayNotifications = notificationsRoutes(notify);
  pomodoro.onEnded = (e) => {
    if (e.sub) void notify.notify(e.sub, async (locale) => roundDone(await translatorFor(locale, undefined), e));
  };
  // the timers that were running when the server stopped: each wakes at its end again
  pomodoro.armAll();
  // the web renderer (the SDK's prebuilt one, `POMODORO_WEB`): Pomodoro serves it at its root and has no web code of its own
  const web = webRenderer({ dir: config.webDir, entry: config.uiEntry, accessory: config.uiAccessory, live: config.uiLive, notifications: config.notifications, app: config.app });
  const secure = config.publicUrl.startsWith("https://");
  const origin = new URL(config.publicUrl).origin;
  const app = new Hono<{ Variables: { session: Session } }>();

  if (!signIn.ready) console.warn("[pomodoro] OWNWING_ID_PUBLIC_KEY is not set: every sign-in is refused until it is");

  // every answer (the renderer's page, the problem pages, the API): never framed by another site, no plugins, its own base
  app.use("*", async (c, next) => {
    await next();
    if (!c.res.headers.has("content-security-policy")) c.res.headers.set("Content-Security-Policy", web.csp);
  });

  app.get("/healthz", (c) => c.text("ok"));
  app.get("/icon.svg", (c) => c.body(ICON, 200, { "Content-Type": "image/svg+xml", "Cache-Control": "public, max-age=3600" }));

  // ───── MCP: coding agents, through OwnWing's MCP gateway (src/mcp.ts; manifest `mcp`). Its own token check, no session.

  app.all(config.mcpPath, (c) => mcp.handle(c.req.raw));

  // ───── 1. Sign-in: OpenID Connect, code + PKCE, with OwnWing (the SDK does the protocol)

  // Where a person goes when Pomodoro can't let them in: OwnWing, which lists their apps.
  const ownwing = `${config.signIn.url}/`;

  /** The words for this request: the person's language (the session's, from OwnWing), else the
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
      console.warn(`[pomodoro] sign-in refused: ${r.reason}`);
      // the reason is for the log (it can name OwnWing's inner address); the person gets a page
      const t = await tr(c);
      return c.html(problemPage(t, r.status === 403 ? noAccess(t, ownwing) : refused(t, r.status)), r.status);
    }
    const { claims } = r;
    // 2. Roles: the token's `scope` holds this person's roles here (the manifest's `auth.roles`)
    if (!hasScope(claims, ROLE) || !claims.usr) {
      const t = await tr(c, ownwingLocale(claims.locale));
      return c.html(problemPage(t, noAccess(t, ownwing)), 403);
    }
    pomodoro.remember(claims.usr, claims.sub); // who they are at OwnWing: a round that ends unseen is told to them
    const id = sessions.start({
      sub: claims.sub, usr: claims.usr, name: claims.name ?? claims.usr, roles: claims.scope.split(" "),
      theme: ownwingTheme(claims.theme) ?? "system", locale: ownwingLocale(claims.locale) ?? null,
    });
    setCookie(c, SESSION_COOKIE, id, { path: "/", httpOnly: true, secure, sameSite: "Lax", maxAge: SESSION_SECONDS });
    return c.redirect(r.next, 302);
  });

  /** "Your OwnWing account" and "All apps" (the renderer's avatar menu): OwnWing's own pages, through our address. */
  app.get("/auth/account", (c) => c.redirect(`${config.signIn.url}/account`, 302));
  app.get("/auth/apps", (c) => c.redirect(`${config.signIn.url}/`, 302));
  app.post("/auth/logout", async (c) => {
    if (!sameOrigin(c)) return forbidden(c);
    sessions.end(getCookie(c, SESSION_COOKIE));
    deleteCookie(c, SESSION_COOKIE, { path: "/", secure });
    return c.redirect(signIn.logoutUrl(), 303); // out of OwnWing too, then back here
  });

  // ───── 3. Events: OwnWing tells us, server to server, when someone is signed out or changes light/dark or language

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

  // ───── The phone's sign-in: OwnWing's iPhone and Android apps trade a five-minute OwnWing token for a session

  app.post("/api/auth/phone", async (c) => {
    if (!c.req.header("content-type")?.startsWith("application/json")) return c.json({ ok: false, error: "JSON only" }, 415);
    const body = (await c.req.json().catch(() => null)) as { token?: unknown; deviceName?: unknown } | null;
    if (!signIn.ready || typeof body?.token !== "string") return c.json({ ok: false, error: "no token" }, 400);
    const { publicKey, issuer, clientId } = config.signIn;
    // the phone's kind of token: no nonce, amr ["device"] (packages/contracts/auth/README.md § OwnWing token); the SDK
    // refuses a coding agent's (`act`): that one is for /mcp alone, never a session
    const r = verifyOwnWingToken(body.token, { publicKey: publicKey!, issuer, audience: clientId, nonce: null, replay });
    if (!r.ok) return c.json({ ok: false, error: r.reason }, 401);
    const { claims } = r;
    if (!hasScope(claims, ROLE) || !claims.usr) return c.json({ ok: false, error: "no access" }, 403);
    const device = typeof body.deviceName === "string" ? body.deviceName.trim().slice(0, 80) : "";
    pomodoro.remember(claims.usr, claims.sub);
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
      // OwnWing itself, asking what someone takes here, or for everything of theirs before they are removed for good: this app
      // keeps it all in their own folder, which Files counts, exports and erases. 404 says so; a 401 would stop the removal
      if (c.req.header("x-ownwing-service")) return c.json({ ok: false, error: "nothing kept here" }, 404);
      if (c.req.path.startsWith("/api/")) return c.json({ ok: false, error: "signed out" }, 401);
      return c.redirect(`/auth/login?next=${encodeURIComponent(c.req.method === "GET" ? c.req.path : "/")}`, 302);
    }
    // the role, on every request too (a session outlives nothing: a role change sends `revoke`)
    if (!s.roles.includes(ROLE)) return c.json({ ok: false, error: "no access" }, 403);
    // a write comes with the renderers' header (a form on another site can't send it), and a browser's from our own address
    // only (another site can't send the phone's bearer)
    if (c.req.method !== "GET" && (c.req.header("x-ownwing-ui") !== "1" || (!bearer && !sameOrigin(c)))) return forbidden(c);
    c.set("session", s);
    await next();
  });

  // ───── The JSON API: what the screens, the live controls and anything else read (contract/), on the one service layer

  /** The person's time zone: `?tz=` (the screens pass `env.timeZone`), else the renderers' header, else UTC. */
  const zone = (c: Context) => zoneOf(c.req.query("tz") ?? c.req.header("x-ownwing-time-zone"));
  const usr = (c: Context) => (c.get("session") as Session).usr;
  /** Every write answers the new state (GET /api/state's shape). */
  const answer = (c: Context, data = pomodoro.load(usr(c)), status: 200 | 201 = 200) => c.json(pomodoro.state(usr(c), zone(c), data), status);

  app.get("/api/state", (c) => answer(c));
  app.get("/api/stats", (c) => c.json(stats(pomodoro.load(usr(c)), zone(c), pomodoro.now())));
  app.get("/api/history", (c) => c.json(history(pomodoro.load(usr(c)), zone(c), pomodoro.now())));

  /** The live activity and its alerts (manifest `ui.live`; README § 2.2), in the person's language. */
  app.get("/api/live", async (c) => {
    const t = await tr(c, c.get("session").locale);
    return serveLive(liveDocument(t, pomodoro.state(usr(c), zone(c))));
  });

  const OPS = ["start", "pause", "resume", "toggle", "skip", "reset"] as const;
  app.post("/api/timer/:op", async (c) => {
    const name = c.req.param("op");
    const body = (await c.req.json().catch(() => ({}))) as Record<string, unknown> | null;
    let op: Op;
    if ((OPS as readonly string[]).includes(name)) op = { op: name as (typeof OPS)[number] };
    else if (name === "extend") {
      const minutes = body?.minutes ?? 5;
      if (typeof minutes !== "number") return failed(c, "invalid");
      op = { op: "extend", minutes };
    } else if (name === "phase") {
      if (!PHASES.includes(body?.phase as Phase)) return failed(c, "invalid");
      op = { op: "phase", phase: body!.phase as Phase };
    } else if (name === "task") {
      const id = body?.id ?? null;
      if (id !== null && typeof id !== "string") return failed(c, "invalid");
      op = { op: "task", id };
    } else return c.json({ ok: false, error: (await said(c)).t("pomodoro.err.unknown", "There's no such action.") }, 404);
    try {
      return answer(c, pomodoro.timer(usr(c), op));
    } catch (e) {
      return failed(c, e);
    }
  });

  app.put("/api/settings", async (c) => {
    const checked = checkSettings(await c.req.json().catch(() => null));
    if (!checked.ok) return c.json({ ok: false, field: checked.field, error: (await said(c)).t("pomodoro.err.setting", "That setting isn't valid.") }, 400);
    return answer(c, pomodoro.settings(usr(c), checked.patch));
  });

  app.get("/api/tasks/:id", async (c) => {
    const task = pomodoro.task(usr(c), c.req.param("id"));
    return task ? c.json(task) : failed(c, new PomodoroError("not_found"));
  });

  app.post("/api/tasks", async (c) => {
    const body = (await c.req.json().catch(() => null)) as Record<string, unknown> | null;
    const input = checkTask(body, false);
    if (!input?.title) return failed(c, "invalid");
    try {
      return answer(c, pomodoro.addTask(usr(c), { title: input.title, estimate: input.estimate, notes: input.notes, current: body?.current === true }).data, 201);
    } catch (e) {
      return failed(c, e);
    }
  });

  app.post("/api/tasks/clear", (c) => answer(c, pomodoro.clearCompleted(usr(c)).data));

  app.patch("/api/tasks/:id", async (c) => {
    const patch = checkTask(await c.req.json().catch(() => null), true);
    if (!patch) return failed(c, "invalid");
    try {
      return answer(c, pomodoro.updateTask(usr(c), c.req.param("id"), patch));
    } catch (e) {
      return failed(c, e);
    }
  });

  app.post("/api/tasks/:id/:what{complete|uncomplete}", async (c) => {
    try {
      return answer(c, pomodoro.updateTask(usr(c), c.req.param("id"), { completed: c.req.param("what") === "complete" }));
    } catch (e) {
      return failed(c, e);
    }
  });

  app.delete("/api/tasks/:id", async (c) => {
    try {
      return answer(c, pomodoro.deleteTask(usr(c), c.req.param("id")));
    } catch (e) {
      return failed(c, e);
    }
  });

  /** OwnWing's Home search (manifest `search`; contract/search.json): this person's tasks, best match first. */
  app.get("/api/search", (c) => {
    const { q, limit } = searchQuery(c.req.url);
    const tasks = pomodoro.load(usr(c)).tasks;
    const hits = rank(tasks, q, [(t) => t.title, (t) => t.notes]).map((task) => ({
      id: task.id,
      title: task.title,
      subtitle: `${task.done} / ${task.estimate}`,
      kind: "task",
      url: `/?entry=${encodeURIComponent(`/api/ui/tasks/${task.id}`)}`,
      date: task.createdAt || undefined,
    }));
    return c.json(searchAnswer("pomodoro", hits, limit));
  });

  /** Its own Notifications place (the web renderer's; the phones ask OwnWing directly): this person's, Pomodoro's only,
   * relayed to OwnWing (`GET /api/notifications`, `POST /api/notifications/read|clear`; contract/README.md). */
  app.on(["GET", "POST"], ["/api/notifications", "/api/notifications/*"], async (c) => (await relayNotifications(c.req.raw, c.get("session").sub)) ?? c.notFound());

  /** The phone signing out of this app: its session ends (OwnWing's own sign-out is the app's). */
  app.delete("/api/session", (c) => {
    sessions.end(bearerOf(c) ?? getCookie(c, SESSION_COOKIE));
    return c.json({ ok: true });
  });

  /** A refused write, in the person's language (the renderers toast `error` as it is). */
  async function failed(c: Context, e: unknown) {
    const code = e instanceof PomodoroError ? e.code : e === "invalid" ? "invalid" : null;
    if (code === "not_found") return c.json({ ok: false, error: (await said(c)).t("pomodoro.err.missing", "No such task.") }, 404);
    if (code === "full") return c.json({ ok: false, error: (await said(c)).t("pomodoro.err.full", "That's as many tasks as Pomodoro keeps. Clear the completed ones first.") }, 400);
    if (code === "invalid") return c.json({ ok: false, error: (await said(c)).t("pomodoro.err.invalid", "That doesn't look right. Check it and try again.") }, 400);
    throw e;
  }

  // ───── The screens (src/screens.ts): documents the web, iPhone and Android renderers draw; the manifest's `ui.entry` is the first

  /** The words for this request, then a screen the SDK checks before it leaves (an invalid one is a bug here: 500, with the problems in the log). */
  const screenOf = async (c: Context, make: (t: Translator, s: Session) => Response | null) => {
    const s = c.get("session");
    const t = await tr(c, s.locale);
    return make(t, s) ?? c.json({ ok: false, error: t.t("pomodoro.err.missing", "No such task.") }, 404);
  };

  app.get("/api/ui/home", (c) => {
    const tab = TABS.find((x) => x === c.req.query("tab"));
    return screenOf(c, (t) => serve(homeScreen(t, tab)));
  });
  app.get("/api/ui/idle", (c) => screenOf(c, (t) => serve(idleScreen(t))));
  app.get("/api/ui/accessory", (c) => screenOf(c, (t) => serve(accessoryScreen(t), { accessory: true })));
  app.get("/api/ui/history", (c) => screenOf(c, (t) => serve(historyScreen(t))));
  app.get("/api/ui/tasks/new", (c) => screenOf(c, (t) => serve(taskForm(t, undefined, { current: c.req.query("current") === "1" }))));
  app.get("/api/ui/tasks/pick", (c) => screenOf(c, (t) => serve(taskPicker(t))));
  app.get("/api/ui/tasks/:id", (c) =>
    screenOf(c, (t, s) => {
      const task = pomodoro.task(s.usr, c.req.param("id"));
      return task ? serve(taskForm(t, task)) : null;
    }),
  );

  /** Server-sent events: `changed` whenever this person's timer, settings or tasks change, so every open screen reads again (the screens' `events`). */
  app.get("/api/ui/events", (c) =>
    streamSSE(c, async (stream) => {
      const who = usr(c);
      let wake: (() => void) | null = null;
      let changed = false;
      const poke = () => {
        changed = true;
        wake?.();
      };
      const mine = watchers.get(who) ?? new Set();
      watchers.set(who, mine);
      mine.add(poke);
      const leave = () => {
        mine.delete(poke);
        if (!mine.size && watchers.get(who) === mine) watchers.delete(who);
      };
      stream.onAbort(leave);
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
        leave();
      }
    }),
  );

  // ───── The web: the renderer's page at the root (a person is signed in: the middleware above), its files, its config

  app.get("*", async (c) => {
    const s = c.get("session");
    const r = await web.handle(c.req.raw, { person: { sub: s.sub, name: s.name, username: s.usr }, locale: s.locale, theme: s.theme });
    return r ?? c.notFound();
  });

  /** A write that didn't come from the renderers (or from another site): plain text. */
  function forbidden(c: Context) {
    return c.text("forbidden", 403);
  }

  /** The person's words for the API's errors (shown as they are: the renderers toast them). */
  const said = (c: Context) => tr(c, c.get("session")?.locale);

  /** A write from our own address (the Origin header), never from another site. */
  function sameOrigin(c: Context) {
    return c.req.header("origin") === origin;
  }

  /** The phone's session, sent as `Authorization: Bearer <session>`. */
  function bearerOf(c: Context) {
    return c.req.header("authorization")?.match(/^Bearer ([A-Za-z0-9_-]{20,})$/)?.[1];
  }

  return Object.assign(app, { pomodoro });
}

// ───── What a person sees when something can't go on (pages.ts, OwnWing's error page), in their language

const notSetUp = (t: Translator): Problem => ({
  symbol: "failed",
  title: t.t("pomodoro.setup.title", "Sign-in isn't set up"),
  text: t.t("pomodoro.setup.text", "Pomodoro isn't connected to OwnWing yet. Whoever runs it can finish the setup."),
  action: t.t("pomodoro.try_again", "Try again"),
  href: "/auth/login",
});

/** A sign-in OwnWing or the checks refused, by the SDK's status (403 is `noAccess`). */
function refused(t: Translator, status: 400 | 401 | 500 | 502): Problem {
  const again = t.t("pomodoro.try_again", "Try again");
  if (status === 400)
    return {
      symbol: "expired",
      title: t.t("pomodoro.refused.stale.title", "This sign-in didn't go through"),
      text: t.t("pomodoro.refused.stale.text", "It took too long, it was started in another tab, or its answer didn't check out. Start again from here."),
      action: t.t("pomodoro.sign_in_again", "Sign in again"),
      href: "/auth/login",
    };
  if (status === 401)
    return {
      symbol: "failed",
      title: t.t("pomodoro.refused.bad.title", "Sign-in wasn't accepted"),
      text: t.t("pomodoro.refused.bad.text", "OwnWing's answer couldn't be verified, or it was already used. Try again."),
      action: again,
      href: "/auth/login",
    };
  if (status === 502)
    return {
      symbol: "offline",
      title: t.t("pomodoro.refused.offline.title", "OwnWing isn't answering"),
      text: t.t("pomodoro.refused.offline.text", "Pomodoro couldn't reach it to finish signing you in. Try again in a moment."),
      action: again,
      href: "/auth/login",
    };
  return notSetUp(t);
}

const noAccess = (t: Translator, ownwing: string): Problem => ({
  symbol: "locked",
  title: t.t("pomodoro.access.title", "No access to Pomodoro"),
  text: t.t("pomodoro.access.text", "Your OwnWing account doesn't include Pomodoro yet. Ask whoever runs OwnWing to give it to you."),
  action: t.t("pomodoro.back_to_ownwing", "Back to OwnWing"),
  href: ownwing,
});

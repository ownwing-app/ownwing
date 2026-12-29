# Build an OwnWing extension

An **extension** is your own app, running in your OwnWing stack as if it were part of it: people
sign in to it with OwnWing, it shows up in the app launcher on the web, the iPhone and Android, the
owner decides who may use it and what they may do, and it hears when someone is signed out.

**Start with one command.** In an OwnWing checkout:

```sh
./ownwing ext new recipes --name "Recipes"           # extensions/recipes, running and tested
tools/scripts/agent/checks.sh <id>                       # here recipes: npm ci, test, build
```

It writes a whole extension from **Pomodoro**, the example in
[`extensions/pomodoro`](../extensions/pomodoro) (a focus timer: rounds and breaks, the tasks you work
on, your day against a goal, your streak), with every name changed, its strings and a placeholder icon
([`tools/scripts/ext-new.py`](../tools/scripts/ext-new.py); `--help` lists `--color`, `--description`, `--order`).
It is an **adaptive** extension: it describes its screens as data and OwnWing's web, iPhone and
Android apps draw them with native controls, so it has no web UI code and no iPhone package
([section 9](#9-your-extensions-screens)).

Your new app starts as Pomodoro under its new name. Its data stays the timer's until you replace it:
the person's file (`extensions/<id>/src/storage.ts`), the service and its rules
(`extensions/<id>/src/pomodoro.ts`, `extensions/<id>/src/timer.ts`), the routes in
`extensions/<id>/src/app.ts`, the shapes in `extensions/<id>/contract/`, then the screens
(`extensions/<id>/src/screens.ts`, `extensions/<id>/src/live.ts`). Sign-in, the role, events and
storage are done. This tutorial explains what the generated app does, part by part, in Pomodoro's code.

You need Node 22 or newer, Python 3 and Docker. You don't need to know OpenID Connect: the SDK does it.

1. [The manifest](#1-the-manifest)
2. [Sign-in with the SDK](#2-sign-in-with-the-sdk)
3. [Roles](#3-roles)
4. [Events](#4-events)
5. [Per-person storage](#5-per-person-storage)
6. [The launcher icon](#6-the-launcher-icon)
7. [Package it and `./ownwing ext add`](#7-package-it-and-ownwing-ext-add)
8. [Testing locally](#8-testing-locally)
9. [Your extension's screens](#9-your-extensions-screens)
10. [Optional: a compiled iPhone module](#10-optional-a-compiled-iphone-module)
11. [Your extension in coding agents (MCP)](#11-your-extension-in-coding-agents-mcp)

Also: [Get apps from Community apps](#get-apps-from-community-apps) and [Publish your app](#publish-your-app).

The rules behind all this (what OwnWing promises an extension, and what it doesn't give it) are
in [`tools/agent/design/extensions.md`](../tools/agent/design/extensions.md); the sign-in contract is
[`packages/contracts/auth/README.md`](../packages/contracts/auth/README.md).

---

## 1. The manifest

`ownwing-extension.json` tells OwnWing who your app is, where it runs, who may do what in it, and
how to show it. `ext new` writes it; this is Pomodoro's:

```json
{
  "id": "pomodoro",
  "name": "Pomodoro",
  "description": "A focus timer: rounds, breaks, tasks and your streak",
  "version": "0.1.0",
  "ownwing": ">=1.0",
  "host": "pomodoro",
  "service": "pomodoro:3000",
  "auth": {
    "redirect": "/auth/callback",
    "postLogout": "/",
    "events": "/auth/events",
    "roles": {
      "use": "Use the timer and keep their own tasks and history"
    },
    "presets": {
      "user": { "name": "User", "roles": ["use"] }
    },
    "defaultRoles": { "admin": ["use"], "member": ["use"] }
  },
  "launcher": { "icon": "icon.svg", "color": "#EE5596", "order": 90 },
  "storage": { "perPerson": "Pomodoro" },
  "ui": { "entry": "/api/ui/home", "accessory": "/api/ui/accessory", "live": "/api/live" },
  "mcp": { "path": "/mcp" },
  "search": { "path": "/api/search" },
  "notifications": { "kinds": { "round.done": "When a focus round or a break ends" } },
  "settings": [
    { "env": "POMODORO_PUBLIC_URL", "label": "Its own address (default https://pomodoro.<your domain>)", "optional": true }
  ]
}
```

| Key | Meaning |
|---|---|
| `id` | 2–24 lowercase letters, digits and dashes, starting with a letter, unique in the install. It is also your **client id** at OwnWing and the `aud` of every token you get. |
| `host`, `service` | Your address (`https://pomodoro.<domain>`), and the container and port the proxy and OwnWing reach inside the stack; you publish no ports. |
| `auth.redirect`, `auth.postLogout`, `auth.events` | Your sign-in callback, where people land after signing out, and where OwnWing posts signed events (step 4). |
| `auth.roles`, `presets`, `defaultRoles` | What the owner can give people in your app (with the admin page's label), named sets of them, and what new people get by account kind. |
| `languages` | What you speak besides English (`["fr", "pt-BR"]`); leave it out for English only. The translation tools write it ([Languages](languages.md#in-your-own-extension)). Someone who chose another language sees your app in English with a short notice. |
| `launcher` | Your icon, the colour behind it and your place in the launcher. |
| `storage.perPerson` | A folder of yours inside each person's files: `/users/<username>/Pomodoro` (step 5). |
| `storage.managed` | `true` when your app names the files in that folder itself (its database records them by path): Files then shows the folder read-only. Default `false`. |
| `ui` | Your screens, as data (step 9): the first one (`entry`), and optionally a bar on every screen (`accessory`) and a live activity (`live`). |
| `mcp` | Only with an MCP server for coding agents (step 11): `{ "path": "/mcp" }`, where it answers on your service (`path` defaults to `/mcp`). |
| `search` | Only to show up in the Home search (step 12): `{ "path": "/api/search" }`. |
| `notifications` | Only to post notifications (step 13): `{ "kinds": { "<kind>": "<when it's sent>" } }`, 1 to 32 kinds. |
| `health` | Only to read some of the phone's health data (step 14): `{ "path": "/api/health", "read": ["activeEnergy", "steps"] }`. Needs `ui`. |
| `backup` | Only with a database of your own: how `./ownwing backup` saves it consistently (step 7). |
| `settings` | Environment variables the installer lists for the owner. |
| `ios` | Only with a native iPhone module (step 10): `{ "module": "…Module", "product": "…Feature" }`. |

You never register your app by hand: OwnWing reads the manifest when it starts. The full rules
are [`extensions/schema/ownwing-extension.schema.json`](../extensions/schema/ownwing-extension.schema.json);
`./ownwing ext check <folder>` checks the ones OwnWing enforces.

## 2. Sign-in with the SDK

OwnWing is an OpenID Connect provider. Your app sends the browser there, gets it back with a
one-time code, trades the code for an **ID token** server to server, checks the token, and starts
its own session. The token is a short-lived **OwnWing token** signed with OwnWing's Ed25519 key.

The [`@ownwing/sdk`](../packages/sdk/typescript) package does every step of that for you (PKCE, `state`,
`nonce`, the code exchange, and all the checks on the token), and it passes the same test vectors
as OwnWing's own apps. There are versions for [Rust](../packages/sdk/rust) and [Swift](../packages/sdk/swift) too;
using any other OpenID Connect library is fine as well.

```sh
npm install @ownwing/sdk hono @hono/node-server
```

> Inside this repo the example uses the SDK from `packages/sdk/typescript` (`"file:../../packages/sdk/typescript"`,
> built by the `preinstall` script). In your own project, use the version above.

**Configuration** comes from the environment the stack gives every app
([`extensions/pomodoro/src/config.ts`](../extensions/pomodoro/src/config.ts)):

```ts
import { configFromEnv as signInFromEnv } from "@ownwing/sdk";

export function configFromEnv(env: Record<string, string | undefined> = process.env): Config {
  const domain = env.OWNWING_DOMAIN?.trim() || "ownwing.localhost";
  const publicUrl = (env.POMODORO_PUBLIC_URL?.trim() || `https://pomodoro.${domain}`).replace(/\/+$/, "");
  return {
    …
    // OWNWING_ID_ISSUER, OWNWING_ID_URL, OWNWING_ID_TOKEN_URL, OWNWING_ID_PUBLIC_KEY; our client id is the manifest's `id`
    signIn: signInFromEnv(env, { clientId: env.POMODORO_CLIENT_ID?.trim() || "pomodoro", publicUrl }),
  };
}
```

Without `OWNWING_ID_PUBLIC_KEY` every sign-in is refused: the SDK fails closed.

**Two routes** do the whole sign-in ([`extensions/pomodoro/src/app.ts`](../extensions/pomodoro/src/app.ts), section 1):

```ts
import { ReplayCache, SignIn, STATE_COOKIE, ownwingLocale, ownwingTheme, safeNext } from "@ownwing/sdk";

const replay = new ReplayCache(); // spent token ids: sign-ins and events alike are single use
const signIn = new SignIn({ ...config.signIn, replay, fetch: deps.fetch });
const secure = config.publicUrl.startsWith("https://");

// 1. Off to OwnWing, with a fresh state, nonce and PKCE verifier kept in a short cookie.
app.get("/auth/login", async (c) => {
  if (!signIn.ready) { … }                  // no OwnWing key yet: a page that says so
  const prompt = c.req.query("prompt") === "login" ? "login" : undefined;
  const { url, cookie } = signIn.begin(safeNext(c.req.query("next")), { prompt });
  setCookie(c, STATE_COOKIE.name, cookie, { path: STATE_COOKIE.path, httpOnly: true, secure, sameSite: "Lax", maxAge: STATE_COOKIE.maxAge });
  return c.redirect(url, 302);
});

// 2. Back from OwnWing: check the state and issuer, trade the code, verify the ID token.
app.get("/auth/callback", async (c) => {
  const pending = getCookie(c, STATE_COOKIE.name);
  deleteCookie(c, STATE_COOKIE.name, { path: STATE_COOKIE.path, secure });
  const r = await signIn.finish({ code: c.req.query("code"), state: c.req.query("state"), iss: c.req.query("iss"), error: c.req.query("error") }, pending);
  if (!r.ok) {
    if (r.relogin) return c.redirect(r.relogin, 302);
    …                                       // a page in the person's language, with r.status
  }
  const { claims } = r;                     // sub (the person), usr (username), name, scope (their roles), theme, locale, …
  // 2. Roles: step 3
  const id = sessions.start({
    sub: claims.sub, usr: claims.usr, name: claims.name ?? claims.usr, roles: claims.scope.split(" "),
    theme: ownwingTheme(claims.theme) ?? "system", locale: ownwingLocale(claims.locale) ?? null,
  });
  setCookie(c, SESSION_COOKIE, id, { path: "/", httpOnly: true, secure, sameSite: "Lax", maxAge: SESSION_SECONDS });
  return c.redirect(r.next, 302);
});
```

After that your app runs on **its own session**
([`extensions/pomodoro/src/sessions.ts`](../extensions/pomodoro/src/sessions.ts): a random id in the
`pomodoro_session` cookie, kept in memory). Keep it at most a day (`SESSION_SECONDS`): OwnWing
asks apps to check back daily, and a silent trip through `/auth/login` does that without the person
noticing. When sign-in can't go on (no access, a stale state, OwnWing not answering), Pomodoro
draws one small page in the person's language
([`extensions/pomodoro/src/pages.ts`](../extensions/pomodoro/src/pages.ts)); it is the only page it
draws itself.

**Signing out** ends your session, then OwnWing's, so one "Sign out" means signed out:

```ts
app.post("/auth/logout", async (c) => {
  if (!sameOrigin(c)) return forbidden(c);
  sessions.end(getCookie(c, SESSION_COOKIE));
  deleteCookie(c, SESSION_COOKIE, { path: "/", secure });
  return c.redirect(signIn.logoutUrl(), 303); // out of OwnWing too, then back here
});
```

Every other request goes through one middleware: it takes a browser's cookie or the phone's bearer
(step 10), and sends strangers to `/auth/login?next=<the page>` (a 401 for `/api/`). It also refuses a
write from another site: one without the renderers' `X-OwnWing-UI: 1` header (step 9), or a
browser's whose `Origin` isn't Pomodoro's own address.

OwnWing's server asks an app things too, with an `X-OwnWing-Service` token in place of a person's
session: what someone takes (`GET /api/usage`), and before they are removed for good, everything of
theirs (`POST /api/export`, then `/api/erase`). Pomodoro answers 404, "nothing kept here": its data is
in the person's own folder (step 5), which Files counts, exports and erases. An app that keeps
people's data anywhere else answers them itself (`packages/contracts/workspace/README.md`); a 401
stops the removal.

## 3. Roles

The ID token's `scope` holds **this person's roles in your app**, as the role names from your
manifest, separated by spaces. The owner gives roles in OwnWing's admin page, where Pomodoro's
one role shows as `pomodoro.use`; your app sees `scope: "use"`.

| Role (admin page) | `scope` word | In Pomodoro |
|---|---|---|
| `pomodoro.use` | `use` | use the timer and keep their own tasks and history |

Its preset is `user`, and admins and members get it by default (`defaultRoles`); the owner changes
that per person or group. An app with more to separate (who may only look, who may change what is
shared) names a role for each and checks the one each action needs.

Check roles with `hasScope` when the session starts, and again on each request:

```ts
import { hasScope } from "@ownwing/sdk";

const ROLE = "use"; // the manifest's auth.roles

// at sign-in: no `use`, no Pomodoro (a page that says so)
if (!hasScope(claims, ROLE) || !claims.usr) { … return c.html(problemPage(t, noAccess(t, ownwing)), 403); }

// and on every request, in the session middleware
if (!s.roles.includes(ROLE)) return c.json({ ok: false, error: "no access" }, 403);
```

OwnWing only gives a token to people who have at least one role in your app, but checking is
cheap and your app stays right if someone mis-configures it.

When the owner changes someone's roles, OwnWing sends your app a `revoke` (next step). Their
next visit signs them in again silently, with the new roles.

## 4. Events

OwnWing tells your server things as they happen, with a signed token posted to
`auth.events`:

```
POST /auth/events   {"token": "<signed event>"}     over the stack's network
```

| Event | What to do |
|---|---|
| `revoke` | End every session of that person (they were paused, removed, or their roles changed). |
| `prefs` | Their light or dark choice, or their language, changed: use it in every session of theirs. |
| `logout` | End the one session named by `sid` (only apps OwnWing marks for it get this). |
| anything else | Answer 200 and ignore it. |

```ts
import { eventAction, verifyOwnWingEvent } from "@ownwing/sdk";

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
```

Pomodoro hands the session's theme and language to the web renderer with every page (step 9), which
draws light, dark, or follows the device for `system`; every screen is built in that language. The
ID token carries the same `theme` and `locale` at sign-in.

OwnWing retries an event it couldn't deliver for a day, so it's fine to be briefly down.

## 5. Per-person storage

With `"storage": { "perPerson": "Pomodoro" }`, each person gets a folder of yours inside their own
files: `/users/<username>/Pomodoro`. It sits next to their photos and documents, so it is backed up
with them and they can see and take their data.

Pomodoro keeps everything there, one plain JSON file per person
([`extensions/pomodoro/src/storage.ts`](../extensions/pomodoro/src/storage.ts)):

```
/users/<username>/Pomodoro/pomodoro.json   one person's settings, timer, tasks and history
/data                                      the app's own folder: unused yet (shared data would go here)
```

Nothing is shared between people, so each person's timer, tasks and history are theirs alone. An app
with shared data (a household's list) keeps it in `/data`, its own folder in the stack.

The username is the token's `usr`. It comes from a verified token, but a path is a path, so check
it anyway before you build one:

```ts
const USERNAME = /^[a-z][a-z0-9-]{1,23}$/;

file(usr: string): string {
  // the username comes from a verified token, but a path is a path: check it anyway
  if (!USERNAME.test(usr)) throw new Error("not an OwnWing username");
  return join(this.usersDir, usr, "Pomodoro", FILE);
}
```

Write safely: a temporary file, then a rename, so a crash never leaves half a file:

```ts
writeFileSync(`${file}.tmp`, JSON.stringify(kept, null, 2) + "\n");
renameSync(`${file}.tmp`, file);
```

Read carefully too: people can open the file, so Pomodoro checks every field it reads (`normalize`),
and a file edited by hand never breaks the app. Only ever touch your own folder in someone's files;
OwnWing gives extensions no other app's data.

**It is an app folder in Files.** Its name at the top of each person's home is kept for your app,
as `Photos` is for Photos: nobody can take that name, rename the folder, move it or put it in the
trash. People still open it and see their files there. When your app names the files itself (a
database keeps each one by its path, so a file renamed behind its back is lost to it), add
`"managed": true`:

```json
"storage": { "perPerson": "Notes", "managed": true }
```

and Files shows the whole folder read-only. Pomodoro keeps one plain JSON file that people may look
at, so it leaves `managed` off.

Files learns the app folders from `OWNWING_APP_FOLDERS`, which `./ownwing` writes into `.env` from
the manifests of the extensions you added (a managed value, like `OWNWING_APPS`: never edit it by
hand) and the stack passes to Files: comma-separated `<id>=<Folder>`, with `:ro` when `managed` is
true, for example `notes=Notes:ro,pomodoro=Pomodoro`. `ext add` and `ext remove` rewrite it.

## 6. The launcher icon

Every OwnWing app has a logo in the same language, drawn on a 120 × 120 grid (the whole style, with every
app's colour, is the `ownwing-icons` skill, `.claude/skills/ownwing-icons/SKILL.md`):

- a tile of **your own bright colour**, flat, corners `rx="30"`, no line around it. The colours kept
  free for new apps are lime `#A3D43B`, clay `#D9A066`, orchid `#D986EA`, food `#FF9A3D` and steel `#8FA9CC`. Ink has to
  read on it: your logo's tile and main button take it, and a pale tone of it is the wall behind your app's screens;
- **one symbol** in flat shapes with no outline, about 72 units wide in the middle, at least 20 from every edge;
- white first, **one part gold** (`#FFC83D`), the thing that matters. No gradient, shadow or letters.

You draw only the symbol, in `.agents/brand/mark.mjs`; `node docs/brand/system/assets.mjs <your folder>` writes `icon.svg`
and any other size you name in it (a favicon, a home-screen icon):

```js
export default {
  color: '#A3D43B',
  // F.p a filled path, F.o a circle, F.l a line; F.w white, F.y gold, F.b and F.lb blue, F.k2 the dark blue of small lines; 0, 0 is the middle of the tile
  symbol: F => F.p('M-22 -36H8L26 -18V30Q26 36 20 36H-22Q-28 36 -28 30V-30Q-28 -36 -22 -36Z', F.w, 4.6)
    + F.o(-13, -15, 6.5, F.y) + F.l('M-14 4H13M-14 20H5', F.k2, 5),
  icons: { 'public/favicon.ico': 'ico', 'public/apple-touch-icon.png': ['bleed', 180] },
};
```

Name it in the manifest (`"launcher": { "icon": "icon.svg", "color": "#EE5596" }`) and serve it at
`/icon.svg` too, for your own favicon and header (Pomodoro does, in
[`extensions/pomodoro/src/app.ts`](../extensions/pomodoro/src/app.ts)). `ext new` draws a
placeholder in your colour; replace its symbol with your own.

## 7. Package it and `./ownwing ext add`

An extension is **one folder**: the manifest, `compose.yaml` (one service), a `Dockerfile`,
`icon.svg`, a README, its code and tests (and `contract/`, `ios/` when it has a phone module). The
[Dockerfile](../extensions/pomodoro/Dockerfile) builds the web renderer and one bundled server
file, and runs it as an unprivileged user; [`compose.yaml`](../extensions/pomodoro/compose.yaml)
names no network (it joins the stack's), publishes no ports (the proxy routes `pomodoro.<domain>` to
`pomodoro:3000` from the manifest), keeps its data in `<OWNWING_DATA>/extensions/<id>`, mounts
people's folders at `/users`, runs as the install's user, `read_only` with every capability dropped.
`ext new` writes both; keep those rules when you change them.

Then, from your OwnWing folder:

```sh
./ownwing ext check extensions/pomodoro     # is the folder a valid extension?
./ownwing ext add extensions/pomodoro       # or a git URL
./ownwing up
```

An extension that describes its screens as data (its manifest has `"ui": {"entry": "/api/ui/home"}`,
see [`packages/contracts/ui/README.md`](../packages/contracts/ui/README.md)) can draw them on the web while you build,
with no OwnWing stack running:

```sh
./ownwing ext preview extensions/<id> --target http://127.0.0.1:3000   # your extension's dev server
```

It prints a page address (`http://127.0.0.1:8788/`; add `?entry=/api/ui/other` for another screen or
`?theme=dark`) and two environment variables to start your extension with. The preview signs in for you
the way the iPhone does (a throwaway key, trusted by nothing but your own dev server).

`ext add` shows what the extension's compose file asks of the machine and lists its `settings`
(set them in `.env`), asks before going on (`--yes` skips the question once you've read it, for a
script), adds it to the stack, and restarts OwnWing if the stack is running so it registers the
app (otherwise `./ownwing up` does). Open `https://pomodoro.<domain>`, or tap Pomodoro in
the launcher. Later: `./ownwing ext list`, `ext remove pomodoro`; new code is `./ownwing up --build`,
which also hands OwnWing a changed manifest or icon. A manifest that breaks the schema is skipped by
OwnWing with only a line in its log, so run `ext check` first.

**Backups.** `./ownwing backup` saves every extension's data folder,
`<OWNWING_DATA>/extensions/<id>/`, in `extensions.tar.gz`; a per-person folder (Pomodoro's JSON) goes
with people's files, which the owner backs up as ever ([backup and restore](backup.md)). Plain files
need nothing more. A database that is written while it runs (Postgres, MySQL, a busy SQLite) can't be copied file
by file, so the manifest says how to dump it:

```json
"backup": {
  "service": "notes-db",
  "dump": "pg_dumpall -U notes --clean --if-exists",
  "restore": "psql -q -U notes -d postgres",
  "skip": ["db"]
}
```

| Key | Meaning |
|---|---|
| `service` | The compose service that holds the database (one of your `compose.yaml`'s). |
| `dump` | A shell command run in that service that prints the whole dump on stdout. |
| `restore` | A shell command run there that reads the dump on stdin. |
| `skip` | Folders under your data folder left out of `extensions.tar.gz` (the database's own files, which the dump replaces). |

Backup runs `docker compose exec -T <service> sh -c "<dump>"` and keeps the output, gzipped, as
`dumps/<id>.gz` in the backup folder; `./ownwing restore` puts the data folder back,
starts the service and pipes the dump into `restore` ([backup and restore](backup.md)).

## 8. Testing locally

You can test everything without an OwnWing server running. The SDK's testing helper makes a
throwaway signing key and signs tokens with it:

```ts
import { testIssuer } from "@ownwing/sdk/testing";
const id = testIssuer("https://ownwing.example.com");   // id.publicKey goes in OWNWING_ID_PUBLIC_KEY
const token = id.sign({ sub: "u_abcdefgh23", aud: "pomodoro", usr: "sam", scope: "use", amr: ["passkey"], auth_time: now - 5, nonce });
```

Pomodoro's tests ([`extensions/pomodoro/test/app.test.ts`](../extensions/pomodoro/test/app.test.ts)) build the app with a
**fake token endpoint** (`createApp` passes a `fetch` to the SDK's `SignIn`), then walk the real browser dance:

```ts
const login = await app.request("/auth/login?next=/");                       // 302 to OwnWing
const authorize = new URL(login.headers.get("location")!);                   // has state, nonce, code_challenge
// the fake endpoint checks the code and PKCE verifier, and answers id.sign({…, nonce})
const callback = await app.request(`/auth/callback?code=hac_test&state=…&iss=…`, { headers: { cookie: cookie(login, "ow_state")! } });
// → 302 to "/", with a pomodoro_session cookie
```

They cover: the redirect and its PKCE parameters, a good sign-in, a state from another browser,
someone without `use`, sign-out, `revoke` and `prefs` events, forged and replayed events, each
person's file landing in `/users/<username>/Pomodoro` and nobody else's, a write from another site
or without the renderers' header refused, the timer and task API, the phone's sign-in, the Home
search, the live document, and every screen validating (no errors, no warnings), idle and running,
in four languages. A test clock (`deps.clock`) moves time on without waiting.
[`timer.test.ts`](../extensions/pomodoro/test/timer.test.ts) checks the timer's rules on their own,
[`mcp.test.ts`](../extensions/pomodoro/test/mcp.test.ts) the MCP server (step 11).

```sh
cd extensions/pomodoro
npm ci && npm test && npm run build
docker build --build-context sdk=../../packages/sdk -t ownwing-pomodoro .   # in this repo (it builds the web renderer too)
```

To click through it for real, run OwnWing on your laptop (`./ownwing init` keeps the default
domain `ownwing.localhost`, which needs no DNS), add the extension, and open
`https://pomodoro.ownwing.localhost`.

## 9. Your extension's screens

An adaptive extension has no UI code of its own. It answers `GET /api/ui/...` with **screen
documents** (JSON: a title, a toolbar, the data it reads, a body of blocks) and OwnWing's apps draw
them natively: SwiftUI on the iPhone, Compose on Android, OwnWing's web renderer in the browser, in
OwnWing's look, light and dark, in the person's language, right to left, with VoiceOver and TalkBack.
The specification is [`packages/contracts/ui/README.md`](../packages/contracts/ui/README.md); the examples to copy are
in [`packages/contracts/ui/examples/`](../packages/contracts/ui/examples) (a task app, settings, charts, a week planner
made only of primitives, a diet and gym app).

**The manifest** names the first screen (every other screen is a path it navigates to) and,
optionally, an `accessory`: a small screen drawn on every screen of the extension
([`packages/contracts/ui/README.md`](../packages/contracts/ui/README.md) § 2.1), and a `live`
document: something running that the person follows from outside the app (§ 2.2). Pomodoro has all three:

```json
"ui": { "entry": "/api/ui/home", "accessory": "/api/ui/accessory", "live": "/api/live" }
```

**A screen**, built in code with the SDK (`@ownwing/sdk/ui`, TypeScript; `ownwing::ui` in Rust,
feature `ui`) and answered per request, so every word is in the person's language:

```ts
import { screen, list, section, repeat, row, expr, act, serve } from "@ownwing/sdk/ui";

app.get("/api/ui/home", async (c) => {
  const t = await translatorFor(session.locale, c.req.header("accept-language"));
  return serve(screen({                                     // serve checks it and answers with the screens' media type
    title: t.t("notes.title", "Notes"),
    largeTitle: true,
    state: { query: "" },                                   // the screen's variables
    data: { notes: { url: "/api/notes", select: "items" } },   // read from your own API with the person's session
    search: { bind: "query" },                              // the platform's search field
    toolbar: [{ id: "add", label: t.t("notes.add", "New note"), icon: "add", action: act.navigate("/api/ui/notes/new", "sheet") }],
    body: list([section([
      repeat({
        items: expr("filter(data.notes, n => contains(lower(n.title), lower(state.query)))"),
        key: expr("note.id"), as: "note",
        template: row({ title: "=note.title", accessory: "chevron", onTap: act.navigate("='/api/ui/notes/' + note.id") }),
      }),
    ])]),
  }));
});
```

What a screen is made of:

- **Ready-made blocks**, native on every platform: `list`, `row` (with swipe actions), `detail`, `form` and
  its `field`s (text, toggle, picker, date, photo…), `chart`, `map`, `tabs`, `sheet`, `empty`, `button`… Revision 3 adds `secret` and `tokens` fields, camera and
  scanner capture, `donut` and `gauge` charts and keyboard shortcuts (`packages/contracts/ui/README.md` § 4.4, § 4.12).
- **Primitives** for anything else: `vstack`, `hstack`, `grid`, `scroll`, `absolute` (children placed by
  coordinates: planners, timelines), `text`, `icon`, `shape`, `path`, `repeat`, `if`.
- **Expressions**: a string starting with `=` (`"=item.done and not state.hidden"`) is a small, safe,
  side-effect-free language with helpers for lists, text, numbers and dates, computed on the device
  and identical on every platform.
- **Actions**, the only side effects: `http` (call your API, then refresh or navigate), `navigate`, `set`
  (state), `confirm`, `toast`, `open`, `share`, `copy`, `haptic`…

Data goes **in** through `data` sources (paths on your own address, fetched with the person's session, kept
for offline reading) and **out** through `http` actions. Your API checks roles as ever: a screen
only hides a button, the server decides. A write carries the header `X-OwnWing-UI: 1`, which a form on
another site can't send, so refuse a write without it (Pomodoro's session middleware does).

**Pomodoro shows most of it**, in [`extensions/pomodoro/src/screens.ts`](../extensions/pomodoro/src/screens.ts):

- **Tabs**: the first screen is four (timer, tasks, stats, settings), and remembers the one you were on.
- **One layout for portrait, one for landscape**: the timer tab switches on `env.orientation`, the ring
  above the controls on a phone held upright, beside them on its side or in a wide window. The ring is
  the `timer` block, which counts on the device between two answers.
- **Swipe actions** on each task (complete, set as current, delete) and a menu; a **form in a sheet** to
  add or edit one; a **gauge** and a **bar chart** in the stats.
- **Keyboard shortcuts**: space starts or pauses, `s` skips, `r` resets, `e` adds five minutes, `1` to
  `3` pick a phase, `n` adds a task, `i` opens the idle screen.
- **One source of truth**: every screen reads `GET /api/state`, every control calls the API, and the
  screens' `events` (`/api/ui/events`, server-sent) make every open screen, on every device, read again
  when anything changes, a round ending by itself included.

**An ambient screen.** Pomodoro's idle screen is a desk clock: full screen with no chrome, the display
kept on, the picture moved a few points each minute so an OLED screen doesn't mark
(`packages/contracts/ui/README.md` § 2.3). One key
in the document makes it one; open it with `act.navigate("/api/ui/idle", "fullScreen")`:

```ts
return screen({
  title: "Pomodoro",
  ambient: { keepAwake: true, dim: 0, shift: true },
  …
});
```

**The accessory bar.** Pomodoro's is one line on every screen while a round runs or waits: the phase,
the task, the time left and a pause button. It hides when the timer is idle (its body's `if`).

**A live activity.** `ui.live` answers a **live document**, and every platform shows it with its own
system surface: the iPhone's Live Activity and Dynamic Island, Android's ongoing notification, the web
tab's title. It carries up to three controls (Pomodoro's: pause, skip, five more minutes) that call your
API without opening the app, and **alerts**, the notifications each device schedules for the end of a
round. It is plain data in the person's language, no expressions
([`extensions/pomodoro/src/live.ts`](../extensions/pomodoro/src/live.ts); § 2.2):

```ts
app.get("/api/live", async (c) => {
  const t = await tr(c, c.get("session").locale);
  return serveLive(liveDocument(t, pomodoro.state(usr(c), zone(c))));
});
```

A screen asks for the person's permission to notify with the `allowNotifications` action, from a
button they tap (Pomodoro's timer tab and settings have one).

**On the web, your extension serves OwnWing's prebuilt renderer at its own root** and has no web code
(`@ownwing/sdk/ui/host`):

```ts
const web = webRenderer({ dir: config.webDir, entry: "/api/ui/home", app: { id: "notes", name: "Notes", color: "#8E5BE8", languages: manifest.languages } });
app.get("*", async (c) => (await web.handle(c.req.raw, { person, locale, theme })) ?? c.notFound());   // after your session check
```

The renderer is built from [`packages/sdk/react`](../packages/sdk/react) (`npm run web` in the extension builds it into
`./web`; the Dockerfile's `web` stage does the same in the image). Its answers carry a strict Content-Security-Policy,
`web.csp`: the page runs only its own scripts and talks only to your extension (and to a basemap's host, when
you pass `mapStyle` or `connect`). Give your other answers the same header, as Pomodoro does. With an
accessory or a live document, pass them too, as Pomodoro does:
`webRenderer({ dir: config.webDir, entry: config.uiEntry, accessory: config.uiAccessory, live: config.uiLive, app: config.app })`.
On the iPhone and Android, the apps find `ui` in OwnWing's `/api/apps` and draw the screens themselves.

**Check them.** `serve()` and `assertValid(doc)` throw with every problem listed (the schema, every
expression, ids, accessibility, limits); Pomodoro's tests validate each screen, idle and running, with
open and completed tasks, in four languages and fail on warnings. A coding agent can check a document without running
anything: the gateway's MCP tool **`ownwing_validate_screen`** (`docs/mcp.md`) returns the errors and
warnings.

**See them while you build.**

```sh
npm run web && npm run build
./ownwing ext preview <id>           # prints OWNWING_ID_ISSUER and OWNWING_ID_PUBLIC_KEY: start your server with them
# then open http://127.0.0.1:8788/   (?entry=/api/ui/other opens another screen, ?theme=dark)
```

The preview serves the web renderer against your dev server and signs in for you, the way the phone does
(a throwaway key trusted by nothing but your own dev server). On a Mac,
`tools/scripts/agent/mac.sh sim --route ext/<id>` draws the same screens natively on the iPhone simulator.

The coding-agent skill `ownwing-extension-screens` (`.claude/skills/`) explains every block, primitive,
expression helper and action with short examples; it is what `./ownwing ext new` points a new
extension's agent at.

---

## 10. Optional: a compiled iPhone module

The OwnWing iPhone app shows every extension in its launcher. An extension with `ui` screens
(section 9) is drawn natively there with nothing to build; a compiled module is for what blocks
can't express (a terminal, screen sharing) and wins on the phone when present. Without either,
tapping an extension opens your web address in Safari. With `./ownwing ext new <id> --ios` you
get a compiled one from the start. Apple lets no app load code at run time, so modules are compiled
into the app: whoever builds their own OwnWing iPhone app includes the ones in their checkout.

What `--ios` writes (from [`tools/templates/extension-ios`](../tools/templates/extension-ios)):

| Part | What it is |
|---|---|
| `extensions/<id>/ios/Package.swift` | A Swift package on OwnWing's core package (`clients/ios/Packages/OwnWingCore`) |
| `<Type>Core` | Foundation only: the models (decoding `contract/<id>.json`) and the API client. Builds and tests on Linux |
| `<Type>Feature` | SwiftUI: `<Type>Module`, conforming to [`OwnWingModule`](../clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/OwnWingModule.swift) (its id, name, mark, sign-in, screens, `devSession`), and its strings' catalog |
| `extensions/<id>/ios/Tests` | The Core test that decodes the contract's fixtures |
| the manifest's `ios` | `{ "module": "<Type>Module", "product": "<Type>Feature" }`, and `"usage"` when it needs the microphone, camera and the like (below) |
| `clients/ios/Extensions.yml`, `clients/ExtensionPackages/<id>`, `clients/ios/OwnWing/App/Extensions.swift` | Written by `clients/ios/scripts/extensions.sh` for this checkout, before every `xcodegen` (the install script, the simulator and CI run it), and git-ignored: each checkout builds the modules of the extensions it holds. It adds every module a manifest names to the app (the link gives each package its id as its name: Xcode names a local package after its folder, and every extension's is `ios`) |

**Its sign-in.** The app signs in to OwnWing once per phone. For your module it fetches a
five-minute OwnWing token (audience = your client id, `amr ["device"]`, no nonce) and calls the
module's `signIn(ownwingToken:deviceName:)`, which trades it at your server for your own session:

```
POST https://pomodoro.<domain>/api/auth/phone   {"token": "…", "deviceName": "Sam's iPhone"}
→ {"ok": true, "session": "…", "expiresIn": 86400}         then: Authorization: Bearer <session>
```

Pomodoro's server already does this (`extensions/pomodoro/src/app.ts`, the SDK's `verifyOwnWingToken`
with `nonce: null`; the iPhone and Android apps use the same exchange to draw its screens); its
fixtures and errors are in [`extensions/pomodoro/contract`](../extensions/pomodoro/contract). A
401 later tells the app to fetch a new OwnWing token and try once more.

**Sensitive actions** take a **step-up**: quick sign-in (Face ID, a fingerprint) or the passcode on the phone, proven to your
server with a 60-second token (`OwnWingStepUp.token(for:reason:bioOnly:)` in the module, the
`X-OwnWing-Step-Up` header; on the server, verify it like a phone token, then `isFreshStepUp` and the
same `sub` as the session). The `ownwing-extension-ios` and `ownwing-extension-signin` skills have
the details.

**The microphone, the camera and the like.** iOS asks the person before an app uses them, with a
sentence from the app's `Info.plist`, and ends an app that opens one without it. Your module can't
add to the app's `Info.plist`, so say what it needs in the manifest, one sentence each:

```json
"ios": { "module": "<Type>Module", "product": "<Type>Feature",
         "usage": { "microphone": "When you record a voice note, Notes hears this iPhone's microphone." } }
```

The names are `microphone`, `camera`, `speech`, `location`, `contacts`, `bluetooth` and `motion`.
`clients/ios/scripts/extensions.sh` writes each sentence into the app (`clients/ios/Extensions.yml`); the keys the
app itself already has (Face ID, photos, the local network) aren't yours to set.

**Build and test.** The Core's tests run on Linux; the app builds on a Mac with Xcode
(`tools/agent/runbooks/iphone.md`):

```sh
tools/scripts/agent/swift.sh --package extensions/<id>/ios test     # or: tools/scripts/agent/checks.sh swift
clients/ios/scripts/extensions.sh                                     # wire this checkout's modules into the app
```

---

## 11. Your extension in coding agents (MCP)

OwnWing has one MCP server for coding agents (Claude Code and the like, `docs/mcp.md`): the gateway
at `mcp.<your domain>`. It reaches each app's own MCP server on the stack's network and shows its
tools as `<app>_<tool>`. Yours joins by saying so in the manifest:

```json
"mcp": { "path": "/mcp" }
```

From then on, the **agent consent screen** (OwnWing, the first time someone connects an agent)
lists your app beside Photos and Files, with a read or write switch, for the people who have a role
in it; **removing the extension** (`./ownwing ext remove`) takes it out of the agents' tools. An app
with no `mcp` key is not offered to agents.

What your server may rely on, and must do:

- **Who calls.** Only the gateway, with a token it trades OwnWing for: an OwnWing token for your
  `id` (two minutes, reused for many calls), `scope` the person's roles in your app, `access`
  `read` or `write` (what the person gave the agent), `act` the agent. `@ownwing/sdk/mcp`
  (`verifyAgentToken`) and `ownwing::agent` (`verify_agent_token`) check it. Answer 401 to anything
  else: a person's own session never opens it.
- **The person's data only.** The agent acts as that person, with the roles in `scope`. Check them
  in each tool as you do in your pages, and never return another person's data, or anything that
  needs a step-up.
- **`access: "read"` never changes anything.** `ownwingTool` refuses a write tool for it (error
  code `forbidden`).
- **Plain tool names** (`search`, `add`, `delete`), a JSON Schema for inputs and outputs, and the
  annotations `readOnlyHint`, `destructiveHint`, `idempotentHint` (the helper sets them).
- **`search {query, limit}`** if you have one: `ownwing_search` calls it on every granted app.
- **Resources** at `ownwing://<your id>/<kind>/<id>`; errors as tool errors with a stable code in
  `structuredContent.error.code`: `not_found`, `invalid_arguments`, `forbidden`, `too_large`, `app_error`.
- **Subscriptions** (`resources/subscribe`): tell watching agents when something changes, from the
  same place your own events come from (`Subscriptions.publish`).

TypeScript, with the official `@modelcontextprotocol/sdk` (install it and `zod` yourself):

```ts
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { createMcpHandler, ownwingTool, ToolError } from "@ownwing/sdk/mcp";
import { z } from "zod";

const handler = createMcpHandler({
  publicKey, issuer, audience: "notes",            // OWNWING_ID_PUBLIC_KEY, OWNWING_ID_ISSUER, your id
  create: () => {
    const server = new McpServer({ name: "notes", version: "1.0.0" });
    ownwingTool(server, {
      name: "search", title: "Search notes", access: "read", role: "view",
      description: "Search the person's notes by words.",
      inputSchema: { query: z.string(), limit: z.number().int().optional() },
      outputSchema: { notes: z.array(z.object({ id: z.string(), title: z.string() })) },
      run: async ({ query, limit }, ctx) => ({ notes: await find(ctx.sub, query, limit ?? 10) }),
    });
    return server;
  },
});
app.all("/mcp", (c) => handler.handle(c.req.raw)); // before your session middleware
```

Rust, with `rmcp` (`ownwing-sdk` with `features = ["mcp"]`): serve `StreamableHttpService` at your
path behind a middleware that calls `ownwing::mcp::authenticate` and puts the `AgentContext` in the
request's extensions; in a tool, `agent_of(&ctx.extensions)`, `guard(&ctx, write, role)`, `ok(…)`,
`fail("not_found", …)`, `tool_annotations(…)`. `packages/sdk/rust/tests/mcp.rs` is a whole server.

**Pomodoro is the example**: [`extensions/pomodoro/src/mcp.ts`](../extensions/pomodoro/src/mcp.ts) (tools
`status`, `start`, `pause`, `resume`, `skip`, `reset`, `extend`, `list_tasks`, `add_task`,
`complete_task`, the resource `ownwing://pomodoro/task/<id>`, subscriptions) and its
[`extensions/pomodoro/test/mcp.test.ts`](../extensions/pomodoro/test/mcp.test.ts); `./ownwing ext new` copies them. The
tools call the same service as the screens, so a round an agent starts shows at once on every device.
To try it: connect an agent to the gateway (`docs/mcp.md`) and ask it to add a task, or to start a round.

## 12. Search: show up in the Home search

OwnWing's Home screen (web, iPhone and Android) has one search box across every app a person may use. An
extension joins by saying so in the manifest:

```json
"search": { "path": "/api/search" }
```

`path` is optional (default `/api/search`, the same path rules as `mcp.path`). Without the key your app is
never asked. OwnWing asks only the people who may use your app (their roles), each **with their own
session of it** (the same `Authorization: Bearer <session from POST /api/auth/phone>` your other `/api/*`
routes take), at `http://<your service><path>` on the stack's network, four seconds at most:

```
GET /api/search?q=<text>&limit=<1..50>
  → {"app":"<your id>","items":[{"id","title","subtitle"?,"kind","url","date"?,"thumb"?}]}
```

- Best matches first, at most `limit` (default 20); an empty `q` answers no items. `kind` is one short word
  (`note`, `recipe`, `task`), `date` is milliseconds since 1970.
- `url` (and `thumb`) are **paths on your own address** (`/?entry=%2Fapi%2Fui%2F...` opens a screen of an
  adaptive app); OwnWing resolves them against your public origin. A path starting `//` or `http` is refused.
- **Privacy: answer only what this person may see**: their own items and the shared ones their roles let them
  view, never another person's. Check roles in the route as you do in every other one; 401 without a session.
- The shape is `packages/contracts/workspace/README.md` § Search; Pomodoro's own is
  [`extensions/pomodoro/contract/search.json`](../extensions/pomodoro/contract/search.json): the
  person's tasks, ranked by title and notes, each opening the task's form.

The SDKs do the plumbing, with the same clamping and ranking in both languages: `searchQuery`
(`q` trimmed and cut to 200 characters, `limit` clamped to 1..50), `searchAnswer` (drops malformed hits, cuts to
the limit) and `rank` (accent- and case-insensitive: a title starting with the query first, then a word
starting with it, then containing it, then a match in the other fields; stable).

```ts
import { rank, searchAnswer, searchQuery } from "@ownwing/sdk/search";

app.get("/api/search", (c) => {                       // after your session middleware
  const { q, limit } = searchQuery(c.req.url);
  const mine = notes.forPerson(c.get("session").usr);  // their own and the shared ones they may view
  const hits = rank(mine, q, ["title", "body"]).map((n) => ({
    id: n.id, title: n.title, kind: "note", url: `/?entry=${encodeURIComponent(`/api/ui/notes/${n.id}`)}`, date: n.updatedAt,
  }));
  return c.json(searchAnswer("notes", hits, limit));
});
```

```rust
use ownwing::search::{answer, rank, SearchHit, SearchQuery};

let q = SearchQuery::from_query(uri.query().unwrap_or(""));        // q, limit
let mine = rank(notes_of(&person), &q.q, |n| vec![n.title.clone(), n.body.clone()]);
let hits = mine.into_iter().map(|n| SearchHit { id: n.id.clone(), title: n.title, subtitle: None, kind: "note".into(),
    url: format!("/n/{}", n.id), date: Some(n.updated_ms), thumb: None }).collect();
Json(answer("notes", hits, q.limit))
```

To test it, sign in as two people in your tests, add a private item for one, and check that the other never
finds it, that an empty `q` answers no items, that `limit` is honoured and that no session is a 401
(`extensions/pomodoro/test/app.test.ts`, § search). `./ownwing ext new` copies Pomodoro's route, test and fixture.

## 13. Notifications: tell people something

OwnWing keeps one feed of notifications per person: the bell on Home (web, iPhone, Android), and each
app's own Notifications place, the same rows for that app alone (`packages/contracts/notifications/README.md`;
why: `tools/agent/decisions/0019-notifications.md`). An extension posts into it from its server. Declare what
you send in the manifest, each kind with when it is sent (the owner sees these):

```json
"notifications": { "kinds": { "round.done": "When a focus round or a break ends" } }
```

A kind is lowercase letters and digits, then also `.`, `_` and `-`, up to 40; its description 1 to 120
characters; 1 to 32 kinds. Without the key, or with a kind it doesn't list, every post is refused.

**Posting, by address.** Your server posts to OwnWing's service address on the stack's network (`http://id:3000`,
`OWNWING_ID_INTERNAL_URL` in your compose file; never through the proxy), **with no key**: OwnWing knows you by
the address your manifest's `service` host has on that network, and you post only as yourself.

```
POST http://id:3000/internal/notifications
  {"sub","kind","title","body"?,"url"?,"actions"?:[{"id","title","url"}],"key"?}
  → 201 {"id","kept":true} | 200 {"kept":false} (they turned your app off, or don't use it) | 400 {"error"} | 403
```

- `sub` is the person at OwnWing (`owner`, `u_…`), from their token's `sub` at sign-in: keep it where your
  server can find it when nobody is signed in (Pomodoro keeps it in the person's file).
- `title` (≤ 120) and `body` (≤ 500) **in the person's language**: ask OwnWing first
  (`GET /internal/notifications/person?sub=` → `{"locale","on"}`, kept a few minutes; the SDK does it), then
  write with your own catalogs (`@ownwing/sdk/i18n`). `on: false`: they turned your app off in Settings ›
  Notifications; send nothing.
- `url` and each action's `url` are **paths on your own address** (`/`, `/?entry=…`); OwnWing makes them absolute.
- `key` (≤ 80): a later post with the same key replaces the earlier one, unread again, so a state that repeats
  stays one row.

**Your own Notifications place** on the web is drawn by the renderer's frame when your manifest has
`notifications` (a place under your own in the sidebar, or a bell in the top bar at phone width or without
places): it reads through your server, same origin, so add the relay, after your sign-in check, for the
session's person only:

```
GET  /api/notifications?since=&before=&limit=   → {"items","unread","apps","next"}   this app's only
POST /api/notifications/read   {"ids"?}         → {"unread"}
POST /api/notifications/clear  {"ids"?}         → {"unread"}
```

The phones ask OwnWing directly; you add nothing for them. The SDKs do all of it:

```ts
import { notificationsRoutes, notifier } from "@ownwing/sdk/notify";

const notify = notifier();                         // OWNWING_ID_INTERNAL_URL, else http://id:3000
const relay = notificationsRoutes(notify);         // GET /api/notifications, POST …/read and …/clear
app.on(["GET", "POST"], ["/api/notifications", "/api/notifications/*"], async (c) => (await relay(c.req.raw, c.get("session").sub)) ?? c.notFound());

// when something happens (never throws: a problem is logged; skipped when they turned you off)
await notify.notify(sub, async (locale) => {
  const t = await translatorFor(locale);
  return { kind: "round.done", title: t.t("pomodoro.alert.focus_done", "Focus done"), url: "/", key: "round" };
});
```

```rust
use ownwing::notify::{ListQuery, Notification, Notifier, Relay};   // features = ["notify"]; blocking (ureq)

let n = Notifier::from_env();
n.notify(&sub, |locale| Notification::new("note.shared", words(locale).shared(&who)).url(format!("/n/{id}")));
let (status, body) = n.relay(&session.sub, Relay::List(ListQuery::from_query(uri.query().unwrap_or(""))));
let (status, body) = n.relay(&session.sub, Relay::Read(Relay::ids(&json).unwrap_or(None)));
```

**Pomodoro is the example**: `round.done` when a round or a break runs to its end (`src/notify.ts`,
`onEnded` in `src/pomodoro.ts`, the relay in `src/app.ts`, `extensions/pomodoro/contract/README.md` §
Notifications, `test/app.test.ts` § notifications); `./ownwing ext new` copies it. To test yours, stand in for
OwnWing with a fake `fetch` that answers `/internal/notifications/person` and records the posts, as Pomodoro's
tests do.

## 14. Health: what the person burned, walked and weighs

An extension can read some of Apple Health from the person's iPhone, without any code there. Declare what you read:

```json
"health": { "path": "/api/health", "read": ["activeEnergy", "restingEnergy", "steps", "workouts", "weight"] }
```

The first time the person opens your extension on their iPhone, OwnWing's app says what it reads and asks; then iOS
asks for each kind. From then on the app posts each day's totals to `path`, on the person's session, when it comes to
the front and now and then in the background. A day replaces the one sent before:

```ts
app.post("/api/health", async (c) => {
  const body = HealthInput.parse(await c.req.json());   // source, timeZone, days: check every number
  for (const day of body.days) await store.healthDay(c.get("session").usr, day);
  return c.json({ days: body.days.length });
});
```

`activeKcal` already includes the workouts: don't add them again. A field that isn't there has no data, or the person
said no (iOS doesn't tell which). The kinds, the body and the rules: `packages/contracts/health/README.md`. `./ownwing ext add` tells the owner what
you read, and `ext update` when it changes. Android doesn't send it yet.

## Get apps from Community apps

Community apps is a public list of apps people built for their homes: open source, each pinned to an exact commit
and reviewed by a person. Everything runs on your server and its data stays there; Community apps only
publishes a list.

```sh
./ownwing ext search                 # every app; ./ownwing ext search recipes shopping
./ownwing ext info recipes           # its description, licence, source, what it asks for
./ownwing ext add recipes            # clone that commit into extensions/recipes, then the usual ext add
./ownwing ext update                 # later: newer versions of what you added
```

`ext add <name>` treats a name with no `/` that isn't a folder here as a Community apps id. It downloads the
app's source into `extensions/<id>/` (where you or your agent can read and change it), then shows
what its compose file asks of the machine and of OwnWing, and asks before adding it, exactly as
for a folder or a git address. A red "Docker socket" line means the app can control your machine:
add it only if you trust its author. Its screens appear on the web, iPhone and Android as soon as it runs.

`ext update` moves each app to the version Community apps lists now. For every one it shows the commits
between your version and the new one and anything that changed in what it asks of the machine, then
asks. It refuses an app whose folder you edited (the files are compared with the commit it came from)
unless you say `--force`; apps added from a git address are updated to the branch head the same way,
and a folder of your own is left alone. `ext list` marks the apps from Community apps and the ones with an
update waiting (from the list as last downloaded; `ext search --refresh` fetches it again).

The list is one file, cached for an hour in `<OWNWING_DATA>/community-apps/` (the commands work offline from
that copy), at `OWNWING_COMMUNITY_APPS_URL` ([configuration](configuration.md)).

## Keep an app private

An app only you (or your family) use doesn't need Community apps. Keep it in a repository of its own,
private if you like, shaped like a community app (its manifest, `compose.yaml` and code at the root),
and add it by its address; any git address your machine can clone works, an SSH one for a private
repository:

```sh
./ownwing ext add git@github.com:you/budget.git   # clones it into extensions/budget, then the usual ext add
./ownwing ext update budget                       # later: its branch's newest commit, after showing the change
```

`ext list` shows it as from `git`. Work on it in `extensions/<id>/` like any clone: commit and push
there, then `ext update` on each install that runs it. It stays out of Community apps until you run
`ext publish` (which needs a public repository and an open-source licence).

## Publish your app

Your app can be in Community apps when it is a public git repository (GitHub, GitLab or Codeberg) with an
open-source `LICENSE`, at a commit you have pushed, `./ownwing ext check` passes, and it has its
**listing**: the way Google Play and the App Store present an app, in its own `store/` folder.

```
store/listing.json        the summary, the description, what's new, the categories, the screenshots' headlines
store/feature-*.webp      the feature graphic, light and dark
store/shot-<n>-*.webp     4 to 8 captioned screenshots of its real screens on the web, iPhone and Android
```

Your coding agent makes it with the app (the `ownwing-app-listing` skill): it writes the words, records
your app's screens on its demo data, draws them on all three platforms, frames them and checks them, and
makes them again when the screens change (`tools/scripts/agent/checks.sh <id>` fails while the listing is
missing or out of date). By hand: write `store/listing.json` (its fields: `tools/agent/design/community-apps.md`
§ The listing), then `tools/scripts/app-listing/make.sh extensions/<id>`. Then, from its folder:

```sh
./ownwing ext publish                          # or: ./ownwing ext publish extensions/recipes
```

It checks the extension and its listing, then writes the Community apps entry (`apps/<id>/app.yml`) from your manifest,
your listing's summary, description and categories, your git remote, the commit you are on and your
`LICENSE`, and, with the GitHub CLI (`gh auth login`), forks
`ownwing-app/ownwing-store` and opens a pull request. Without `gh` it prints the listing and the
steps to do by hand; `--print` does that on purpose. The Community apps checks clone your repository at that
commit, validate it, build it and report what it asks of the machine; a maintainer merges. To release
a new version, push it and run `ext publish` again: it opens the pull request that moves the listing
to the new commit; give it a new `whatsNew` for the new version. ownwing.app shows your app's page with
the feature graphic, the gallery and what's new, read from `store/` at that commit. Categories: home,
family, money, food, health, media, productivity, education, utilities, developer, other.

## Checklist

- [ ] Started from `./ownwing ext new` (or kept everything it writes).
- [ ] Its listing in `store/`, current (`tools/scripts/agent/checks.sh <id>`).
- [ ] `ui.entry` in the manifest and screens that validate (no errors, no warnings) in the extension's tests;
      no web UI code: the prebuilt renderer is served at its root.
- [ ] `ownwing-extension.json` with a unique `id`, your roles and a launcher entry.
- [ ] Sign-in at `/auth/login` and `/auth/callback`; your own session, a day at most; sign-out
      through OwnWing.
- [ ] Roles checked from `scope`, at sign-in and on every action.
- [ ] `POST /auth/events` handles `revoke` and `prefs`, JSON only.
- [ ] Your data in `/data`; people's own data only in `/users/<username>/<your folder>`
      (`"managed": true` if your app names the files there itself).
- [ ] A database of your own? A `backup` entry in the manifest that dumps and restores it.
- [ ] `icon.svg` in the family style, with a colour of your own.
- [ ] `compose.yaml`: one service, the stack's network, no published ports.
- [ ] Tests that sign in against a fake token endpoint.
- [ ] Should it show in the Home search? `search` in the manifest and `GET /api/search`: only what the
      person may see, a path `url`.
- [ ] Does it tell people things? `notifications.kinds` in the manifest, posts in the person's language with
      `@ownwing/sdk/notify` (or `ownwing::notify`), the `/api/notifications` relay for its own place.
- [ ] Does it read health data? `health` in the manifest with the least it needs, and a `POST` that checks every number.
- [ ] An MCP server for coding agents? `mcp` in the manifest, only the gateway's token accepted,
      write tools refused for `access: "read"`, the person's own data only.

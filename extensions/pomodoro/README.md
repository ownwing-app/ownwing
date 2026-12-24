# Pomodoro: OwnWing's example extension

A focus timer: focus rounds and breaks, the tasks you work on, today against your goal, your streak and your
history. Every device draws the same timer, because the server keeps it: start a round on the laptop, pause it
from the phone's Lock Screen. It has no web UI code (its screens are data that the web, iPhone and Android apps
draw natively), and it is the template `./ownwing ext new <id>` copies to start your own app.
[`docs/extensions.md`](../../docs/extensions.md) builds an extension step by step.

What it shows:

| Part | Where |
|---|---|
| The manifest OwnWing reads | `ownwing-extension.json` |
| Sign-in with OwnWing (OpenID Connect, code + PKCE) | `src/app.ts` § 1, with `@ownwing/sdk` |
| A role from the token's `scope`: `use` | `src/app.ts` § 2, and on every request |
| Events: `revoke` signs the person out, `prefs` sets light or dark and the language | `src/app.ts` § 3, `src/sessions.ts` |
| A pure state machine, settled on every read, woken at each round's end | `src/timer.ts`, `src/pomodoro.ts` |
| Its screens, as data: tabs (timer, tasks, stats, settings), a timer laid out for portrait and landscape, an idle screen with a ring, swipe actions, forms in sheets, a gauge and bar charts, keyboard shortcuts | `src/screens.ts` (the SDK's builders), answered under `/api/ui/` in `src/app.ts` |
| An ambient idle screen (a desk clock, kept awake) and an accessory bar on every screen | `idleScreen`, `accessoryScreen` in `src/screens.ts` |
| A live activity (the iPhone's Lock Screen and Dynamic Island, Android's ongoing notification, the web's tab title) with controls and end-of-round alerts | `src/live.ts`, `GET /api/live` |
| The web: OwnWing's prebuilt renderer served at its root, no web code of its own | `src/app.ts` (`webRenderer`), `npm run web` builds it |
| Per-person files: `/users/<username>/Pomodoro/pomodoro.json` | `src/storage.ts` |
| The phone's sign-in (`POST /api/auth/phone`, a bearer session) and the JSON API (`/api/state`, …) | `src/app.ts`, shapes in `contract/` |
| An MCP server for coding agents (the timer, the tasks) and OwnWing's Home search (the tasks) | `src/mcp.ts`, `GET /api/search` |
| Sign-in errors (the one page it draws itself) | `src/pages.ts` |
| The launcher icon | `icon.svg` (also served at `/icon.svg`) |
| One container, no published ports | `Dockerfile`, `compose.yaml` |

## Roles

| Role | In the token's `scope` | Lets them |
|---|---|---|
| `pomodoro.use` | `use` | use the timer and keep their own tasks and history |

Admins and members get it (manifest `defaultRoles`); the owner changes that per person or group in OwnWing's
admin page. Each person's timer, tasks and history are theirs alone.

## Settings

The stack sets these from its `.env`. Only `OWNWING_ID_PUBLIC_KEY` has no default.

| Variable | Default | What |
|---|---|---|
| `POMODORO_PUBLIC_URL` | `https://pomodoro.<OWNWING_DOMAIN>` (with the published port when it isn't 443) | its own address, as browsers see it |
| `POMODORO_CLIENT_ID` | `pomodoro` | its client id at OwnWing (the manifest's `id`) |
| `OWNWING_ID_ISSUER` | `https://ownwing.<OWNWING_DOMAIN>` | OwnWing's address |
| `OWNWING_ID_URL` | the issuer | where browsers go to sign in |
| `OWNWING_ID_TOKEN_URL` | `http://id:3000/oauth/token` | where the server trades codes, on the stack's network |
| `OWNWING_ID_PUBLIC_KEY` | (none: sign-in refused) | OwnWing's Ed25519 public key, base64url |
| `POMODORO_DATA` | `/data` | its own folder (`OWNWING_DATA/extensions/pomodoro` on the host) |
| `POMODORO_USERS` | `/users` | people's folders (`OWNWING_USERS` on the host) |
| `POMODORO_WEB` | `../web` next to `dist/server.js` (`/app/web` in the image) | the web renderer's build |

## Work on it

```sh
npm ci          # also builds ../../packages/sdk/typescript (the "preinstall" script)
npm test        # the timer's rules, sign-in against a fake OwnWing, events, the API, every screen validated, the live document, MCP
npm run build   # type-check, then one bundled dist/server.js
npm run web     # the web renderer (packages/sdk/react) built into ./web, which the server serves at its root
docker build --build-context sdk=../../packages/sdk -t ownwing-pomodoro .   # builds the renderer too
```

See its screens while you build them: start it (`npm run build`, then `node dist/server.js` with the two variables
`./ownwing ext preview pomodoro` prints) and run `./ownwing ext preview pomodoro`.

Add it to an OwnWing install with `./ownwing ext add extensions/pomodoro`.

Outside this repo, depend on the published SDK instead (`"@ownwing/sdk": "^0.1.0"`) and delete
the `preinstall` script and the Dockerfile's `sdk` lines.

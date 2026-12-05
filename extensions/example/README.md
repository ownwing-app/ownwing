# Links: OwnWing's example extension

A shared list of bookmarks for everyone in the house, plus a private list for each person. It is
small on purpose (about 700 lines of TypeScript, none of it web UI: its screens are data that the web, iPhone and Android apps draw natively) so you can read all of it, and it is the template
`./ownwing ext new <id>` copies to start your own app. [`docs/extensions.md`](../../docs/extensions.md)
builds it step by step.

What it shows:

| Part | Where |
|---|---|
| The manifest OwnWing reads | `ownwing-extension.json` |
| Sign-in with OwnWing ID (OpenID Connect, code + PKCE) | `src/app.ts` § 1, with `@ownwing/sdk` |
| Roles from the token's `scope`: `view`, `edit` | `src/app.ts` § 2 and § 4 |
| Events: `revoke` signs the person out, `prefs` sets light or dark | `src/app.ts` § 3, `src/sessions.ts` |
| Its screens, as data: a list with search and swipe actions, a detail, an add/edit form | `src/screens.ts` (the SDK's builders), answered under `/api/ui/` in `src/app.ts` |
| The web: OwnWing's prebuilt renderer served at its root, no web code of its own | `src/app.ts` (`webRenderer`), `npm run web` builds it |
| Per-person files: `/users/<username>/Links/links.json` | `src/storage.ts` |
| The phone's sign-in (`POST /api/auth/phone`, a bearer session) and the JSON API (`/api/links`) | `src/app.ts`, shapes in `contract/` |
| Sign-in errors (the one page it draws itself) | `src/pages.ts` |
| The launcher icon | `icon.svg` (also served at `/icon.svg`) |
| One container, no published ports | `Dockerfile`, `compose.yaml` |

## Roles

| Role | In the token's `scope` | Lets them |
|---|---|---|
| `links.view` | `view` | see the shared links and keep their own private ones |
| `links.edit` | `edit` | add and remove shared links |

New admins get both, members get `view` (manifest `defaultRoles`); the owner changes that per
person or group in OwnWing ID's admin page.

## Settings

The stack sets these from its `.env`. Only `OWNWING_ID_PUBLIC_KEY` has no default.

| Variable | Default | What |
|---|---|---|
| `LINKS_PUBLIC_URL` | `https://links.<OWNWING_DOMAIN>` (with the published port when it isn't 443) | its own address, as browsers see it |
| `LINKS_CLIENT_ID` | `links` | its client id at OwnWing ID (the manifest's `id`) |
| `OWNWING_ID_ISSUER` | `https://id.<OWNWING_DOMAIN>` | OwnWing ID's address |
| `OWNWING_ID_URL` | the issuer | where browsers go to sign in |
| `OWNWING_ID_TOKEN_URL` | `http://id:3000/oauth/token` | where the server trades codes, on the stack's network |
| `OWNWING_ID_PUBLIC_KEY` | (none: sign-in refused) | OwnWing ID's Ed25519 public key, base64url |
| `LINKS_DATA` | `/data` | the shared list (`OWNWING_DATA/extensions/links` on the host) |
| `LINKS_USERS` | `/users` | people's folders (`OWNWING_USERS` on the host) |
| `LINKS_WEB` | `../web` next to `dist/server.js` (`/app/web` in the image) | the web renderer's build |

## Work on it

```sh
npm ci          # also builds ../../packages/sdk/typescript (the "preinstall" script)
npm test        # sign-in against a fake OwnWing ID, events, storage, every screen validated
npm run build   # type-check, then one bundled dist/server.js
npm run web     # the web renderer (packages/sdk/react) built into ./web, which the server serves at its root
docker build --build-context sdk=../../packages/sdk -t ownwing-links .   # builds the renderer too
```

See its screens while you build them: start it (`npm run build`, then `node dist/server.js` with the two variables
`./ownwing ext preview example` prints) and run `./ownwing ext preview example`.

Add it to an OwnWing install with `./ownwing ext add extensions/example`.

Outside this repo, depend on the published SDK instead (`"@ownwing/sdk": "^0.1.0"`) and delete
the `preinstall` script and the Dockerfile's `sdk` lines.

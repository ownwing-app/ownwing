# OwnWing ID

The one sign-in for every OwnWing app, at **https://id.&lt;your domain&gt;**: Face ID, Touch ID, Windows Hello or a fingerprint
(passkeys bound to that host) or a username and passcode, with a two-step code for those who turned
one on. It is an OpenID Connect provider: every web app (Photos, Files, Notes, Calendar, Reminders, Contacts), the MCP gateway (which signs coding agents in) and
the extensions sign people in with the authorization code flow and PKCE; the OwnWing iPhone, Android, Mac and Windows
apps sign in with the native flow and keep a rotating refresh token; and it can stand in front of other sites
on your server through an nginx proxy (the outpost). Spec and test vectors:
[`packages/contracts/auth/`](../../packages/contracts/auth/README.md); design: [`tools/agent/design/sso.md`](../../tools/agent/design/sso.md).

| Path | What |
|---|---|
| `server/` | Rust (axum): `env.rs` (configuration), `api.rs` (routes, account API, the launcher, sessions), `flows.rs` (sign-in flows and their stages, step-up), `oidc.rs` (`/oauth/*`, discovery, consent), `grants.rs` (refresh-token families, consents), `applications.rs` (the registry and how a new install seeds it), `outpost.rs` (protected sites), `policy.rs` (lockout), `totp.rs` (two-step codes), `admin.rs` (people, groups, roles, apps), `users.rs` (people, kinds, roles, groups, the apps' scopes), `audit.rs`, `events.rs` (revoke, prefs and logout events to the apps), `token.rs` (Ed25519 JWS), `session.rs` (cookie, passcode hash), `passkeys.rs` (WebAuthn), `devices.rs` / `browsers.rs` (the sessions), `bin/vectors.rs` (regenerates the test vectors) |
| `web/` | React + Vite, in OwnWing's design (`.claude/skills/ownwing-design`): the brand pages `/signin`, `/setup`, `/welcome`, `/consent`, `/denied`; behind sign-in one settings app laid out like Apple's Settings (`Settings.tsx`, its router `router.ts`): `/` (your apps), `/account`, `/security` (passkeys, devices), `/general`, `/server`, and for admins `/people`, `/sso` (applications, roles, protected sites; `/apps` still works), `/activity`; `public/icons/` (the launcher's icons) |
| `Dockerfile` | the image the OwnWing stack builds (service `id`, no published port) |

## Run it

The OwnWing stack at the repo root runs it (`./ownwing init`, `./ownwing up`; service `id`).
`init` creates the signing key and the session secret in `<data>/secrets/id/` (`ownwing-id keygen`,
inside the container) and puts the public key in `.env` as `OWNWING_ID_PUBLIC_KEY`, which every app
reads. Its data is `<data>/id/`. Caddy sends `id.<domain>` to `id:3000` on the stack's network;
OwnWing ID never publishes a port.

**First start (no passcode in any file).** A new OwnWing ID has nobody. `./ownwing up` prints a
one-time setup link (valid 15 minutes; `./ownwing setup-link` makes a new one). The page asks for the owner's name, username and passcode, signs
them in and offers a passkey; once the owner exists it is closed for good. Passcodes live only as
scrypt hashes in `data/users.json`.

## Configuration

Only environment variables (`server/src/env.rs`), set by the stack's `compose.yaml` from `.env`. A
wrong value stops the start with a message naming it.

| Variable | Default | What |
|---|---|---|
| `OWNWING_DOMAIN` | `ownwing.localhost` | every host below is `<name>.<domain>`; `*.localhost` needs no DNS on a laptop |
| `OWNWING_HOST_ID` | `id.<domain>` | OwnWing ID's own host: the token issuer and the passkeys' site |
| `OWNWING_ID_ISSUER` | `https://<id host>` | the issuer, if it isn't that host's origin |
| `OWNWING_APPS` | `photos,files,notes,calendar,reminders,contacts` | the core apps a new install registers |
| `OWNWING_EXTENSIONS_DIR` | none | the folder the enabled extensions are mounted in, read-only (below) |
| `OWNWING_HOST_<APP>` (`PHOTOS`, `FILES`, `NOTES`, `CALENDAR`, `REMINDERS`, `CONTACTS`, or an extension's id in capitals, `-` as `_`) | `<app>.<domain>`; an extension's manifest `host` under the domain | each app's public host, or an `https://host[:port]` address |
| `OWNWING_EVENTS_<APP>` | `http://photos:8080`, `http://files:8080`; an extension's `http://<service><auth.events without /auth/events>` | where it takes signed events, on the stack's network |
| `OWNWING_PROTECTED_SITES` | none | sites the outpost guards from the start: `id=host[:Name]`, comma separated (`status=status.example.com:Uptime Kuma`) |
| `OWNWING_ID_INTERNAL_URL` | `http://id:3000` (the stack: `http://id:3000`) | how the proxy reaches OwnWing ID (the outpost's snippet) |
| `OWNWING_ID_CA_FILE` | `<data>/ca-root.crt` | the install's local CA root (PEM) for the iPhone and Mac setup profile; `./ownwing up` and `./ownwing ca` keep it while Caddy uses its own CA (`packages/contracts/auth/README.md` § App passwords) |
| `OWNWING_ID_APP_ID` | none | the iPhone app's App ID, `<team id>.<bundle id>` (`ABCDE12345.app.ownwing`): what an App Attest attestation must be for |
| `OWNWING_ID_APP_ATTEST` | `required` with `OWNWING_ID_APP_ID`, else `off` | App Attest for the phone's step-up key (`server/src/attest.rs`): `required` (only App Store or TestFlight builds' attested keys answer with Face ID), `optional` (checked when sent, Xcode's development builds too), `off` (dev builds, the simulator) |
| `OWNWING_ID_ARCHIVE` | `<OWNWING_ID_DATA>/archive` | where removing a person for good saves each app's export (`<username>-<YYYY-MM-DD>/<app>.zip`; `server/src/workspace.rs`) |
| `OWNWING_ID_SIGNING_KEY_FILE`, `OWNWING_ID_SECRET_FILE` | (set by the stack) | the signing key and the session secret |
| `OWNWING_HOST_MCP` | `mcp.<domain>` | the MCP gateway's host: registered as the `mcp` application, the resource coding agents' tokens are bound to (`packages/contracts/auth/README.md` § Coding agents) |
| `OWNWING_ID_MCP_SECRET_FILE` | (set by the stack: `secrets/mcp_client_secret`) | the gateway's client secret; seeds the `mcp` application's |
| `OWNWING_TZ` | `UTC` | the container's time zone |

**Applications are seeded once.** On its first start OwnWing ID registers each app at
`https://<its host>/auth/callback` (sign-out back to its origin), with its events address, the
iPhone app (`ownwing-ios`), the Android app (`ownwing-android`) and the configured protected sites. From then on `data/applications.json`
is the only source (OwnWing ID › Single sign-on): changing a variable later doesn't change an app already
there. An app or site the configuration gains later is added once on the next start, unless its host is
taken. A core app's client id is its name (`photos`, `files`); an extension's is its
manifest's `id`.

**Extensions come from their manifests.** With `OWNWING_EXTENSIONS_DIR` set (the stack mounts it
read-only), OwnWing ID reads `<dir>/<folder>/ownwing-extension.json` on every start
(`server/src/extensions.rs`), checked against
[`extensions/schema/ownwing-extension.schema.json`](../../extensions/schema/ownwing-extension.schema.json);
a bad manifest is logged and skipped. Each one registers its application (public address from
`host`, redirect and sign-out addresses, events address from `service` + `auth.events`), its roles
(`auth.roles` are the scopes, `auth.presets` the built-in roles `<id>.<preset>`, `auth.adminOnly`,
`auth.defaultRoles`) and its launcher tile (`launcher.color`, and `launcher.icon` from the folder,
served at `/icons/ext/<id>.svg`). When a manifest changes, its application follows, except for what
an admin changed in OwnWing ID › Single sign-on. Its roles are kept in `data/extensions.json`, so an
extension whose folder isn't mounted on some start keeps its application and everyone's roles. When an
install already holds an application with a manifest's id (registered before it had a manifest), the
stored application is adopted as it is (its events address, its names) and follows the manifest
from then on.

**The launcher.** `GET /api/apps` lists the apps a signed-in person may open, each with its public
address, icon and colour (`packages/contracts/auth/README.md` § The launcher). The iPhone app finds every
app from it, knowing only OwnWing ID's address.

## Upgrading an install

Back up first (`./ownwing backup <dir>`: `data/id/` and `secrets/id/`). The signing key must not change: note
the `x` of `https://<id host>/.well-known/jwks.json` before, check it after, then sign in on the
web (passkey and passcode), open each app, and each module on the iPhone. Rolling back = the
previous image.

On start OwnWing ID repairs what older builds left in `data/`. A phone record in `devices.json`
that still holds a long-lived token of its own is signed out, and the token's hash leaves the file
(the log says how many). The iPhone app deletes the token, signs out of every module and shows the
sign-in screen once.

## Protecting a site (the outpost)

OwnWing ID can stand in front of a site that has no sign-in of its own to OwnWing: an nginx proxy
asks it about every request (`auth_request`) and sends whoever isn't signed in through OwnWing ID
first. Each site gets its own cookie on its own host, set through `/.ownwing-auth/` on that host.
Who may open it is chosen in OwnWing ID › Single sign-on › the site (admins by default). Code:
`server/src/outpost.rs`.

Add a site in Apps › Add a site, or list it in `OWNWING_PROTECTED_SITES`. Never put the proxy's
own admin page behind it (a mistake there would lock you out of the fix), nor OwnWing ID's host.
The apps that sign in with OwnWing ID themselves don't need it.

**For each site**, add the snippet below to its nginx server block (Apps › the site shows the same,
with a Copy button). In Nginx Proxy Manager: Hosts › Proxy Hosts › the site › Edit › Advanced ›
"Custom Nginx Configuration", then Save. Open the site in a private window: it should send you to
OwnWing ID, then back. If something is wrong, remove the snippet: the site is as it was.

```nginx
# OwnWing ID in front of this site (apps/auth/README.md, Protecting a site)
auth_request /.ownwing-auth/check;
auth_request_set $ownwing_user $upstream_http_x_ownwing_user;
error_page 401 = @ownwing_signin;

location /.ownwing-auth/ {
    auth_request off;
    proxy_pass http://id:3000;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header X-Real-IP $remote_addr;
}

location = /.ownwing-auth/check {
    internal;
    auth_request off;
    proxy_pass http://id:3000/.ownwing-auth/check;
    proxy_pass_request_body off;
    proxy_set_header Content-Length "";
    proxy_set_header Host $host;
    proxy_set_header X-Original-URI $request_uri;
    proxy_set_header X-Forwarded-Proto $scheme;
}

location @ownwing_signin {
    auth_request off;
    add_header Cache-Control "no-store" always;
    return 302 https://$host/.ownwing-auth/start$request_uri;
}
```

(`http://id:3000` is `OWNWING_ID_INTERNAL_URL`; Apps › the site shows the address your install uses.) What it does: every request asks
`/.ownwing-auth/check` (internal, never reachable from outside); a 401 sends the browser to
`/.ownwing-auth/start/<the page>`, then to OwnWing ID's `/oauth/authorize` (code + PKCE), and back
to `/.ownwing-auth/callback`, which sets the site's cookie. The check answers `X-OwnWingLab-User`,
`-Sub`, `-Kind`, `-Name`; a site that reads such a header can be given it with
`proxy_set_header X-OwnWingLab-User $ownwing_user;` too. Signing out of OwnWing ID (or being paused,
or taken off the site's list) shuts the site within 15 seconds. `/.ownwing-auth/signout` on the site
signs out of OwnWing ID too.

**Its limit:** it guards the site's address. If the site's container also publishes a port on the
server, that port still answers directly; publish it on `127.0.0.1` only, or not at all, with the
proxy reaching it over the Docker network.

## Operate

**What is in `data/`** (`<data>/id/`, mode 600; back it up with `secrets/`): `users.json` (every
person: the owner, `sub "owner"`, and the people the owner invites; passcode hashes, TOTP secrets),
`roles.json`, `groups.json`, `applications.json` (every app, the phone, the protected sites),
`passkeys.json`, `browsers.json` and `devices.json` (the sessions), `grants.json` (refresh-token
families, hashes only), `consents.json`, `lockout.json`, `outbox.json` (events not yet delivered),
`audit-YYYY-MM.jsonl` (the audit log).

- **Who has an account**: `docker compose exec id ownwing-id people` (at the repo root).
- **Applications and protected sites**: OwnWing ID › Single sign-on (admins): redirect and sign-out
  addresses, token lifetimes, consent, "Ready for everyone", the events address, who may open a site.
- **Locked out after wrong passcodes**: it lifts by itself (at most 15 minutes per miss); a passkey
  still works meanwhile.
- **Someone can't sign in at all** (forgot the passcode, lost the phone or the authenticator, or the
  owner locked out): `docker compose exec id ownwing-id recover <username>` prints a single-use link
  (72 h) to choose a new passcode and turns their two-step codes off; their old passcode keeps
  working until then. Admins do the same from People › Reset.
- **Change a passcode**: account page or the iPhone app › How you sign in › Passcode.
- **Sign every browser out of OwnWing ID**: replace `secrets/session_secret`, restart.
- **Sign a phone out**: account page › Where you're signed in › Sign out (or Settings › Sign out on
  the phone): its refresh token and every token it had end.
- **Rotate the signing key**: delete `secrets/id/signing_key`, run `./ownwing init` (it makes a
  key where none exists and puts the new public key in `.env`), then `./ownwing up`. Every app session
  made before stays valid until it expires.

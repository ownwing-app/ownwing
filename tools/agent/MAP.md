# Map: the whole system on one page

Reference, not a required read: `AGENTS.md` routes each job to its skill and tree, which go deeper. An install's own facts (its machines, addresses,
proxy, deploy habits) live in `local/` (git-ignored), see `local/AGENTS.md` if present.

## The apps

| App | What | Code | Stack service, host | Data (`<data>` = `OWNWING_DATA`, `<users>` = `OWNWING_USERS`) | iPhone module |
|---|---|---|---|---|---|
| **OwnWing** (the sign-in) | The one sign-in (OpenID Connect provider, step-up, the outpost), people and roles | `apps/auth` Rust `server/` + Vite `web/` | `id` → `ownwing.<domain>` | `<data>/id/*.json`, `<data>/secrets/id/` | the app itself (`OwnWingCore`) |
| **Photos** | Photos on the plain files | `apps/photos` Rust `server/`, React `web/`, OpenVINO `ml/` | `photos` (gateway + one library process per person), `photos-ml` → `photos.<domain>` | `<data>/photos/` (catalogue, models); library `<users>/<name>/Photos` | `PhotosCore`, `PhotosFeature` |
| **Files** | The drive | `apps/files` Rust `server/` + React `web/` | `files` → `files.<domain>` | `<data>/files/` (`files.db`, `spaces/<sub>/index.db`); files `<users>/<name>` | `FilesCore`, `FilesFeature` |
| **Calendar**, **Reminders** | Calendars, events, lists and to-dos; CalDAV for the phones' own apps | `apps/calendar` Rust `server/` (on `packages/crates/dav`) + React `web/` (both apps) | `calendar` → `calendar.<domain>` and `reminders.<domain>` | `<data>/calendar/` (`calendar.db`, `sessions.db`, `index/<owner>.db`); `.ics` files `<users>/<name>/Calendar/<calendar>/`, the family's `<users>/_family/Calendar/` | `CalendarCore`, `CalendarFeature`, `RemindersCore`, `RemindersFeature` |
| **Contacts** | Address books and contacts; CardDAV for the phones' own apps; birthdays for Calendar, faces from Photos | `apps/contacts` Rust `server/` (on `packages/crates/dav`) + React `web/` | `contacts` → `contacts.<domain>` | `<data>/contacts/` (`contacts.db`, `sessions.db`, `index/<owner>.db`); `.vcf` files `<users>/<name>/Contacts/<book>/`, the family's `<users>/_family/Contacts/` | `ContactsCore`, `ContactsFeature` |
| **Notes** | Notes, folders, attachments; imports (Keep, Evernote, Markdown) | `apps/notes` Rust `server/` + React `web/` | `notes` → `notes.<domain>` | `<data>/notes/` (database, attachments) | `NotesCore`, `NotesFeature` |
| **MCP gateway** | One MCP endpoint for coding agents: tools of every app, signed in through OwnWing | `apps/mcp` Rust `server/` | `mcp` (default profile) → `mcp.<domain>` | none of its own | — |
| **Pomodoro** (the example extension) | A focus timer to copy: tasks, stats, an idle screen, the accessory, a live activity | `extensions/pomodoro` | `pomodoro` (`./ownwing ext add extensions/pomodoro`) | its per-person folder `<users>/<name>/Pomodoro` (`<data>/extensions/pomodoro/` unused yet) | — |
| Any other extension | Its own app, `tools/agent/extensions.md` lists those in this checkout | `extensions/<id>` (its `AGENTS.md`) | `<host>.<domain>` (`./ownwing ext add extensions/<id>`) | `<data>/extensions/<id>/`; its per-person folder `<users>/<name>/<Folder>` (an app folder in Files) | its own package, if any |

The stack (`compose.yaml`, `Caddyfile`, the `./ownwing` CLI) puts them behind Caddy, the only
published port: `trees/stack.md`. The stack is the only way they run; each app reads its machine's
settings from variables (`design/ownwing.md` § The configuration contract).

The clients are the web apps, the iPhone app and the Android app (decision 0021); a computer uses the
web apps and mounts Files over WebDAV at `files.<domain>/OwnWing/` (`docs/computers.md`). The iPhone app is `clients/ios/` (XcodeGen `project.yml`, core modules in `clients/ios/Packages/OwnWingCore`, each
extension's module in its own `extensions/<id>/ios` package). Response shapes shared by web and
iPhone live in `packages/contracts/<app>/` (an extension's in `extensions/<id>/contract/`); the Swift tests
decode them. One name per thing, in code, wire and data alike: `design/names.md` maps the old ones.

## Sign-in (only one way)

- **Web apps**: `/auth/login` → OwnWing `/oauth/authorize` (code + PKCE, public clients) → the
  app's `/auth/callback` redeems the code at `OWNWING_ID_TOKEN_URL` (in the stack
  `http://id:3000/oauth/token`) and verifies the ID token (an OwnWing token, Ed25519, the key in
  `OWNWING_ID_PUBLIC_KEY`). Sign out: `/oauth/logout`.
- **iPhone**: the native flow + PKCE, a rotating refresh token in the keychain; each module's OwnWing
  token by token exchange, traded at the module's `/api/auth/phone` for its session.
- **Sensitive actions**: web `prompt=login` + `auth_time`; iPhone a step-up token (`X-OwnWing-Step-Up`,
  `acr` "bio" or "passcode", ≤ 60 s). An extension may require "bio" (Face ID itself) for its most powerful screens.
- **Events**: OwnWing signs `revoke` / `prefs` events to each app's events address (Apps page).
- **Other sites on your server**: the outpost, the proxy's `auth_request` (nginx) or `forward_auth`
  (Caddy, `ownwing_protect`) to `/.ownwing-auth/check`. Never in front of OwnWing itself.
- Contract: `packages/contracts/auth/README.md`. Design: `design/sso.md`. Tree: `trees/auth.md`.

## Notifications (one feed)

OwnWing keeps each person's notifications (`<data>/id/notifications/<sub>.json`); the apps post to
`http://id:3000/internal/notifications` (core apps with OwnWing's internal key, extensions known by
their address), each app's own web page reads through its server, the phones ask OwnWing.
Alerts come from polling and background refresh, no push keys. Contract
`packages/contracts/notifications/README.md`, ADR 0019, screens `ownwing-design` › `references/notifications.md`.

## Machines an agent works with

| Machine | For |
|---|---|
| A Linux box with Docker | every check (`tools/scripts/agent/checks.sh`: Rust, Node and Swift Core tests run in containers), the dev servers below, a test stack (`trees/stack.md` § Testing) |
| A Mac with Xcode | the iPhone app: simulator screenshots and installs, over SSH with `tools/scripts/agent/mac.sh` (`MAC_HOST=user@mac`, or `local/scripts/mac-hosts`) |

## Dev and test servers (safe to use)

| Server | Where | For |
|---|---|---|
| `photos-test` | `127.0.0.1:8097` | Photos on a reflinked copy of a library (`apps/photos/scripts/test-server.sh`); never test on a real one |
| `files-dev` | dev image | Files tests (`apps/files/scripts/dev.sh`) |
| an extension's | its guide's § See it | its own dev server (`tools/scripts/agent/mac.sh sim` also tunnels :3101) |

## Deploy, backups, rollback

The stack: `./ownwing update` (pull, rebuild, restart), `./ownwing backup` / `restore <dir>`
(`docs/backup.md`). Back up before an update that migrates data (an extension may migrate its database when it
starts; OwnWing's signing key must survive every deploy: back up `secrets/`, check the
JWKS `x` after). An install's own routine is in its `local/`.

## The repo at a glance

Six folders at the top (decision 0014): what runs (`apps/`, `extensions/`), what ships to people's
devices (`clients/`), what is shared (`packages/`), what people read (`docs/`) and what builds the
repo (`tools/`).

```
ownwing, compose.yaml, Caddyfile, .env.example   the stack and its CLI
apps/                   the web apps and their servers
  auth/                 OwnWing: Rust server/ + Vite web/ (ownwing.<domain>)
  photos/               Photos: Rust server/, React web/, OpenVINO ml/
  files/                Files: Rust server/ + React web/
  calendar/             Calendar and Reminders: Rust server/ + React web/ (calendar.<domain>, reminders.<domain>)
  contacts/             Contacts: Rust server/ + React web/ (contacts.<domain>)
  notes/, mcp/          Notes, and the MCP gateway
extensions/pomodoro/    Pomodoro, the example extension and the template; extensions/schema/ the manifest schema
extensions/<id>/        any other extension: its own AGENTS.md, .agents/, contract/, ios/ (tools/agent/extensions.md)
clients/                what runs on people's devices
  ios/                  the iPhone app: project.yml (XcodeGen) + Packages/OwnWingCore (core modules)
  android/              the Android app (Kotlin, Compose); app/fastlane/ its store text for F-Droid

  installer/            npx ownwing
packages/               what apps, extensions and clients share
  contracts/            JSON each core server answers, per app; decoded by the Swift and Kotlin tests
  sdk/                  sign-in and screen helpers for extensions (Rust, TypeScript, Swift, React)
  crates/dav/           the DAV layer (CalDAV, CardDAV) the DAV servers share
  crates/stack/         the stack's trust: X-Real-IP from the proxy only, the keys to /internal/ routes
docs/                   user documentation (install, configuration, backup, iPhone, extensions)
  site/                 ownwing.app, rendered from docs/ (Astro)
  brand/                icons and marks (the ownwing-icons skill)
  launch/               the launch kit: Product Hunt, F-Droid's entry, the film
tools/                  what builds and runs the repo
  scripts/              agent/ (checks.sh, cargo.sh, swift.sh, mac.sh, docs-paths.py, ...), ci/, release/, demo/, i18n/
  i18n/                 languages, the translation memory, the glossary (tools/scripts/i18n/i18n)
  templates/            what the extension generator copies (the iPhone module)
  agent/                maps, trees, runbooks, memory, decisions, designs (tools/agent/README.md)
.claude/skills/         ownwing (the router) and ownwing-* (one per kind of job); vendored ones
```

## Checks (runbook: `runbooks/checks.md`)

`tools/scripts/agent/checks.sh <area>…` runs the areas you touched in parallel (no area: all); the areas
are whatever `tools/scripts/agent/checks.sh --list` prints. It is the gate before a commit, with
`tools/scripts/agent/mac.sh sim` for iPhone screens. GitHub Actions also runs on every push (path-filtered).

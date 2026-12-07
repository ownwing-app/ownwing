# OwnWing extensions

Status: accepted (owner, 2026-12-01). Anyone can plug their own app into OwnWing: it signs in
with OwnWing, shows up in the app launcher on the web and in the iPhone app, hears OwnWing
ID's events and runs in the same stack, without being part of OwnWing. Core (`apps/`, `clients/ios/`,
`packages/contracts/`, the core docs and skills) never depends on or names one; an install has an extension
only if it adds it, and an extension uses nothing a third party couldn't. `tools/agent/extensions.md`
(generated, git-ignored) lists the ones in this checkout. One ships with the core, and is the one
extension the core's docs, skills and code may name:

- **`extensions/pomodoro`**: **Pomodoro**, the example people read and copy: a focus timer (focus
  rounds and breaks, the tasks worked on, today against a goal, the streak, the history), kept by the
  server so every device shows the same one. One container, OwnWing sign-in, one role (`use`),
  events (`revoke`, `prefs`), a launcher tile, per-person data (`/users/<username>/Pomodoro/pomodoro.json`),
  a JSON API (`/api/state`, `/api/timer/…`, `/api/tasks`), and every adaptive part (`src/screens.ts`):
  tabs (timer, tasks, stats, settings), a ring timer laid out for portrait and landscape, swipe actions,
  forms in sheets, a gauge and bar charts, keyboard shortcuts, an ambient idle screen (a desk clock),
  the accessory bar (`ui.accessory`) and a live activity with end-of-round alerts and up to three
  controls (`ui.live`, `src/live.ts`; `packages/contracts/ui/README.md` § 2.2), Home search
  (`GET /api/search`), a notification when a round ends (`notifications.kinds`, `src/notify.ts`, the
  `/api/notifications` relay) and an MCP server for coding agents (`src/mcp.ts`). The quickest way to see what
  an extension is, and the template `./ownwing ext new <id>` copies (the timer's data stays in the copy
  until its author replaces it); `docs/extensions.md` walks through it.

## What an extension is

A folder (in this repo, any git repo, or anywhere on disk) with:

```
ownwing-extension.json   the manifest (below)
compose.yaml               its services; joins the stack's network; publishes no ports
icon.svg                   its launcher icon (also served at /icon.svg by the app)
README.md                  what it does, its settings
AGENTS.md + CLAUDE.md      its agent guide: "## Common changes" first, then "## See it"
.agents/                   its own agent material (below)
ios/ (optional)            a Swift package with a native module (below)
AGENTS.md, CLAUDE.md       its agent guide (below)
.agents/                   its own agent material: skills, parity, catalogs, checks (below)
```

### Its agent material

An extension grows on its own, so it carries its own docs; the core's never describe it:

```
AGENTS.md (+ CLAUDE.md: @AGENTS.md)     the guide: Common changes, See it, then the rest
.agents/skills/<id>-<topic>/SKILL.md    its skills; tools/scripts/agent/sync-agents.sh links them into
                                        .claude/skills/ at session start (git-ignored links)
.agents/parity.md                       its web ↔ iPhone rows (same columns as tools/agent/parity.md)
.agents/design/, decisions/, memory/    its own specs, decisions and durable facts
```

`tools/agent/extensions.md` is generated from these (git-ignored): the index of the extensions present.

### The manifest (`ownwing-extension.json`)

```jsonc
{
  "id": "sample-notes",                 // a-z0-9-, unique in the install; the OIDC client id
  "name": "Sample Notes",
  "description": "Sample notes for the household",
  "version": "1.0.0",
  "ownwing": ">=1.0",                 // the framework version it needs
  "host": "sample-notes",               // its address: <host>.<OWNWING_DOMAIN> (overridable)
  "service": "sample-notes:3000",       // the container and port Caddy and OwnWing reach
  "auth": {
    "redirect": "/auth/callback",       // OIDC code + PKCE, public client
    "postLogout": "/",
    "events": "/auth/events",           // signed revoke / prefs events (optional)
    "roles": {                          // what people can be given in this app (admin UI)
      "view": "Read the notes",
      "act": "Delete anyone's notes"
    },
    "adminOnly": ["act"],               // optional: only admin accounts may be given these
    "presets": {                        // optional: named sets of roles the admin UI offers
      "viewer": { "name": "Viewer", "roles": ["view"] }
    },
    "defaultRoles": { "admin": ["view", "act"], "member": ["view"] }  // by account kind
  },
  "launcher": { "icon": "icon.svg", "color": "#16171A", "order": 50 },
  "storage": { "perPerson": "Notes",   // optional: /users/<name>/Notes mounted, an app folder in Files
               "managed": false },      // true: the app names the files there itself (its database
                                        // records them by path), so Files shows the folder read-only
  "mcp": { "path": "/mcp" },            // optional: its MCP server for coding agents (path defaults to /mcp)
  "notifications": { "kinds": {         // optional: what it posts into OwnWing's notifications, from its
    "note.shared": "When someone shares a note with you" } },  // server, by address, no key (1–32 kinds;
                                        // packages/contracts/notifications/README.md); its web frame
                                        // gets a Notifications place
  "backup": {                           // optional: how ./ownwing backup saves its database
    "service": "sample-notes-db",       // a service of its compose file
    "dump": "pg_dumpall -U notes --clean --if-exists",  // sh, prints the dump on stdout
    "restore": "psql -q -U notes -d postgres",          // sh, reads it on stdin
    "skip": ["db"]                      // folders under <OWNWING_DATA>/extensions/<id>/ left out
  },
  "settings": [                         // env the installer asks for, documented in README
    { "env": "SAMPLE_NOTES_PUBLIC_URL", "label": "Its own address", "optional": true }
  ],
  "ui": { "entry": "/api/ui/home" },     // optional: its screens as data, drawn natively everywhere
                                        // (packages/contracts/ui/README.md); listed on /api/apps
  "ios": { "module": "SampleNotesModule", "product": "SampleNotesFeature",  // optional native module:
           "usage": { "microphone": "…" } }  // the OwnWingModule type and the library product of
                                        // ios/Package.swift that holds it, and what it asks iOS
                                        // for, with its sentence (below)
}
```

The JSON Schema is `extensions/schema/ownwing-extension.schema.json` (OwnWing checks the same
rules, `apps/auth/server/src/extensions.rs`, and skips a manifest that breaks them); `./ownwing ext
check <dir>` checks a folder against the main ones. A real one is `extensions/pomodoro/ownwing-extension.json` (Pomodoro).

## An extension's agent material

Each extension carries what an agent needs to work on it, and the core names none of it (ADR 0009,
`tools/agent/decisions/0009-extensions-own-their-agent-material.md`). The layout:

```
extensions/<folder>/
  AGENTS.md            its guide: "## Common changes" (where each kind of change goes), "See it"
  CLAUDE.md            "@AGENTS.md" (Claude Code reads CLAUDE.md)
  .agents/
    skills/<id>-<topic>/SKILL.md (+ references/)   its skills; the folder starts with "<id>-"
    parity.md          its web ↔ iPhone table (the columns of tools/agent/parity.md); required with "ios"
    i18n.json          {"apps": [{id, name, catalog, code, runtime?}]}, paths relative to its folder
    glossary.tsv       optional: extra kept terms (tools/i18n/glossary.tsv's format); its name is kept anyway
    tm/<code>.tsv      its translation memory (written by tools/scripts/i18n/i18n; the core's is tools/i18n/tm/)
    checks.sh,         optional, executable: `--list` prints "area what" lines (areas "<id>" or
                       "<id>-<x>"); `checks.sh <area>` runs one from any folder, exit 0 = ok
    dev.json           optional: its iPhone dev servers (below)
    routes.sh          optional: prints its simulator routes beyond the matchers
                       (tools/scripts/agent/routes.sh runs it from the repo root)
    design/ decisions/ memory/   optional, its own
```

`.agents/dev.json` says what the simulator needs to reach the extension's dev server:

```json
{ "simTunnels": [3101], "simEnv": ["OWNWING_DEV_<ID>_URL", "OWNWING_DEV_<ID>_COOKIE"] }
```

- `simTunnels`: ports on 127.0.0.1 (1024–65535) that `tools/scripts/agent/mac.sh sim` reverse-tunnels to
  the Mac, after the core's (8097, 8099); a port already taken is skipped with a warning.
- `simEnv`: the `OWNWING_DEV_*` variables its module reads in dev (`devSession`, its UI tests), listed
  by `tools/scripts/agent/mac.sh tunnels`. Every `OWNWING_DEV_*` set is passed to the app anyway; this says
  which ones are this extension's.

Both are optional; `tools/scripts/agent/docs-paths.py` checks the file's shape.

How it is attached, with no core file to edit:

- `tools/scripts/agent/sync-agents.sh` links each skill into `.claude/skills/<name>` (a relative
  symlink), drops links whose skill is gone, refuses a name that doesn't start with the
  extension's id or clashes with another skill, and writes the index `tools/agent/extensions.md` (each
  extension's guide, skills, parity table, design, catalogs, check areas). The links and the index
  are git-ignored. It runs at every Claude Code session start (`.claude/settings.json`), from
  `tools/scripts/agent/setup-hooks.sh`, after `./ownwing ext new|add|remove`, in the `stack` check and
  the pre-commit hook; `--check` exits 1 when anything is stale.
- The translation pipeline reads every `.agents/i18n.json`; `tools/scripts/agent/checks.sh` adds every
  `.agents/checks.sh --list` area (an extension with only a `package.json` is still an area named
  after its folder).
- `./ownwing ext new` writes all of it (a starter skill `<id>-dev`); an extension added from
  another repo brings its own. `tools/scripts/agent/docs-paths.py` checks the skills' names and
  frontmatter, the paths its `.agents/` names, and that core docs name no extension;
  `tools/scripts/agent/core-generic.py` that core code, tests, fixtures and config don't either (no
  exceptions: OwnWing learns every extension from its manifest).

## The contract with OwnWing

| Integration | How | What OwnWing provides |
|---|---|---|
| **Install** | `./ownwing ext add <dir or git URL>`, `ext list`, `ext remove <id>`, `ext check <dir>` (`ext update <id>` planned) | the extension's compose file joins the stack (`include:` in the git-ignored `compose.extensions.yaml`, read with the stack's `.env`), its settings go to `.env`, Caddy routes `<host>.<domain>` (or `OWNWING_HOST_<ID>`) to `service` (`data/caddy/sites/ext-<id>.caddy`, rewritten on every `up`), and the manifest and its icon are copied to `data/id/extensions/<id>/` for OwnWing (`OWNWING_EXTENSIONS_DIR=/data/extensions` in the `id` container). `ext add` first shows what its compose file asks of the machine (mounts, the Docker socket, privileges, devices, published ports) and asks |
| **Network and data** | its services declare no network: they join the stack's default network (named after the project, `ownwing`) and reach `id:3000` by name; no fixed `container_name`, no published port | its own folder `<OWNWING_DATA>/extensions/<id>/` with a random `secrets/session_secret` made by `ext add` (`${OWNWING_DATA}` is absolute in `.env`); Pomodoro's `compose.yaml` is the example (one that also runs on its own can `extends` its standalone compose file and `!reset` the name and port) |
| **Sign-in** | standard OpenID Connect, code + PKCE (`packages/contracts/auth/README.md`) | OwnWing registers it as an application from the manifest on start (redirect URIs, post-logout, events address, roles); the ID token is an OwnWing token whose `scope` holds the person's roles here |
| **Helpers** | small libraries, not required | `packages/sdk/` with a token verifier and the login/callback flow for Rust, TypeScript and Swift (extracted from the core apps' and the iPhone's code, which already do exactly this) |
| **People and roles** | manifest `roles` | OwnWing's admin page shows them per person and group; people see only apps they have a role in |
| **Events** | `POST <events>` with a signed token | `revoke` (sign this person out) and `prefs` (light/dark) |
| **Launcher** | manifest `launcher` | `GET https://<id host>/api/apps` lists every app the person may open (core and extensions: id, name, url, icon, color, core, and `ui` for an adaptive one); the web apps' app switchers and the iPhone hub read it |
| **Adaptive UI** | manifest `ui.entry`, screen documents served by the extension | the web, iPhone and Android renderers draw them natively (`tools/agent/design/adaptive-ui.md`, the spec `packages/contracts/ui/README.md`); `@ownwing/sdk/ui` validates them |
| **Per-person files** | manifest `storage.perPerson`, `storage.managed` | `/users/<name>/<folder>` mounted, created at first sign-in. The folder is an *app folder* in Files: its name at the top of a person's home is kept for the app (it can't be taken, renamed, moved or trashed), like Photos'; with `managed: true` Files shows it read-only ("Managed by <app>"). `./ownwing` writes `OWNWING_APP_FOLDERS` into `.env` from the added extensions' manifests (a managed value, like `OWNWING_APPS`): comma-separated `<id>=<Folder>[:ro]`, `:ro` when `managed`, e.g. `sample-notes=Notes:ro,pomodoro=Pomodoro`; `compose.yaml` passes it to `files`. Photos' folder stays Files' own knowledge (a core app) |
| **Coding agents (MCP)** | manifest `mcp` (`path`, default `/mcp`), an MCP server (Streamable HTTP) on its `service`; SDK helpers `@ownwing/sdk/mcp` and `ownwing::agent` / `ownwing::mcp` | OwnWing lists it in `GET /internal/mcp/apps` (`http://<service><path>`) for the agents given it, read from the manifests it loaded (so a removed extension leaves at once), and offers it on the agent consent screen like a core app (read or write, for people with a role in it). The gateway reaches it with an exchanged token: audience its `id`, `scope` the person's roles, `access` `read`/`write`, `act` the agent; the SDK verifies it (reusable within its 120 s, unlike a sign-in token). `tools/agent/design/mcp.md` § 5, `docs/extensions.md` § 11 |
| **Backups** | manifest `backup` | `./ownwing backup` runs `docker compose exec -T <service> sh -c "<dump>" \| gzip > extensions/<id>.dump.gz` and leaves the `skip` folders (relative to `<OWNWING_DATA>/extensions/<id>/`) out of `extensions.tar.gz`; `restore` starts the service and pipes the dump into `restore`. Without `backup`, the extension's data folder is saved as files (`docs/backup.md`) |
| **Step-up** | for sensitive actions | web `prompt=login` + `auth_time`; iPhone `X-OwnWing-Step-Up` (as the core apps) |

Extensions get no secret of OwnWing's and no access to other apps' data: only what the contract
above gives them. They run with the stack's defaults (non-root, no Docker socket) unless their own
compose file asks for more, which `ext add` shows the owner before adding (one that reads the host
may ask for the Docker socket and host mounts: an owner's choice).

## On the iPhone

The iPhone app stays fully native (`AGENTS.md`):

- **Every extension** appears in the hub and the launcher from `/api/apps`; tapping one without a
  native module opens its own web address in Safari (allowed: it is the extension's own site).
- **A native module**: an extension may ship `ios/`, a Swift package with a type conforming to
  `OwnWingModule` (in `OwnWingUI`: id, name, mark, a root `View`, its sign-in exchange). The iPhone
  project includes every `extensions/*/ios` package it finds at build time (XcodeGen), and the hub
  uses the native module when the installed extension's id matches. Apple doesn't allow loading code
  at run time, so native modules are compiled in; anyone building their own iPhone app adds theirs.
  Since 2026-12-01 each extension's `ios` is its own package (`<Type>Core`, `<Type>Feature` with its
  module, tests, optional UI tests; `./ownwing ext new <id> --ios` writes one from
  `tools/templates/extension-ios`), depending on `clients/ios/Packages/OwnWingCore`. `clients/ios/scripts/extensions.sh` reads each manifest's `"ios"` entry and
  writes `clients/ExtensionPackages/<id>` (a symlink to `../../extensions/<id>/ios`: Xcode names a
  local package after its folder, every extension's is `ios`, so two would collide; through the
  link each is named by its id, at the same depth (three folders down, hence in `clients/`, not `clients/ios/`) so its
  `../../../clients/ios/Packages/OwnWingCore` resolves; 2026-12-02), `clients/ios/Extensions.yml` (XcodeGen: the package by its link, its product,
  its `UITests/`) and `clients/ios/OwnWing/App/Extensions.swift` (the module types the app registers at
  launch). They are per checkout and git-ignored (2026-12-03): `extensions.sh` writes them before
  every xcodegen (`tools/scripts/agent/mac.sh sim`, the install script and CI run it), so a checkout
  builds the extensions it holds and the repo commits none. **What a module asks iOS for** (2026-12-03): iOS ends an app that opens
  the microphone, camera and the like without a sentence for it in the app's `Info.plist`, which
  only the app can hold; so the manifest's `ios.usage` names what the module needs
  (`microphone`, `camera`, `speech`, `location`, `contacts`, `bluetooth`, `motion`) with the one
  sentence iOS shows, and `extensions.sh` writes it into `clients/ios/Extensions.yml` under the app
  target's `info.properties` (XcodeGen merges it into `project.yml`'s; `NSMicrophoneUsageDescription`
  and so on). A key the core's `project.yml` already holds can't be taken; two extensions asking for
  the same one share it, their sentences joined. OwnWing checks the field like the rest of the
  manifest (`apps/auth/server/src/extensions.rs`, the schema); the hub,
  launcher, sign-in, reconnects and "Needs you" treat a registered module like a core one
  (`OwnWingUI/OwnWingModule.swift`, `OwnWingCore/ModuleID.swift` `ModuleCatalog`).

## Layout after the move

```
apps/            OwnWing's core: auth (OwnWing), photos, files
extensions/      pomodoro/ (Pomodoro: the example and the generator's template), schema/, any others
packages/sdk/             rust/, typescript/, swift/: optional helpers for extensions
clients/ios/             the OwnWing iPhone app (core modules) + extension packages at build time
compose.yaml     the stack; includes enabled extensions
```

## Order of work

1. The manifest schema, `/api/apps`, and OwnWing registering applications from manifests
   (with the stack: `tools/agent/design/ownwing.md` § Order of work, step 2).
2. `./ownwing ext …` and the stack's `include:` of extension compose files.
3. An app can leave the core as an extension: its server, web app, contract (`contract/`) and
   iPhone module (its own `ios/` package) move to `extensions/<id>/` with a manifest, and it works
   only through the contract; its agent material (guide, parity rows, skills, design, decisions,
   memory) moves into its own folder (§ Its agent material); core loses every reference to it, in
   code, docs, strings, catalogs and CI. OwnWing registers it from the manifest; an application
   an install already stored under its id follows the manifest from then on, so people's grants
   keep working. Two former core apps left this way (2026-12-01, 2026-12-03).
4. The example extension (`extensions/pomodoro` since 2026-12-06) and `packages/sdk/` (extracted, with tests);
   `docs/extensions.md` (a tutorial that walks through the example).
5. The iPhone: hub and launcher from `/api/apps`, Safari tiles, `OwnWingModule` packages.

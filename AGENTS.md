# OwnWing: agent guide

**OwnWing** is your agentic private cloud, MIT-licensed (decision 0013). Web apps in `apps/`:
**Photos**, **Files** (the drive), **Notes**, **Calendar** and **Reminders**, **Contacts**, the
**MCP gateway** (`apps/mcp`, for coding agents), all signed in by **OwnWing's sign-in** (`apps/auth`, the `id` service); screens
are adaptive UI (data the clients draw natively) and extensions, built by coding agents, add more.
One Docker Compose stack runs them (`./ownwing`, `compose.yaml`, `Caddyfile`); extensions plug in
from `extensions/` (**Pomodoro**, `extensions/pomodoro`, ships here as the one to copy; § Extensions);
one native SwiftUI iPhone app in `clients/ios/` holds them all as modules, and its native Android
twin in `clients/android/` (Kotlin, Compose, Material 3 Expressive). Those three are the clients
(decision 0021): a computer uses the web apps, and has Files in Finder or File Explorer through
**OwnWing Drive** (`clients/drive/`, Mac and Windows, decision 0022) in the menu bar (`docs/computers.md`);
English by default, other languages when someone asks (decision 0024). Releases are published from the maintainers' development repository, one new commit
and tag per release on top of the public history (`docs/releasing.md`); community:
https://discord.gg/jek3qUzUzv.

**Layout:** six folders at the top: `apps/` and `extensions/` (what runs), `clients/` (iOS, Android,
OwnWing Drive, the installer), `packages/` (contracts, sdk, crates), `docs/` (user docs; `docs/site`,
`docs/brand`, `docs/launch`) and `tools/` (scripts, i18n, templates, `agent/` the context). The
stack's files (`compose.yaml`, `Caddyfile`, `ownwing`) stay at the root. Decision 0014.

**Setting OwnWing up or running an install** (not changing its code): the `ownwing` skill's
commands, `/ownwing init` first (`$ownwing init` in Codex). `npx ownwing install` (`clients/installer/`)
clones the repo and starts an agent on it.

**How to start:** find the job below, load its skill (`.claude/skills/<skill>/SKILL.md`;
`.agents/skills` is the same folder, for other agents), read only the files it and its tree name.
Bigger jobs chain skills: the `ownwing` router skill lists the chains. Every job ends with `ownwing-workflow` (checks, `tools/agent/parity.md`, commit). Don't sweep the
repo: each app is large (Photos alone is ~20k lines); the trees exist so you don't have to.

**Reference, read when you need it:** `tools/agent/MAP.md` (the system on one page: services, hosts, data,
sign-in, dev servers), `tools/agent/design/ownwing.md` (the product), `tools/agent/memory/MEMORY.md` (durable
facts), `tools/agent/decisions/README.md` (why things are shaped this way), `tools/agent/status.md` (what's
open). An install's own notes (its machines, proxy, deploys) live in git-ignored `local/`, see
`local/AGENTS.md` if present.

**Once per clone:** `tools/scripts/agent/setup-hooks.sh` (a pre-commit hook: blocks secrets, runs the doc
and translation checks on what you stage).

## Task → skill → where

Each `tools/agent/trees/<app>.md`, and each extension's own `AGENTS.md`, opens with a **Common changes**
table (the change → the exact files, in order, with the gotcha) and a **See it** line: start there
before grepping. When a change teaches you where something lives, add the row: the docs grow with the
code (`./ownwing ext new` writes a new extension's guide; `docs-paths.py` fails if an app has none).

| The job | Skill | Then read |
|---|---|---|
| Set OwnWing up on a machine, or run one: status, add an app, invite, the iPhone, fix | `ownwing` (`init`, …) | `.claude/skills/ownwing/references/init.md`, `run.md` beside it; `local/AGENTS.md` if present |
| A web feature in Photos, Files or Notes | `ownwing-web` | `tools/agent/trees/<app>.md`, then the app's `AGENTS.md` |
| Calendar or Reminders: the server, CalDAV (`packages/crates/dav`), the web | `ownwing-web` | `tools/agent/trees/calendar.md`, then `apps/calendar/AGENTS.md` |
| The MCP gateway (`apps/mcp`), the `npx ownwing mcp` bridge: agents' sign-in, routing, namespacing, limits | `ownwing-web` | `tools/agent/trees/mcp.md`, then `apps/mcp/AGENTS.md`; `docs/mcp.md` |
| Contacts: the server, CardDAV (`packages/crates/dav`), the web | `ownwing-web` | `tools/agent/trees/contacts.md`, then `apps/contacts/AGENTS.md` |
| An API response or endpoint, a fixture, a Swift model, web ↔ iPhone sync | `ownwing-contracts` | `tools/agent/trees/contracts.md`, `tools/agent/parity.md` |
| The adaptive UI: screen documents, blocks, actions, the expression language, `@ownwing/sdk/ui` | `ownwing-contracts` | `tools/agent/trees/ui.md`, `packages/contracts/ui/README.md`; design `tools/agent/design/adaptive-ui.md` |
| An iPhone screen in a core module, the simulator | `ownwing-ios` | `tools/agent/trees/ios.md`, `tools/agent/runbooks/iphone.md` |
| The Android app: a screen, sign-in, a module, its build | `ownwing-android` | `tools/agent/trees/android.md`, `docs/android.md` |
| OwnWing Drive (`clients/drive/`): the Mac and Windows app that puts Files in Finder and File Explorer (File Provider, Cloud Files), its menu, Settings, sign-in, build | — | `tools/agent/trees/drive.md`, decision 0022 |
| An extension's own work (its features, screens, checks) | its own skills (`<id>-*`) | its `extensions/<id>/AGENTS.md` (`tools/agent/extensions.md` lists them) |
| A new extension (someone's own app in the stack), copied from Pomodoro | `ownwing-extension-new` | `tools/agent/design/extensions.md`, `docs/extensions.md` |
| An app's listing: the feature graphic, captioned screenshots on the web, iPhone and Android, the descriptions, what's new (made with every app, refreshed when it changes) | `ownwing-app-listing` | `tools/agent/design/community-apps.md` § The listing, `tools/scripts/app-listing/` |
| An extension's screens as data (the web, iPhone and Android draw them; `ui` in its manifest), a block or action for them | `ownwing-extension-screens` | `packages/contracts/ui/README.md`, `tools/agent/trees/ui.md`, `packages/sdk/README.md` |
| Sign-in, roles, events, per-person storage inside an extension; `packages/sdk/` | `ownwing-extension-signin` | `packages/sdk/README.md` |
| An extension's compiled iPhone module (`extensions/<id>/ios`; only for what screens can't express) | `ownwing-extension-ios` | `tools/agent/design/extensions.md` |
| OwnWing's sign-in (`apps/auth`): OIDC, tokens, step-up, applications, people and roles, the outpost | `ownwing-id` | `tools/agent/trees/auth.md`, `packages/contracts/auth/README.md`; people: `tools/agent/design/multi-user.md` |
| A user-visible string (English only), a language somebody asked for, dates and numbers | `ownwing-i18n` | `tools/i18n/`, `tools/scripts/i18n/i18n` |
| How a screen looks: the app frame, colours, type, sign-in, waiting and settings pages | `ownwing-design` | its `references/app-shell.md`, `apps/files/web/src/styles/tokens.css`, OwnWingUI `Palette` |
| Home (OwnWing's start page, the iPhone's and Android's hub: one screen) or the search across the apps | `ownwing-design` | its `references/home.md`; `packages/contracts/workspace/README.md` § Search |
| An icon, a logo, a favicon, a launcher icon, `AppMark` | `ownwing-icons` | `docs/brand/README.md` |
| The stack: `compose.yaml`, Caddy, the `./ownwing` CLI, `.env`, a new service | `ownwing-stack` | `tools/agent/trees/stack.md` |
| Install, update, back up, restore, deploy to a live install | `ownwing-deploy` | this machine's install first, if `local/` exists: `local/runbooks/deploy-nas.md` (its routine wins); else `docs/install.md`, `docs/backup.md` |
| Checks, commit, push, worktrees | `ownwing-workflow` | `tools/agent/runbooks/checks.md` |
| The repo, tooling, CI | — | `tools/agent/trees/repo.md` |
| The release pipeline, update feeds, F-Droid, demo data, the public history | — | `tools/agent/runbooks/release.md`, `docs/releasing.md` |
| User docs (install, configuration, backup, the iPhone, Android) | — | `docs/` (`docs/configuration.md` mirrors `.env.example`); they're also ownwing.app's docs |
| The website, ownwing.app (landing page, docs site) | `ownwing-design` | `docs/site/README.md` |

## Commands

```sh
tools/scripts/agent/checks.sh --list               # the check areas and what each covers
tools/scripts/agent/checks.sh <area> [<area>…]     # the areas you touched, in parallel; no area: all (~5 min)
python3 tools/scripts/agent/docs-paths.py          # docs: named paths, skills, check areas, skill frontmatter
tools/scripts/i18n/i18n check                      # strings, after any t("id", "English") change (extract first); a missing translation never fails
clients/ios/scripts/extensions.sh                    # this checkout's iPhone extension files (git-ignored; dev-sim, install and CI run it)
tools/scripts/agent/mac.sh sim --route <route> [--dark]   # an iPhone screen in the simulator, on a Mac over SSH
tools/scripts/agent/routes.sh                             # every simulator route and OWNWING_DEV_* variable, read from the code
tools/scripts/agent/cargo.sh <crate dir> test      # one Rust crate in Docker (rust:1.100.0-trixie)
tools/scripts/agent/swift.sh test [--filter <Name>]   # the Swift Core packages on Linux, in Docker
tools/scripts/agent/android.sh <gradle tasks>      # the Android app in Docker: assembleDebug, testDebugUnitTest, lintDebug
```

Logs of `checks.sh` are in `~/.cache/ownwing-agent/checks/<check>.log`; the runbook is
`tools/agent/runbooks/checks.md`. Node: `eval "$(fnm env)"` in a fresh shell (the scripts do it
themselves). Local checks are the gate; GitHub Actions runs after the push, path-filtered, slower.

Dev servers (safe; never test on real data):

| App | Start | Where |
|---|---|---|
| Photos | `apps/photos/scripts/test-server.sh`, on a copy from `apps/photos/scripts/make-test-library.sh` | `127.0.0.1:8097` |
| Files | `apps/files/scripts/dev-server.sh` (throwaway folders) | `127.0.0.1:8099` |
| Notes | `apps/notes/scripts/dev-server.sh` (a throwaway data folder) | `127.0.0.1:8098` |
| Calendar, Reminders | `apps/calendar/scripts/dev-server.sh` (throwaway folders; `dev-signin.sh` prints a cookie) | `127.0.0.1:8095` |
| Contacts | `apps/contacts/scripts/dev-server.sh` (throwaway folders; `dev-signin.sh` prints a cookie) | `127.0.0.1:8100` |
| An extension | its `AGENTS.md` § See it | its own |

## Rules that hold everywhere

- **iOS is fully native.** Every screen is SwiftUI on the servers' JSON: no WKWebView, no embedded
  web page, an extension's module included (a terminal or a remote screen too: drawn natively from
  the same sockets the web uses). Opening an outside
  service's own site in Safari is fine. *Why:* the owner wants a real app, not a wrapper.
- **OwnWing's sign-in is the only sign-in.** Every web app, extension and the iPhone use its OpenID
  Connect (code + PKCE; the native flow on the phone) and its step-up for sensitive actions. No app
  keeps a password, passcode, passkey or token scheme (`packages/contracts/auth/README.md`). *Why:* one
  login with Face ID everywhere, and one place to revoke it.
- **The web apps stay first-class.** Never remove or degrade a web feature to make iOS easier.
  *Why:* the web apps are used daily on the laptop.
- **One product on every system.** A feature is built the same way on the web, the iPhone and
  Android, OwnWing's three clients (decision 0021): the same structure, words, logic and principles,
  each in its system's own design language (Android: Material 3 Expressive, its icons, shapes and
  lists, never the iPhone's look), unless the owner says otherwise. Building
  one, check every system: where it lives on each, what each draws, that each follows the same
  rule (shared logic lives once, on the server, when it can). `tools/agent/parity.md` changes in
  the same commit: ✅ on each, or a dated "⏳ <system> later" cell. *Why:* nothing diverges, and gaps
  stay visible.
- **One contract per server, one service layer.** iOS talks to the servers the web uses; shapes live
  in `packages/contracts/<app>/` (an extension's in `extensions/<id>/contract/`) and the Swift tests decode
  them; a response change updates its fixture and Swift model together. New iOS endpoints call the
  web's domain functions (the same service layer the web's routes call). *Why:* validation, scopes and the
  audit trail stay identical.
- **Core never depends on an extension.** `apps/`, `clients/ios/` core, `packages/contracts/` and the core
  docs and skills don't name an extension (Pomodoro, the example and template, excepted); extensions plug in
  through their manifest (`clients/ios/scripts/extensions.sh` on the phone).
  *Why:* an install without the extension must still build and run.
- **Secrets never enter git, and no machine in code.** `secrets/`, `.env*` (but `.env.example`),
  `prefs/`, `.data/`, `local/` are ignored and the hook blocks them; defaults, fixtures, tests and
  docs name no install's hosts, IPs, paths or people (`example.com`, `ownwing.localhost`, `alice`;
  `tools/agent/design/ownwing.md` § The configuration contract). The person you work for types
  passwords, passcodes and sudo prompts. *Why:* the repo describes the product for every install; one install's facts stay on it.
- **English by default.** Every visible string goes through `t("area.what", "English")` and is written
  in English only. Never translate, or start a translate run, unless a person asked for a language
  (`ownwing-i18n`; `docs/languages.md`). An app that lacks someone's language shows English and says so.
  *Why:* the owner's rule (decision 0024): translating everything into 53 languages cost more than it gave.
- **No legacy.** A replacement removes what it replaces, in the same change: the old name,
  address, setting, endpoint, code path, fallback, flag, redirect or compatibility branch. Never
  keep one "for compatibility" or "for now", and don't ask whether to: the owner's install moves
  once (a one-time step in `local/`) and the old thing goes. *Why:* the owner's rule (2026-12-02);
  legacy kept beside the new is what slows every later change.
- **Commit when a change is done and its checks pass**, ending with the session's attribution line.
  No force-push, no rewriting pushed history. Deploying to a live install is a separate step, only
  when the task is about it (its routine is in `local/`).
- Video work uses HyperFrames, never Remotion. Icons, logos and marks follow `ownwing-icons`
  (files in `docs/brand/`). Per-app guides still apply inside each app: `apps/photos/AGENTS.md`,
  `apps/files/AGENTS.md`, and each extension's own `AGENTS.md`.

## Extensions

Each extension carries its own agent material and grows on its own:

```
extensions/<id>/AGENTS.md + CLAUDE.md          its guide: "## Common changes", "## See it", then the rest
extensions/<id>/.agents/skills/<id>-<topic>/   its skills (SKILL.md)
extensions/<id>/.agents/parity.md              its web ↔ iPhone rows (the parity rule holds there)
extensions/<id>/.agents/design/, decisions/, memory/   its own specs, decisions, facts
```

Its skills and guide attach by themselves: tools/scripts/agent/sync-agents.sh, run at session start,
links each extension's skills into `.claude/skills/` (git-ignored links) and writes
`tools/agent/extensions.md`, the generated index of the extensions in this checkout. Work inside an
extension starts at its `AGENTS.md`. The core's docs and skills never name an extension (Pomodoro,
`extensions/pomodoro`, ships with the core as the example and the generator's template and may be named): describe a
mechanism generically, and put anything about one extension in its own folder. Core code, tests,
fixtures, scripts and config don't either (`tools/scripts/agent/core-generic.py`, in the `stack` check and
the pre-commit hook): tests use a fictional extension, Sample Notes (`apps/auth/server/testdata/sample-notes`); a
script finds extensions in `extensions/*/` (an extension's simulator ports: its `.agents/dev.json`).

## Gotchas

- **One name per thing.** Every old product name left code, wire, data and installs on 2026-12-02;
  `tools/agent/design/names.md` maps each to its new one, and a name it doesn't list is derived the same
  way. Only history keeps them: `tools/agent/decisions/` and git. `docs-paths.py` fails on one in a doc.
- **Generated files are never hand-edited**; change the source and regenerate. Translations: an
  app's `en.json`, `<code>.json`, the runtime copies (`tools/scripts/i18n/i18n extract`, `build`).
  The brand's colours, marks, `shell.css`, `tokens.css`, birds and icons on every
  system: `docs/brand/system/` (`node docs/brand/system/assets.mjs`). Token vectors: `packages/contracts/auth/vectors.json` (the `vectors` bin in `apps/auth/server`). The
  iPhone's extension list: `clients/ios/Extensions.yml`, `clients/ExtensionPackages/`,
  `clients/ios/OwnWing/App/Extensions.swift` (`clients/ios/scripts/extensions.sh`; per checkout, git-ignored). Managed
  `.env` values (`COMPOSE_FILE`, `OWNWING_URL_PORT`, `OWNWING_APPS`, `OWNWING_APP_FOLDERS`) are written
  by `./ownwing`. The Xcode project comes from `clients/ios/project.yml`.
- **A new `.env.example` variable** gets a row in `docs/configuration.md`, in the same order
  (`tools/scripts/agent/config-docs.py`, in the `stack` check).
- **A changed extension manifest or icon** reaches an install with its next `./ownwing up` or `update`, which
  hands it to OwnWing again and restarts it (`ext_send_changed`).
- **Never `git stash`, `git checkout` or `git reset` a shared working tree**: other agents keep
  uncommitted work there. Separate work goes in a worktree under `.claude/worktrees/`, and runs
  that worktree's own `tools/scripts/agent/*`.
- **New scripts:** `core.filemode` is off, so `chmod +x` isn't recorded: after `git add`, run
  `git update-index --chmod=+x <file>`. Stage files by name, never `git add -A`.
- **Data migrations:** an extension may migrate its database when it starts, and the sign-in's
  signing key must survive every deploy: back up first (`./ownwing backup`).

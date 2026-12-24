---
name: ownwing-extension-new
description: "Start a new OwnWing extension with the generator, `./ownwing ext new <id> [--name N] [--color #RRGGBB] [--ios]`, which writes extensions/<id> from Pomodoro (the example) with every name changed, its own agent material (AGENTS.md, .agents/ with its parity table, catalogs and a starter skill, linked by sync-agents.sh), a placeholder icon, and no UI code of its own (its screens are data the web, iPhone and Android apps draw natively; with --ios also a compiled iPhone module); then replace Pomodoro's timer and tasks with the app's own data, screens and icon, check it (`tools/scripts/agent/checks.sh <id>`, `./ownwing ext check`) and add it to a stack (`ext add`). Use when someone asks for a new extension, a new app or plug-in in the stack, an app for notes, recipes or chores, a third-party app that signs in with OwnWing, or scaffolding under extensions/."
---

# A new OwnWing extension

One command makes it; never copy Pomodoro by hand.

```sh
./ownwing ext new recipes --name "Recipes" --color "#13A898"
tools/scripts/agent/checks.sh <id> i18n              # its tests (every screen validated) and build, the catalogs
./ownwing ext preview <id>                     # its screens on the web, against its dev server
```

The id is 2–24 of `a-z 0-9 -` (a host name too); the name, colour (default: a free hue),
`--description` and `--order` (default: after every extension) are optional. It refuses a taken or
OwnWing id and leaves nothing behind when it fails. `./ownwing ext new --help` lists the options.

## What it makes

- `extensions/<id>/`: **Pomodoro under the new name**, running and tested, an *adaptive* extension: its screens are
  data (`src/screens.ts`, built with the SDK's builders and answered under `/api/ui/`, the manifest's `ui.entry`),
  drawn natively by the web, iPhone and Android apps; the web renderer is OwnWing's prebuilt one, served at its
  root (`@ownwing/sdk/ui/host`; `npm run web`, the Dockerfile's `web` stage), so it has **no web UI code and no
  iPhone package**. Also: sign-in with OwnWing, one role (`use`), events, per-person storage, its words in
  `t()` strings in English, the phone's sign-in (`POST /api/auth/phone`, a bearer session), a JSON API
  (`/api/state`, `/api/timer/…`, `/api/tasks`) the screens read, tabs, charts, an ambient idle screen, an accessory
  bar (`ui.accessory`), a live activity with alerts and controls (`ui.live`, `src/live.ts`), an MCP server,
  `GET /api/search` for OwnWing's Home search (manifest `search`), a notification when a round ends (manifest
  `notifications.kinds`, `src/notify.ts`, the `/api/notifications` relay; replace the kind with the app's own or
  remove all three), and its fixtures in `contract/` (`<id>.json`,
  `live.json`, `search.json`, `auth-phone.json`). Every identity is renamed: manifest, env prefix (`RECIPES_*`),
  i18n ids (`recipes.*`), cookie, compose service, Dockerfile paths, launcher colour and order, per-person folder.
  A fresh README and a placeholder logo (a page with a list, on its colour): `.agents/brand/mark.mjs` and the `icon.svg` made from it.
- Its docs and agent material, all inside its folder (ADR 0009; no core file is edited for them):
  - `extensions/<id>/AGENTS.md` (a Common changes table and See it, for the next agent; add rows
    as you learn where things live) and `CLAUDE.md` (`@AGENTS.md`);
  - `.agents/parity.md`: its web ↔ iPhone table (the columns of `tools/agent/parity.md`), first row
    filled; update it with every feature change;
  - `.agents/i18n.json`: its catalogs, paths relative to its folder (`src/locales` from `src`, and
    with `--ios` the module's Locales from its ios/Sources); `tools/scripts/i18n/i18n extract` finds it,
    and its name is kept as written from the manifest (extra kept terms: `.agents/glossary.tsv`);
  - `.agents/skills/<id>-dev/SKILL.md`: a starter skill (a trigger naming the extension, pointing
    at its guide). The router names no extension, so this is how an agent anywhere in the repo
    learns it exists; grow it with `references/` or sibling `<id>-<topic>` skills.
  - Then `tools/scripts/agent/sync-agents.sh` links the skill into `.claude/skills/` and lists the
    extension in `tools/agent/extensions.md` (both git-ignored; it also runs at every session start).
- With `--ios` (only for what blocks can't express; the compiled module then wins on the phone): `extensions/<id>/ios/` from `tools/templates/extension-ios` (`<Type>Core`: models decoding
  the contract and the API client, signed in through OwnWingCore's exchange; `<Type>Feature`:
  `<Type>Module: OwnWingModule` with a list screen, an add sheet, settings, its
  `AppMark`, `catalogBundle`, `devSession`; a Core test decoding the fixture), the manifest's
  `ios` entry, and `clients/ios/scripts/extensions.sh` run (`clients/ios/Extensions.yml`, the link
  `clients/ExtensionPackages/<id>`, `clients/ios/OwnWing/App/Extensions.swift`: per-checkout files, git-ignored,
  written again before every xcodegen).
- Nothing per extension to edit in checks or CI: `tools/scripts/agent/checks.sh <id>` and
  `.github/workflows/extensions.yml` find every `extensions/*/package.json`; more areas of its own
  go in an executable `.agents/checks.sh` (`--list` prints "area what", areas `<id>` or `<id>-<x>`).

## What you still decide

1. **The data.** What is left of Pomodoro is the timer's data, not its name: the `Pomodoro` service
   class and lowercase `pomodoro` in code (`src/pomodoro.ts`, `src/timer.ts`, `src/stats.ts`), a
   person's `pomodoro.json`, "pomodoros" as a count, `/api/state`, `/api/timer/…`, `/api/tasks`. Replace
   it with yours in `src/storage.ts` (keep the username check, write-then-rename and `normalize`), the
   service, the API routes in `src/app.ts` after the session middleware (keep §§ 1–3 and
   `/api/auth/phone`), `contract/` and its README; with `--ios`, the Swift models and screens. Change
   both sides in one commit (`ownwing-contracts`).
1b. **The screens**: replace Pomodoro's in `src/screens.ts` (and the live document in `src/live.ts`) with the
   app's own, from blocks and primitives (`ownwing-extension-screens` explains them, with examples;
   `packages/contracts/ui/examples/` has whole apps), and keep the test that validates every screen with no errors
   and no warnings. Drop what it doesn't need (the idle screen, the accessory, the live activity, with the
   manifest's `ui.accessory` and `ui.live`). No web code, no Swift: one document is the web, iPhone and Android screen.
2. **The roles**: `auth.roles` and presets in `ownwing-extension.json` (Pomodoro has one, `use`), `ROLE` and
   `hasScope(…)` in `src/app.ts`, the people's `scope` in `extensions/<id>/test/app.test.ts`.
3. **The icon**: draw its own with `ownwing-icons` (icon.svg, and the same in the module's
   `AppMark.Kind`); keep `launcher.color` its tile colour.
4. **The words**: write `t("<id_with_underscores>.<what>", "English")`, run
   `tools/scripts/i18n/i18n extract` (it reads `.agents/i18n.json`). English is enough: `extract` writes a catalog, and the
   manifest's `languages`, only for a language its words are 80 % translated into (`ownwing-i18n`).
5. **Its listing**, unasked, once its screens are real: `ownwing-app-listing` writes `store/listing.json`
   (the descriptions, what's new, the category, 4–8 captioned shots on the web, iPhone and Android) and makes the
   feature graphic and screenshots, light and dark, from its demo data (`extensions/<id>/scripts/demo-data.mjs`: give it data that
   fills every screen shown). It is part of finishing the app, and of finishing every later change to its screens,
   icon, manifest or demo data: `checks.sh <id>` fails (`<id>-listing`) while it is missing or stale. The generator
   copies no listing (Pomodoro's pictures are Pomodoro's).
6. **Its agent material as it grows**: Common changes rows in `AGENTS.md`, rows in
   `.agents/parity.md`, skills in `.agents/skills/<id>-<topic>/` (the folder must start with its
   id; `tools/scripts/agent/sync-agents.sh` refuses others), design notes and decisions in
   `.agents/design/` and `.agents/decisions/`. Never in the core's `tools/agent/`.

Keep every sign-in test in `extensions/<id>/test/app.test.ts` (redirect + PKCE, foreign state, missing role,
sign-out, revoke, prefs, forged and replayed events, cross-site posts, the phone exchange) and add
your data's. Sign-in in depth: `ownwing-extension-signin`. Screens in depth: `ownwing-extension-screens`. A compiled iPhone
module (step-up, dev routes, the simulator): `ownwing-extension-ios`. Tutorial: `docs/extensions.md`.

## Check it, run it

```sh
tools/scripts/agent/checks.sh <id> i18n [swift]        # npm ci + test + build, its listing; catalogs; Swift Core on Linux
./ownwing ext check extensions/<id>
docker compose --env-file .env.example -f extensions/<id>/compose.yaml config --quiet
```

Quick look without the stack: `npm run web && npm run build`, then `./ownwing ext preview <id>` (it prints
the two variables to start the server with: `PORT=3999 <ENV>_DATA=$(mktemp -d) <ENV>_USERS=$(mktemp -d)
<ENV>_WEB=web OWNWING_ID_ISSUER=… OWNWING_ID_PUBLIC_KEY=… node dist/server.js`) and open `http://127.0.0.1:8788/`: the
renderer signs in for you. Without the preview, the server's pages redirect to `/auth/login`, which answers 500 until
`OWNWING_ID_PUBLIC_KEY` is set (fail closed). In a stack (a
throwaway install on other ports, never a live one's: the three lines in `tools/agent/trees/stack.md`
§ Testing, `COMPOSE_PROJECT_NAME=ownwing-test … ./ownwing init … && ./ownwing up`), then
`./ownwing ext add extensions/<id> --yes` and its launcher tile (`docs/extensions.md` § 7).

Its own database (Postgres, SQLite in a service): give the manifest a `backup` block (the compose
service, a `dump` command printing it on stdout, a `restore` reading it on stdin, data folders to
`skip`) so `./ownwing backup` saves it consistently. Its per-person folder (`storage.perPerson`) is
an app folder in Files (kept at the top of each home, can't be renamed or trashed); set
`storage.managed: true` when the app names the files there itself (its database records them by
path), so Files shows it read-only. Both: `tools/agent/design/extensions.md` § The contract with OwnWing.

Per-person files and images (a photo per item, an attachment): keep them under the person's folder
next to the data, `/users/<username>/<App>/…` (`storage.ts` checks the username and writes through a
temporary file and a rename: do the same for bytes); take uploads as `multipart/form-data` with a
size cap and a type check by the file's first bytes (not its name); serve them only to their owner
through the app (`Content-Type` from that check, `X-Content-Type-Options: nosniff`, never from a
public folder). The phone uploads with `client.raw` and a multipart body and loads images through
the module's signed-in client, not a plain URL. Photos does all of this at scale (`apps/photos`
`fileops.rs`, `media.rs`): read it for patterns, don't copy its catalogue. A changed manifest or icon reaches the install with `./ownwing up`.
The generator itself is tested by the `ext-new` checks area (`tools/scripts/agent/test-ext-new.sh`).

## Don'ts

- Don't write web UI or Swift for what a screen document can say; don't fork the renderer for one extension.
- Don't copy-and-sed an extension: change the generator (`tools/scripts/ext-new.py`, Pomodoro,
  `tools/templates/extension-ios`) and its test instead, so every next extension gets the fix.
- No `ports:`, `container_name` or `networks:` in its compose file; it runs as
  `${OWNWING_UID}:${OWNWING_GID}`, `read_only`, `cap_drop: [ALL]`.
- No password, passcode or token scheme of its own: OwnWing is the only sign-in.
- Nothing outside `/users/<usr>/<perPerson>` in people's folders; no default naming a real machine.
- Core never names it, not even in a generated file: the iPhone's are per-checkout and git-ignored
  (`docs-paths.py` and `core-generic.py` fail on a core doc or file that does). A web change and its iPhone side land together (its `.agents/parity.md`);
  finish with `ownwing-workflow`.

---
name: ownwing
description: "OwnWing's front door. `/ownwing init` sets OwnWing up on this machine: it reads the machine, asks where the drives, domain and apps go, then builds and starts everything. `/ownwing <command>` runs an install (status, update, add an app, invite someone, the iPhone, fix, backup). For any change to OwnWing's code it routes to the right ownwing-* skill: load it first, before any other skill or file, whenever the work is in the OwnWing repo (the sign-in, Photos, Files, Pomodoro, an extension, the iPhone app, the stack, contracts, icons, deploys, checks or commits). Use when someone wants to install, set up, configure, start or run OwnWing, says init, or when starting any OwnWing change, bug fix, feature, new app or extension, API change, iPhone screen, deploy, or when unsure where something lives."
---

# OwnWing

Two kinds of job come here: **running** OwnWing (someone's own cloud on their machine) and
**changing** it (its code). Running it is a command below; changing it is § Route the job.

## Commands

`/ownwing <command>` in Claude Code, `$ownwing <command>` in Codex, or the same words in any agent.
Each one is for the person who runs the install: plain words, their decisions, their passwords.

| Command | What it does | Read |
|---|---|---|
| `init` | Set this machine up: read it, ask a few questions, build, start, hand over the account link. Run again to change a choice | [references/init.md](references/init.md) |
| *(none)*, `status` | What runs, where, what's left to do | [references/run.md](references/run.md) § Status |
| `add <app or extension>` | Photos, or an extension (an app from Community apps by name, a folder, a git address); `add <name> from Community apps`, `update`, `publish my app` | [references/run.md](references/run.md) § Add |
| `invite` | Someone in the home gets an account and their apps | [references/run.md](references/run.md) § Invite |
| `iphone` | Build and install the iPhone app (a Mac with Xcode) | [references/run.md](references/run.md) § iPhone |
| `fix` | Something is down, won't sign in, or warns about certificates | [references/run.md](references/run.md) § Fix |
| `update`, `backup`, `restore` | Back up, update and verify; put a backup back | `ownwing-deploy` |

An install's own facts (its folders, address, drive, choices) are in git-ignored `local/AGENTS.md`
once `init` has run: read it first for every command.

## Route the job

The task → skill → files table and the rules that hold everywhere are in `AGENTS.md` (always
loaded); this skill doesn't repeat them. Pick the skill there, load it, read only what it names.

### Chain skills for bigger jobs

Load them in this order; every job ends with `ownwing-workflow` (checks, `tools/agent/parity.md`, commit).

- **Work inside an existing extension**: its own skill or `extensions/<id>/AGENTS.md` first (it
  names its files, checks and parity table, `extensions/<id>/.agents/parity.md`), then the core
  skills it reaches (`ownwing-contracts`, `ownwing-extension-ios`, `ownwing-i18n`) →
  `ownwing-workflow`.
- **A new extension**: `ownwing-extension-new` → `ownwing-extension-screens` (its screens: the web, iPhone and
  Android apps draw them) → `ownwing-extension-signin` → `ownwing-icons` (its launcher icon) →
  `ownwing-app-listing` (its Community apps presentation, unasked) → `ownwing-workflow`; `ownwing-extension-ios` only for
  a compiled module (what blocks can't express).
- **Work inside an extension that changes what it shows** (screens, icon, demo data, a new version): end with
  `ownwing-app-listing` before `ownwing-workflow` (its check fails while the listing is stale).
- **An extension's screens** (a list, a form, a chart, a planner; src/screens.ts; `ui` in a manifest):
  `ownwing-extension-screens` → `ownwing-i18n` (its words) → `ownwing-workflow`. A new block or action for
  every extension is `tools/agent/trees/ui.md` (Common changes).
- **A field or endpoint the iPhone needs from a core app**: `ownwing-web` (the server, through the
  same service layer) → `ownwing-contracts` (fixture, Swift model, decoder test) → `ownwing-ios`
  (the screen) → `ownwing-workflow`.
- **A web-only feature in a core app**: `ownwing-web` → `ownwing-workflow` (a dated "iOS later"
  row in `tools/agent/parity.md`).
- **An iPhone screen on data the server already sends**: `ownwing-ios` → `ownwing-workflow`.
- **An Android screen on data the server already sends**: `ownwing-android` → `ownwing-workflow`
  (the same feature on the iPhone, or a dated "⏳ Android later" / "iOS later" cell in `tools/agent/parity.md`).
- **A change to sign-in or tokens**: `ownwing-id` → `ownwing-contracts` (fixtures, vectors) →
  `ownwing-workflow` (every verifier's checks).
- **A new user-visible string in any of these**: add `ownwing-i18n` before `ownwing-workflow` (English only).
- **"Add Italian", "in my language"** → `ownwing-i18n` § Someone asks for a language → `ownwing-workflow`.
- **A new or restyled screen**: `ownwing-design` (and `ownwing-icons` for a mark) alongside
  `ownwing-web` or `ownwing-ios`.
- **A new service in the stack**: `ownwing-stack` → `ownwing-workflow`; deploying it to a live
  install is `ownwing-deploy`, only when the task is about that install.

### Each app's depth

Read the tree, then only the files it lists.

| App | Tree | Its own guide |
|---|---|---|
| Photos | `tools/agent/trees/photos.md` | `apps/photos/AGENTS.md` |
| Files | `tools/agent/trees/files.md` | `apps/files/AGENTS.md` |
| Notes | `tools/agent/trees/notes.md` | `apps/notes/AGENTS.md` |
| An extension's own work | its `extensions/<id>/AGENTS.md` (Common changes first) | its own skills (`<id>-*`, linked into `.claude/skills/` at session start); `tools/agent/extensions.md` lists them |
| OwnWing's sign-in (`apps/auth`) | `tools/agent/trees/auth.md` | `packages/contracts/auth/README.md` |
| The iPhone app | `tools/agent/trees/ios.md` | `tools/agent/runbooks/iphone.md` |
| The Android app | `tools/agent/trees/android.md` | `docs/android.md` |
| The stack | `tools/agent/trees/stack.md` | `docs/configuration.md` |

Not sure where something lives: `tools/agent/MAP.md` (the system on one page). Code names (`photos`,
`files`, `id` for the sign-in) survive in env variables, containers, cookies and stored data: search for both.

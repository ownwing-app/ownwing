---
name: ownwing-web
description: "Changes OwnWing's core web apps and their servers: Photos, Files and Notes (each Rust + React). Use when a task touches apps/photos, apps/files or apps/notes: an API, page, component, scan, thumbnail, upload, share or drive rule, or says Photos, Files, Notes, drive, library, React, Vite, axum. Not for OwnWing ID (ownwing-id), iPhone screens (ownwing-ios) or extensions (each extension's own skills; a new one: ownwing-extension-new)."
---

# OwnWing's core web apps

Two apps, each its own server and host, each a client of OwnWing ID. Each is large: read its
tree, then only the files it names.

## Change something in an app

1. Read the app's tree and own guide (table below), then only the files they name; look up the
   feature's row in `tools/agent/parity.md`.
2. Change the service or handler first, then the web UI; write or extend the test beside it.
   The iPhone's endpoints call the same domain code (the handlers in `server/src/api.rs` over the
   same modules).
3. Run the app's checks: `tools/scripts/agent/checks.sh photos|files` (or the commands below).
4. Look at UI changes in a browser on the dev server, light and dark (the `playwright-cli` skill;
   phones: Playwright's iPhone device). The dev loop is in the app's reference.
5. A response changed → `ownwing-contracts` (fixture, Swift model, parity row); the iPhone screen →
   `ownwing-ios`.
6. Finish with `ownwing-workflow`. Deploying is separate (`ownwing-deploy`).

| App | Tree · guide | Read when working on it | Checks (in the app's folder) |
|---|---|---|---|
| Photos (`apps/photos`) | `tools/agent/trees/photos.md` · `apps/photos/AGENTS.md` | [references/photos.md](references/photos.md) | `scripts/dev.sh cargo test --release`; `cd web && npm run lint && npm run build` |
| Files (`apps/files`) | `tools/agent/trees/files.md` · `apps/files/AGENTS.md` | [references/files.md](references/files.md) | `scripts/dev.sh cargo test --release`; `cd web && npm run lint && npm run build` |
| Notes (`apps/notes`) | `tools/agent/trees/notes.md` · `apps/notes/AGENTS.md` | `packages/contracts/notes/README.md` | `tools/scripts/agent/cargo.sh apps/notes/server test`; `cd web && npm run lint && npm run build` |

[references/signin.md](references/signin.md): read when touching an app's sign-in callback,
session, logout or events with OwnWing ID.

## Rules

- **One service layer** for the web and the phone: validation, scopes and the audit trail stay
  identical; never a phone-only path around it.
- **Web first-class, parity kept**: never trim a web feature for the phone; a feature on one side
  ships on the other or gets a dated row in `tools/agent/parity.md`.
- **Sign-in is OwnWing ID only**: never an app-local password or token scheme; token changes are
  `ownwing-id`.
- **Names**: code folders and Swift types are new; env vars, crates, cookies, containers and
  databases keep `PHOTOS_*`, `FILES_*`, `photos_session`, `files_session`, `X-Files` (`tools/agent/design/ownwing.md` § Names). Search for both.
- **Design**: the calm console inside each app (grey shell, white cards, black for structure, one
  accent per app, green/red only for money and state, light or dark from OwnWing ID's `theme`):
  `tools/agent/memory/ownwing-design-language.md`, `apps/photos/DESIGN.md`; Files
  takes Photos' tokens with its iris accent (`apps/files/web/src/styles/tokens.css`). The frame
  (top bar, the sidebar that opens and closes, search, avatar menu, phone header and tab bar) and the
  settings page are the same in every app: `ownwing-design` › `references/app-shell.md`. Sign-in,
  waiting and error pages are OwnWing's (`ownwing-design`); marks `ownwing-icons`. Design skills:
  `impeccable` (each app keeps `.impeccable/`), `emil-design-eng` (third-party: installed per person, if at all).

## Don'ts

- Don't point a dev or test server at a person's real folder, library or database.
- Don't reach OwnWing ID's address from browser code: the apps go through their own
  `/auth/account`, `/auth/apps` and `/auth/logout` (Photos, Files).
- Don't add a `container_name`, a host, an IP or a personal name to code or compose files;
  fixtures use invented people and data.

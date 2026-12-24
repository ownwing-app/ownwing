# OwnWing: the product

Status: accepted (owner, 2026-12-01). This repo becomes **OwnWing**, your agentic private cloud (MIT, decision 0013) that
anyone can run on their own laptop, server or NAS. An install's own machines (its server, the Mac that builds the iPhone app,
proxy, addresses) live in a private repo checked out into the git-ignored `local/` folder.
Every name, the product's and each app's, is the one in § Names; `names.md` maps the old ones.

> **OwnWing is your agentic private cloud.** Photos, Files, Notes, Calendar, Reminders and
> Contacts on your own NAS or server, one sign-in (OwnWing), an MCP gateway so your coding
> agents can work in it, and extensions your agent builds as you need them (their screens are
> adaptive UI, drawn natively on the web, iPhone and Android). Replace recurring cloud
> subscriptions with software you run yourself. Your apps and data stay on hardware you control,
> and you decide who gets access.
>
> **Your agentic private cloud.**

Every introduction (the website, the README, a film) says both halves, private and agentic, and then that it grows (owner,
2026-12-24): **you stop looking and ask** (find a note, move a meeting, write a list), **on your own server, open source**, and
**a missing app is described to your coding agent**, which builds it. Never claim that nothing leaves the server: what an agent
reads goes to the model it runs on, which the person chooses, a model at home included.

## Names

| Thing | Name | Notes |
|---|---|---|
| The suite, repo README, installer, setup screens | **OwnWing** | lower-case in identifiers: `ownwing` |
| The one sign-in | **OwnWing** ("your OwnWing account"; no "ID", decision 0016) | the "OwnWing token", `X-OwnWing-Step-Up`, `/api/auth/phone`, the `ownwing-id` binary, `OWNWING_ID_*` variables, at `ownwing.<domain>` |
| The apps | **Photos**, **Files**, **Notes**, **Calendar**, **Reminders**, **Contacts**, the **MCP gateway**; anything else is an extension (`design/extensions.md`) | one plain name per app, owner's decision 2026-12-01. In the UI: "Photos", or "OwnWing Photos" where it stands alone. Folders, modules, client ids, token audiences, cookies, variables and databases all use the same name (`photos`, `files`) |
| The iPhone app | **OwnWing** | display name, Xcode target and scheme; the bundle id is `<prefix>.ownwing`, the prefix from configuration (below) |
| The Android app | **OwnWing** | `clients/android/` (`tools/agent/trees/android.md`) |
| UI copy about the machine | **OwnWing** (the suite) or "your server" (the machine) | the owner's machine is not the product |

Every older name was replaced everywhere on 2026-12-02: `names.md` is the table.

## What someone else does

```
git clone <repo> ownwing && cd ownwing
./ownwing init        # asks: domain (default ownwing.localhost), where data and people's files live;
                        # writes .env, generates every secret and the OwnWing signing key
./ownwing up          # docker compose up: Caddy + OwnWing + Files, Photos (+ extensions)
                        # prints https://ownwing.<domain>/setup?code=… (the one-time owner setup link)
./ownwing status | logs <app> | update | backup | restore <dir> | down | ca (export the local CA)
```

On a laptop the default domain `ownwing.localhost` needs no DNS: browsers send every
`*.localhost` name to 127.0.0.1. On a LAN or with a public domain they set `OWNWING_DOMAIN` and
point `*.<domain>` at the machine.

## One stack

- **`compose.yaml` at the repo root** includes every service, built from `apps/*`. Profiles turn
  parts on: `core` (caddy, id, files), `photos` (photos, photos-ml; GPU optional via
  `compose.gpu.yaml`).
  `COMPOSE_PROFILES` in `.env` picks; the default is both. Extensions (`design/extensions.md`)
  join through `include:` in the generated `compose.extensions.yaml`. Built 2026-12-01:
  `trees/stack.md`.
- **Caddy** (bundled) is the only published port (80/443). `tls internal` by default (a local CA;
  `./ownwing ca` exports its root for phones and laptops); with `OWNWING_ACME_EMAIL` and a
  public domain, Let's Encrypt. People who already run a proxy (Nginx Proxy Manager, Traefik) set
  `OWNWING_PROXY_NETWORK`: Caddy stays off and the apps join their proxy's network
  (`compose.proxy.yaml`, 2026-12-01).
- **Hosts** under `OWNWING_DOMAIN`: `ownwing.` (the sign-in; its variable is `OWNWING_HOST_ID`, decision 0016), `photos.`, `files.`, and one per extension (its manifest's `host`). Each can be overridden (`OWNWING_HOST_ID=…`) so an
  install can use other names (e.g. `auth.` for the sign-in).
- **Services reach each other by service name** on the stack's one network (`id:3000`); nothing
  depends on a host IP, and no
  service has a fixed `container_name`, so several installs can share a machine.
- **Data**: `OWNWING_DATA` (apps' own state: databases, catalogues, keys; default `./data`) and
  `OWNWING_USERS` (each person's files: `<users>/<username>/`, with `Photos/` and an app folder per
  extension that keeps documents (its manifest's `storage.perPerson`); default `./users`). `OWNWING_TZ` for every container.

## Trust inside the stack

Every service, and every extension, shares one network (§ One stack): being on it proves nothing.
Two rules, both in one crate the core servers share (`packages/crates/stack`, 2026-12-05):

- **The client's address is the proxy's word only.** Caddy (`Caddyfile` `(upstream)`, also in
  front of the outpost's check) or the install's own proxy sets `X-Real-IP`; anyone else could set
  it too, and it feeds per-address brakes, lockouts and Files' home-only links. So a server believes
  it only when the TCP peer is the proxy: the host `OWNWING_PROXY_HOST` names (compose.yaml passes
  `caddy` to OwnWing, Files, Photos, Calendar and Contacts; `compose.proxy.yaml` passes `.env`'s, the install's own
  proxy's container name or address), resolved in DNS and asked again every 30 s (a restarted
  container gets a new address; a peer that sends `X-Real-IP` and isn't known asks again after 2 s),
  never waiting more than a second; no answer: nobody is the proxy. From anyone else the
  connection's own address counts. `stack::proxy::layer`, in front of every route, rewrites
  `X-Real-IP` to that address (handlers read a header they can trust) and marks the request
  `forwarded` when it came through the proxy or carries a forwarding header (OwnWing's `/mcp`
  and `/internal/mcp/*`, bearer-checked, also refuse those). Behind your own proxy with
  `OWNWING_PROXY_HOST` empty every client has the proxy's address: `./ownwing up` and `doctor` say so.
- **Internal routes need their service's key.** OwnWing's app-password check (Files, Calendar and
  Contacts call it), Photos' people and faces (Contacts) and Contacts' birthdays (Calendar) answer
  only a caller that sends `X-OwnWing-Internal-Key` with the key of the service it calls (compared in
  constant time; else 403). One key per service that answers internal routes,
  `<OWNWING_DATA>/secrets/service/{id,photos,contacts}` (32 random bytes in hex; `init` makes
  them and `up` makes a missing one, `backup` copies them; the folder is 700, the files 644 so a
  service an install runs as another user, by its `compose.override.yaml`, still reads the one file
  mounted into it), mounted read-only at
  `/run/service/<service>` into that service and its callers only: Calendar holds `id` and
  `contacts`, never `photos`; no extension holds any (`./ownwing ext add` shows an extension that
  takes a stack service's name on the network, which would let it hear a key). Why not OwnWing's
  signed service tokens (`X-OwnWing-Service`, its calls to the apps)? Only OwnWing can mint them,
  and these callers are the apps themselves (to one another, and to OwnWing): a caller would
  need a credential of its own to ask for one, which is what the key is. Why per service and not one
  key: a service that parses what strangers send (Calendar's subscriptions, Files' documents) holds
  only the keys of the routes it needs.

Routes that already carry their own credential stay as they are: OwnWing's events and service
calls to the apps (its signed tokens), the MCP gateway's registry and audit (the agent's token),
Photos' gateway to its libraries (a per-start secret).

## The configuration contract

Every app reads only environment variables (or `*_FILE` secrets) for anything about the machine.
The stack sets them from `.env` (the only way the apps run). **No code default may name one install's machine**: no private domain or
LAN address, no NAS volume path, username, time zone or business name, no one NAS model's bay
layout and no proxy's container name. Defaults are generic (`localhost`, `./data`) or the value is
required and the app says so at start.

| Variable (set by the stack) | Used by |
|---|---|
| `OWNWING_ID_ISSUER`, `OWNWING_ID_URL` = `https://<id host>`; `OWNWING_ID_TOKEN_URL` = `http://id:3000/oauth/token`; `OWNWING_ID_PUBLIC_KEY` (from `init`) | every app |
| `PHOTOS_PUBLIC_URL`, `FILES_PUBLIC_URL`, an extension's `<ID>_PUBLIC_URL` | each app |
| OwnWing's applications (redirect URIs, events addresses) | seeded at first start from the hosts in `.env` |
| `*_USERS_ROOT=/users`, `*_USERS_LABEL` (what the UI shows for the path) | Photos, Files, an extension that keeps per-person files |
| `TZ` | all |
| An extension's own settings (what it reads, its addresses) | the manifest's `settings` (its `<ID>_*` variables, or a mounted config file); anything that names a machine is off unless configured |

## One product on every system

The product's criteria, for every feature (owner, 2026-12-06):

- **Three clients: the web, the iPhone and Android** (decision 0021). A laptop (Mac, Windows,
  Linux) uses the web apps; its only native tie is Files mounted over WebDAV with the system's own
  tools (Finder, a Windows network drive, GNOME Files or davfs2: `docs/computers.md`), and its
  calendar and contacts apps over CalDAV and CardDAV (`docs/sync-clients.md`).
- **The same everywhere.** The web, the iPhone and Android have the same interfaces, design, words,
  logic and principles, unless the owner says otherwise. Each draws them in its own controls (the web's grouped list, SwiftUI, Material 3
  Expressive); none adds, drops or reorders a part on its own.
- **One logic, once.** What every system needs is answered once, by the server, and the clients
  draw it: Home's search and Today come from OwnWing for all three (`packages/contracts/workspace/README.md`),
  not from a fan-out each client writes again.
- **Checked on each.** Building a feature means looking at it on every system (screenshots on the
  web, the iPhone and Android) and keeping `tools/agent/parity.md` true: a gap is a dated cell,
  never an omission.
- **Home is one screen** on all of them: `.claude/skills/ownwing-design/references/home.md`.

## The iPhone app

- Display name OwnWing; `clients/ios/project.yml` reads the bundle id prefix and team from
  `clients/ios/Config.xcconfig` (git-ignored; `Config.example.xcconfig` committed), so anyone builds with
  their own Apple account. An install keeps its own in `local/ios/` (`mac.sh` sends it to the Mac).
- First launch asks for the address of their OwnWing (`ownwing.example.com`), then discovers the apps
  from it (OwnWing lists each application's public URL); no host defaults in code.

## An install's own notes: `local/`

`local/` is git-ignored here. An install that agents work on keeps a private git repo checked out
there, with everything true only of its machines:

- `.env` for the stack and `compose.override.yaml` (e.g. no Caddy behind an existing proxy and
  its network; a GPU device for photos-ml; an extension's host mounts and sidecars).
- `AGENTS.md` for that machine: its server, its Mac (addresses, keys), its proxy (hosts, the
  outpost), certificates, DNS, remote access, backups and rollback habits, the deploy routine;
  `status.md` for what's deployed where.
- `memory/`, `runbooks/`, `trees/`: facts and steps about that setup, not the product.
- `local/scripts/mac-hosts` (the Mac addresses `tools/scripts/agent/mac.sh` reads), `clients/ios/Config.xcconfig`
  (the bundle-id prefix and team `mac.sh` sends), `env/<app>.env` (an app's dev scripts' settings:
  `apps/photos/scripts/env.sh`, `apps/files/scripts/env.sh`).

The main repo's `AGENTS.md` and `tools/agent/MAP.md` say: an install's own notes live in `local/`
(git-ignored), see `local/AGENTS.md` if present.

## Public readiness

- Done 2026-12-01: `LICENSE` (AGPL-3.0 then; MIT since 2026-12-04, decision 0013; "Copyright (C) 2026 OwnWing contributors" in the README),
  `README.md` (the story and the quick start), `docs/` (install on a laptop, a server, a NAS;
  configuration; backups; the iPhone app; troubleshooting; extensions), `SECURITY.md`,
  `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`; `tools/agent/` describes the product, not one install.
- Fixtures, seeds, screenshots and tests carry no personal data (names, amounts, the business).
  `packages/contracts/auth/vectors.json` too (regenerated by `apps/auth/server/src/bin/vectors.rs`): its
  test tokens carry Alex and Sara and the issuer `https://ownwing.example.com`, signed with a fixed test
  key; every SDK, the server and CI check it byte for byte.
- The git history holds one install's personal setup, so the public repository starts from a
  **fresh history** (owner, 2026-12-03; `tools/agent/design/workspace.md` § 12): one clean commit, the
  full history kept private.

### Before the repository goes public (the launch checklist)

- [x] The release pipeline: `.github/workflows/release.yml`, its secrets in `docs/releasing.md`,
  the platforms' conventions in `tools/agent/runbooks/release.md` (2026-12-03).
- [x] The fresh-history script: `tools/scripts/release/fresh-history.sh` (scans: paths that never go
  public, gitleaks, emails, tailnet addresses, the owner's own patterns) (2026-12-03).
- [x] F-Droid's store text in `clients/android/app/fastlane/metadata/android/` and the entry's draft,
  `docs/launch/f-droid/app.ownwing.yml` (2026-12-03).
- [x] Made-up demo data an install can load: `./ownwing demo` (2026-12-03).
- [x] The owner writes `local/release/personal-patterns.txt` (their names, emails, domains, hosts,
  addresses), runs the script from a clone of its own, reads the result over once.
- [ ] Every app and doc of the launch merged, every check green, the open bugs in `tools/agent/status.md`
  fixed; the family run-through (§ 12 of the workspace design).
- [x] The GitHub secrets and variables of `docs/releasing.md` set (Android's; Apple's after the launch); a dry run of the release
  (Actions › Release, publish off) green on every platform.
- [x] The repo renamed to `ownwing` (or the new public one created), its address in
  `docs/site/src/lib/site.ts`, `docs/site/src/lib/remark-doc-links.mjs`, `clients/installer/package.json` and
  `docs/launch/f-droid/app.ownwing.yml`; the fresh history pushed there by the owner.
- [x] The first tag, `v0.1.1` (2026-12-04). From `v0.2.1` (2026-12-08) each release is a new commit
  and tag on top of the public history, never moved (`tools/agent/runbooks/release.md`).
- [ ] The F-Droid merge request, on a fixed tag (`v0.3.0` or later); the Product Hunt launch, Monday
  2026-12-07.

## Order of work

1. Each app: configuration contract (no machine defaults), OwnWing naming in its UI and docs,
   personal data out of fixtures (one worktree per app; this doc is the shared contract).
2. The stack: `compose.yaml`, Caddy, profiles, `./ownwing` CLI, application seeding in OwnWing.
3. Public docs, `LICENSE`, README.
4. An install's `local/` repo filled, the main repo's agent folder made generic (done 2026-12-01).
5. Existing installs moved onto the stack (done 2026-12-02); the per-app installs' scripts,
   compose files and docs removed.

# Community apps

Status: accepted (owner, 2026-12-04; decision 0015). First version for the public launch. Its first name, Store,
went on 2026-12-07, when the owner renamed it Community apps (`tools/agent/design/names.md`): every home is missing some
small app, anyone's coding agent builds it, and every other home adds it.

**What keeps the old word, and why.** Three things outside this repository, or already on installs, still say
`store`: the index's address `https://store.ownwing.app/index.json` and its repository `ownwing-app/ownwing-store`
(DNS, GitHub Pages and that repository's CI; every install's CLI reads the address), the listing's folder in each
extension, `store/` (`store/listing.json` and its pictures, read at each pinned commit by that repository's CI and
by the release's Pomodoro listing), and `.ownwing-store.json`, the record `ext add` leaves in an installed app (on
installs today; `ext update` and `ext list` find their apps by it). Moving the address and the repository is one
step outside this repository; the folder and the record then move with it, together.

People build their own apps for OwnWing (extensions, `docs/extensions.md`), mostly with their coding
agent. Community apps lets them share those apps, and lets anyone find one and add it to their own
OwnWing in one command, the way DuckDB's community extensions and Obsidian's community plugins work:
a public list of open-source apps, reviewed by a bot and a person, installed from a pinned commit.

## Principles

- **Your server, your data.** A community app runs on your server like any extension: its data stays in
  `<data>/extensions/<id>/`, it signs in with your OwnWing account, and Community apps never sees who installs
  what. The catalog is a static file; installing is a `git clone` of a public repository.
- **Open source, editable.** Every listed app is public source under an OSI licence. Installing puts
  its source in `extensions/<id>/` where you (or your agent) can change it; `ext update` keeps your
  edits safe (it refuses to overwrite a changed checkout unless you say so).
- **Seamless.** `./ownwing ext add <store id>` resolves the id, shows what the app asks of the
  machine and of OwnWing (mounts, Docker socket, ports; scopes, roles), and adds it; its screens
  appear on the web, iPhone and Android with no app update, because they are data.
- **Pinned and reviewed.** A listing names a repository and an exact commit. A pull request to the
  Community apps repository adds or bumps it; CI checks it; a maintainer merges it.

## Pieces

### 1. The Community apps repository: `github.com/ownwing-app/ownwing-store` (public, MIT)

```
apps/<id>/app.yml        one listing per app
schema/app.schema.json   what app.yml may say
scripts/                 validate.py, build-index.py
.github/workflows/       check (on pull requests), publish (on main: index.json to GitHub Pages)
CONTRIBUTING.md          how to list your app (or: ./ownwing ext publish)
```

`app.yml`:

```yaml
id: recipes                 # = the extension's manifest id, lowercase, unique in Community apps
name: Recipes
summary: Family recipes with shopping lists        # ≤ 80 characters
description: |              # Markdown, a few lines
  ...
repo: https://github.com/<owner>/<repo>
ref: 3f2c1e…                # a full 40-character commit sha
path: .                     # the extension's folder in that repo, when it isn't the root
author: { name: …, github: … }
license: MIT                # SPDX; OSI-approved only
categories: [home, food]    # from the schema's list
needs: [docker-socket]      # only when its compose file asks for more than the ordinary
```

Everything else (the icon, colour, scopes, roles, what the compose file asks for, which platforms
draw its screens) is read from the extension's own manifest at that commit, never typed twice; its
presentation (the pictures and what's new) from its own `store/` folder at that commit (§ The listing).
`./ownwing ext publish` writes `app.yml`, copying `summary`, `description` and `categories` from that folder.

### The listing: `store/` in the extension (added 2026-12-06)

An app's presentation, the way Google Play and the App Store show apps, travels with its code, so Community apps
shows exactly what it reviewed at the pinned commit:

```
<extension>/store/listing.json
<extension>/store/feature-light.webp, feature-dark.webp      the feature graphic, 1024 × 500
<extension>/store/shot-<n>-light.webp, shot-<n>-dark.webp    n = 1…8: phone 1080 × 1920, web 1920 × 1200
```

`listing.json`:

| Field | What | Limits |
|---|---|---|
| `summary` | one line: what it is for (copied into `app.yml`) | 80 characters |
| `description` | Markdown, the long description (copied into `app.yml`) | 2000 |
| `whatsNew` | Markdown: what this version brings | 500 |
| `version` | the manifest version `whatsNew` is for; another version is an incomplete listing | = the manifest's |
| `categories` | copied into `app.yml` | 1–3 of the schema's list |
| `feature.headline` | the feature graphic's line | 48 |
| `screenshots[]` | `platform` (`web`, `iphone`, `android`), `screen` (an address the app answers, `/api/ui/home?tab=stats`), `headline` (40), `caption` (90, optional) | 4–8; an adaptive app shows all three platforms |
| `sources` | the files its screens and demo data come from (default `src`, without locales and tests) | |
| `record` | `start` and `demo`, shell commands, when the defaults (`node dist/server.js`, `extensions/<id>/scripts/demo-data.mjs`) don't fit | |
| `generated` | written by the composer: the pictures and `digest`, a hash of the manifest, the icon, the listing's other fields and its `sources` | |

The pictures are made from the app's real screens with no server: its answers on its demo data are recorded once
(the web preview's `--record`) and replayed to the web renderer (`--replay`), the iPhone simulator (the `listing/<n>`
route) and Android (Paparazzi), then composed in HTML and CSS (`tools/scripts/app-listing/`, the
`ownwing-app-listing` skill). A listing is **stale** when the digest no longer matches: `checks.sh <id>` fails
(`<id>-listing`), `ext check` warns, `ext publish` refuses. The Community apps CI may check the same with
`tools/scripts/app-listing/listing.py` at the pinned commit.

**CI on a pull request** (`check`): schema-validate `app.yml`; clone `repo` at `ref`; validate its
`ownwing-extension.json` against OwnWing's schema; run OwnWing's `./ownwing ext check` on it; build
its images; fail on a published port, a privileged container, or the Docker socket unless the
listing says `needs: [docker-socket]` (shown in red in the catalog); require a LICENSE matching
`license`; post a summary comment (what it asks for). **On main** (`publish`): `build-index.py`
writes `index.json` (every listing plus what was read from each manifest: icon as a data URL,
colour, scopes, roles, the machine requests, version, updated date) and publishes it with GitHub
Pages at `https://store.ownwing.app/index.json`.

The first listing is **Pomodoro** (`extensions/pomodoro` in the OwnWing repository), the example extension.

### 2. The CLI (`./ownwing ext …`, in this repository)

| Command | What it does |
|---|---|
| `ext search [words]` | lists community apps (name, summary, author), from the index (`OWNWING_COMMUNITY_APPS_URL`, default the URL above; cached for an hour in `<data>/community-apps/`) |
| `ext info <id>` | the listing, what it asks for, its licence and repository |
| `ext add <id>` | an id with no `/` that isn't a folder here resolves through Community apps: clone `repo` at `ref` into `extensions/<id>` (with `path`), record the source in `extensions/<id>/.ownwing-store.json`, then the usual `ext add` (it shows the machine requests and asks) |
| `ext update [<id>]` | for community apps: if Community apps has a newer `ref`, show the change (commits, new requests) and move to it; refuses when the checkout has local changes unless `--force`; a git URL install updates to the branch head |
| `ext publish [<dir>]` | for authors: checks the extension, then opens a pull request to the Community apps repository with its `app.yml` (with `gh`; prints the steps without it) |

The `ownwing` skill gains "add an app from Community apps" and "publish my app" in plain words.

### 3. The website: ownwing.app/apps

A **Community apps** section on the home page (every home is missing some small app; an agent builds it as an
extension; every other home adds it with `./ownwing ext add <id>`; three featured apps, "Publish yours" and the
Discord channel where people show what their agents built), and the
catalog: `/apps/` (search box, categories, cards with the feature graphic, icon, name, summary, author) and one page
per app (`/apps/<id>/`: the feature graphic, a sideways gallery of the captioned screenshots, light or dark with
the page, description, what's new, what it asks for, licence, source link, the
install command `./ownwing ext add <id>` with a copy button, "or ask your agent: add <name> from
Community apps"). Built from `index.json` at build time (a snapshot in the site's data folder,
refreshed by a script and on each deploy), so the page stays static and needs no API.

### 4. Later

- Browsing and installing from inside OwnWing (the launcher's "Get apps" page on the web, iPhone and
  Android, the install done by a small opt-in host helper, since containers run on the host): it shows the same
  listing (§ The listing), the feature graphic and the gallery in the system's own controls.
- Signed listings, download counts that don't track people (none in the first version), ratings.

## Rules

- The core never depends on a community app; the Community apps repository and index name OwnWing, not the other
  way round (the CLI reads a URL).
- A community app is an extension like any other: everything in `docs/extensions.md` holds.
- Review is a person's: CI informs, a maintainer merges.

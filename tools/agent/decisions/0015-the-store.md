# 0015 · The OwnWing Store: community apps from a public, reviewed list

Date: 2026-12-04 · Status: accepted (owner's decision, 2026-12-04); renamed 2026-12-07 · Design: `tools/agent/design/community-apps.md`

People build their own OwnWing apps (extensions) with their coding agent. The owner wants them shared
and installed as easily as DuckDB's community extensions or Obsidian's community plugins.

## Decision

- A public **Store repository** (`ownwing-app/ownwing-store`) holds one `app.yml` per app: its
  repository and an exact commit. Pull requests add or bump listings; CI checks them (schema, the
  extension's manifest, `ext check`, an image build, what it asks of the machine); a maintainer merges.
  On main, CI publishes `index.json`.
- The CLI resolves Store ids: `ext search`, `ext info`, `ext add <id>`, `ext update`, `ext publish`.
- ownwing.app gets a Store section and a static catalog (`/apps/`, `/apps/<id>/`) built from the index.
- Listed apps are open source (OSI licences); installed source sits in `extensions/<id>/`, editable.
- No tracking: the catalog is a static file and installing is a clone of a public repository.

## Consequences

- The Store is the place the community's apps live; the core stays free of them (rule: core never
  depends on an extension).
- Installing from inside the apps (web, iPhone, Android) needs a host helper and comes later.

## Renamed: Community apps (2026-12-07)

On launch day the owner renamed the Store **Community apps** and put the idea up front: every home is missing
some small app, anyone's coding agent builds it, and every other home adds it with one command. The name goes
everywhere people read it (the CLI, the docs, the skills, ownwing.app) and from this repository's code
(`OWNWING_COMMUNITY_APPS_URL`, `<data>/community-apps/`, `tools/scripts/app-listing/`, the
`ownwing-app-listing` skill; `tools/agent/design/names.md`). What still says `store` lives outside this
repository or on installs: `store.ownwing.app` and `ownwing-app/ownwing-store`, each extension's `store/`
listing folder (that repository's CI reads it at each pinned commit), and the `.ownwing-store.json` record
in an installed app; they move together, in one step outside this repository (the design's note).

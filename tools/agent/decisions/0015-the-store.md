# 0015 · The OwnWing Store: community apps from a public, reviewed list

Date: 2026-12-04 · Status: accepted (owner's decision, 2026-12-04) · Design: `tools/agent/design/store.md`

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

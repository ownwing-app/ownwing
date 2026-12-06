# 0014 · Six folders at the top

Date: 2026-12-04 · Status: accepted (owner's decision, 2026-12-04) · Supersedes: the flat layout of
`tools/agent/decisions/0001-monorepo.md` (a folder per concern at the top)

The repository had grown to eighteen visible folders at its top (`android`, `apps`, `brand`,
`contracts`, `crates`, `desktop`, `docs`, `extensions`, `fastlane`, `i18n`, `installer`, `ios`,
`launch`, `scripts`, `sdk`, `templates`, `website`, `agent`). Someone opening the repository on
GitHub, a person or an agent, had to read all of them to learn which ones matter. It ships publicly,
so the first page has to say what OwnWing is.

## Decision

Six folders, nested by role; the stack's own files and the repository's front matter stay at the root.

| Folder | Holds | Was |
|---|---|---|
| `apps/` | the web apps and their servers | `apps/` |
| `extensions/` | apps that plug in (Links, the manifest schema, an install's own) | `extensions/` |
| `clients/` | what runs on people's devices: `ios/`, `android/` (its F-Droid text in `app/fastlane/`), `desktop/`, `installer/` | `ios/`, `android/`, `desktop/`, `installer/`, `fastlane/` |
| `packages/` | what apps, extensions and clients share: `contracts/`, `sdk/`, `crates/` | `contracts/`, `sdk/`, `crates/` |
| `docs/` | what people read: the user docs (`*.md`), `site/` (ownwing.app), `brand/`, `launch/` | `docs/`, `website/`, `brand/`, `launch/` |
| `tools/` | what builds and runs the repository: `scripts/`, `i18n/`, `templates/`, `agent/` | `scripts/`, `i18n/`, `templates/`, `agent/` |

Root files: `README.md`, `LICENSE`, `AGENTS.md`, `CLAUDE.md`, `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`,
`SECURITY.md`, `compose*.yaml`, `Caddyfile`, `ownwing`, `.env.example`; hidden folders (`.agents`,
`.claude`, `.github`, `.githooks`) stay where tools look for them.

## Consequences

- Every path in code, docs, skills, workflows and scripts moved in one change (`git mv`, history follows:
  `git log --follow`). Nothing keeps the old paths (the no-legacy rule).
- F-Droid reads `fastlane/metadata/android/<locale>` at the repository root or directly in the build's
  `subdir` (fdroidserver `update.py`), so the store text is in `clients/android/app/fastlane/`, beside
  the module the entry builds (`subdir: clients/android/app`), not at `clients/android/`.
- The iPhone app's extension packages are linked at `clients/ExtensionPackages/<id>`, not inside
  `clients/ios/`: SwiftPM resolves a link's `../` lexically, so the link must sit as deep as
  `extensions/<id>/ios` (three folders) for `../../../clients/ios/Packages/OwnWingCore` to resolve
  from both.
- Docker builds see the same tree under `/src` (`packages/crates`, `packages/sdk` are build contexts of
  the same names), so a Cargo `path = "../../../packages/…"` holds on the host and in the image.
- An install's clones (the NAS, the Mac) just pull. Cloudflare Pages' root directory is `docs/site`.
- A path that is two levels deep is the price; the trees (`tools/agent/trees/repo.md`) and
  `AGENTS.md` give the short tour.

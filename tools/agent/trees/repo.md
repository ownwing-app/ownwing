# Tree: the repo, tooling and CI

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A check area | `tools/scripts/agent/checks.sh` (`ALL` and the `case`), `tools/agent/runbooks/checks.md`, the checks table in the root `AGENTS.md`, a workflow in `.github/workflows/` (path-filtered) | local checks are the gate; Actions lags |
| An agent helper script | `tools/scripts/agent/<name>.sh` (source `lib.sh` for `$REPO`, `$CACHE`), executable bit set (`git update-index --chmod=+x`: `core.filemode` is off here) | name no machine; an install's values live in `local/` |
| A path a doc names | the doc, then `python3 tools/scripts/agent/docs-paths.py` (every backticked path must exist) | write paths from the repo root, or the tree's app folder |
| A configuration variable | `.env.example` + `docs/configuration.md` (`tools/scripts/agent/config-docs.py`) | `tools/agent/trees/stack.md` |
| A skill | `.claude/skills/ownwing-*/SKILL.md`, routed from `ownwing` | `docs-paths.py` checks its frontmatter and paths; `.agents/skills` (a committed link to `.claude/skills`) gives Codex, Gemini CLI and the others the same skills |
| The website (ownwing.app) | `docs/site/README.md` § Where things come from: `src/pages/index.astro` (the landing page), `src/lib/site.ts` (the docs' order, the repo address), `docs/*.md` for the docs themselves | a new doc gets a row in `DOC_GROUPS`; the site never names an extension but Pomodoro |
| The setup an agent runs | `.claude/skills/ownwing/references/init.md` (`/ownwing init`), `run.md` (the everyday commands), `clients/installer/bin/ownwing.mjs` (`npx ownwing install`: clone, skills, start the agent), `docs/coding-agents.md` | a new `./ownwing init` flag goes in `init.md`'s command; the installer has no dependencies (Node ≥ 18 only) |
| A release step, a feed, a platform's build | `tools/agent/runbooks/release.md` (the conventions each platform's folder follows), `.github/workflows/release.yml`, `tools/scripts/release/` (`apple.sh`, `feeds.py`), `docs/releasing.md` (secrets) | a platform without its folder or secrets is skipped by `prepare`, never failed |
| Demo data | `tools/scripts/demo/demo.py` (`./ownwing demo`); an app's own loader in `apps/<app>/demo/load` | made-up content only; the guard refuses real data without `--force` |
| A translation | `tools/scripts/i18n/i18n` (`extract`, `todo`, `apply`, `build`, `check`); `tools/i18n/` (locales, glossary, memory) | skill `ownwing-i18n` |

## Layout

Six folders at the top, nested by role (decision 0014): `apps/` and `extensions/` (what runs),
`clients/` (what ships to devices), `packages/` (what is shared), `docs/` (what people read) and
`tools/` (what builds the repo). The stack's own files stay at the root.

```
apps/        auth photos files notes calendar contacts mcp
extensions/  pomodoro (the example) schema  (+ an install's own, git-ignored)
clients/     ios android (app/fastlane/: F-Droid's store text)  desktop installer
packages/    contracts crates sdk
docs/        *.md (user docs)  site/ (ownwing.app)  brand/  launch/
tools/       scripts/ (agent ci release demo i18n ext-new.py)  i18n/  templates/  agent/
```

| Path | What | Owner doc |
|---|---|---|
| `extensions/<id>/` | An extension (`tools/agent/design/extensions.md`): manifest, its app, `contract/`, optional `ios/` package, its own `AGENTS.md` and `.agents/` | its `AGENTS.md`; `tools/agent/extensions.md` lists them |
| `apps/photos/` | Photo library: `server/` Rust, `web/` React, `ml/` Python/OpenVINO | `trees/photos.md` |
| `apps/files/` | Files, the drive: `server/` Rust, `web/` React + Vite | `trees/files.md` |
| `apps/auth/` | OwnWing, the one sign-in: `server/` Rust, `web/` React + Vite | `trees/auth.md` |
| `apps/calendar/` | Calendar and Reminders: `server/` Rust, `web/` React + Vite (both apps) | `trees/calendar.md` |
| `apps/contacts/` | Contacts: `server/` Rust, `web/` React + Vite | `trees/contacts.md` |
| `packages/crates/` | Rust libraries several apps share: `packages/crates/dav` (CalDAV, CardDAV), `packages/crates/stack` (the stack's trust: `X-Real-IP` from the proxy only, the keys to `/internal/` routes; built by path, compose passes `packages/crates` as the `crates` build context) | `packages/crates/dav/README.md`, `packages/crates/stack/README.md` |
| `clients/ios/` | The OwnWing iPhone app | `trees/ios.md` |
| `clients/desktop/` | The Windows sync app on its Rust engine (the Mac's app is `clients/ios`'s `OwnWingMac`, decision 0018) | `trees/desktop.md` |
| `packages/contracts/` | Shared response fixtures | `trees/contracts.md` |
| `packages/contracts/ui/` | The adaptive UI's specification, schema and expression vectors | `trees/ui.md` |
| `tools/scripts/agent/` | Agent helpers: `checks.sh` (local checks), `swift.sh` (Core tests in `swift:6.2-noble`), `cargo.sh` (Rust tests in `rust:1.100.0-trixie`), `mac.sh` (iOS steps on the Mac), `routes.sh` (every iPhone dev route, from the Swift matchers), `docs-paths.py` (paths the docs name exist), `config-docs.py` (`docs/configuration.md` ↔ `.env.example`) | memory `local-checks`, `ios-builds` |
| `tools/scripts/ci/` | the iOS workflow's simulator helpers | — |
| `tools/scripts/release/` | the release workflow's helpers (`apple.sh`: signing, notarization, the `.dmg`, Sparkle; `feeds.py`: `SHA256SUMS`, `latest.json`, `appcast.xml`), `fresh-history.sh` (the public repository's first commit) and its `gitleaks.toml` | `runbooks/release.md` |
| `tools/scripts/demo/` | `./ownwing demo`: made-up data for an install | `runbooks/release.md` § Demo data |
| `clients/android/app/fastlane/metadata/android/` | the Android app's store text and screenshots, read by F-Droid at each tag | `docs/releasing.md` § F-Droid |
| `docs/launch/` | the launch kit: `product-hunt.md`, F-Droid's entry draft (`f-droid/`) | `tools/agent/design/workspace.md` § 12 |
| `compose.yaml`, `compose.gpu.yaml`, `Caddyfile`, `ownwing`, `.env.example` | The OwnWing stack: every app in one Compose project behind Caddy, and its CLI | `trees/stack.md` |
| `docs/site/` | `ownwing.app`: the landing page and `docs/` rendered as the documentation (Astro, static; the `website` check) | `docs/site/README.md` |
| `clients/installer/` | `npx ownwing`: the npm package `ownwing` (install, update), tests in `clients/installer/test/` (the `stack` check) | `docs/coding-agents.md` |
| `README.md`, `docs/`, `LICENSE`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` | For people running and contributing to OwnWing (MIT); `docs/configuration.md` mirrors `.env.example` | — |
| `tools/agent/` | This context: trees, memory, decisions, design, parity, status | `tools/agent/README.md` |
| `.claude/skills/` | OwnWing's own skills: `ownwing` (the router: start there), `ownwing-*` (one per kind of job: workflow, contracts, icons, …). Only OwnWing's own skills live here (and extensions' links). Third-party skills the docs mention (`impeccable`, `apple-design`, `emil-design-eng`, `write-swift`, …) are each person's own, installed at the user level, never vendored: their licences aren't ours to redistribute. Each app keeps its `.impeccable/` design context. | — |

History: each app's full git history was merged in on 2026-11-29 (`git log -- apps/photos` works);
the old per-app repositories are superseded by this one.

## GitHub

- `gh` reads workflow runs (`gh run list`). An install's own repo facts (its remote, tokens,
  push habits) live in its `local/AGENTS.md`.

## CI (`.github/workflows/`)

GitHub Actions runs every workflow on a push to its paths. It lags, and it can be refused when an
account's minutes run out, so checks run locally first (`tools/scripts/agent/checks.sh`, `swift.sh`, `cargo.sh`; the table in
`AGENTS.md`) and iOS builds on a Mac (`tools/scripts/agent/mac.sh`, `trees/ios.md` § Build and
test). Memory `local-checks`, `ios-builds`.

| Workflow | Paths | Would do |
|---|---|---|
| `ios.yml` | `clients/ios/**`, `packages/contracts/**`, `extensions/*/{ios,contract}/**`, manifests, `tools/scripts/ci/**` | Linux: `swift test` on the Core targets and each `extensions/*/ios` package. macOS 15: package tests on the iOS simulator, `xcodegen`, build for simulator and device (unsigned), simulator screenshots (artifact `ownwing-simulator-screens`) |
| `extensions.yml` | `extensions/**`, `packages/sdk/**`, `tools/templates/**`, the generator | each extension's check areas (`checks.sh --extensions`, one job per area; `[macos]` ones on a Mac runner), every manifest (`./ownwing ext check`), `tools/scripts/agent/test-ext-new.sh` |
| `photos.yml` | `apps/photos/**` | web lint + build; server `cargo test` in `rust:1.100.0-trixie` with libvips/ffmpeg |
| `ownwing-id.yml` | `apps/auth/**`, `packages/contracts/auth/**` | web lint + build; server `cargo test` in `rust:1.100.0-trixie` and the test vectors up to date; the Docker image starts and serves `/signin` |
| `release.yml` | a `v*.*.*` tag (or run by hand on a tag) | `prepare` (what builds, and why the rest skips), the checks and every image, then Android (signed APK), the iPhone and the Mac App Store (App Store Connect), the Mac's notarized `.dmg` with Sparkle, Windows' installer; the GitHub release with `SHA256SUMS`, `latest.json`, `appcast.xml` (`runbooks/release.md`) |
| `i18n.yml` | `tools/i18n/**`, `tools/scripts/i18n/**`, the SDKs' i18n runtimes, OwnWing's web, extensions' `src/` | `tools/scripts/i18n/i18n.py check` and its unit tests |

Files has no workflow. If runs come back, keep `ios.yml` path-filtered (macOS minutes cost 10× on
private repos) and add no scheduled macOS jobs.

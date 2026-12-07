# Runbook: checks before a commit

`tools/scripts/agent/checks.sh` runs them all in parallel (about 5 minutes), or name the areas you touched
(`tools/scripts/agent/checks.sh --list` prints them; the table below says what each runs). It prints `ok` / `FAILED` per check; logs are in
`~/.cache/ownwing-agent/checks/<check>.log`. This is the gate (GitHub Actions also runs on every push, path-filtered, but it lags and was
refused once when the account's minutes ran out, 2026-11-30), plus `tools/scripts/agent/mac.sh sim` for anything under `clients/ios/` that isn't Core.

| Check | What it runs |
|---|---|
| `auth` | `cargo test --all-targets` (rust:1.100.0-trixie) + web lint/build |
| `photos`, `files` | `scripts/dev.sh cargo test --release` (their dev image has libvips/ffmpeg) + web lint/build |
| `notes` | `tools/scripts/agent/cargo.sh apps/notes/server test` (rust:1.100.0-trixie) + web lint/build |
| `mcp` | `cargo test --all-targets` in `apps/mcp/server` (rust:1.100.0-trixie): the 401 challenge, routing and namespacing, an app going down, the gateway tools and the limits, against fake apps (real `rmcp` servers) and a fake OwnWing. The npx bridge's test runs in `stack` |
| `calendar` | `tools/scripts/agent/cargo.sh apps/calendar/server test` (rust:1.100.0-trixie; the server builds `packages/crates/dav` and `packages/sdk/rust` by path) + web lint/build |
| `contacts` | `tools/scripts/agent/cargo.sh apps/contacts/server test` (the server builds `packages/crates/dav` and `packages/sdk/rust` by path) + web lint/build |
| `dav` | `tools/scripts/agent/cargo.sh packages/crates/dav test`: the DAV layer with the requests iOS, macOS and Thunderbird send |
| `swift` | the Core packages' tests in `swift:6.2-noble` (`tools/scripts/agent/swift.sh test`) |
| `android` | `tools/scripts/agent/android.sh assembleDebug testDebugUnitTest lintDebug`: the debug APK, the JVM tests (the `packages/contracts/` fixtures, OwnWing's sign-in against a fake server, Files) and Android lint, in the image `clients/android/dev/Dockerfile` builds (JDK 17 + the Android SDK) |
| `desktop` | `cargo test --workspace` in `clients/desktop/` (rust:1.100.0-trixie): the sync engine against its fake OwnWing and Files, the Windows app's sign-in listener; `clients/desktop/scripts/windows.sh`: `OwnWing.exe` cross-compiled for `x86_64-pc-windows-gnu` (MinGW image built once). The Mac app is the Apple app's `OwnWingMac` target: `swift` covers its shared Core, the Mac builds the rest (`tools/scripts/agent/mac.sh mac-shot`, `tools/agent/trees/ios.md` § The Mac) |
| `<extension folder>` | each extension's own areas, found by the script (`--extensions` lists them): an `extensions/<folder>/.agents/checks.sh` lists its areas and runs each, what it runs is its `--list` line (a line ending in `[macos]` needs a Mac: skipped on Linux, run on a macOS runner in CI); without one, an `extensions/<folder>` with a `package.json` is one area named after the folder (`pomodoro` for Pomodoro): `npm ci` (builds `packages/sdk/typescript` first), `vitest`, `tsc` + bundle |
| `ext-new` | `tools/scripts/agent/test-ext-new.sh`: `./ownwing ext new demo-notes --ios` in a copy of the repo, then its `ext check`, compose config, i18n check, `clients/ios/scripts/extensions.sh` (each module its own package, `clients/ExtensionPackages/<id>`), its `.agents/` (parity, i18n, a skill linked into `.claude/skills/`, `tools/agent/extensions.md`) with no core file edited, `npm test` + build and the Swift Core tests (Docker) |
| `website` | `npm ci` and `npm run build` in `docs/site/` (Astro): the landing page and every `docs/*.md` rendered, the brand marks copied from `docs/brand/`, each Store app's listing pictures (its `store/`) |
| `<id>-listing` | runs with every extension's area (`<id>`): `tools/scripts/store-listing/listing.py check extensions/<id>`, its Store listing present, valid and current (`ownwing-store-listing`) |
| `sdk` | `packages/sdk/typescript` vitest, `packages/sdk/rust` `cargo test` (rust:1.100.0-trixie), `packages/sdk/swift` `swift test` (`swift.sh --package packages/sdk/swift`); all run `packages/contracts/auth/vectors.json` |
| `ui-web` | `packages/sdk/react` (the adaptive UI's web renderer, `@ownwing/ui-react`): `npm ci`, eslint + `tsc`, vitest (`packages/contracts/ui/vectors.json` through the renderer's evaluator, the block mapping against `schema.json`, actions, gestures, controller, cache, step-up, `ext preview`'s sign-in), `vite build`, then `e2e/interact.mjs` in Chromium against `e2e/fake-server.mjs` (the planner's drag calls the move action, sheets, forms, paging, search, events, offline cache, step-up round trip, right-to-left, unknown blocks). Needs Playwright's Chromium (`npx playwright install chromium`). `npm run shots` (after a build) writes the screenshots of the four examples to `packages/sdk/react/shots/` |
| `i18n` | `tools/scripts/i18n/i18n check` (each app's `en.json` matches its `t("id", "English")` calls, every translation in `tools/i18n/tm/` is valid for its language, the catalogs, runtime copies and locale tables are rebuilt-identical, no orphan files) + the pipeline's unit tests (`tools/scripts/i18n/tests`). The runtimes' own tests run in `sdk` (TypeScript, Rust) |
| `stack` | `tools/scripts/agent/cargo.sh packages/crates/stack test` (the stack's trust crate: `X-Real-IP` from the proxy only, the internal keys), `bash -n ownwing`, `node --test` in `clients/installer/` (the npx installer: flags, the `.agents/skills` link, each agent's start), `tools/scripts/agent/config-docs.py` (`docs/configuration.md` lists every `.env.example` variable, in order), `tools/scripts/agent/core-generic.py` (no core code, test, fixture or config names an extension but Pomodoro), `tools/scripts/agent/sync-agents.sh` (each extension's `.agents/` skills linked, none refused), `docker compose config` of `compose.yaml` and the extensions' `compose.yaml` with `.env.example`, `caddy validate` of the `Caddyfile` |

One-offs: `tools/scripts/agent/cargo.sh <crate dir> <cargo args>` (e.g. `apps/auth/server test oidc`),
`tools/scripts/agent/swift.sh test --filter <Name>`, `tools/scripts/agent/swift.sh --package packages/sdk/swift test` (one package),
`tools/scripts/agent/android.sh testDebugUnitTest --tests '*ContractTests'` (any Gradle task).

Node: `eval "$(fnm env)"` first in a fresh shell (the scripts do it themselves).

Once per clone, `tools/scripts/agent/setup-hooks.sh` points git at `.githooks/`: its pre-commit hook
refuses `.env*` (but `.env.example`), `secrets/`, `prefs/`, `.data/` and `local/` paths, runs
`tools/scripts/agent/docs-paths.py` when docs or skills are staged, and `tools/scripts/i18n/i18n check` (~17 s)
when a staged change touches `t(` calls, a catalog or `tools/i18n/`. `git commit --no-verify` skips it;
the checks above still apply.

Before committing a change that several agents or sessions touched, run the whole set once on the
combined tree. Never `git stash` or `git checkout` the shared working tree to compare: other agents'
uncommitted work lives there.

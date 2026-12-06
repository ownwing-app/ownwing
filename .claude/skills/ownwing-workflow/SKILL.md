---
name: ownwing-workflow
description: "Lands work in the OwnWing repo: a worktree per separate job, the local checks (tools/scripts/agent/checks.sh by area), docs-paths.py, simulator screenshots, the parity.md rule, secrets, then commit and push. Use before starting a change (worktree) and at the end of every OwnWing job: run the tests or checks, \"is it green\", commit, push, open a PR, wrap up."
---

# OwnWing workflow: start clean, check, commit

Every OwnWing job ends here. The gate is the local checks: GitHub Actions also runs after a push
(path-filtered, `tools/agent/trees/repo.md` § CI) but lags and can be refused, so a missing run is
neither a pass nor a failure.

## Start

1. Separate work goes in its own worktree under `.claude/worktrees/` (git-ignored):
   `git worktree add .claude/worktrees/<name> -b claude/<name>`; work only there, and run that
   worktree's own `tools/scripts/agent/*` (they act on the checkout they live in). It has no
   `node_modules` and no `local/`; the checks run `npm ci` themselves.
2. Never `git stash`, `git checkout` or `git reset` the shared working tree: other agents keep
   uncommitted work there. Compare with `git show <rev>:<path>` or `git diff <rev>`.

## Every system

A feature is the same on the web, the iPhone, Android and, where it applies, the Mac and Windows
apps (`AGENTS.md` § Rules: one product on every system), unless the owner said otherwise. Before
you call it done, go through each: where the feature lives there, that it draws the same parts,
words and order in that system's controls, that it follows the same logic (one server answer for
all when it can be), and that you looked at it there (screenshots: web at 375/768/1280 light and
dark, `tools/scripts/agent/mac.sh sim`, the Android Paparazzi shots or emulator). One you couldn't
build or see gets a dated "⏳ <system> later" cell and a line in your report, never silence.

## Check

```bash
tools/scripts/agent/checks.sh files swift      # the areas you touched
tools/scripts/agent/checks.sh                  # all, in parallel, a few minutes (before merging shared work)
```

Areas: `tools/scripts/agent/checks.sh --list` prints them (an extension's own area is named in its
`AGENTS.md`). It prints
`ok` / `FAILED` per check; logs in `~/.cache/ownwing-agent/checks/<check>.log` (read the
failing one right after your run: every checkout shares them). What each runs:
`tools/agent/runbooks/checks.md`.

| You changed | Areas / command |
|---|---|
| `apps/<app>` | that app (`auth` is OwnWing ID) |
| `clients/ios/Packages`, `packages/contracts/`, `extensions/*/ios` | `swift` |
| `extensions/pomodoro` | `pomodoro` (and `ext-new`: it is the generator's template) |
| `extensions/<id>` | the area its `AGENTS.md` names (usually its id) |
| `packages/sdk/` or `packages/contracts/auth/vectors.json` | `sdk` plus every app that verifies tokens |
| `compose.yaml`, `Caddyfile`, `ownwing`, `.env.example`, `docs/configuration.md` | `stack` |
| a `t("id", "English")` string, `tools/i18n/`, `tools/scripts/i18n/`, a `locales/` catalog | `i18n` (and the app's area) |
| agent docs or skills | `python3 tools/scripts/agent/docs-paths.py` |
| an extension's manifest or iPhone package | `clients/ios/scripts/extensions.sh` (rewrites this checkout's `clients/ios/Extensions.yml`, `clients/ExtensionPackages/` and `clients/ios/OwnWing/App/Extensions.swift`: per-checkout and git-ignored, never committed; `mac.sh sim`, the install and CI run it before every xcodegen), then `swift` |
| iPhone screens (under `clients/ios/`, not Core) | on a Mac: `tools/scripts/agent/mac.sh sim --route <route>`, again with `--dark` |
| `clients/android/` | `android` (APK, JVM tests, lint); its screens: Paparazzi (`tools/scripts/agent/android.sh recordPaparazziDebug --tests '<test>'`) |

Say in your report which checks ran and their result; never claim one you didn't run. One-off
commands, the Mac and the cache: [references/checks-detail.md](references/checks-detail.md).

## Commit

1. `tools/agent/parity.md` changes in the same commit as any feature change, on any system: ✅ in
   each column (web, iOS, Android; the desktop apps in the Notes when they apply), or a dated
   "⏳ iOS later (YYYY-MM-DD)" / "⏳ Android later (…)" / "⏳ web later (…)"; "Shared logic" rows change
   on every side together. A response shape changed → `ownwing-contracts` first.
2. Stage files by name (`git add <paths>`), never `git add -A`: a shared tree holds others' work.
3. New script: `core.filemode` is false, so after `git add` run
   `git update-index --chmod=+x <file>` and check `git ls-files -s <file>` shows `100755`.
4. Subject: one plain sentence, area first when it helps (`Files: the listing carries the item's
   owner`), no `feat:` / `fix:`; the body says why (`CONTRIBUTING.md`). End with the attribution
   line the session gives you (a `Co-Authored-By:` line), no other. One logical change per commit,
   each leaving the checks green.

## Push

- Push when done and checked, unless the person or the brief says not to ("commit, don't push").
  The install's remote and branch habits are in its `local/AGENTS.md`.
- Never force-push or rewrite pushed history; don't merge into `main` unless asked. `gh run list`
  for the Actions runs when they matter. `tools/scripts/agent/mac.sh install` builds what `main` holds on
  the Mac: push first.
- A commit or push is never a deploy: that is `ownwing-deploy`, only when the task is about an
  install.

## Never

- Secrets in git: `.env*` (but `.env.example`), `secrets/`, `.data/`, `prefs/`, `data/`, `users/`,
  `backups/`, `local/` are ignored on purpose. The person types passwords, passcodes and sudo
  prompts; never ask them to paste one into the chat.
- A machine in code: defaults, fixtures, tests and docs name no install's hosts, IPs, paths or
  people (`example.com`, `ownwing.localhost`, Alice). An install's facts stay in its `local/`.

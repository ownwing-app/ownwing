# Runbook: the release pipeline, for the apps it builds

`.github/workflows/release.yml` builds each platform **by convention**: when a platform's folder
provides what's below, the next tag builds, signs and ships it; until then the run's summary says
why it skipped. The owner's side (secrets, cutting a tag, F-Droid, App Store Connect):
`docs/releasing.md`. Nothing here is a publish step: a tag pushed by the owner is.

## How OwnWing releases

A normal project's releases, from 0.2.0 on: each release is a new version, its notes and one new
commit with its tag on top of the public history. The owner publishes from the development repository
with `local/release/publish.sh --tag vX.Y.Z` (git-ignored, the owner's: it runs
`tools/scripts/release/fresh-history.sh` for the scanned tree, commits it on top of the public `main`,
pushes it and the tag; `--message "…"` publishes a commit between releases without a tag). Never a
recut: the public history only grows, a tag is never moved or reused, and a failed release is fixed
in the next patch version. Agents prepare a release in the tree and never run the publish step.

| Step | Where | Gotcha |
|---|---|---|
| The version | Android's `versionName`/`versionCode` literals (`clients/android/app/build.gradle.kts`), `MARKETING_VERSION` (`clients/ios/project.yml`), `clients/installer/package.json`, each app's `Cargo.toml` and web `package.json`, the F-Droid draft (`docs/launch/f-droid/app.ownwing.yml`) | `versionCode` is the tag's build number (`feeds.py --version-code`): F-Droid reads the literals at the tag |
| The notes | `docs/launch/release-notes/<tag>.md` (`v0.2.0.md`), committed before the publish | the workflow uses the file as the GitHub release's text; for the people who run an install: what's new, what changed, any step after `./ownwing update` |
| A commit between releases | `publish.sh --message "…"` | no tag, no release workflow; installs get it with `./ownwing update` |

## What each platform's folder provides

| Platform | The workflow runs | The folder must |
|---|---|---|
| Android (`clients/android/`) | `./gradlew --no-daemon :app:assembleRelease` in `clients/android/` (JDK 21, the Android SDK 37.1), then `zipalign` + `apksigner` with the release keystore | have an executable `clients/android/gradlew`; leave one `*release*.apk` under `**/outputs/apk/` (unsigned is fine: CI signs); read the Gradle properties `ownwingVersionName` and `ownwingVersionCode` when present (`findProperty`), falling back to its own literals, which the release commit sets to the tag's (F-Droid builds from them); free dependencies only, reproducible (`docs/releasing.md` § F-Droid); `applicationId` is `app.ownwing`, the build's default (no property needed; `ownwing.appIdPrefix` replaces it for an install's own id), the name of `docs/launch/f-droid/app.ownwing.yml` |
| iPhone (`clients/ios/`) | `clients/ios/scripts/extensions.sh`, `xcodegen generate`, archive the `OwnWing` scheme (Release) for `generic/platform=iOS`, export `app-store-connect` and upload | already does: the build settings it passes are `MARKETING_VERSION`, `CURRENT_PROJECT_VERSION`, `DEVELOPMENT_TEAM`, `OWNWING_BUNDLE_PREFIX`, `OWNWING_DISTRIBUTION`; signing stays Automatic |

The clients are the web apps (in the server's images), the iPhone and Android (decision 0021): no
desktop build. The Android app's updater, once it exists, reads `latest.json` at the stable
address `https://github.com/<owner>/<repo>/releases/latest/download/<file>` (the repository from the app's build configuration, never a machine's), checks the file's
`sha256` before installing, and treats a higher `versionCode` as newer. The shape:
`tools/scripts/release/feeds.py` (it writes it; there is no fixture yet).

## Change the pipeline

| Change | Where | Gotcha |
|---|---|---|
| A platform's build command | `.github/workflows/release.yml` (its job), this table, `docs/releasing.md` | the `prepare` job decides what builds: add the folder and secret test there, with the reason it skips |
| Apple signing and the upload | `tools/scripts/release/apple.sh` | bash 3.2 on the macOS runner's `/bin/bash`: no `mapfile`; secrets only from the environment, files only in `$RUNNER_TEMP` |
| A feed's shape (`latest.json`, `SHA256SUMS`) | `tools/scripts/release/feeds.py`, the apps' readers, `docs/releasing.md` § Update feeds | the build-number formula is shared by Android and App Store Connect: never lower it |
| A new secret or variable | the workflow, `docs/releasing.md`'s tables | never echo one; decode to `$RUNNER_TEMP` and delete it after |

Check a change: `actionlint` in Docker reading the file on stdin (`docker run --rm -i
rhysd/actionlint:1.7.7 -stdin-filename release.yml - < .github/workflows/release.yml`: the worktree's
files aren't readable from the container), `bash -n` and `shellcheck` on the scripts, and
`python3 tools/scripts/release/feeds.py` on a folder of dummy files.

## Demo data

`./ownwing demo` (`tools/scripts/demo/demo.py`) writes made-up data into one person's folder by each app's
storage convention, and refuses an install whose people's folders already hold files it didn't
write (`--force` overrides). An app whose data isn't plain files there (Notes' database), or that
wants its own content, ships an executable `apps/<app>/demo/load`: the loader then calls it instead
of its built-in part, with `--users <dir> --user <name> --data <OWNWING_DATA> --url <its address>`
(Calendar's covers Reminders). Made-up content only: `alice`, `example.com`, `555-01xx` numbers.

## The public repository

`tools/scripts/release/fresh-history.sh <new folder>`: run from a clone of its own (it refuses the
shared working tree), with the owner's patterns in `local/release/personal-patterns.txt`. It scans the
committed tree (paths that never go public, gitleaks with `tools/scripts/release/gitleaks.toml`,
emails, tailnet addresses, the owner's patterns) and makes one clean commit of it; the publish step
(§ How OwnWing releases) puts that tree on top of the public `main`. Agents never run either for real
and never push their result.

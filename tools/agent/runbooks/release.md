# Runbook: the release pipeline, for the apps it builds

`.github/workflows/release.yml` builds each platform **by convention**: when a platform's folder
provides what's below, the next tag builds, signs and ships it; until then the run's summary says
why it skipped. The owner's side (secrets, cutting a tag, F-Droid, App Store Connect):
`docs/releasing.md`. Nothing here is a publish step: a tag pushed by the owner is.

## What each platform's folder provides

| Platform | The workflow runs | The folder must |
|---|---|---|
| Android (`clients/android/`) | `./gradlew --no-daemon :app:assembleRelease` in `clients/android/` (JDK 21, the Android SDK 37.1), then `zipalign` + `apksigner` with the release keystore | have an executable `clients/android/gradlew`; leave one `*release*.apk` under `**/outputs/apk/` (unsigned is fine: CI signs); read the Gradle properties `ownwingVersionName` and `ownwingVersionCode` when present (`findProperty`), falling back to its own literals, which the release commit sets to the tag's (F-Droid builds from them); free dependencies only, reproducible (`docs/releasing.md` § F-Droid); `applicationId` is `app.ownwing`, the build's default (no property needed; `ownwing.appIdPrefix` replaces it for an install's own id), the name of `docs/launch/f-droid/app.ownwing.yml` |
| iPhone (`clients/ios/`) | `clients/ios/scripts/extensions.sh`, `xcodegen generate`, archive the `OwnWing` scheme (Release) for `generic/platform=iOS`, export `app-store-connect` and upload | already does: the build settings it passes are `MARKETING_VERSION`, `CURRENT_PROJECT_VERSION`, `DEVELOPMENT_TEAM`, `OWNWING_BUNDLE_PREFIX`, `OWNWING_DISTRIBUTION`; signing stays Automatic |
| Mac (`clients/ios`, target `OwnWingMac`, decision 0018) | `clients/ios/scripts/extensions.sh`, `xcodegen generate` from `clients/ios/project.yml`, archive the `OwnWingMac` scheme (`MAC_SCHEME`) for `generic/platform=macOS` twice: `OWNWING_DISTRIBUTION=app-store-connect` (uploaded) and `developer-id` (exported, put in `OwnWing-<version>.dmg`, notarized, stapled: the release asset) | the iPhone's bundle id `$(OWNWING_BUNDLE_PREFIX).ownwing` (one App ID for both systems), its File Provider `.files`; sandboxed in both; the app group is `$(TeamIdentifierPrefix)…` on macOS, so the Developer ID export needs Developer ID profiles for the app and `.files` with the app group and keychain group; Automatic signing; `CFBundleVersion` from `CURRENT_PROJECT_VERSION`. No updater yet: Sparkle isn't linked, so the appcast waits (`OWNWING_UPDATE_FEED` is passed for when it is) |
| Windows (`clients/desktop/windows/`) | `pwsh clients/desktop/windows/scripts/release.ps1 -Version <1.2.3> -BuildNumber <n> -OutDir <dir>` on `windows-latest`, then Trusted Signing when it is set up | provide that script; it builds the app and leaves exactly one installer (`.exe`, `.msi` or `.msix`) in `-OutDir`, named `OwnWing-Setup-<version>.<ext>` |

All four: the app's own updater (Android, Windows: `latest.json`; the Mac's GitHub build: Sparkle, once the app links it)
reads the stable address `https://github.com/<owner>/<repo>/releases/latest/download/<file>`
(the repository from the app's build configuration, never a machine's), checks the file's
`sha256` before installing, and treats a higher `versionCode` as newer. The shape:
`tools/scripts/release/feeds.py` (it writes it; there is no fixture yet).

## Change the pipeline

| Change | Where | Gotcha |
|---|---|---|
| A platform's build command | `.github/workflows/release.yml` (its job), this table, `docs/releasing.md` | the `prepare` job decides what builds: add the folder and secret test there, with the reason it skips |
| Apple signing, notarization, the `.dmg`, Sparkle | `tools/scripts/release/apple.sh` | bash 3.2 on the Mac runner's `/bin/bash`: no `mapfile`; secrets only from the environment, files only in `$RUNNER_TEMP` |
| A feed's shape (`latest.json`, `appcast.xml`, `SHA256SUMS`) | `tools/scripts/release/feeds.py`, the apps' readers, `docs/releasing.md` § Update feeds | the build-number formula is shared by every platform and App Store Connect: never lower it |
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

`tools/scripts/release/fresh-history.sh <new folder>`: the owner runs it from a clone of its own (it
refuses the shared working tree), with their patterns in `local/release/personal-patterns.txt`. It
scans the committed tree (paths that never go public, gitleaks with
`tools/scripts/release/gitleaks.toml`, emails, tailnet addresses, the owner's patterns) and makes a new
repository with one commit. Agents never run it for real and never push its result.

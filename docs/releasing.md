# Releasing OwnWing

For maintainers. OwnWing is released like any project: each release is a new version with its notes,
one new commit on top of the public history, and its tag. Nothing already published is rewritten: the
history only grows, and a tag is never moved or reused.

One workflow, `.github/workflows/release.yml`, turns a version tag into a release: it runs the checks,
builds every app, signs them, sends the iPhone build to App Store Connect, and attaches the downloads
to the GitHub release:

| Platform | Built on | Goes to |
|---|---|---|
| The server (every app's image) | Linux | built and tested; installs build their own images (`./ownwing up`), so none is published |
| Android | Linux, Gradle, signed with `apksigner` | `OwnWing-<version>.apk` on the GitHub release; F-Droid builds the same tag (below) |
| iPhone | macOS, Xcode | App Store Connect: TestFlight, then the App Store |

The web apps ship inside the server's images; on a computer people use them, and Files as a drive
over WebDAV ([computers.md](computers.md)), so there is no desktop download.

Every release also carries `SHA256SUMS` and `latest.json`. A platform whose folder or secrets don't
exist yet is skipped, and the run's summary says why; the rest still ships.

## Cut a release

Work happens in the maintainers' development repository; the public repository receives one commit
per release ([The public repository](#the-public-repository) below).

1. **Pick the version**: the next one after the newest tag, `vMAJOR.MINOR.PATCH` (a new feature or
   a change people notice: minor; fixes only: patch). Every release has a version no tag had before.
2. **Set it in the tree** in the development repository: Android's `versionName` and `versionCode`
   literals (`clients/android/app/build.gradle.kts`, which F-Droid reads), Apple's `MARKETING_VERSION`
   (`clients/ios/project.yml`), the installer's `clients/installer/package.json`, the apps'
   `Cargo.toml` and `package.json` versions, and F-Droid's draft (`docs/launch/f-droid/app.ownwing.yml`).
3. **Write the notes**: `docs/launch/release-notes/<tag>.md` (below), and commit both.
4. **Publish**: the maintainers' publish step makes the scanned tree, adds it as one new commit on
   top of the public `main` and pushes the tag on it. The tag starts the release workflow. Installs
   reach the release with `./ownwing update` (a fast-forward).

- **Versions come from the tag**: `v1.2.0`, or `v1.2.0-beta.1` (also `-alpha.N`, `-rc.N`) for a
  pre-release, which GitHub marks as one and the update feeds skip (below).
- **One build number everywhere** (Android's `versionCode`, Apple's `CFBundleVersion`):
  major × 100,000,000 + minor × 100,000 + patch × 100, minus 100 plus N for a pre-release N. `python3 tools/scripts/release/feeds.py --tag v1.2.0 --repo x/y --dir . --version-code`
  prints it. Majors up to 20 fit Android's limit.
- **Release notes**: `docs/launch/release-notes/<tag>.md` (for example `v0.2.1.md`) becomes the
  release's text; every release has one, written for the people who run an install: what's new, what
  changed, and any step they take after updating. Without one, GitHub writes notes from the commits.
- **A dry run**: Actions › Release › Run workflow, an existing tag, *publish* off. It builds and
  tests everything and keeps the files as the run's artifact, without a GitHub release or uploads.
- A failed platform fails the release job, so nothing is published half-way; fix it and release the
  next patch version (tags are never moved or reused).

## Secrets and variables

Set them in the repository's Settings › Secrets and variables › Actions. Secrets are never printed
or committed; everything signing-related lives only there (and in your own offline backup).

### Secrets

| Secret | For | What |
|---|---|---|
| `ANDROID_KEYSTORE_BASE64` | Android | the release keystore (`.jks`), base64 |
| `ANDROID_KEYSTORE_PASSWORD` | Android | its password |
| `ANDROID_KEY_ALIAS` | Android | the key's alias in it |
| `ANDROID_KEY_PASSWORD` | Android | the key's password, when it differs from the keystore's (optional) |
| `APP_STORE_CONNECT_KEY_ID` | iPhone | the App Store Connect API key's id |
| `APP_STORE_CONNECT_ISSUER_ID` | iPhone | its issuer id |
| `APP_STORE_CONNECT_API_KEY_BASE64` | iPhone | the key's `.p8` file, base64 |
| `APPLE_DISTRIBUTION_P12_BASE64` | iPhone (optional) | *Apple Distribution* as a `.p12`, base64; without it, Xcode's cloud signing signs through the API key |
| `APPLE_DISTRIBUTION_P12_PASSWORD` | the same | its password |

### Variables

| Variable | For | What |
|---|---|---|
| `APPLE_TEAM_ID` | iPhone | the Apple Developer team id (10 characters) |
| `OWNWING_BUNDLE_PREFIX` | iPhone | the bundle-id prefix the published app uses (`<prefix>.ownwing`, as in `clients/ios/Config.example.xcconfig`) |
| `ANDROID_RELEASE_TASK` | Android | the Gradle task, when it isn't `:app:assembleRelease` |
| `ANDROID_JDK` | Android | the JDK version (default 21, what the Android build image uses; F-Droid's entry installs the same) |
| `RELEASE_CHECK_AREAS` | tests | the `tools/scripts/agent/checks.sh` areas the release runs (default `auth swift sdk stack i18n website`) |

## Making each secret

**Android keystore**, once, kept forever (losing it means no update can ever install over the app
again; keep a copy offline):

```bash
keytool -genkeypair -v -keystore ownwing-release.jks -alias ownwing -keyalg RSA -keysize 4096 -validity 10000
base64 -w0 ownwing-release.jks      # → ANDROID_KEYSTORE_BASE64 (on a Mac: base64 -i ownwing-release.jks)
keytool -list -v -keystore ownwing-release.jks | grep SHA256   # the fingerprint F-Droid's metadata names
```

**App Store Connect API key**: App Store Connect › Users and Access › Integrations › App Store
Connect API › Team Keys › +. Role *Admin* lets Xcode's cloud signing make certificates and profiles
on its own (with *App Manager*, add the `.p12` secrets). Download the `.p8` (only once), note its
key id and the issuer id above the list, then `base64 -i AuthKey_XXXX.p8`.

**App Store Connect record**: create the iOS app with the bundle id `<prefix>.ownwing` before the
first upload. Uploaded builds appear in
TestFlight after Apple's processing; add them to the public TestFlight group (it asks for a beta
review once), then submit for the App Store from App Store Connect.

## Update feeds

Each release carries the feed the Android app will read. No app updates itself yet (people install a
newer release by hand, [privacy.md](privacy.md)), so today the feed only waits for the in-app updater.
It sits at a stable address that always points to the newest release that isn't a pre-release:

| File | Read by | Address |
|---|---|---|
| `latest.json` | the Android app, once it checks for updates (not built yet) | `https://github.com/<owner>/<repo>/releases/latest/download/latest.json` |

`latest.json` holds the version, the tag, the build number, the release notes' address and, per
platform, the file, its address, size and SHA-256 (the app checks the hash before installing).
`tools/scripts/release/feeds.py` writes it, with `SHA256SUMS`.

## F-Droid

F-Droid builds OwnWing from this repository itself, from each `v*` tag.

- **The store text and screenshots** live here, in `clients/android/app/fastlane/metadata/android/en-US/` (title, short
  and full description, `changelogs/<versionCode>.txt`, `images/phoneScreenshots/`, drawn from the app by `clients/android/scripts/store-shots.sh`). F-Droid reads
  them at each tag: its tooling looks for `fastlane/metadata/android/<locale>` at the repository root
  or directly in the build's `subdir` (`clients/android/app` in the entry's draft), so the folder sits
  in the module, beside `build.gradle.kts`.
- **The application id** is `app.ownwing` (ownwing.app reversed): the Android build's default
  (`clients/android/app/build.gradle.kts`), so the release workflow and F-Droid set nothing and both
  produce the same id. A build under your own id sets `ownwing.appIdPrefix` (`<prefix>.ownwing`,
  [android.md](android.md)).
- **The entry** in F-Droid's data repository: `docs/launch/f-droid/app.ownwing.yml` is the draft (named
  after the id). Before the first merge request to `gitlab.com/fdroid/fdroiddata`: the release
  certificate's SHA-256 fingerprint.
- **Reproducible builds**: F-Droid builds the tag, compares its APK with ours from the GitHub
  release (`Binaries:`), and when they match it publishes ours, with our signature. So one app
  updates from GitHub or F-Droid. For the builds to match, the Android build must be
  reproducible: pinned Gradle, plugin and dependency versions (the Gradle wrapper and a version
  catalog), no timestamps or build-machine paths in the APK, `vcsInfo` off or the same commit, the
  same JDK major on both sides, and no Google Play Services or other non-free dependency (F-Droid
  refuses them). The tagged tree's `versionName` and `versionCode` must be the tag's, since F-Droid
  reads them from the build file. If a release doesn't match, F-Droid signs its own build instead,
  and that copy can't update over the GitHub one: fix the difference rather than ship both.

## The public repository

The public repository's history is the releases: each one a commit on top of the last, made from the
development repository's tree, and its tag. `tools/scripts/release/fresh-history.sh` makes that tree
as one clean commit, after its secret and personal-data scans pass. Run it from a clone of its own
(never the shared working tree); it needs your own patterns in `local/release/personal-patterns.txt`
(one regular expression per line, whole words like `\bJane\b`: your names, emails, domains,
hostnames, addresses). The maintainers' publish step (in their git-ignored `local/release/`) takes
that tree, commits it on top of the public `main` with the previous release as its parent, pushes
it and the tag, and refuses a tag that already exists. A commit between releases (docs, a fix that
waits for the next version) is published the same way without a tag.

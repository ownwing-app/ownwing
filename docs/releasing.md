# Releasing OwnWing

For maintainers. One workflow, `.github/workflows/release.yml`, turns a version tag into a release:
it runs the checks, builds every app, signs and notarizes them, sends the iPhone and Mac App Store
builds to App Store Connect, and attaches the downloads to the GitHub release:

| Platform | Built on | Goes to |
|---|---|---|
| The server (every app's image) | Linux | built and tested; installs build their own images (`./ownwing up`), so none is published |
| Android | Linux, Gradle, signed with `apksigner` | `OwnWing-<version>.apk` on the GitHub release; F-Droid builds the same tag (below) |
| iPhone | macOS, Xcode | App Store Connect: TestFlight, then the App Store |
| Mac, App Store build | macOS, Xcode | App Store Connect: the Mac App Store |
| Mac, GitHub build | macOS, Xcode, Developer ID, notarized and stapled (the Apple app's `OwnWingMac` target, `docs/mac.md`) | `OwnWing-<version>.dmg` and `appcast.xml` (a Sparkle feed, for an updater not built yet) on the GitHub release |
| Windows | Windows | the installer on the GitHub release; unsigned until Trusted Signing is set up (below) |

Every release also carries `SHA256SUMS` and `latest.json`. A platform whose folder or secrets don't
exist yet is skipped, and the run's summary says why; the rest still ships.

## Cut a release

```bash
git tag -a v1.2.0 -m "OwnWing 1.2.0"
git push origin v1.2.0
```

- **Versions come from the tag**: `v1.2.0`, or `v1.2.0-beta.1` (also `-alpha.N`, `-rc.N`) for a
  pre-release, which GitHub marks as one and the update feeds skip (below).
- **One build number everywhere** (Android's `versionCode`, Apple's `CFBundleVersion`, Sparkle's
  version): major × 100,000,000 + minor × 100,000 + patch × 100, minus 100 plus N for a
  pre-release N. `python3 tools/scripts/release/feeds.py --tag v1.2.0 --repo x/y --dir . --version-code`
  prints it. Majors up to 20 fit Android's limit.
- **Release notes**: `docs/launch/release-notes/<tag>.md` (for example `v0.1.1.md`) becomes the
  release's text when it exists; without one, GitHub writes notes from the commits.
- **A dry run**: Actions › Release › Run workflow, an existing tag, *publish* off. It builds and
  tests everything and keeps the files as the run's artifact, without a GitHub release or uploads.
- A failed platform fails the release job, so nothing is published half-way; fix it and push a new
  tag (tags are never moved).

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
| `APP_STORE_CONNECT_KEY_ID` | iPhone, Mac | the App Store Connect API key's id |
| `APP_STORE_CONNECT_ISSUER_ID` | iPhone, Mac | its issuer id |
| `APP_STORE_CONNECT_API_KEY_BASE64` | iPhone, Mac | the key's `.p8` file, base64 |
| `APPLE_DEVELOPER_ID_P12_BASE64` | Mac, GitHub build | the *Developer ID Application* certificate and its private key, as a `.p12`, base64 |
| `APPLE_DEVELOPER_ID_P12_PASSWORD` | Mac, GitHub build | the `.p12`'s password |
| `APPLE_DISTRIBUTION_P12_BASE64` | iPhone, Mac App Store (optional) | *Apple Distribution* (and *Mac Installer Distribution*) as one `.p12`, base64; without it, Xcode's cloud signing signs through the API key |
| `APPLE_DISTRIBUTION_P12_PASSWORD` | the same | its password |
| `SPARKLE_PRIVATE_KEY` | Mac, GitHub build | Sparkle's EdDSA private key; without it the `.dmg` ships with no appcast |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | Windows signing (later) | the app registration that may sign with Trusted Signing |

### Variables

| Variable | For | What |
|---|---|---|
| `APPLE_TEAM_ID` | iPhone, Mac | the Apple Developer team id (10 characters) |
| `OWNWING_BUNDLE_PREFIX` | iPhone, Mac | the bundle-id prefix the published apps use (`<prefix>.ownwing`, as in `clients/ios/Config.example.xcconfig`) |
| `MAC_SCHEME` | Mac | the Mac app's Xcode scheme, when it isn't `OwnWingMac` |
| `MAC_MIN_SYSTEM` | Mac | the oldest macOS the appcast offers updates to (default 26.0, the app's own minimum) |
| `ANDROID_RELEASE_TASK` | Android | the Gradle task, when it isn't `:app:assembleRelease` |
| `ANDROID_JDK` | Android | the JDK version (default 21, what the Android build image uses; F-Droid's entry installs the same) |
| `RELEASE_CHECK_AREAS` | tests | the `tools/scripts/agent/checks.sh` areas the release runs (default `auth swift sdk stack i18n website`) |
| `TRUSTED_SIGNING_ENDPOINT`, `TRUSTED_SIGNING_ACCOUNT`, `TRUSTED_SIGNING_PROFILE` | Windows signing (later) | the Trusted Signing account's region endpoint, its name and the certificate profile |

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

**Developer ID certificate**: Xcode › Settings › Accounts › Manage Certificates › + › Developer ID
Application (the Account Holder can make it). In Keychain Access, export it with its private key as
a `.p12` with a password; `base64 -i developer-id.p12`.

**Sparkle key**: from the Sparkle release the workflow uses (`SPARKLE_VERSION` in
`tools/scripts/release/apple.sh`), run `bin/generate_keys` once (it keeps the key in your login keychain
and prints the public key for the Mac app's `SUPublicEDKey`), then `bin/generate_keys -x sparkle.key`
and paste the file's one line as `SPARKLE_PRIVATE_KEY`.

**App Store Connect records**: create one app with both platforms, iOS and macOS (the iPhone and
Mac apps share the bundle id `<prefix>.ownwing`: one purchase, one record), before the first upload. Uploaded builds appear in
TestFlight after Apple's processing; add them to the public TestFlight group (it asks for a beta
review once), then submit for the App Store from App Store Connect.

## Update feeds

Each release carries the feeds the apps will read. No app updates itself yet (people install a newer
release by hand, [privacy.md](privacy.md)), so today the feeds only wait for the in-app updaters. Each sits at a stable address that always
points to the newest release that isn't a pre-release:

| File | Read by | Address |
|---|---|---|
| `latest.json` | the Android and Windows apps, once they check for updates (not built yet) | `https://github.com/<owner>/<repo>/releases/latest/download/latest.json` |
| `appcast.xml` | the Mac's GitHub build, once it checks for updates with Sparkle (not built yet) | `https://github.com/<owner>/<repo>/releases/latest/download/appcast.xml` |

`latest.json` holds the version, the tag, the build number, the release notes' address and, per
platform, the file, its address, size and SHA-256 (the apps check the hash before installing).
`tools/scripts/release/feeds.py` writes both, with `SHA256SUMS`.

## Windows signing

Until it is set up the installer is unsigned: SmartScreen warns once ([windows.md](windows.md)).
To sign with Microsoft's Trusted Signing:

1. In Azure, create a Trusted Signing account and pass its identity validation (an organization, or
   an individual where it's offered), then a *Public Trust* certificate profile.
2. Register an app in Microsoft Entra ID with a client secret, and give it the *Trusted Signing
   Certificate Profile Signer* role on the account.
3. Add the three `AZURE_*` secrets and the three `TRUSTED_SIGNING_*` variables. The next release
   signs the installer (the *Sign with Trusted Signing* step); check that step's action version
   against Microsoft's current one when you turn it on.
4. Then publish it to `winget`: `wingetcreate new <the installer's release address>` opens the pull
   request to `microsoft/winget-pkgs` once; later releases can run `wingetcreate update`.

## F-Droid

F-Droid builds OwnWing from this repository itself, from each `v*` tag.

- **The store text and screenshots** live here, in `clients/android/app/fastlane/metadata/android/en-US/` (title, short
  and full description, `changelogs/<versionCode>.txt`, `images/phoneScreenshots/`). F-Droid reads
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

The public repository starts from a fresh history: one clean commit of the tree, made by
`tools/scripts/release/fresh-history.sh` after its secret and personal-data scans pass. Run it from a
clone of its own (never the shared working tree); it needs your own patterns in
`local/release/personal-patterns.txt` (one regular expression per line, whole words like
`\bJane\b`: your names, emails, domains, hostnames, addresses). It makes the new repository and
prints the push command; publishing is your step.

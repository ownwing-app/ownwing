---
name: ownwing-android
description: "Changes the OwnWing Android app (clients/android/): Kotlin and Jetpack Compose, fully native, the iPhone app's twin on the same servers and contracts: sign-in with OwnWing (client ownwing-android), the hub, Settings, the Files module, its JVM tests, its Docker build and APK. Use when a task touches clients/android/ or says Android, Kotlin, Compose, APK, Gradle, F-Droid. The iPhone: ownwing-ios; a server's shape: ownwing-contracts."
---

# The OwnWing Android app

Native Kotlin + Compose (min SDK 26), one app holding every OwnWing app as a module, like the
iPhone's. It talks to the same servers and JSON as the web and the iPhone; it never shows a web page.

## Change it

1. Find the row in `tools/agent/trees/android.md` § Common changes (the change → the files, in order).
2. **Data**: the server already answers it? The model in `core/Models.kt` or the module's
   `*Models.kt`, lenient (a default for every field), and a line in `ContractTests.kt` for its
   fixture in `packages/contracts/<app>/`. Not yet: the server first (`ownwing-web`), then `ownwing-contracts`.
3. **The screen** in **Material 3 Expressive**, from the OwnWing set in `ui/` (theme, segmented
   lists, bars, FABs): read [references/material.md](references/material.md) first. The same
   structure, words and spacing as the web and the iPhone, Android's idiom: never the iPhone's look
   (`ownwing-design`; Home is its `references/home.md`). Every string
   `t("android.<area>.<what>", "English")`, then `tools/scripts/i18n/i18n extract` and `build`
   (`ownwing-i18n`), in English only; reuse the iPhone's English word for word where it fits.
4. **Check**: `tools/scripts/agent/checks.sh android` (APK, JVM tests, lint in Docker), and measure
   the screen against `ownwing-design`'s spacing checklist (SKILL.md § The spacing checklist: the same
   lengths in dp, `Space` tokens, in Material's shapes). No emulator in
   the checks yet: say a screen is unchecked on a device unless you ran it on one.
5. `tools/agent/parity.md`: the Android column (✅, or a dated "⏳ Android later"), then `ownwing-workflow`.

## Rules

- **One product on every system** (`AGENTS.md` § Rules): a screen here is the web's and the
  iPhone's too, the same parts, words, order and logic in Material 3 Expressive; check both before
  calling it done, and give each its ✅ or dated "⏳ later" cell in `tools/agent/parity.md`.
- **Fully native**: no WebView, ever (ADR 0004 holds for Android); an outside site opens in the browser.
- **Free dependencies only** (F-Droid, GitHub releases): AndroidX, Kotlin, OkHttp; no Google Play
  services, no Firebase, no proprietary SDK.
- **Same server, same contract**: the endpoints the web and the iPhone call; a module's 401 goes to
  `AppModel.handleUnauthorized`; one OwnWing refresh at a time.
- **No install's values in git**: the application id prefix and signing are in git-ignored
  `clients/android/config.properties`.
- **Core never names an extension**, here as everywhere.
- Generated, never hand-edited: `app/src/main/assets/locales/*.json` (i18n), the launcher icon
  drawables (`clients/android/scripts/icons.py`).

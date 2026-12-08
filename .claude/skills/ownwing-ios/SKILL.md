---
name: ownwing-ios
description: "Changes the OwnWing iPhone app's core (clients/ios/): fully native SwiftUI, the OwnWingCore package (OwnWingUI, Photos and Files modules), screens, tabs and sheets, sign-in and Face ID step-up, dev routes, Linux Core tests and simulator screenshots or installs from a Mac. Use when a task touches clients/ios/ or a core module's Swift, or says iPhone, iOS, SwiftUI, phone app, simulator, screenshot, Xcode. An extension's module (extensions/<id>/ios): ownwing-extension-ios; app icons: ownwing-icons."
---

# The OwnWing iPhone app (core)

One native SwiftUI app (iOS 26, Swift 5 mode, `@Observable` models) holding every app as a module.
It talks to the same servers and JSON as the web apps; it never shows a web page.

## A screen, tab or sheet in a core module

1. **Does it exist already?** `tools/agent/trees/ios.md` (its module map: every tab and screen) and the
   module's shell `<M>Feature/Shell/` (Files: `FilesFeature/Shell/FilesApp.swift`) answer it; a grep
   of the module's `Feature`/`Core` folders confirms. If it exists, stop: say where it is and ask
   what should change. Otherwise note where it plugs in (the `TabView`, the routes, the actions host).
2. **Data**: if the server already answers it, find the model in `<M>Core` and the fixture in
   `packages/contracts/<app>/`. If not, the server first (`ownwing-web`), then fixture, lenient `Codable`
   model and decoding test (`ownwing-contracts`).
3. **The view** in `<M>Feature/`, from `OwnWingUI` and the module's own theme (e.g.
   `FilesFeature/Theme/FilesTheme.swift`); haptics through `Haptics`, animation through
   `OwnWingMotion`; present full-screen things from a stable host, not from a list. Every string
   `t("ios.<area>.<what>", "English")`, then `tools/scripts/i18n/i18n extract` (ownwing-i18n;
   `references/platforms.md` there for plurals, dates, right to left, the language setting).
4. **A dev route** in the module's handler (`FilesApp.swift` `applyDevRoute`, `PhotosApp.swift`), so it can be screenshotted.
5. **Check** (below), light and dark, and measure it against `ownwing-design`'s spacing checklist
   (SKILL.md § The spacing checklist: `Space` tokens, `SegmentedPicker`, one 16 pt edge); the same
   feature on the web and Android (or a dated "⏳ web later" / "⏳ Android later" cell in
   `tools/agent/parity.md`); then `ownwing-workflow`.

## Check

```bash
tools/scripts/agent/swift.sh test                      # Linux, Docker: OwnWingCore + every *Core, each extension package
tools/scripts/agent/swift.sh test --filter FilesContractTests
tools/scripts/agent/mac.sh sim --route files/recent     # a Mac: syncs your tree, builds, screenshots
tools/scripts/agent/mac.sh sim --route files/recent --dark
```

SwiftUI (`OwnWingUI`, `*Feature`, the app) builds only on the Mac: `swift.sh` can't catch a view error,
`mac.sh sim` does. It prints screenshot paths (`~/.cache/ownwing-agent/shots/`): open them with Read
and look. No Mac reachable: say the screens are unchecked. Routes, dev servers, the Mac, installing
on the phone: [references/simulator.md](references/simulator.md).

## Rules

- **Fully native**: no WKWebView or embedded web page, ever (ADR 0004,
  `tools/agent/memory/ios-native-only.md`); an external service's own site in Safari is fine.
- **Core never names an extension**: `clients/ios/` reaches them only through `OwnWingModule`
  (`clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/OwnWingModule.swift`).
- **Same server, same contract**; web stays first-class; parity row in the same commit.
- **One product on every system** (`AGENTS.md` § Rules): a screen here is the web's and Android's
  too, the same parts, words, order and logic in SwiftUI; check both before calling it done, and
  give each its ✅ or dated "⏳ later" cell in `tools/agent/parity.md`.
- **Stored names stay old**: `ModuleID.photos.rawValue` is `"photos"` (`files` `"files"`; an
  extension's module, its manifest `id`); they key the keychain and settings, and dev routes use them
  (`photos/`, `files/`).
- No `.sensoryFeedback` (use `.ownwingSensory`), no ad-hoc colours where `Palette` / the module theme
  has one, no glassmorphism outside the photo viewer (`tools/agent/memory/ownwing-design-language.md`;
  `ownwing-design`).
- Don't rename a `ModuleID` raw value, keychain key or `UserDefaults` key; don't mutate a model in
  a view's `init` for a dev route (run it once from a `.task`).
- New Swift files need no project edit (XcodeGen); don't commit `OwnWing.xcodeproj` or
  `clients/ios/Config.xcconfig`.

## Read when

- [references/code-map.md](references/code-map.md): where things are in `clients/ios/`, and how sign-in,
  token exchange and step-up work on the phone.
- [references/new-module.md](references/new-module.md): a whole new core module (rare; an extension
  is the usual way).
- A new or changed behaviour: the module's spec (`tools/agent/design/photos-ios.md` Photos,
  `tools/agent/design/drive.md` Files), the web side (`tools/agent/trees/photos.md`, `tools/agent/trees/files.md`) and its
  `tools/agent/parity.md` rows. Swift style: `write-swift`; motion and gestures: `apple-design` (third-party skills, if you have them installed).

# Where things are in the iPhone app

Read when locating code under `clients/ios/`. The full layout and its hard-won rules: `tools/agent/trees/ios.md`
(§ Rules learned the hard way, § Build and test, § Design, and each module's map).

## `clients/ios/Packages/OwnWingCore/Sources/`

| What | Where |
|---|---|
| API client, keychain, modules' addresses, sign-in, step-up | `OwnWingCore/` (`APIClient`, `CredentialStore`, `ModuleID.swift`, `Modules.swift`, `OwnWingID*.swift`, `OwnWingStepUp.swift`, `PKCE.swift`) |
| Design language | `OwnWingUI/Brand.swift` (the colours and paints), `Theme.swift` (`Palette`, `ModuleStyle`, `ModuleLook`, `Space`, `Metrics`), `Typeface.swift`, `Room.swift` and `RoomBar.swift` (a module's painted header, its sheet, the bar of places), `Moment.swift` (a quiet page with a bird, `MessageView`), `Components.swift` (`Card`, `PaintCard`, `StatTile`, `Chip`, buttons, `LoadableView`, `ErrorBanner`), `Steps.swift` (`Steps`, `Meter`), `Charts.swift`, `ModuleChrome.swift` (‹ Home, `ModuleAccountMenu`), `Haptics.swift`, `Motion.swift`, `AppMark.swift`, `Drawings.swift` (generated from `docs/brand/system`) |
| A module's models, API, rules (Foundation only, tested on Linux) | `<M>Core/` (PhotosCore, FilesCore) |
| A module's screens and `<M>Model` | `<M>Feature/` (shell, tabs and its dev routes in `Shell/`) |
| Fixture decoding tests | `clients/ios/Packages/OwnWingCore/Tests/CoreTests/` |
| The app: entry, sign-in, Face ID lock, hub, settings, account and people, module screens | `clients/ios/OwnWing/App/` (`AppModel`, `RootView` + `ModuleScreen`, `HubView`, `Lock`, `StepUpKey`, `StepUpPrompt`, `AccountView`, `PeopleView`, `DevMarks`) |
| Strings: `t("id", "English")`, the ICU runtime, `OwnWingID.you` | `OwnWingCore/I18n.swift`, catalogs in `clients/ios/OwnWing/Resources/Locales/` |
| Taps in the simulator (XCUITest) | `clients/ios/OwnWingUITests/` |
| Modules list | `ModuleID` / `ModuleCatalog` (`ModuleCatalog.core`, `ModuleLook.core`) |

## Sign-in on the phone

Spec: `packages/contracts/auth/README.md` § The iPhone, § Step-up.

- The native flow with PKCE, a rotating refresh token in the keychain, each module's OwnWing token by
  token exchange traded at its `/api/auth/phone`.
- A module's 401 goes to `AppModel.handleUnauthorized` (no per-module sign-in screen).
- A sensitive action asks `OwnWingStepUp.token(for:reason:)` and sends the token as the server asks;
  Face ID step-ups can't run in the simulator (no Secure Enclave).

## The language

The phone's, or the account's when the person picks Settings › General › Language
(`OwnWingLanguage`); `t()` reads a global, so a screen that must change at once reads
`app.language.revision`. Detail: the ownwing-i18n skill, `references/platforms.md` § iPhone.

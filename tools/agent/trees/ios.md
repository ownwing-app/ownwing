# Tree: the OwnWing iPhone app (`clients/ios/`)

Native SwiftUI, iOS 26 (Liquid Glass), Swift 5 language mode, `@Observable` models. No web views (ADR 0004).
An extension's module is native too, whatever it shows (a terminal, a remote screen): Swift drawing
its own pixels from the WebSockets the web uses, never a web view of the web client, with a Face ID
step-up at OwnWing ID (`acr` "bio") in front of anything that powerful.
The Xcode target and scheme are still `Home`. Runbook: `tools/agent/runbooks/iphone.md`; skill `ownwing-ios`.

## See it

`tools/scripts/agent/routes.sh` prints every dev route (read from the Swift matchers) and the `OWNWING_DEV_*`
variables. Then `tools/scripts/agent/mac.sh sim --route <route> [--route …] [--dark]` and Read the
screenshots it prints. Examples: `hub`, `hub/apps`, `hub/search-<text>`, `signin`, `server`, `marks`, `settings/people`,
`settings/storage`, `settings/person-<sub>[/erase|/erase-job]`,
`photos/home`, `photos/library/viewer-info`, `photos/more/folders/<path>`,
`files/grid`, an extension's `<id>/<page>`, `<module>/entry-settings`.
The first segment opens the module (`OWNWING_DEV_OPEN`). Each module signs in to its dev server through
its variables (Debug only; no OwnWing ID, no lock):

| Module | Variables | Dev server (this machine; `mac.sh sim` tunnels 8097, 8099 and each extension's `.agents/dev.json` ports) |
|---|---|---|
| Photos | `OWNWING_DEV_PHOTOS_URL` + `_COOKIE` | `apps/photos/scripts/test-server.sh` :8097; set by itself while `photos-test` runs (`tools/agent/trees/photos.md`) |
| Files | `OWNWING_DEV_FILES_URL` + `_TOKEN` | `apps/files/scripts/dev-server.sh` :8099 |
| An extension | its own `OWNWING_DEV_<ID>_*` (its `AGENTS.md` § See it); a Face ID step-up against a fake OwnWing ID: `OWNWING_DEV_ID_URL` + `OWNWING_DEV_ID_DEVICE_TOKEN` | its own dev server (its guide says which) |
| none needed | `OWNWING_DEV_BACKUP_DEMO=1` (a demo Photos), `OWNWING_DEV_ADMIN=1`, `OWNWING_DEV_LANG=fr` | Settings reads `packages/contracts/auth/*.json`, the hub's search and Today `packages/contracts/{files,photos}/search-hits.json` and `packages/contracts/workspace/today.json` (dev-sim passes them) |

A dev route runs once per launch from a `.task` (mutating a model in a view's `init` re-runs on every
redraw). The simulator has no Secure Enclave: Face ID step-ups only run on the phone.

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A field the server added | `Sources/<M>Core/Models.swift`, optional; the fixture in `packages/contracts/<app>/`; the decode test in `Tests/CoreTests/<M>*Tests.swift`; the screen | decoders stay lenient: an unknown shape fails one source, not the screen |
| A new screen in a core module | `Sources/<M>Feature/Screens/…`; its case in the module's route enum (`PhotosRoute` + `photosDestinations()`, `FilesRoute` + `FilesStack`); a dev route in the module's router (`PhotosRoute.dev`, `FilesModel.applyDevRoute`); `parity.md` | present full-screen things from a stable host (below) |
| A server call | `Sources/<M>Core/<M>API.swift` | same endpoint and service layer as the web |
| An OwnWing Settings page | `clients/ios/OwnWing/App/SettingsView.swift` `SettingsPage` (+ `dev`, + its `navigationDestination`), `SettingsPages.swift`, `SettingsParts.swift`; its search hit in `SettingsSearch.swift` | Apple Settings structure (`ownwing-design`); the same rows and words as OwnWing ID's web page |
| An OwnWing ID admin page (People, Groups, Single sign-on) | `PeopleView.swift`, `GroupsView.swift`, `SingleSignOnView.swift`; their data `AdminData.swift` (one per Settings sheet, `.environment`); calls in `OwnWingCore/OwnWingIDAccount.swift`; Two-Step Codes `TwoStepView.swift` | every change: `confirmIdentity` (Face ID), then the call with `confirmed: true` (a step-up token); dev mode reads `packages/contracts/auth/{people,catalog,groups,applications,totp}.json` (`DevFixture`, passed by `dev-sim.sh`) |
| A launcher tile | `AppModel.ownwingApps` (native modules, then `webApps`: `/api/apps` entries with no module, opened in Safari), `OwnWingUI/AppMarks.swift` `AppLauncher` | core never names an extension: a web-only app is whatever `/api/apps` lists |
| A row in a module's Settings | `OwnWingUI/SettingRows.swift` (`SettingLabel` + `IconChip`; the first group `ModuleSettingsYou`, `ModuleSettingsScheme`, the last `ModuleSettingsSignOut`), then the module's settings screen | the same groups, rows and words as the web's settings page (`ownwing-design` › `references/app-shell.md`); in dev sign-in there is no OwnWing person, so You and Sign out hide |
| A module's own setting | `PhotosFeature/Screens/SettingsScreen.swift` (`PhotosPrefs`), `FilesFeature/Screens/Settings.swift` | light/dark is OwnWing ID's, never a module's |
| The hub card | `Sources/<M>Feature/Shell/<M>Summary.swift` (Files: `FilesSummary.swift`), `clients/ios/OwnWing/App/HubView.swift` `card(_:)`; an extension's `hubCard()` | |
| The hub's search, Today, Quick note, Recent files, memory cards | `OwnWingCore/Workspace.swift` (shapes, `WorkspaceSearch`, `Today`; test `WorkspaceContractTests`), `clients/ios/OwnWing/App/HubWorkspace.swift`; a module's "open at" hand-off: `FilesFeature/Shell/FilesLinks.swift`, `PhotosModel.link` | apps found by id at run time (`calendar`, `reminders`, `notes`), never by type; a 404 is no search, not an error |
| Storage, storage limit, Remove for good | calls and shapes in `OwnWingCore/Workspace.swift`; screens `clients/ios/OwnWing/App/StorageViews.swift` (in `ProfilePage` and `PersonSheet`) | the sheet is presented by `PersonWorkspaceHost` on the person's page, not a row |
| A visible string | `t("ios.<area>.<what>", "English", [vars])`, then `tools/scripts/i18n/i18n extract`; catalogs `Home/Resources/Locales/` (generated) | never a bare literal in `Text`; numbers through `Format` |
| A haptic or animation | `OwnWingUI/Haptics.swift` (`Haptics.*`, `.ownwingSensory`), `OwnWingMotion` | Settings › Haptics / Animations turn them all off |
| An extension's module | `extensions/<id>/ios` (`OwnWingModule`), manifest `"ios"`, `clients/ios/scripts/extensions.sh` (writes `Extensions.yml`, `Home/App/Extensions.swift`) | core never names it; skill `ownwing-extension-ios` |
| A UI test | `clients/ios/OwnWingUITests/*` (an extension's in `extensions/<id>/ios/UITests`) with `OWNWING_DEV_*` launch env | a looping animation stalls XCUITest 60 s per step (`OWNWING_DEV_STEADY_CURSOR=1`) |

New Swift files need no project edit (XcodeGen). Checks: `tools/scripts/agent/swift.sh test` (Linux: every
Core target and each `extensions/*/ios` package); SwiftUI builds only on the Mac (`mac.sh sim`).

## Layout

```
clients/ExtensionPackages/<id>    links to ../../extensions/<id>/ios, written by scripts/extensions.sh (each module's package by its id)
clients/ios/
  project.yml, Extensions.yml   XcodeGen spec (OwnWing.xcodeproj is generated); Extensions.yml by scripts/extensions.sh
  Home/App/                     OwnWingApp, AppModel (clients, modules, dev sign-in), RootView (sign-in, lock, hub,
                                ModuleScreen), HubView, Settings*, Account/People, Lock, StepUp*, Language,
                                ServerAddressView, DevMarks, TwoStepView, GroupsView, SingleSignOnView, AdminData,
                                Extensions.swift (generated)
  Home/Resources/               Assets.xcassets, Locales/ (generated, app `ios`)
  Packages/OwnWingCore/
    Sources/UICore/             the adaptive UI's evaluator, documents, actions, offline cache (Foundation only)
    Sources/UIFeature/          its SwiftUI renderer and AdaptiveModule
    Sources/OwnWingCore/           APIClient, CredentialStore, ModuleID + ModuleCatalog, ServerSettings (Modules.swift),
                                OwnWingID* + PKCE, Loadable, Format, I18n
    Sources/OwnWingUI/             Theme (Palette), Components, Charts, RemoteImage, SignIn frame, ModuleChrome,
                                Haptics, Motion, AppMark, OwnWingModule, ModuleLook
    Sources/<M>Core/            models + API + rules, Foundation only (tested on Linux)
    Sources/<M>Feature/         SwiftUI screens, <M>Model, <M>Summary (hub card)
    Tests/CoreTests/            decode every packages/contracts/ fixture, binary timeline, module catalogue
  OwnWingUITests/                  real taps in the simulator
  scripts/                      dev-sim.sh, install-on-iphone.sh, extensions.sh
extensions/<id>/ios/            an extension's package (<Type>Core, <Type>Feature, Tests; from tools/templates/extension-ios)
```

## Names, servers, build identity

- People see **OwnWing**, **OwnWing ID**, **Photos**, **Files** and each extension by its
  own name (`ModuleID.title`); Swift types use them. What an installed phone stores keeps the old ids:
  `ModuleID.photos.rawValue` is `"photos"` (`files` `"files"`; an extension's is its id), which keys the
  keychain and `server.<id>` / `discovered.<id>` / `clientid.<id>`, and names the dev routes.
- **No address is built in.** First launch: `ServerAddressView` asks for OwnWing ID's address. After
  sign-in `AppModel.discoverApps` reads `GET /api/apps` into `ServerSettings` (each module's address
  and client id). A typed address in Settings › Servers wins.
- **Bundle id and team** from `clients/ios/Config.xcconfig` (git-ignored) through `Base.xcconfig`.

## Modules

| Module | Auth (per module, keychain) | Core | Screens |
|---|---|---|---|
| Photos | token exchange → `photos_session` cookie | `Timeline.swift` (32-byte binary records), `Models.swift` (`Asset`…), `Desk`, `Backup/`, `PhotosAPI` | `PhotosFeature/` below |
| Files | token exchange → Files session as `Authorization: Bearer`; writes send `X-Files: 1` | `FilesAPI` (chunked uploads with SHA-256), `Models.swift` (`FilesNode`, `FilesKind`, `FilesRules`), `Sharing.swift` (grants, links, activity) | `FilesFeature/` below |
| An extension | token exchange at its `/api/auth/phone` → its own session; sensitive actions a step-up | its `<Type>Core` in `extensions/<id>/ios` | its `<Type>Feature`; its own guide (`tools/agent/extensions.md` lists them) |

A 401 on a module's main screen means its own session ended: OwnWing ID reconnects it
(`RootView.ModuleScreen` → `AppModel.handleUnauthorized`).

### Photos (`Sources/PhotosFeature/`), spec `tools/agent/design/photos-ios.md`

```
Theme/PhotosTheme.swift      tokens, accents, PhotosPrefs keys, PhotosStyle
Shell/PhotosApp.swift        TabView (Home · Library · Memories · People · More), PhotosRoute, photosDestinations, dev routes
Shell/PhotosModel.swift      API, status, SSE refresh, timeline ETag cache, actions with Undo toasts
Components/GridLayout.swift  port of web grid/layout.ts (keep in step); PhotoGrid; FolderBreadcrumb
Actions/                     ActionsHost (sheets + trash confirm), Sheets, SelectionBar, SaveToPhotos
Backup/                      phone backup and Free up space (rules in PhotosCore/Backup)
Screens/                     Home, Library, Memories, People, Search, Albums+Folders, Places, Desk, Similar, Settings, PhotoListScreen
Viewer/                      ViewerScreen, PhotoPager (UIPageViewController), ViewerHost, InfoSheet, Editor (Core Image)
```

### Files (`Sources/FilesFeature/`)

```
FilesModel.swift           me, folders, lists, live changes (`/api/events`), actions with Undo, FilesRoute
Uploads.swift              upload queue and its pill (whole folders too; sends through FilesCore `FilesTransfer`)
Shell/FilesProviderHost.swift  the app's half of OwnWing in the Files app: hands the extension the session, registers the domain, signals changes
Shell/FilesApp.swift       TabView (My Drive · Shared · Recent · Starred + search; the Trash a pushed `.trash`), FilesStack, FilesChrome, dev routes
Shell/FilesSummary.swift   hub card
Components/Files.swift     Glyph, NodeRow, NodeCard, NodeMenu, FolderCrumbs, AppNote
Components/Selection.swift select mode: FilesSelection, SelectableRow/Card, the bulk actions' bottom bar
Screens/                   Browse (FolderScreen, FilesSort, New menu; Recent/Starred/Trash; Search), Settings,
                           Sharing (Shared tab, a shared folder / Family, Links, the share sheet, activity; P2)
Actions/Sheets.swift       NameSheet, FolderBrowser + Move, InfoSheet, DecorateSheet
Actions/Scan.swift         the document scanner (VisionKit) → one PDF → ScanSaveSheet (name, folder, upload)
Viewer/FilesViewer.swift   pager: zoomable images, PDFKit, AVPlayer, text
```

### Adaptive extensions (`Sources/UICore/`, `Sources/UIFeature/`), spec `packages/contracts/ui/README.md`, tree `tools/agent/trees/ui.md`

An extension whose `/api/apps` entry has `ui` and that this build has no compiled module for opens
natively: `AppModel.syncAdaptive` (on the saved list at launch, and after `GET /api/apps`) gives it a
`ModuleCatalog` entry, a `ModuleLook` (monogram in its colour), an `APIClient` and an `AdaptiveModule`
(`AppModel.adaptive`); the hub card, launcher tile, ‹ Home and reconnects work as for any module
(`ModuleScreen`, `HubView.card`). A compiled module (`extensions[id]`) wins. The session is the
extension's `/api/auth/phone` exchange; a 401 renews it in place (`renewAdaptive`, no screen rebuild).
Simulator: `ui/<example>` (bundled fake), `ext/<id>` (an extension's dev server, `OWNWING_DEV_EXT_*`).

### OwnWing in the Files app and the share sheet (`clients/ios/FileProvider`, `clients/ios/ShareExtension`)

Two extension targets in `project.yml` (`OwnWingFiles`, `OwnWingShare`), entitlements in `clients/ios/Entitlements/`
(an app group and a keychain group, from `OWNWING_APP_GROUP` / `OWNWING_KEYCHAIN_GROUP`). They never sign in: the app
copies the Files session it holds into `FilesProviderLink` (keychain group, `AppModel.syncFilesProvider`:
launch, Files sign-in, sign-out, account switch). Rules and tests: `FilesCore/Provider.swift` (ids,
capabilities, what is never shown (the Vault), conflict names, `FilesProviderState` change tracking) and
`FilesCore/Transfer.swift` (`FilesTransfer`, `FilesFolderWalk`); tests `FilesProviderTests`.

| Change | Where | Gotcha |
|---|---|---|
| What the Files app may do with an item | `FilesProviderRules.caps`, `ProviderItem.capabilities` | the server refuses anyway (`fixed`, read-only app folders) |
| A new write from the Files app | `FileProviderExtension.swift` (createItem, modifyItem, deleteItem) | the Files app moves to the trash by `modifyItem` with the trash as parent, and deletes for good from there |
| How server changes reach Files | `FilesModel.listen` → `FilesProviderHost.signalChange`; `ProviderContext.changes`, `FilesProviderState.apply` | an anchor is only good as handed out (`canResume`); a listing the Files app was just given is `absorb`ed, not reported |
| The share sheet | `ShareExtension/ShareViewController.swift`; activation rule in `project.yml` | the system's copy of a shared file lives only inside the load callback: copy it there |

Mac only: `mac.sh sim` builds the extensions with the app; they run on a device (a File Provider needs the
Files app, the share sheet needs the Share menu), and App Groups need a paid Apple team.

## Languages

Every visible string is `t("ios.<area>.<what>", "English", [vars])` (OwnWingCore `I18n.swift`; an
extension's own catalog `<id>.ios.*` in its package, registered through
`OwnWingModule.catalogBundle`). The phone's language wins by default; Settings › General › Language
(`clients/ios/OwnWing/App/Language.swift`) can follow the account's `locale` instead. Server-supplied text and
Apple's names stay as they come.

## Rules learned the hard way

- **Present full-screen things from a stable host, never from a list screen** (a re-rendering
  presenter tears down what it presents): Photos' viewer is presented by `PhotosViewerHost`
  (`.photosViewerHost()`).
- **Map annotation views get no SwiftUI environment**: pass what a pin draws as plain values.
- **One gesture owner per surface**: the viewer's swipe, zoom, tap and pull-to-close live in UIKit (`PhotoPager`).
- A bug report about taps: write the failing UI test first, then fix.

## Build and install

- **Linux:** `tools/scripts/agent/swift.sh test`. SwiftUI can't build on Linux.
- **The Mac:** `tools/scripts/agent/mac.sh` (`MAC_HOST=user@mac` or `local/scripts/mac-hosts`): `sim` syncs
  `clients/ios/`, `packages/contracts/` and the extensions' packages and runs `clients/ios/scripts/dev-sim.sh`; `install` runs
  `clients/ios/scripts/install-on-iphone.sh` (log `clients/ios/build/install.log`). `errSecInternalComponent` = the
  Mac's keychain is locked: ask for it to be unlocked. The phone must trust the server's CA (`./ownwing ca`, `docs/iphone.md`).
- `.github/workflows/ios.yml` builds unsigned on push to `clients/ios/`; it can't install.

## New module

**An extension's** (the usual way): skill `ownwing-extension-ios`; `./ownwing ext new <id> --ios` writes one from `tools/templates/extension-ios`.
**A core module**: server JSON + `packages/contracts/<m>/`; a `ModuleID` and `ModuleInfo` in `ModuleCatalog.core`,
a `ModuleLook`; `Sources/<M>Core` + `<M>Feature` in `Package.swift` and `project.yml`; `AppModel`
client + model (token exchange; register the app in OwnWing ID, `tools/agent/trees/auth.md`), `RootView.ModuleScreen`,
the hub card; `CoreTests`; `parity.md`.

Design: one accent per module (Photos yellow `#F4CE23`, Files iris, each
extension its own), light or dark from OwnWing ID; skills `ownwing-design`, `apple-design`, `write-swift`.

# Tree: the OwnWing iPhone app (`clients/ios/`)

Native SwiftUI, iOS 26 (Liquid Glass), Swift 5 language mode, `@Observable` models. No web views (ADR 0004).
An extension's module is native too, whatever it shows (a terminal, a remote screen): Swift drawing
its own pixels from the WebSockets the web uses, never a web view of the web client, with a Face ID
step-up at OwnWing (`acr` "bio") in front of anything that powerful.
The Xcode target and scheme are still `Home`. Runbook: `tools/agent/runbooks/iphone.md`; skill `ownwing-ios`.

## See it

`tools/scripts/agent/routes.sh` prints every dev route (read from the Swift matchers) and the `OWNWING_DEV_*`
variables. Then `tools/scripts/agent/mac.sh sim --route <route> [--route …] [--dark]` and Read the
screenshots it prints. Examples: `hub`, `hub/search-<text>`, `hub/at-<ms>` (Home's entrance frozen), `signin`, `server`, `marks`, `settings/people`,
`settings/storage`, `settings/person-<sub>[/erase|/erase-job]`,
`photos/home`, `photos/library/viewer-info`, `photos/more/folders/<path>`,
`files/grid`, an extension's `<id>/<page>`, `<module>/entry-settings`.
The first segment opens the module (`OWNWING_DEV_OPEN`). Each module signs in to its dev server through
its variables (Debug only; no OwnWing, no lock):

| Module | Variables | Dev server (this machine; `mac.sh sim` tunnels 8097, 8099 and each extension's `.agents/dev.json` ports) |
|---|---|---|
| Photos | `OWNWING_DEV_PHOTOS_URL` + `_COOKIE` | `apps/photos/scripts/test-server.sh` :8097; set by itself while `photos-test` runs (`tools/agent/trees/photos.md`) |
| Files | `OWNWING_DEV_FILES_URL` + `_TOKEN` | `apps/files/scripts/dev-server.sh` :8099 |
| An extension | its own `OWNWING_DEV_<ID>_*` (its `AGENTS.md` § See it); a Face ID step-up against a fake OwnWing: `OWNWING_DEV_ID_URL` + `OWNWING_DEV_ID_DEVICE_TOKEN` | its own dev server (its guide says which) |
| none needed | `OWNWING_DEV_BACKUP_DEMO=1` (a demo Photos; `off` or `failing`: the red backup card), `OWNWING_DEV_BACKUP_PROMPT=1` (the backup question asked after a sign-in, route `hub`), `OWNWING_DEV_ADMIN=1`, `OWNWING_DEV_LANG=fr` | Settings reads `packages/contracts/auth/*.json`, Home's search and Today `packages/contracts/auth/search.json` and `hub.json` (`OWNWING_DEV_SEARCH`, `OWNWING_DEV_HUB`); the hub routes also get `OWNWING_DEV_HOME=1` (every module ready, no server), `OWNWING_DEV_NOW` + `TZ=UTC`, `OWNWING_DEV_PERSON` and a Home apps list with Pomodoro's mark, the web's and Android's screenshot data (dev-sim passes them all) |

A dev route runs once per launch from a `.task` (mutating a model in a view's `init` re-runs on every
redraw). The simulator has no Secure Enclave: Face ID step-ups only run on the phone.

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A field the server added | `Sources/<M>Core/Models.swift`, optional; the fixture in `packages/contracts/<app>/`; the decode test in `Tests/CoreTests/<M>*Tests.swift`; the screen | decoders stay lenient: an unknown shape fails one source, not the screen |
| A new screen in a core module | `Sources/<M>Feature/Screens/…`; its case in the module's route enum (`PhotosRoute` + `photosDestinations()`, `FilesRoute` + `FilesStack`); a dev route in the module's router (`PhotosRoute.dev`, `FilesModel.applyDevRoute`); `parity.md` | present full-screen things from a stable host (below) |
| A server call | `Sources/<M>Core/<M>API.swift` | same endpoint and service layer as the web |
| A segmented control, a spacing or size | `OwnWingUI/SegmentedPicker.swift` (every 2–5-way choice; never `.pickerStyle(.segmented)`), `OwnWingUI/Theme.swift` (`Space` the scale, `Metrics` the components' measures) | the lengths are ownwing-design's (`references/tokens.md` § Spacing and components), in pt; a `Form`/`List` keeps the system's own row rhythm |
| An OwnWing Settings page | `clients/ios/OwnWing/App/SettingsView.swift` `SettingsPage` (+ `dev`, + its `navigationDestination`), `SettingsPages.swift`, `SettingsParts.swift`; its search hit in `SettingsSearch.swift` | Apple Settings structure (`ownwing-design`); the same rows and words as OwnWing's web page |
| An OwnWing admin page (People, Groups, Single sign-on) | `PeopleView.swift`, `GroupsView.swift`, `SingleSignOnView.swift`; their data `AdminData.swift` (one per Settings sheet, `.environment`); calls in `OwnWingCore/OwnWingIDAccount.swift`; Two-Step Codes `TwoStepView.swift` | every change: `confirmIdentity` (Face ID), then the call with `confirmed: true` (a step-up token); dev mode reads `packages/contracts/auth/{people,catalog,groups,applications,totp}.json` (`DevFixture`, passed by `dev-sim.sh`) |
| A launcher tile | `AppModel.ownwingApps` (native modules, then `webApps`: `/api/apps` entries with no module, opened in Safari), `OwnWingUI/AppMarks.swift` `AppLauncher` | core never names an extension: a web-only app is whatever `/api/apps` lists |
| A row in a module's Settings | `OwnWingUI/SettingRows.swift` (`SettingLabel` + `IconChip`; the first group `ModuleSettingsYou`, `ModuleSettingsScheme`, the last `ModuleSettingsSignOut`), then the module's settings screen | the same groups, rows and words as the web's settings page (`ownwing-design` › `references/app-shell.md`); in dev sign-in there is no OwnWing person, so You and Sign out hide |
| A module's own setting | `PhotosFeature/Screens/SettingsScreen.swift` (`PhotosPrefs`), `FilesFeature/Screens/Settings.swift` | light/dark is OwnWing's, never a module's |
| Home (the hub): the top row, the two-line greeting, the pill search, Today's bento, the Workspace and More apps cards | `clients/ios/OwnWing/App/HubView.swift` (`topRow`, `greeting`, `groups`, `card`, `HomeMark`, `HubClock`), `HubWorkspace.swift` (`HubTodayBento`: Next, the Calendar and Reminders counts), the entrance `HubArrival.swift` (`HubArrival`, `.arrive`, `.arriveCard`, `CountUp`, `HubGlow`; home.md § Arriving; route `hub/at-<ms>` freezes it at that moment), `AppModel.homeMark` (an extension's `mark` from `/api/apps`, else its letter on its colour); the spec `.claude/skills/ownwing-design/references/home.md` | one screen with the web and Android: change all three (`parity.md` § Home and search); no status lines (a module not ready yet is drawn at 40 %) |
| Home's search and Today | OwnWing's `/api/search`, `/api/hub` (`/api/hub/thumb` for thumbnails, the phone's bearer): `OwnWingCore/Workspace.swift` (`OwnWingID.SearchAnswer`, `HubAnswer`, `TodayItem.when`, `WorkspaceSearch`; test `WorkspaceContractTests`), `clients/ios/OwnWing/App/HubWorkspace.swift`; opening at the item `AppModel.openFound` (`WorkspaceSearch.target` → `FoundTarget`), each module's "open at" hand-off: `PhotosModel.foundPhoto` (the viewer, `ViewerHost.swift`), `FilesFeature/Shell/FilesLinks.swift`, `NotesModel.open(note:)`, `CalendarModel.open(event:)`, `RemindersModel.open(reminder:)`, `ContactsModel.open(contact:)`; closing the item goes Home (`OwnWingCore/ModuleReturn.swift` `HomeReturn`, each model's `homeReturn`, read in its app's `onChange`); the left-edge swipe at a module's first screen `App/ModuleEdgeSwipe.swift` (stacks report `reportsModuleDepth`) | a hit's `url` is absolute on its app: the module gets the path (`WorkspaceSearch.path`); no module here, Safari |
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
    Sources/<M>Feature/         SwiftUI screens, <M>Model
    Tests/CoreTests/            decode every packages/contracts/ fixture, binary timeline, module catalogue
  OwnWingUITests/                  real taps in the simulator
  scripts/                      dev-sim.sh, install-on-iphone.sh, extensions.sh
extensions/<id>/ios/            an extension's package (<Type>Core, <Type>Feature, Tests; from tools/templates/extension-ios)
```

## The Mac (`OwnWingMac`, decision 0018)

The same app on the Mac: a second target in `clients/ios/project.yml` (macOS 26) built from the same package and the
shared app shell (`OwnWing/App`, minus the iPhone's `OwnWingApp`, `RootView`, `ModuleEdgeSwipe`, `DevLivePreview`), with
the Mac's own frame in `clients/ios/Mac/`, and Finder's OwnWing as `OwnWingFilesMac` (the `FileProvider` sources built
for macOS). Words: the same `ios` catalog; a sentence that names the device has a `_mac` twin (`AppleDevice.isMac`).

**See it.** `tools/scripts/agent/mac.sh mac-shot --route <route> [--route …] [--dark]`: the iPhone's routes and `OWNWING_DEV_*`
variables (`clients/ios/scripts/dev-env.sh` is shared with `dev-sim.sh`), a Debug build signed ad hoc as `<id>.dev`,
each window drawn into `~/.cache/ownwing-agent/mac-shots/<route>.png` by the app itself (`Mac/MacDevShot.swift`, no
screen-recording permission). Install for real: `tools/scripts/agent/mac.sh install-mac` (this tree, Release, signed,
into `/Applications`; `clients/ios/scripts/install-on-mac.sh`, run in the Mac's Terminal for the keychain).

| Change | Where, in order | Gotcha |
|---|---|---|
| The window: sidebar, places, what the window in front follows | `Mac/MacWindow.swift` (`MacPlace`, `MacSidebar`; `AppModel.focus`) | each window keeps its own place; `app.open` reaches the key window |
| A menu or shortcut | `Mac/MacCommands.swift` | ⌘1 Home, ⌘2… the apps in Home's order |
| Settings in the app menu | `Mac/MacSettings.swift` (`MacSettingsRoute`), the shared `SettingsScreen` | Home's avatar and a module's account open the window at a page |
| The menu bar's live item | `Mac/MacLive.swift`, `LiveCenter.shown` (the Live Activity's content), `Live/Shared/LiveViews.swift` | Live Activities are the iPhone's (`#if os(iOS)`); controls run `OwnWingLiveControlIntent` in the app |
| How a shared screen looks on the Mac (rows, type, forms, sheets, sizes) | `ownwing-design` › `references/brand.md` § 11; the levers `Metrics.type`, `Metrics` (Mac values), `GroupedList`, `SegmentedPicker` in OwnWingUI | never the iPhone's measures on the Mac; never change the iPhone's drawing for the Mac |
| An iOS-only API in shared code | `OwnWingUI/Platform.swift` (`PlatformImage`, `Pasteboard`, `Platform.open`, the Mac's versions of `navigationBarTitleDisplayMode`, `fullScreenCover`, `.topBarTrailing`…) | a shim only when SwiftUI has no Mac meaning; a UIKit view gets a Mac twin of the same name (`PhotoPagerMac`, Files' `ZoomableImage`) or `#if os(iOS)` with its entry point hidden, and a dated parity row |
| A sentence that names "this iPhone" | `AppleDevice.isMac ? t("<key>_mac", "…this Mac…") : t("<key>", "…")` | both literals, so `i18n extract` finds them |
| Signing | `Entitlements/OwnWingMac*.entitlements`; `install-on-mac.sh` (`SIGNING=team` with Xcode's account, `local` without: no keychain group, no Finder) | on macOS the app group is `$(TeamIdentifierPrefix)…` |
| An extension's compiled module on the Mac | `"mac": true` in its manifest's `ios` (`clients/ios/scripts/extensions.sh`) | without it the Mac draws its screens from data, or opens it in the browser |



- People see **OwnWing**, **Photos**, **Files** and each extension by its
  own name (`ModuleID.title`); Swift types use them. What an installed phone stores keeps the old ids:
  `ModuleID.photos.rawValue` is `"photos"` (`files` `"files"`; an extension's is its id), which keys the
  keychain and `server.<id>` / `discovered.<id>` / `clientid.<id>`, and names the dev routes.
- **No address is built in.** First launch: `ServerAddressView` asks for OwnWing's address. After
  sign-in `AppModel.discoverApps` reads `GET /api/apps` into `ServerSettings` (each module's address
  and client id). A typed address in Settings › Servers wins.
- **Bundle id and team** from `clients/ios/Config.xcconfig` (git-ignored) through `Base.xcconfig`.

## Modules

| Module | Auth (per module, keychain) | Core | Screens |
|---|---|---|---|
| Photos | token exchange → `photos_session` cookie | `Timeline.swift` (32-byte binary records), `Models.swift` (`Asset`…), `Desk`, `Backup/`, `PhotosAPI` | `PhotosFeature/` below |
| Files | token exchange → Files session as `Authorization: Bearer`; writes send `X-Files: 1` | `FilesAPI` (chunked uploads with SHA-256), `Models.swift` (`FilesNode`, `FilesKind`, `FilesRules`), `Sharing.swift` (grants, links, activity) | `FilesFeature/` below |
| An extension | token exchange at its `/api/auth/phone` → its own session; sensitive actions a step-up | its `<Type>Core` in `extensions/<id>/ios` | its `<Type>Feature`; its own guide (`tools/agent/extensions.md` lists them) |

A 401 on a module's main screen means its own session ended: OwnWing reconnects it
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
(`AppModel.adaptive`); its tile on Home, the launcher, ‹ Home and reconnects work as for any module
(`ModuleScreen`, `HubView.groups`). A compiled module (`extensions[id]`) wins. The session is the
extension's `/api/auth/phone` exchange; a 401 renews it in place (`renewAdaptive`, no screen rebuild).
Simulator: `ui/<example>` (bundled fake), `ext/<id>` (an extension's dev server, `OWNWING_DEV_EXT_*`).

### Live activities (`clients/ios/Live`, `OwnWing/App/LiveCenter.swift`), spec `packages/contracts/ui/README.md` § 2.2

An adaptive extension whose `/api/apps` entry has `ui.live` (`AdaptiveModule.live`) is followed by `LiveCenter`
(one per app, `AppModel.syncLive` after `syncAdaptive` and sign-out): it fetches the live document when a screen of the
extension appears, after a successful non-GET `http` and on a screen's events (`AdaptiveContext.liveHandler`), when the
app comes to the foreground, at `refreshAt` and after a control; then starts, updates or ends the extension's Live
Activity (`OwnWingLiveAttributes`), replaces its notification requests (`UILiveAlertPlan`: `live.<ext>.<alert>`, category
`live.<ext>` with the controls as actions) and plays the focus sound (`UIFeature/UIFocusSound.swift`, AVAudioEngine). It
is the notification center's delegate (alerts show in front; an action runs the control in the background).
`clients/ios/Live/Shared` (attributes, `OwnWingLiveControlIntent`, the faces) is compiled into the app and the
`OwnWingLive` widget extension (`Live/Widget`, the `ActivityConfiguration`); a tap opens `ownwing://live?ext=…&path=…`
(`RootView.onOpenURL` → `AppModel.openLive`). Pure rules and tests: `UICore/Live.swift`, `UILiveTests`.

| Change | Where | Gotcha |
|---|---|---|
| What the Lock Screen or the Dynamic Island draws | `Live/Shared/LiveViews.swift`; look at it with the route `live/preview` (light and dark) | the simulator can't show the real Lock Screen; the widget has no catalogs: words come in the content state (`paused`) |
| When it fetches, what a control sends | `OwnWing/App/LiveCenter.swift` (`refresh`, `run`) | a LiveActivityIntent runs in the app's process: `run` awaits the refetch so the activity is updated before iOS suspends the app |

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
client + model (token exchange; register the app in OwnWing, `tools/agent/trees/auth.md`), `RootView.ModuleScreen`,
its tile on Home (`HubView.groups`); `CoreTests`; `parity.md`.

Design: one accent per module (Photos yellow `#F4CE23`, Files iris, each
extension its own), light or dark from OwnWing; skills `ownwing-design`, `apple-design`, `write-swift`.

# Tree: OwnWing Drive (`clients/drive/`)

A small app for the Mac and for Windows whose only job is the Files drive (decision 0022): OwnWing's
mark in the menu bar or the notification area, a menu (state, Open in Finder / File Explorer, Open
Files on the web, Settings…, Quit), and Settings (the account, open at login, the version), with
"OwnWing" in Finder's sidebar (a File Provider) and File Explorer's navigation pane (a Cloud Files
sync root). It signs in with OwnWing in the browser (client `ownwing-drive`, a loopback redirect on
any port) and reaches Files as the iPhone does: the access token exchanged for Files' OwnWing token,
then Files' `/api/auth/phone` session, renewed while it runs. Not a client: no app's screens, no
parity column.

## Common changes

| Change | Files, in order | Gotcha |
|---|---|---|
| A menu item or a Settings row | Mac `mac/App/App.swift` (`DriveMenu`, `SettingsScreen`), state in `Drive.swift`; Windows `windows/src/tray.rs`, `settings.rs`, state in `app.rs` | Both systems, the same words (`drive.*` ids); then `tools/scripts/i18n/i18n extract` and translate |
| A server call (sign-in, the Files session, sign-out) | Mac `mac/Sources/DriveCore/Server.swift` + `mac/Tests/DriveCoreTests/`; Windows `windows/src/account.rs`, `logic.rs` (+ their tests) | The server's side is `apps/auth` (`applications.rs` `DRIVE`, `oidc.rs` `code_grant`'s device session and `exchange_grant`, `oidc_test.rs` `the_drive_app_…`) and Files' `/api/auth/phone` |
| What Finder shows or does with a file | The iPhone's File Provider, `clients/ios/FileProvider/` (rules in `FilesCore/Provider.swift`, tested on Linux); the Mac's host side `mac/App/Finder.swift` (the domain, the session link, signals) | One extension for both: a change shows in the iPhone's Files app too. It re-reads the session link when the app renews it (`ProviderContext.fresh`) |
| What File Explorer shows or does | Windows `windows/src/cf.rs` (Cloud Files callbacks, placeholders) and the sync engine beside it (`windows/README.md`) | Untested until it runs on a Windows PC |
| The Mac build: targets, entitlements, signing | `mac/project.yml`, `mac/Base.xcconfig` (bundle prefix and team; the iPhone's `clients/ios/Config.xcconfig` is read too), `mac/Entitlements/` | The app and extension share a keychain group and an app group: only a team build (`-allowProvisioningUpdates`) gets them; Info.plists are written by xcodegen |
| The icons | `docs/brand/tools/drive-icons.py` writes `mac/Resources/AppIcon.icns`, `MenuBar*.png`, `windows/assets/OwnWing.ico` | Never edit them by hand |
| The version | `mac/project.yml` (`MARKETING_VERSION`, `CURRENT_PROJECT_VERSION`), `windows/Cargo.toml` (+ `Cargo.lock`) | A release passes VERSION/BUILD to the Mac build |

## See it

- **Mac**: `tools/scripts/agent/mac.sh drive` (syncs, `swift test`), `… drive build` (compiles the
  app and its extension, unsigned), `… drive install` (builds and signs with the team in a Terminal
  window on the Mac, since an SSH session has no keychain, and opens `/Applications/OwnWing
  Drive.app`). On the Mac itself: `clients/drive/scripts/mac.sh [test|install|zip]`. The extension's
  registration: `pluginkit -mAvvv -p com.apple.fileprovider-nonui`; its state: `fileproviderctl dump`.
- **Windows**: `tools/scripts/agent/cargo.sh clients/drive/windows test` (the logic and the sync
  engine on a fake Files, on Linux), `clients/drive/scripts/windows.sh` (the .exe, MinGW in Docker),
  `… clippy -- -D warnings`. Running it needs a Windows 10 or 11 PC (`windows/README.md`).
- Checks: `tools/scripts/agent/checks.sh drive` (Windows: tests, .exe, clippy); the Mac's on a Mac.
  Releases: `drive-windows` and `drive-mac` in `.github/workflows/release.yml`
  (`OwnWing-Drive-<version>.exe`, `.zip`; neither signed by Apple or Microsoft yet, and the Mac's
  is built without a team, so its Finder extension can't get the session).

## Layout

```
clients/drive/
  mac/project.yml              the Xcode project (XcodeGen): the app, and OwnWingDriveFiles (../../ios/FileProvider)
  mac/Package.swift            DriveCore (server calls, on OwnWingCore for t() and PKCE) + its tests
  mac/App/                     App.swift (menu bar, Settings), Drive.swift (state, the session's renewal,
                               Files' events), Finder.swift (the File Provider domain), BrowserReturn.swift
                               (loopback), Keychain.swift
  mac/Resources/               icons, Locales/ (the pipeline's catalogs; the extension's strings too)
  mac/Entitlements/, Base.xcconfig
  windows/                     Rust on Win32: src/ (logic, account, signin, tray, settings, cf, the sync engine), locales/
  scripts/                     mac.sh, install-on-mac.sh, windows.sh
```

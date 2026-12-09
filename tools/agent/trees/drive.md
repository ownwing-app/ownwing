# Tree: OwnWing Drive (`clients/drive/`)

A small app for the Mac and for Windows whose only job is the Files drive (decision 0022): OwnWing's
mark in the menu bar or the notification area, a menu (state, Open in Finder / File Explorer,
Connect or Disconnect, Settings…, Quit), and Settings (the account, connect when it starts, open
at login; on Windows the drive letter and the 4 GB file limit). It signs in with OwnWing in the
browser (client `ownwing-drive`, a loopback redirect on any port), makes its own Files app password
right after (`POST /api/account/app-passwords`; an `ownwing-drive` token counts as fresh for two
minutes after its sign-in, `apps/auth/server/src/api.rs` `caller`), and mounts
`https://files.<domain>/OwnWing/` with the system's own WebDAV. Not a client: no app's screens, no
parity column.

## Common changes

| Change | Files, in order | Gotcha |
|---|---|---|
| A menu item or a Settings row | Mac `mac/Sources/OwnWingDrive/App.swift` (`DriveMenu`, `SettingsScreen`), state in `Drive.swift`; Windows `windows/src/tray.rs`, `settings.rs`, state in `app.rs` | Both systems, the same words (`drive.*` ids); then `tools/scripts/i18n/i18n extract` and translate |
| A server call (sign-in, app password, sign-out) | Mac `mac/Sources/DriveCore/Server.swift` + `mac/Tests/DriveCoreTests/`; Windows `windows/src/account.rs`, `logic.rs` (+ their tests) | The server's side is `apps/auth` (`applications.rs` `DRIVE`, `oidc.rs` `code_grant`'s device session, `oidc_test.rs` `the_drive_app_…`) |
| How the drive mounts | Mac `mac/Sources/OwnWingDrive/Mount.swift` (NetFS); Windows `windows/src/drive.rs` (`WNetAddConnection2W`), `reg.rs` (its label and icon) | macOS names a WebDAV volume after the last part of its address, which is why Files' WebDAV is at `/OwnWing/`; there is no option for it |
| The icons | `docs/brand/tools/drive-icons.py` writes `mac/Resources/AppIcon.icns`, `MenuBar*.png`, `windows/assets/OwnWing.ico` | Never edit them by hand |
| The version | `mac/Resources/Info.plist`, `windows/Cargo.toml` (+ `Cargo.lock`) | A release passes VERSION/BUILD to the Mac build |

## See it

- **Mac**: `tools/scripts/agent/mac.sh drive` (syncs, `swift test`), `tools/scripts/agent/mac.sh drive
  install` (builds, signs in a Terminal window on the Mac, since an SSH session has no keychain, and
  opens `/Applications/OwnWing Drive.app`). On the Mac itself: `clients/drive/scripts/mac.sh
  [test|install|zip]`.
- **Windows**: `tools/scripts/agent/cargo.sh clients/drive/windows test` (the logic, on Linux),
  `clients/drive/scripts/windows.sh` (the .exe, MinGW in Docker), `… clippy -- -D warnings`. Running
  it needs a Windows 10 or 11 PC (`windows/README.md`).
- Checks: `tools/scripts/agent/checks.sh drive` (Windows: tests, .exe, clippy); the Mac's tests on a
  Mac. Releases: `drive-windows` and `drive-mac` in `.github/workflows/release.yml`
  (`OwnWing-Drive-<version>.exe`, `.zip`; neither signed by Apple or Microsoft yet).

## Layout

```
clients/drive/
  mac/Package.swift            DriveCore (server calls, on OwnWingCore for t() and PKCE) + the app
  mac/Sources/OwnWingDrive/    App.swift (menu bar, Settings), Drive.swift (state), BrowserReturn.swift
                               (loopback), Keychain.swift, Mount.swift
  mac/Resources/               Info.plist, icons, Locales/ (the pipeline's catalogs)
  windows/                     Rust on Win32: src/ (logic, account, signin, tray, settings, drive, reg, cred), locales/
  scripts/                     mac.sh, install-on-mac.sh, windows.sh
```

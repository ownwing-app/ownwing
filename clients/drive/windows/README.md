# OwnWing Drive for Windows

A small tray app (Rust, no installer, one `OwnWingDrive.exe`) that signs in with OwnWing and puts your
Files drive in File Explorer the way OneDrive does: an **OwnWing** entry with OwnWing's icon in the
navigation pane, opening the folder `%USERPROFILE%\OwnWing`. The folder is a Windows **Cloud Files** sync
root (cfapi): every file is a placeholder (name, size, date) until you open it, when Windows asks the app
for the bytes; right click a file or folder for **Always keep on this device** and **Free up space**; what
you change, add or delete in the folder goes up to Files. Sign-in is OwnWing's OpenID Connect (client
`ownwing-drive`, code + PKCE through the browser and a loopback address). (Mac twin: `clients/drive/mac/`.)

## What it does

- **Tray icon**: left click opens the OwnWing folder (the menu when signed out); right click: the state
  ("Up to date", "Syncing…", "Paused", "Not signed in", "Some items couldn't sync", "Can't reach your
  drive", with the reason in the tooltip), Open in File Explorer, Open Files on the web, Pause or Resume
  syncing, Sign in… (when signed out), Settings…, Quit OwnWing Drive.
- **Settings…** (plain Win32 window, system font, per-monitor DPI): Account (signed in as, the OwnWing and
  Files addresses, Sign out… with a confirmation; or Sign in with OwnWing), General ("Open with Windows"),
  Version.
- **Sync**: a pass every 15 seconds, and at once when Files' change stream (`GET /api/events`) names a folder;
  every 20th pass looks at every folder again (a 304 each when nothing changed). Remote changes come down as
  placeholders (or as files, in a folder or file kept on this device), local ones go up, a file changed on
  both sides keeps both ("Report (ALICE-PC).pdf"), a delete on one side is a delete on the other (Files' trash,
  never for good). Local changes are noticed by the next pass, not instantly.
- **Sign out** does one more pass (so nothing waiting is lost), removes the placeholders and the files kept on
  this PC, the sync root and the navigation pane entry, and revokes the refresh token at OwnWing (which ends
  this PC's device session). If that last pass couldn't upload everything, the folder stays as an ordinary
  folder. Signed out from OwnWing's account page instead, the app notices at its next pass: the sync root and
  the entry go, the folder's files stay.
- **Quit** stops the sync; the sync root stays registered (files you kept on this device still open; the others
  need the app running).
- One instance (a named mutex); starting it again opens Settings in the running one.
- Files kept: `%APPDATA%\OwnWing Drive\settings.json` (OwnWing's and Files' addresses, the username, "Open with
  Windows"), `%LOCALAPPDATA%\OwnWing Drive\sync.db` (SQLite: what Files had, what was last synced, uploads under
  way, pause) and Credential Manager (`OwnWing Drive/refresh`, the rotating refresh token). No secret is in a
  file or in git.
- Certificates come from the Windows store (rustls platform verifier), so an install's own CA you trusted works.

## Explorer's navigation pane

The entry is made with the **registry**, as OneDrive and Nextcloud's Windows client do: under
`HKCU\Software\Classes\CLSID\{6f776e77-696e-4700-8000-0000646976e1}` a shell folder class named "OwnWing"
(`System.IsPinnedToNameSpaceTree` = 1, `DefaultIcon` = this exe's first icon, an `Instance` of the generic folder
`{0E5AAE11-A475-4c5b-AB00-C66DE400274E}` with `InitPropertyBag\TargetFolderPath` = the sync root), its key under
`…\Explorer\Desktop\NameSpace`, and `HideDesktopIcons\NewStartPanel` so it isn't also a desktop icon
(`logic::nav_pane_entries`, written by `navpane.rs`, removed when signing out). The sync root itself is
`CfRegisterSyncRoot` (`cf.rs`) with progressive hydration, and `CfConnectSyncRoot` for the hydration callback.

Why not `StorageProviderSyncRootManager.Register` (WinRT)? It is the packaged-app way: its display name and icon
are resources of the app's package, and an unpackaged exe (this one: one file, no installer, no MSIX) has no
package identity to resolve them. OneDrive's and Nextcloud's unpackaged clients use the registry for that reason.
Moving to an MSIX later would swap `navpane.rs` for the WinRT call and nothing else.

## Layout

```
Cargo.toml            standalone crate ownwing-drive-windows (its own [workspace]); bin OwnWingDrive
build.rs              embeds locales/<code>.json (optional folder) and, for Windows targets, the icon,
                      manifest (per-monitor-v2 DPI, common controls 6, Windows 10) and version via windres
assets/               OwnWing.ico, OwnWingDrive.manifest
src/logic.rs          pure: addresses, PKCE, authorize URL, the navigation pane's registry entries,
                      settings JSON, status and tray menu shape
src/account.rs        pure: OwnWing's sign-in, refresh, token exchange, sign-out (over a Transport trait)
src/signin.rs         pure: the browser's side (loopback pages, callback)
src/sync/             pure: the engine. files.rs (Files' API), db.rs (SQLite), planner.rs (remote vs last
                      synced vs local → actions), engine.rs (a pass; the `LocalSide` trait), mirror.rs
                      (a plain-folder side), fake.rs + tests.rs (a fake OwnWing and Files, the engine's tests)
src/texts.rs, words.rs, http.rs, error.rs   pure: words, `t("drive.…", "English")`, HTTP (ureq), the error
src/cred.rs reg.rs navpane.rs cf.rs winutil.rs app.rs tray.rs settings.rs   Windows only
```

## Files' API it uses (packages/contracts/files/README.md)

Sign-in: OwnWing `/.well-known/openid-configuration` (is this an OwnWing), `/oauth/authorize`, `/oauth/token`
(code, refresh, and the token exchange for audience `files`), `/oauth/revoke`, `GET /api/apps` (Files' address);
then Files `POST /api/auth/phone {token}` → `{token, person}`, sent as a bearer token. Sync: `GET
/api/nodes/{id|root}/children` (pages of 2000, ETag), `GET /api/nodes/{id}`, `POST /api/nodes` (folder), `PATCH
/api/nodes/{id}` (name), `POST /api/nodes/move`, `POST /api/nodes/trash`, `GET /api/files/{id}?download=1`
(Range), `POST /api/uploads` (conflict `keep` or `replace`), `PUT /api/uploads/{id}/{n}` (16 MiB chunks, with
`Content-Digest`), `GET`/`DELETE /api/uploads/{id}`, `GET /api/events` (server-sent events). Every write sends
`X-Files: 1`.

## Build and test

```sh
tools/scripts/agent/cargo.sh clients/drive/windows test            # the logic and the engine, on Linux
clients/drive/scripts/windows.sh                                    # OwnWingDrive.exe, cross-compiled (Docker, MinGW)
clients/drive/scripts/windows.sh clippy -- -D warnings              # lints for the Windows target
```

The .exe lands in `$TARGET/drive-windows/x86_64-pc-windows-gnu/release/OwnWingDrive.exe`
(`$TARGET` is `~/.cache/ownwing-agent/cargo-target/<checkout hash>`, see `tools/scripts/agent/lib.sh`).

## Try it on a PC (Windows 10 version 1809 or later, an NTFS profile folder)

1. Copy `OwnWingDrive.exe` to the PC (anywhere you keep it: "Open with Windows" and the navigation pane's icon
   record its path).
2. Run it. Settings opens: **Sign in with OwnWing**; the browser asks for your OwnWing address
   (`https://ownwing.example.com`), then OwnWing's sign-in.
3. "OwnWing" appears in File Explorer's navigation pane; its folder fills with placeholders. Open a file (it
   comes down), right click › Always keep on this device / Free up space, add a file (it goes up), then check
   Files on the web.

## What is not verified

Nothing was run on a Windows PC. The pure parts are covered by the tests (the sign-in and token exchange, the
registry entries as data, the planner, the engine against a fake OwnWing and Files, with a plain folder as the
local side). The Win32 parts only compile and pass clippy for `x86_64-pc-windows-gnu`; they are untested:

- the navigation pane entry (the registry values and Explorer picking them up, its icon, no duplicate on the
  desktop, its removal) and the sync root registration (`CfRegisterSyncRoot` with progressive hydration);
- the Cloud Files calls: placeholders (`CfCreatePlaceholders`, `CfUpdatePlaceholder`, `CfConvertToPlaceholder`),
  hydration through `fetch_data` in 4 MiB ranges, pinned and "free up space" behaviour, and the sign-out wipe;
- the tray, the Settings window, the Credential Manager and the Run key, as before.

## What it can't do (yet)

- Local changes are found by the 15-second pass, not by watching the folder.
- Files' read-only app folders (Photos, extensions') sync down; a change made to them here is refused by Files
  and shows as "Some items couldn't sync".
- No choice of folders to keep off this PC (the engine has it; there is no menu for it), no per-file progress.
- Plain HTTP (an install without HTTPS) is refused, except `localhost` for development.

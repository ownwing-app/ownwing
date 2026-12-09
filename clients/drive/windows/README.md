# OwnWing Drive for Windows

A small tray app (Rust, no installer, one `OwnWingDrive.exe`) that signs in with OwnWing and shows your
OwnWing Files drive in File Explorer as a network drive, named "OwnWing" with the OwnWing icon.
It maps Files' WebDAV (`https://files.example.com/OwnWing/`) with `WNetAddConnection2W`: nothing is synced
or copied, Windows opens files on demand. Sign-in is OwnWing's OpenID Connect (client `ownwing-drive`,
code + PKCE through the browser and a loopback address); the app asks OwnWing for an app password for Files,
named "<this PC> · OwnWing Drive", which you can revoke in OwnWing › Sign-in & security › App passwords.
(Mac twin: `clients/drive/mac/`.)

## What it does

- **Tray icon**: left click opens the drive (when connected); right click: status line ("Not signed in",
  "Connecting…", "Connected as alice", "Not connected", "Can't reach your drive" with the reason in the
  tooltip), Open in File Explorer, Connect or Disconnect, Sign in…, Settings…, Quit OwnWing Drive.
- **Settings…** (plain Win32 window, system font, per-monitor DPI): Account (Sign in with OwnWing, Sign
  out), Drive (drive letter, "Connect when OwnWing Drive starts", "Start with Windows"), Large files, About.
- **Large files**: Windows' WebClient refuses files over 50 MB until `FileSizeLimitInBytes` is raised. "Allow
  files up to 4 GB…" runs `reg add` and restarts the WebClient service elevated (Windows asks), then
  connects the drive again.
- **Quit** disconnects the drive; it connects again when the app starts (if "Connect when OwnWing Drive
  starts" is on). Nothing stays mapped without the app that knows the password.
- One instance (a named mutex); starting it again opens Settings in the running one.
- Files kept: `%APPDATA%\OwnWing Drive\settings.json` (address, username, Files' address, app password id,
  letter, the two toggles) and Credential Manager (`OwnWing Drive/refresh`, `OwnWing Drive/app-password`).
  No secret is in the settings file or in git.
- At every start the refresh token is used once (it rotates): that keeps the device session alive (OwnWing
  ends one after 60 days unused). A refusal means you signed out elsewhere: the app forgets and shows "Not
  signed in".
- Certificates come from the Windows store (rustls platform verifier), so an install's own CA you trusted works.
  Windows only maps WebDAV over HTTPS with a certificate it trusts: `docs/computers.md` § Your install's certificate.

## Layout

```
Cargo.toml            standalone crate ownwing-drive-windows (its own [workspace]); bin OwnWingDrive
build.rs              embeds locales/<code>.json (optional folder) and, for Windows targets, the icon,
                      manifest (per-monitor-v2 DPI, common controls 6) and version via windres
assets/               OwnWing.ico, OwnWingDrive.manifest
src/logic.rs          pure: addresses, PKCE, authorize URL, remote name, Explorer's registry names,
                      drive letters, settings JSON, tray menu shape, the elevated command
src/account.rs        pure: OwnWing's sign-in, tokens, app passwords, sign-out (over a Transport trait)
src/signin.rs         pure: the browser's side (loopback pages, callback)
src/texts.rs, words.rs, http.rs   pure: words, `t("drive.…", "English")`, HTTP (ureq)
src/cred.rs reg.rs drive.rs winutil.rs app.rs tray.rs settings.rs   Windows only
```

## Build and test

```sh
tools/scripts/agent/cargo.sh clients/drive/windows test            # the pure logic, on Linux
clients/drive/scripts/windows.sh                                    # OwnWingDrive.exe, cross-compiled (Docker, MinGW)
clients/drive/scripts/windows.sh clippy -- -D warnings              # lints for the Windows target
```

The .exe lands in `$TARGET/drive-windows/x86_64-pc-windows-gnu/release/OwnWingDrive.exe`
(`$TARGET` is `~/.cache/ownwing-agent/cargo-target/<checkout hash>`, see `tools/scripts/agent/lib.sh`).

## Try it on a PC (Windows 10 or 11)

1. Copy `OwnWingDrive.exe` to the PC (anywhere you keep it: "Start with Windows" records its path).
2. Run it. Settings opens: **Sign in with OwnWing**; the browser asks for your OwnWing address
   (`https://ownwing.example.com`), then OwnWing's sign-in (it asks for a fresh sign-in).
3. The drive appears in This PC as "OwnWing". The WebClient service must exist and be able to start
   (Windows 10/11 have it; Windows Server needs the "WebDAV Redirector" feature).
4. Files over 50 MB: Settings › Allow files up to 4 GB…, answer Windows' prompt.

## What it can't do

- No offline copy, no sync: the drive needs the network. A WebDAV drive is also slower than a local folder.
- WebClient's limits stay Windows': 50 MB per file until raised, 4 GB at most.
- Nothing is verified on a real PC yet: the Win32 calls (mapping, the Explorer label and icon keys, the
  Settings window, the tray) are untested; the sign-in and the pure logic are covered by unit tests.
- Plain HTTP (an install without HTTPS) is refused, except `localhost` for development.

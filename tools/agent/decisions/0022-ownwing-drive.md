# 0022 · OwnWing Drive: Files in Finder and File Explorer, from the menu bar

Date: 2026-12-09 · Status: accepted (owner's decision, 2026-12-09) · Amends: 0021 (a computer's one
native integration gets an app of its own)

The owner, in their words: the Mac and Windows apps should only be for WebDAV, to access files; it
should use the OwnWing logo, sit in the top bar, have a quit option and the settings WebDAV needs.

0021 left a computer with the web apps and Files over WebDAV through the system's own tools: Finder ›
Connect to Server, Windows' Map network drive, with an app password made by hand. That works, but it
is a page of steps (make an app password, copy it, type an address, tick boxes, raise a Windows
limit in the registry), and nothing says the drive is OwnWing's.

## Decision

- **OwnWing Drive** (`clients/drive/`) is a small app for the Mac and for Windows whose only job is
  the Files drive. It is not a client in 0021's sense: it draws no app's screens and holds no
  feature, so `tools/agent/parity.md` keeps three columns and every feature is still built for the
  web, the iPhone and Android.
- **Where it lives:** OwnWing's mark in the menu bar (Mac) or the notification area (Windows). Its
  menu: the state ("Connected as alice"), Open in Finder / File Explorer, Connect or Disconnect, Open
  Files on the web (Mac), Settings…, Quit OwnWing Drive. Settings: the account (sign in, sign out),
  connecting when it starts, opening at login / with Windows, the version; on Windows also the
  drive letter and Windows' file-size limit (50 MB by default, raised to 4 GB with the
  administrator's OK).
- **Sign-in is OwnWing's** (AGENTS.md § Rules): the system browser, code + PKCE at a loopback
  address on any port (RFC 8252 § 7.3), as client `ownwing-drive` (`apps/auth`, a native client like
  the phones'). The computer gets its own device session ("Alex's Mac", kind `mac` or `windows`),
  listed and signed out with the person's devices. With a sign-in made moments before (`max_age=0`;
  OwnWing counts an `ownwing-drive` token as fresh for two minutes after it, the phones still need
  their step-up) it makes its own **app password** for Files, read and write, named for the
  computer, and keeps it with the refresh token in the Keychain or Credential Manager. Signing out
  revokes both.
- **The drive is the system's own WebDAV** at `https://files.<domain>/OwnWing/` (NetFS on the Mac,
  `WNetAddConnection2` on Windows): the same mount as by hand (`docs/computers.md`), nothing kept on
  the computer, nothing new on the server.
- **Built here:** the Mac app is a Swift package (`DriveCore` on OwnWingCore for `t()` and PKCE,
  tested with `swift test`; the SwiftUI app) bundled and signed by `clients/drive/scripts/mac.sh`;
  the Windows app is Rust on Win32, cross-compiled with MinGW in Docker
  (`clients/drive/scripts/windows.sh`). Both translate into OwnWing's 54 languages (catalogs
  `drive-mac`, `drive-windows`). Check area `drive`; `tools/scripts/agent/mac.sh drive`.

## Why

The owner wants the laptop's drive to be one click and recognisably OwnWing's, without bringing
back what 0021 removed: a second copy of every screen. An app that only signs in and mounts is a
few hundred lines on each system, has nothing to keep in step with the web and the phones, and
leaves the server unchanged.

## What it doesn't do

Files on demand and offline copies (a WebDAV mount opens files over the network; `rclone bisync`
keeps a folder, `docs/sync-clients.md`), Calendar and Contacts (CalDAV and CardDAV, set up as
before), or a custom icon on the mounted volume: macOS names a WebDAV volume after the last part of
its address and has no option to change it or its icon, so Files' WebDAV is at `/OwnWing/` (it was
`/dav/` until 2026-12-09, when Finder showed the drive as `dav`); Windows' label and icon for the
mapped drive are set in the person's registry.

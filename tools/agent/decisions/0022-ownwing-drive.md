# 0022 · OwnWing Drive: Files in Finder and File Explorer, from the menu bar

Date: 2026-12-09 · Status: accepted (owner's decision, 2026-12-09) · Amends: 0021 (a computer's one
native integration gets an app of its own)

The owner, in their words: the Mac and Windows apps should only be for WebDAV, to access files; it
should use the OwnWing logo, sit in the top bar, have a quit option and the settings WebDAV needs.
Then, the same day, on seeing the drive in Finder: it should appear like Nextcloud and iCloud Drive,
with the logo.

0021 left a computer with the web apps and Files over WebDAV through the system's own tools: Finder ›
Connect to Server, Windows' Map network drive, with an app password made by hand. That works, but it
is a page of steps (make an app password, copy it, type an address, tick boxes, raise a Windows
limit in the registry), and nothing says the drive is OwnWing's: a network drive is listed under the
server's name with a generic icon, and neither system lets an app change that.

## Decision

- **OwnWing Drive** (`clients/drive/`) is a small app for the Mac and for Windows whose only job is
  the Files drive. It is not a client in 0021's sense: it draws no app's screens and holds no
  feature, so `tools/agent/parity.md` keeps three columns and every feature is still built for the
  web, the iPhone and Android.
- **Where it lives:** OwnWing's mark in the menu bar (Mac) or the notification area (Windows). Its
  menu: the state ("In Finder as alice"), Open in Finder / File Explorer, Open Files on the web,
  Settings…, Quit OwnWing Drive. Settings: the account (sign in, sign out), opening at login / with
  Windows, the version.
- **The drive is the system's own cloud-storage place**, as iCloud Drive, OneDrive and Nextcloud
  are: "OwnWing" with OwnWing's mark under Locations in Finder (a File Provider extension, the
  iPhone's own `clients/ios/FileProvider` built for the Mac) and in File Explorer's navigation pane (a
  Cloud Files sync root, `%USERPROFILE%\OwnWing`). Files are placeholders until opened; what the
  person changes there goes through Files' API (the same `ops` as the web, a delete to the trash),
  and Files' event stream keeps it current. The Vault never shows.
- **Sign-in is OwnWing's** (AGENTS.md § Rules): the system browser, code + PKCE at a loopback
  address on any port (RFC 8252 § 7.3), as client `ownwing-drive` (`apps/auth`, a native client like
  the phones'). The computer gets its own device session ("Alex's Mac", kind `mac` or `windows`),
  listed and signed out with the person's devices. It reaches Files as the iPhone does: its access
  token exchanged (RFC 8693) for Files' OwnWing token, traded at Files' `/api/auth/phone` for a
  session it renews while it runs; the refresh token in the Keychain or Credential Manager. No app
  password, nothing new on the server.
- **Built here:** the Mac app is an Xcode project (`clients/drive/mac/project.yml`, XcodeGen: the
  SwiftUI app, `DriveCore` on OwnWingCore tested with `swift test`, and the File Provider extension)
  built by `clients/drive/scripts/mac.sh`; the app and its extension share a keychain group and an
  app group, so a working build is signed with an Apple team. The Windows app is Rust on Win32 with
  the Cloud Files API, cross-compiled with MinGW in Docker (`clients/drive/scripts/windows.sh`). Both
  translate into OwnWing's 54 languages (catalogs `drive-mac`, `drive-windows`). Check area `drive`;
  `tools/scripts/agent/mac.sh drive`.

## Why

The owner wants the laptop's drive to be one click and recognisably OwnWing's, without bringing
back what 0021 removed: a second copy of every screen. The phone's File Provider and Files' API
already do everything a cloud-storage place needs, so the Mac reuses them and Windows follows the
same model; nothing has to be kept in step with the web beyond what the iPhone already is.

## What it doesn't do

Calendar and Contacts (CalDAV and CardDAV, set up as before), a folder synced in full ahead of time
on the Mac (`rclone bisync` keeps one, `docs/sync-clients.md`), or Linux (WebDAV by hand,
`docs/computers.md`).

## History

The first OwnWing Drive (2026-12-09, the same day) mounted Files' WebDAV with its own app password
(OwnWing counted an `ownwing-drive` token as fresh for two minutes after its sign-in to allow it).
Finder listed it under the server's name with a generic icon, which is why the owner asked for the
File Provider; the WebDAV mount, the app password and that freshness rule went with it. Files'
WebDAV moved from `/dav/` to `/OwnWing/` on the way, and stays there for mounting by hand.

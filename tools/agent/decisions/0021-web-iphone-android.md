# 0021 · Three clients: the web, the iPhone and Android

Date: 2026-12-08 · Status: accepted (owner's decision, 2026-12-08, for version 0.2.1); amended by 0022 (OwnWing Drive) · Supersedes:
0018 (the Mac app), the Windows sync app of 0011 · Amends: 0004 (the Apple app has one target again),
0011 (its Mac and Windows apps), 0014 (`clients/` holds ios, android and the installer), 0017 (its
WinUI 3 renderer)

The owner, in their words: it's too much to maintain all of them at once.

Until now OwnWing had five clients: the web apps, the iPhone app, the Android app, the Mac app
(the iPhone's code in a second target, `OwnWingMac`, 0018) and a Windows sync app (a Rust engine
putting Files in File Explorer, clients/desktop/). Every feature was built, checked and kept in
step on each, with a parity column for each, and every release built, signed and shipped each.

## Decision

- **OwnWing's clients are the web apps, the iPhone app and the Android app.** Nothing else.
  `clients/` holds `ios`, `android` and the installer; the Apple project builds the iPhone app alone.
- **A computer uses the web apps.** On a Mac, a Windows PC or a Linux desktop, every app is the web
  app in a browser: they stay first-class, as they always were.
- **The one native integration on a computer is Files over WebDAV,** with the system's own tools:
  Finder › Go › Connect to Server, Windows' Map network drive (or a WebDAV client), GNOME Files, KDE,
  `davfs2`, rclone. The address is `https://files.<domain>/dav/`, signed in with an app password for
  Files (`docs/computers.md`). The computer's calendar and contacts apps keep CalDAV and CardDAV
  (`docs/sync-clients.md`).
- **"One product on every system"** means the web, the iPhone and Android: `tools/agent/parity.md` has
  those three columns, and the agent material, the docs and ownwing.app name those three.
- **Removed in the same change** (no legacy): the `OwnWingMac` target and its frame (clients/ios/Mac/),
  the Mac builds of the File Provider and the shared packages, `mac.sh`'s Mac-app commands, the Mac
  release builds (the `.dmg`, the Mac App Store build, Sparkle's appcast) and their secrets;
  clients/desktop/ (the Rust sync engine and the Windows app), its check area, its catalog, its
  OwnWing sign-in client (ownwing-desktop), the Windows installer and its signing; docs/mac.md,
  docs/windows.md and tools/agent/trees/desktop.md.

## Why

Five clients meant every feature five times, five sets of screenshots, five builds to sign in each
release, for one maintainer and their agents. The laptop already had the web apps, used daily and
kept first-class (`AGENTS.md` § Rules); what the Mac and Windows apps added beyond them was mostly Files
on the computer's own disk, and WebDAV gives the drive to Finder, Explorer and Linux with no client of
ours. Three clients is what can be kept equal.

## What a computer loses

Files on demand (a file downloaded when opened, kept offline when asked) and the Mac's menu-bar live
timer. A WebDAV mount opens files over the network; `rclone bisync` keeps a chosen folder on the
computer (`docs/sync-clients.md`). If a desktop client comes back, it is a new decision, built on the
same contracts.

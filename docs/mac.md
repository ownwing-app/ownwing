# OwnWing for Mac

OwnWing for Mac puts your OwnWing files in Finder, like iCloud Drive: an **OwnWing** place in
Finder's sidebar with everything in your Files drive. Files download when you open them; what you
change, add or delete there goes back to your OwnWing.

It needs macOS 14 (Sonoma) or later and an OwnWing account with the Files app.

## Install

Today you build it yourself: [Building it yourself](#building-it-yourself) below. The Mac App Store
build and a signed, notarized `.dmg` download are coming soon.

If your install makes its own certificates (the default without Let's Encrypt), trust its root
first: `./ownwing ca` shows how (one command on a Mac).

## Sign in

1. Open OwnWing: its icon appears in the menu bar.
2. Type your OwnWing ID address (the one you sign in at, like `https://id.example.com`) and choose
   **Sign in**.
3. OwnWing ID opens in a browser window: sign in as usual (Touch ID, or your passcode).
4. **OwnWing** appears in Finder's sidebar.

Your Mac is listed with your devices in your OwnWing account; signing it out there signs the app out.

## What syncs

- Everything in **My Drive**. Files appear right away but download only when opened; choose
  **Download Now** or **Keep Downloaded** in Finder to keep them on the Mac, **Remove Download** to
  free the space.
- Changes both ways: what you edit, add, rename, move or delete in Finder goes to Files (deleted items
  go to Files' trash, never deleted for good); changes made elsewhere show up in Finder within seconds.
- **Conflicts:** when a file changed on your Mac and somewhere else at the same time, both are kept:
  yours as a copy named with your Mac's name, like `Report (Alex's MacBook).pdf`.
- **Pause syncing** from the menu-bar icon stops sending and receiving until you resume.
- **Folders shown in Finder**: untick a folder at the top of My Drive to leave it out of this Mac.
- Read-only app folders (an app's own folder in Files) open but can't be changed.

## Updating

The app doesn't update itself yet. Build the newer version the same way (pull the repository and run
the steps under [Building it yourself](#building-it-yourself) again); the signed download and the App
Store build, when they arrive, will update the usual way.

## Sign out

Menu-bar icon › **Sign out**. OwnWing leaves Finder's sidebar and its downloaded copies are removed
from the Mac; your files stay in OwnWing.

## Calendar, Reminders and Contacts

The Mac's own Calendar, Reminders and Contacts sync with OwnWing through a profile: OwnWing ID ›
Sign-in & security › This Mac opens it, and System Settings › General › Device Management installs
it (also from the iPhone app's same page). By hand: [sync-clients.md](sync-clients.md).

## Without the app

Finder can also open Files over WebDAV with an app password (Go › Connect to Server), without files
on demand: [sync-clients.md](sync-clients.md).

## Building it yourself

From the repository, on a Mac with Xcode, [rustup](https://rustup.rs) and XcodeGen
(`brew install xcodegen`):

```sh
cd clients/desktop/mac
cp Config.example.xcconfig Config.xcconfig   # your bundle id prefix and Apple team
scripts/build-engine.sh                      # the sync engine, arm64 + x86_64
xcodegen generate
open OwnWingMac.xcodeproj
```

A File Provider needs a paid Apple Developer membership (an app group and keychain sharing); a free
Personal Team builds the app but can't sign the Finder extension. The coming App Store build will run
in Apple's sandbox, and the download will be signed with a Developer ID and notarized.

# OwnWing for Windows

OwnWing for Windows puts your OwnWing files in File Explorer, like OneDrive: an **OwnWing** folder
(`%USERPROFILE%\OwnWing`) with everything in your Files drive. Files download when you open them; what
you change, add or delete there goes back to your OwnWing.

It needs Windows 10 (version 1809) or Windows 11, and an OwnWing account with the Files app.

## Install

Today you build it from source: [Building it yourself](#building-it-yourself) below (on Linux with
Docker, or on Windows with Rust). The installer on GitHub releases, and a `winget` package, are coming
soon; the installer won't be code-signed at first, so Windows SmartScreen may warn once (**More
info › Run anyway**).

If your install makes its own certificates (the default without Let's Encrypt), trust its root
first: `./ownwing ca` exports `ownwing-root-ca.crt`; double-click it › Install Certificate › Local
Machine › Trusted Root Certification Authorities.

## Sign in

1. Start OwnWing: its icon appears in the notification area (by the clock), and your browser opens.
2. Type your OwnWing ID address (the one you sign in at, like `https://id.example.com`) and choose
   **Continue**.
3. Sign in at OwnWing ID as usual (Windows Hello, or your passcode). The page says you can close it.
4. The OwnWing folder fills with your files.

Your PC is listed with your devices in your OwnWing account; signing it out there signs the app out.
The sign-in is kept in Windows' Credential Manager.

## What syncs

- Everything in **My Drive**. Files appear right away (a cloud icon) and download when opened.
  Right-click › **Always keep on this device** keeps a file or folder downloaded; **Free up space**
  makes it online-only again.
- Changes both ways: what you edit, add or delete in the OwnWing folder goes to Files (deleted items
  go to Files' trash, never deleted for good); changes made elsewhere arrive within seconds.
- **Conflicts:** when a file changed on your PC and somewhere else at the same time, both are kept:
  yours as a copy named with your PC's name, like `Report (DESKTOP-1).pdf`.
- **Pause syncing** from the icon's menu stops sending and receiving until you resume.
- **Folders on this PC**: untick a folder at the top of My Drive to leave it out of this PC (its local
  copy goes; it stays in OwnWing).

## Updating

The app doesn't update itself yet. Build the newer version again from the repository (or, once the
installer is on GitHub releases, run the newest release's installer over the old one).

## Sign out

The icon's menu › **Sign out**. The folder stops syncing and is no longer an OwnWing folder; what
was downloaded stays where it is.

## Without the app

Explorer can map Files as a network drive over WebDAV with an app password, without files on
demand; Thunderbird and Outlook add-ins take Calendar and Contacts: [sync-clients.md](sync-clients.md).

## Building it yourself

From the repository, on Linux with Docker (no Windows needed):

```sh
clients/desktop/scripts/windows.sh      # OwnWing.exe for x86_64-pc-windows-gnu
```

Or on Windows with Rust: `cd clients/desktop` and `cargo build --release -p ownwing-windows`.

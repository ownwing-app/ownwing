# On a computer

On a Mac, a Windows PC or a Linux desktop, OwnWing is its web apps: open your OwnWing address
(`https://ownwing.example.com`) in any browser, sign in, and Home leads to each app. Two things also
reach the computer's own apps:

- **Your Files drive** in Finder or File Explorer, as iCloud Drive or OneDrive are: on a Mac or a
  Windows PC with **OwnWing Drive** (below). Or as a network drive over WebDAV, by hand, also on
  Linux, with an **app password** ([sync-clients.md](sync-clients.md) § App passwords).
- **Calendar, Reminders and Contacts** in the computer's own calendar and contacts apps, over CalDAV
  and CardDAV ([sync-clients.md](sync-clients.md)). On a Mac, OwnWing › Sign-in & security › App
  passwords › **Set up this Mac** adds them in one go; Thunderbird, GNOME and KDE take the addresses.

## OwnWing Drive (Mac and Windows)

OwnWing Drive puts **OwnWing**, with its mark, in Finder's sidebar under Locations or in File
Explorer's navigation pane, beside iCloud Drive or OneDrive, and keeps OwnWing's mark in the menu bar
(Mac) or beside the clock (Windows). Download it from the
[latest release](https://github.com/ownwing-app/ownwing/releases/latest): `OwnWing-Drive-<version>.zip`
for a Mac (macOS 14 or later; unzip it and move OwnWing Drive to Applications) or
`OwnWing-Drive-<version>.exe` for Windows 10 or 11.

1. Open it: OwnWing's mark appears in the menu bar, and Settings opens.
2. Type your OwnWing address, the one you sign in at in a browser (`ownwing.example.com`), and
   choose **Sign in with OwnWing**. Your browser opens OwnWing's sign-in.
3. Back in OwnWing Drive, **OwnWing** appears in Finder or File Explorer, and a Finder window opens on it.

Your drive is there as it is on the web, folder by folder: a file downloads when you open it (Finder
or Explorer can remove downloads again to free up space; on Windows, **Always keep on this device**
keeps one), and what you add, rename, move or delete there happens in Files (a delete goes to Files'
trash). It works wherever the computer reaches your OwnWing, as the iPhone's Files app does. The
Vault never shows, and folders an app manages for you are read-only.

The computer signs in like a phone: it appears in OwnWing › Sign-in & security › Devices, where you
can sign it out. Its menu: Open in Finder (or File Explorer), Open Files on the web, Pause syncing (Windows),
Settings…, Quit. Settings: sign out (OwnWing leaves Finder or Explorer, with what it downloaded), open at login
(Start with Windows), the version. OwnWing is in Finder or Explorer while OwnWing Drive runs:
quitting it uploads what was waiting and takes OwnWing out, and opening it brings OwnWing back. If
the computer's sign-in has ended (signed out from Devices), Settings opens to sign in again. Your install's certificate must be trusted first if it uses
OwnWing's own authority (below).

Neither build is signed by Apple or Microsoft yet: the first time, macOS says it can't check the
app (System Settings › Privacy & Security › **Open Anyway**), and Windows SmartScreen asks (**More
info › Run anyway**). On a Mac, OwnWing in Finder also needs a copy signed with an Apple team, which
the download isn't yet: build it on your Mac with Xcode (`clients/drive/README.md`) until it is.

## Files as a drive, by hand

Your Files drive is at **`https://files.example.com/OwnWing/`**, with your domain in place of
`example.com` (and `:<port>` after the name if HTTPS isn't on 443). Sign in with your OwnWing
username (not your email) and an app password for **Files**: make one named for the computer in
OwnWing › Sign-in & security › App passwords, read and write (a read-only one lists and downloads,
nothing else).

You see the drive as it is on the web: the Vault never shows, folders an app manages for you are
read-only, a file you save over keeps what it had as an earlier version, and a delete goes to Files'
trash. Activity says "through WebDAV" with the app password's name. Files open over the network;
nothing is kept on the computer, and Finder shows the drive under the server's name. For a folder kept on the computer and synced both ways, use
`rclone bisync` ([sync-clients.md](sync-clients.md) § Keep a folder in step).

### Your install's certificate

With Let's Encrypt (`OWNWING_ACME_EMAIL`) there is nothing to do. With OwnWing's own certificate
authority (the default), the computer must trust its root first, or the connection is refused (Windows)
or warns each time (Finder, GNOME): on the server, `./ownwing ca` writes `ownwing-root-ca.crt` and prints
the command for each system:

| System | Trust the root |
|---|---|
| macOS | `sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain ownwing-root-ca.crt`, or open it in Keychain Access › Get Info › Trust › Always Trust |
| Windows | `certutil -addstore -f ROOT ownwing-root-ca.crt`, as administrator (or double-click it › Install Certificate › Local Machine › Trusted Root Certification Authorities) |
| Debian, Ubuntu | `sudo cp ownwing-root-ca.crt /usr/local/share/ca-certificates/ownwing.crt && sudo update-ca-certificates` |
| Fedora, Arch | `sudo trust anchor --store ownwing-root-ca.crt` |

### macOS: Finder

1. Finder › Go › **Connect to Server** (⌘K).
2. `https://files.example.com/OwnWing/` › Connect.
3. Registered User: your username and the app password (Keychain can remember it).

The drive appears under Locations in Finder's sidebar. Finder locks a file while an app has it open;
the lock ends when the app closes it, and after an hour at most. To connect again at login, drag the
mounted drive into System Settings › General › Login Items.

### Windows: a network drive

1. File Explorer › This PC › **Map network drive**.
2. Folder: `https://files.example.com/OwnWing/`; tick **Connect using different credentials**.
3. Your username and the app password.

Or in a terminal: `net use Z: https://files.example.com/OwnWing/ /user:alice *` (it asks for the app
password). Windows only accepts WebDAV over HTTPS with a certificate it trusts (above), and its
WebClient service refuses files over 50 MB until you raise `FileSizeLimitInBytes` under
`HKLM\SYSTEM\CurrentControlSet\Services\WebClient\Parameters` (to `4294967295`), then restart the
WebClient service. A WebDAV client such as WinSCP or Cyberduck connects to the same address
without either limit.

### Linux: GNOME Files, KDE, davfs2

- **GNOME Files**: Other Locations › Connect to Server › `davs://files.example.com/OwnWing/`, then your
  username and the app password. Or Settings › Online Accounts › Calendar, Contacts and Files, with
  Files at `https://files.example.com/OwnWing/`.
- **KDE Dolphin**: `webdavs://files.example.com/OwnWing/` in the address bar.
- **davfs2**, a mount every program sees, at login or by hand:

  ```sh
  sudo apt install davfs2                 # or dnf, pacman; let users mount it when asked
  sudo usermod -aG davfs2 "$USER"         # then sign out and in again
  mkdir -p ~/OwnWing ~/.davfs2
  echo 'https://files.example.com/OwnWing/ alice <app password>' >> ~/.davfs2/secrets
  chmod 600 ~/.davfs2/secrets
  # /etc/fstab, one line:
  # https://files.example.com/OwnWing/ /home/alice/OwnWing davfs user,noauto,_netdev 0 0
  mount ~/OwnWing
  ```

  davfs2 trusts the system's roots; if it still asks about the certificate, copy
  `ownwing-root-ca.crt` to `/etc/davfs2/certs/` and add `trust_ca_cert ownwing-root-ca.crt` to
  `/etc/davfs2/davfs2.conf`.

## Away from home

The drive and the calendars reach the same addresses wherever the computer can reach your server:
at home, or over a tailnet ([tailnet.md](tailnet.md)).

# The Mac app

OwnWing for Mac is the whole of OwnWing in a native Mac app: Home and its search, Photos, Files,
Notes, Calendar, Reminders, Contacts, your extensions, Settings, and OwnWing in Finder's sidebar.
It is the iPhone app's twin, built from the same Swift code (decision 0018), with a Mac's own frame:
a sidebar, the toolbar, menus and keyboard shortcuts, as many windows as you like, Settings in the
app menu, and an extension's live timer in the menu bar. It talks only to your server.

Today you build your own copy from the source, signed with your own Apple account: the rest of this
page. A signed, notarized download on each GitHub release and the Mac App Store build come with the
release pipeline (`docs/releasing.md`).

## What you need

- A Mac on **macOS 26** with **Xcode 26** or newer, and [XcodeGen](https://github.com/yonaskolb/XcodeGen):
  `brew install xcodegen`. The Xcode project is generated from `clients/ios/project.yml`.
- Your Apple account added to Xcode (Xcode › Settings › Accounts). A free Apple ID works on your own
  Mac. Without an account the script still builds and signs the app with your Apple Development
  certificate, for this Mac only, but then OwnWing in Finder, Sign in with Touch ID and the Touch ID
  step-up key are off (they need a provisioning profile).
- An OwnWing the Mac can reach, on a real domain (`ownwing.example.com`).

## Build and install

The same bundle id and team as the iPhone app (`clients/ios/Config.xcconfig`, from
`Config.example.xcconfig`; [iphone.md](iphone.md) § 1). Then, on the Mac:

```bash
clients/ios/scripts/install-on-mac.sh
```

It generates the project, builds a Release copy, signs it, puts it in `/Applications` (replacing
an older OwnWing) and opens it. Run it again to update. In Xcode instead: `cd clients/ios &&
scripts/extensions.sh && xcodegen generate && open OwnWing.xcodeproj`, then run the **OwnWingMac**
scheme.

If your install makes its own certificates (the default without Let's Encrypt), trust its root
first: `./ownwing ca` shows how (one command on a Mac).

## First launch

1. Type your OwnWing's address (the one you sign in at in a browser) and choose **Continue**.
2. Sign in with your username and passcode (and your two-step code if you use one). **Use Touch ID
   next time** keeps the passcode on this Mac behind Touch ID.
3. Touch ID (or your Mac's password) opens OwnWing from then on, and again after five minutes away.

Your Mac is listed with your devices in Settings › Devices; signing it out there signs the app out.

## What it shows

- **The window**: the sidebar holds Home, then your apps as Home groups them (Workspace, More apps).
  An app OwnWing lists without a Mac module opens in your browser. Each window keeps its own place;
  **File › New Window** (⌘N) opens another.
- **Home**: the same page as on the web, the iPhone and Android: the greeting, one search across your
  apps, Today and your apps.
- **Each app** with its own screens, as on the iPhone: its tabs sit in the toolbar.
- **Extensions** draw their screens from the data they send, as on the iPhone and Android; an
  extension whose compiled iPhone module also builds for the Mac (`"mac": true` in its manifest) runs
  that module.
- **Settings** (OwnWing › Settings…, ⌘,): your account, your apps, sign-in and security, this Mac,
  the server; **Your Account…** opens your profile.
- **Menus and shortcuts**: **Go** › Home (⌘1) and each app (⌘2…), **View** › the sidebar,
  **OwnWing** › Sign Out of OwnWing.
- **The menu bar**: while an extension runs a live activity (Pomodoro's timer), its glyph and
  counter sit in the menu bar; click it for the title, the progress and its buttons, which work
  without opening the window. Its alerts arrive as notifications, with the same buttons.

## OwnWing in Finder

**OwnWing** appears in Finder's sidebar with your Files drive, like iCloud Drive, once Files is
connected. Files download when you open them (**Download Now**, **Keep Downloaded** and **Remove
Download** are Finder's); what you change, add, rename, move or delete there goes back to Files
(deleted items go to Files' trash). The Vault is never listed. It needs a build signed with your
Apple account (Xcode › Settings › Accounts), not the account-less one.

## Not on the Mac yet

The iPhone's phone-only parts stay on the phone: backing up the phone's photo library and Free up
space, the document scanner, Live Text in the photo viewer, the share sheet's Save to OwnWing.
`tools/agent/parity.md` lists each with its date.

## Calendar, Reminders and Contacts in the Mac's own apps

The Mac's own Calendar, Reminders and Contacts sync with OwnWing through a profile: Settings › This
Mac › Calendars, Reminders & Contacts opens it in Safari, and System Settings › General › Device
Management installs it. By hand: [sync-clients.md](sync-clients.md).

## When something goes wrong

- **The build says "No Accounts"**: Xcode has no Apple account; add it in Xcode › Settings ›
  Accounts, or let the script sign for this Mac only (it does by itself, without Finder).
- **"OwnWing can't be opened"**: a copy signed by a free Apple ID stops opening after a while; run
  the script again.
- **Can't reach the server**: check the address, and that the Mac trusts your server's certificate.

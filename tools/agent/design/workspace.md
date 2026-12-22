# The full workspace: everything OwnWing adds before launch

Status: **accepted** (owner, 2026-12-03, every choice in § 13). This is the launch's scope:
nothing else gets added before the launch, and everything in it ships on the web, the iPhone and
Android (§ 11). Decision record: `tools/agent/decisions/0011-the-launch-workspace.md`.
Decision 0021 (2026-12-08) supersedes its Mac and Windows apps (§ 10 and their distribution in § 11): OwnWing's
clients are the web, the iPhone and Android, and a computer mounts Files over WebDAV (`docs/computers.md`).

The owner's brief (2026-12-03): OwnWing is a **local cloud**, an alternative to Google Workspace,
Nextcloud and iCloud on the household's own server. Finish every app so it has everything people
expect from those three, then publish it (open source, Product Hunt) for people to use fully on
their own devices: iPhone, Android, Mac and Windows. **Left out on purpose:** off-site backup (the
local server is the copy for now; `./ownwing backup` to a local disk stays), email (nothing local
needs it) and video calls.

## 1. Where OwnWing stands

| What people expect | Google | iCloud | Nextcloud | OwnWing today | At launch |
|---|---|---|---|---|---|
| One sign-in, Face ID, family accounts | ✅ | ✅ | ✅ | ✅ OwnWing | ✅ + app passwords for sync clients (§ 3.1) |
| Files, shared folders, links | Drive | iCloud Drive | Files | ✅ phase 1; sharing not yet | ✅ every phase (§ 7) |
| Files in the computer's and phone's file browser | ✅ | ✅ | ✅ | — | ✅ Mac and Windows apps, iPhone Files app, Android, WebDAV (§ 7, § 10) |
| Photos with backup, search, faces, places | Photos | Photos | Memories | ✅ | ✅ + shared albums, the family library (§ 8) |
| Calendar, synced to the phone's own app | Calendar | Calendar | Calendar | — | ✅ **Calendar** (§ 4) |
| Reminders and to-dos | Tasks | Reminders | Tasks | — | ✅ **Reminders** (§ 4) |
| Contacts, synced to the phone | Contacts | Contacts | Contacts | — | ✅ **Contacts** (§ 5) |
| Notes | Keep | Notes | Notes | — | ✅ **Notes** (§ 6) |
| Search across every app | ✅ | Spotlight | ✅ unified search | per app | ✅ one search (§ 3.5) |
| A phone app on iPhone and Android | ✅ | iPhone | ✅ | iPhone, built yourself | ✅ iPhone (App Store), Android (GitHub, F-Droid) (§ 12) |
| Email, video calls, off-site backup | ✅ | ✅ | ✅ | — | — (out, § 12) |

## 2. The apps

The core grows from OwnWing, Photos and Files to seven apps: every install runs them.

| App | Replaces | Web | iPhone | Android |
|---|---|---|---|---|
| **Calendar** | Google Calendar, iCloud Calendar, Nextcloud Calendar | `calendar.<domain>` | native module + the iPhone's own Calendar, synced | native module + Android's own calendar, synced |
| **Reminders** | Google Tasks, iCloud Reminders, Nextcloud Tasks | `reminders.<domain>` | native module + the iPhone's own Reminders, synced | native module + Android's task providers, synced |
| **Contacts** | Google, iCloud and Nextcloud Contacts | `contacts.<domain>` | native module + the iPhone's own Contacts, synced | native module + Android's own contacts, synced |
| **Notes** | Apple Notes, Google Keep, Nextcloud Notes | `notes.<domain>` | native module, offline | native module, offline |

Calendar, Reminders and Contacts sync with the phone's own apps as well as having their own
modules: calls and messages show names, the lock screen shows alerts, widgets and Siri work.

## 3. Groundwork every app shares (build first)

### 3.1 App passwords in OwnWing

The sync clients built into phones and computers (CalDAV, CardDAV, WebDAV: the iPhone's Calendar,
Contacts and Reminders, macOS, Windows Explorer, Thunderbird, rclone) can't do OpenID Connect: they
send a username and a password. OwnWing issues those passwords, so no app keeps one and the
one-sign-in rule holds (`packages/contracts/auth/README.md`):

- **One per device, scoped per app:** made in OwnWing › Sign-in & security › App passwords (web,
  iPhone, Android): a name ("Alice's iPhone"), its apps (Calendar, Reminders, Contacts, Files),
  each read or read-write; created behind a step-up, shown once, stored as a slow hash.
- Listed with "last used" and the address it came from; revoked one by one, and all of them with
  the person's sessions when an admin pauses or removes the person.
- Apps check them on OwnWing's internal address (with the key to its internal routes, never through Caddy): a
  username and password in, the person's `sub`, `username` and scopes out (planned: a fixture in
  `packages/contracts/auth/`, cached a minute by the app). Failed attempts are rate-limited per person and
  per address, like sign-in.
- The native apps (iPhone, Android, Mac, Windows) sign in with OwnWing's native flow and never
  need one; they exist for the clients OwnWing doesn't write.

### 3.2 One-tap iPhone and Mac setup

OwnWing serves a configuration profile (`.mobileconfig`) made for the person and the device:
the CalDAV and CardDAV accounts with a fresh app password, and the install's local CA root when
the stack uses `tls internal` (today a separate step, `./ownwing ca`). The OwnWing app's
Settings › This iPhone › Calendar, Reminders & Contacts opens it in Safari; iOS installs it from
Settings. The same profile works on a Mac. Removing it (or revoking the app password) stops the
sync. Android needs no profile: the OwnWing app registers its own sync account (§ 11).

### 3.3 One DAV layer, built in Rust

Calendar and Reminders (CalDAV), Contacts (CardDAV) and Files' phase 5 (WebDAV) speak the same
protocol family: discovery (`/.well-known/caldav`, principals, home sets), `PROPFIND`, `REPORT`,
`sync-collection`, ETags and collection tags, `If-Match`, scheduling inside the install. OwnWing
builds it (owner, 2026-12-03, instead of embedding Radicale, RustiCal or Stalwart): one Rust
library that all four servers use, with the app passwords of § 3.1, OwnWing's sharing (§ 3.4) and
plain files behind it.

### 3.4 One sharing model

Files phase 2 defines sharing (a grant: a person or the family, viewer or editor; Shared with me;
the family space under `<users>/_family/`). Calendar (shared and family calendars), Reminders
(shared lists), Contacts (the family address book), Notes (shared folders and notes) and Photos
(shared albums, the family library) use the same grant shape, the same share sheet on every
device, and the same words. Each app keeps its own grants: no app reads another's data.

### 3.5 One search across the apps

Home on every system (OwnWing's start page, the iPhone's and Android's hub) has one search field.
It asks OwnWing (`GET /api/search`), which asks each app the person can use for its top results
(files, photos, notes, contacts, events, reminders, an extension's own records when its manifest
declares `search`) as that person, and answers them grouped by app. Each app answers from its own
index, with its own permissions, in one shared shape (`packages/contracts/workspace/README.md` § Search).

### 3.6 Storage per person and removing a person for good

From `tools/agent/design/multi-user.md` § Not built yet: each app reports a person's usage to OwnWing,
People shows it with a soft quota, and removing a person for good exports then deletes their data
in every app, the new ones included.

## 4. Calendar and Reminders

Two apps with their own icons and hosts, on one server (`apps/calendar` (planned), Rust + React
like Files), because the iPhone keeps events and reminders in one CalDAV account.

**Calendar** (web, iPhone module, Android module, the same places and words):
- Day, week, month, year and list views; a mini month in the sidebar; today, jump to a date,
  keyboard shortcuts on the web; the week start and time format from the person's language.
- Many calendars with their own colours; show or hide each; all-day and multi-day events;
  repeating events (every repeat rule iOS and Android write, with one occurrence changed or
  deleted); time zones per event; alerts; a location with a map; notes; attachments from Files.
- Drag to create, move and resize; Undo after every change, like Files.
- **Family:** share a calendar with a person or the family (view or edit); one Family calendar
  everyone sees; invite people in the household to an event, who accept or decline in OwnWing or
  in the phone's own calendar (scheduling inside the install: no email); free and busy among the
  household.
- **Outside calendars:** Birthdays (from Contacts), public holidays for the person's country,
  subscriptions to any `.ics` link (read-only, refreshed by the server), import and export `.ics`
  (a Google Takeout or iCloud export goes in as is).
- Search events by title, place and notes.
- Alerts: in the browser while a tab is open; on the phones, the phone's own calendar fires them
  from the synced events (no push server: the cloud stays local).

**Reminders** (web, iPhone module, Android module):
- Lists with colours and icons; smart lists (Today, Scheduled, Flagged, Completed, All).
- A reminder: title, notes, due date and time, repeat, priority, flag, subtasks, a link to an
  event or a file.
- Shared lists with a person or the family; assign a reminder to someone in the household.
- Today's reminders also show in Calendar's day view.

**Storage:** every event and reminder a plain `.ics` file in
`<users>/<username>/Calendar/<calendar>/` (reminders' lists are collections there too), the
family's in `<users>/_family/Calendar/`; an index (SQLite, per person) for date ranges, sync
tokens and search. Files shows the Calendar folder read-only, as any app's managed folder.

**Done when** the acceptance list passes on a real iPhone, an Android phone and a Mac: setup in
one tap, two calendars and a reminders list appear, a change anywhere shows everywhere within a
minute, a repeating event with one changed occurrence survives a round trip, the Family calendar
appears on two people's phones, an invitation accepted on a phone shows in the inviter's browser.

## 5. Contacts

Web (`contacts.<domain>`), iPhone module, Android module, and the phones' own contacts synced:
- Cards with every field iOS and Android write: name parts, photo, company and title, phones,
  emails, addresses, birthday and dates, relations, websites, notes, custom labels.
- Groups (labels) and favourites; search as you type; sort by first or last name.
- Find and merge duplicates.
- Import vCard, Google CSV and Outlook CSV; export vCard and CSV, one card or all.
- The family address book, shared like a calendar (§ 3.4).
- **Linked to Photos:** pick the Photos person for a contact; their face becomes the contact's
  photo, Photos' People shows the contact's name, and a contact opens their photos.
- Birthdays feed Calendar (§ 4).

**Server** (`apps/contacts`, built 2026-12-03): a `.vcf` per card in `<users>/<username>/Contacts/<book>/`,
the family's in `<users>/_family/Contacts/`, an index per person.

## 6. Notes

Web (`notes.<domain>`), iPhone module and Android module, the same places and words:
- Folders (nested), pinned notes, recent, a 30-day trash; list or gallery view.
- **Rich text:** headings, bold, italics, underline, strikethrough, colours, lists, checklists
  (tap to tick), tables, quotes, code, links, dividers; images, files and drawings dropped, pasted,
  or picked from Photos and Files.
- Tags (`#word`); search inside every note, images' text included (Photos' OCR).
- Share a note or a folder with a person or the family (view or edit); **people editing the same
  note at once** see each other's changes and cursors live.
- Version history per note: see and restore an earlier version.
- **Locked notes:** opening one asks for a fresh OwnWing step-up (Face ID or fingerprint on the
  phones). Not encryption (the server can read its disk, as in `tools/agent/design/drive.md` § 2), and
  the app says so plainly.
- Import Google Keep (Takeout), Evernote (`.enex`) and Markdown folders; export a note or a
  folder as Markdown or PDF.
- On the phones: offline reading and writing with sync on reconnect, **scan documents** into a
  note with the camera, "Add to Notes" in the share sheet.

**Server** (`apps/notes` (planned), Rust + React): notes live in a database (owner, 2026-12-03,
for rich text), one per person under the app's data, with their attachments beside it; counted in
the person's storage (§ 3.6), in `./ownwing backup`, and in a person's export. Each note is a
shared rich-text document (a CRDT) so live editing, offline phones and versions merge the same way.

## 7. Files: every phase

`tools/agent/design/drive.md` § 2 is the feature list; every phase ships before the launch, on the web,
the iPhone and Android:
- **P2 Sharing:** with people and the family, Shared with me, the family space, links (expiry,
  password, downloads off) that open **on the home network and the tailnet only**, upload-only
  links, activity.
- **P3 Versions and search:** versions, comments, words inside documents in search, tags, text and
  Markdown edited in place, the Vault (a folder behind a step-up). **Office previews are light:**
  the server reads `.docx`, `.xlsx`, `.pptx` and the OpenDocument kinds into a simple preview
  (text, headings, lists, tables, sheets, slides with their images) that the web and the phones
  draw natively; no PDF conversion, no office suite in the stack. The iPhone can also hand the file
  to Quick Look.
- **P4 AI**, on the server's own hardware: search by meaning, text in scans (OCR), document types,
  duplicates and similar files, the sensitive-file guard, storage tips, organise suggestions, for
  everyone; **ask your files and summaries** switch on when the server has a GPU.
- **P5 WebDAV:** Finder, Explorer and rclone with app passwords (§ 3.1), file locking, restoring a
  folder from the filesystem's snapshots.
- **P6 Phones:** the iPhone's File Provider (OwnWing in the Files app, keep downloaded, optimise
  storage) and Android's document provider (OwnWing in every app's file picker), scan to PDF, the
  share sheet; every "iOS later" row in `tools/agent/parity.md` § Files (whole-folder uploads, folder
  ZIPs, multi-select, search's date and starred filters). iPhone side done 2026-12-03
  (`tools/agent/design/drive.md` § Log); Android's document provider is later.

## 8. Photos: the family

- **Shared albums:** several household members add photos and videos, everyone sees who added
  what, leave or remove.
- **The family library** (`_family`, like iCloud's Shared Library): move photos into it; everyone
  in the family sees them.
- **Added by itself:** the phone's backup puts photos into the family library when they were taken
  at home or have family members in them (each person turns it on and picks the rules).
- On the web, the iPhone and Android, like the rest of Photos.

## 9. OwnWing, the hub and the phones

- App passwords (§ 3.1) and the setup profile (§ 3.2).
- Storage per person and removing a person for good (§ 3.6).
- **Switching accounts** on a shared phone (iPhone and Android).
- **App Attest** when the iPhone registers its step-up key (Android: key attestation, without
  Google's services); signing out one session from an app (`tools/agent/design/sso.md` § Not yet).
- The "iOS later" rows of `tools/agent/parity.md` § OwnWing (two-step setup, Groups, Apps).
- **Home**, one screen on the web and both phones (2026-12-06, `.claude/skills/ownwing-design/references/home.md`):
  the greeting, one search across the apps (§ 3.5), Today (the next events and reminders due), the
  apps as tiles; nothing else.

## 10. The computers: Mac and Windows apps

- **Mac (decision 0018, 2026-12-06):** the whole of OwnWing, the iPhone app's code in a native macOS
  target (`clients/ios`, `OwnWingMac`): Home, every app, the extensions, Settings, a sidebar, menus and
  shortcuts, the live timer in the menu bar, and OwnWing in Finder's sidebar through the iPhone's File
  Provider built for macOS. It replaced the Rust-engine sync app.
- **Windows:** a sync app on a Rust engine (clients/desktop/) and the Cloud Files API: OwnWing in
  Explorer's navigation pane, placeholders downloaded when opened, "always keep on this device", status
  icons, folders to choose, pause, conflicts kept as a copy with the device's name. A full Windows app
  like the Mac's is not started (decision 0018's follow-ups).

## 11. Android

A native Android app (planned: `clients/android/`), the iPhone app's twin: Kotlin and Jetpack Compose,
**fully native, no web views**, the same rule as the iPhone.
- Everything the iPhone has: the hub, Photos with phone backup, Files, Calendar, Reminders,
  Contacts, Notes, extensions' modules, fingerprint or face step-up, the OwnWing screens.
- Android's own calendar, tasks and contacts synced through an account the app registers (no
  extra sync app needed).
- Parity: `tools/agent/parity.md` gains an Android column; a feature ships on the web, the iPhone and
  Android, or gets a dated "Android later" row. Extensions get an Android module beside their iPhone
  one (the generator and `ownwing-extension-*` skills learn it).

## 12. Ready for people (the launch)

- **Getting the apps** (owner, 2026-12-03): each platform where its people already get apps, and
  GitHub releases for every platform that installs from a download.
  - iPhone: the **App Store**, after a public TestFlight (the owner's Apple Developer account).
    No `.ipa` on GitHub; building your own copy from the source (`docs/iphone.md`) stays possible.
  - Mac: the **Mac App Store** and a **notarized download on GitHub releases**, two builds of the
    same code and bundle id (installing one replaces the other). The App Store build runs in
    Apple's sandbox (the File Provider is made for it); the GitHub build is signed with the
    Developer ID and updates itself (Sparkle).
  - Android: a signed **APK on GitHub releases**, updated from inside the app (it checks the
    releases), and **F-Droid** (built from source: free dependencies only, no Google services).
    OwnWing registers as a verified Android developer, so the APK keeps installing on phones that
    require it for apps from outside Google Play.
  - Windows: an **installer on GitHub releases**, updated from inside the app; unsigned at first
    (SmartScreen warns once), signed later (Microsoft's Trusted Signing); a `winget` package too.
  - One release pipeline: a version tag builds, signs and notarizes the Mac, Android and Windows
    apps, uploads them with their checksums to the GitHub release, and sends the iPhone and Mac
    builds to App Store Connect.
- **The repository goes public with a fresh history:** one clean first commit; the full history
  stays private; the repo renamed to `ownwing`; `packages/contracts/auth/vectors.json` regenerated without
  a real name (`tools/agent/design/ownwing.md` § Public readiness).
- **It works for a family, end to end:** a scratch install with three people (owner, adult, child)
  using every app on the web, an iPhone, an Android phone, a Mac and a Windows PC; every check
  green; the open bugs in `tools/agent/status.md` fixed; the stack's known gaps closed
  (`tools/agent/trees/stack.md` § Known gaps).
- **Every string through `t()`, in English** (other languages on request, decision 0024), accessibility (VoiceOver, TalkBack, keyboard, contrast)
  and a speed pass on every app, light and dark.
- **A security review** of the new surface: app passwords, the DAV endpoints, sharing, links, the
  desktop and Android sign-in.
- **The stack:** profiles for the four new apps, on by default; `./ownwing init` asks which to run;
  OwnWing seeds their applications; a Caddy site each; their folders in `make_dirs`, `backup` and
  `restore`; new variables in `.env.example` and `docs/configuration.md`; a `docs/` guide for
  reaching the install over a tailnet for people who want sync away from home (nothing is opened to
  the internet by default).
- **The launch kit:** the landing page (`docs/site/`, ownwing.app) with the new apps and every
  platform; a docs page per new app and per platform; the README with screenshots (web, iPhone,
  Android, Mac, Windows; light and dark); a launch film made with HyperFrames; made-up demo data an
  install can load (photos, files, notes, events, reminders, contacts); the Product Hunt listing
  (name, tagline, gallery, the maker's first comment).

## Not in this launch

Off-site backup, email, video calls and chat (the owner's brief); end-to-end encryption
(`tools/agent/design/drive.md` § 2); forms; a music or film server (an extension can add one later).

## 13. The owner's choices (2026-12-03)

| Question | Choice |
|---|---|
| New core apps | Calendar, Reminders, Contacts, Notes; nothing opt-in is added |
| Calendar, Reminders and Contacts' server | built in Rust on one DAV layer shared with Files' WebDAV |
| App passwords | one per device, each scoped per app, read or read-write |
| iPhone and Mac setup | a one-tap profile; a manual guide in `docs/` for other clients |
| Phones for Calendar, Reminders, Contacts | full native modules **and** the phone's own apps synced |
| Calendar between people | sharing, a Family calendar, invitations and free/busy inside the house |
| Reminders | its own app (`reminders.<domain>`), same server as Calendar |
| Calendar extras | Birthdays, holidays, `.ics` subscriptions, import and export |
| Contacts | linked to Photos' People; groups, favourites, duplicates, import/export, the family address book |
| Notes | rich text in a database; live editing together; Face ID lock (not encryption); versions, scanning, Keep/Evernote import, Markdown/PDF export |
| Files | P2, P3, P4, P5, P6 all before launch; AI chat only with a GPU; links on the home network and tailnet only; light Office previews, no PDF conversion |
| Photos | shared albums, the family library, added by itself from the phone's backup |
| OwnWing | storage per person, removal for good, account switching on a phone, App Attest |
| Search, Home | one search across apps (through OwnWing); Home shows the greeting, the search, Today and the apps, the same on every system |
| Android | a native app with everything the iPhone has; APK on GitHub and F-Droid |
| Mac | the full app, the iPhone's code in a native macOS target, Finder through the same File Provider (decision 0018) |
| Windows | a native sync app on a Rust engine (Cloud Files API) |
| Distribution | iPhone: the App Store (TestFlight first). Mac: the Mac App Store and a notarized download on GitHub. Android: an APK on GitHub and F-Droid. Windows: an installer on GitHub. One release pipeline for all |
| Git history | a fresh public history |
| Launch kit | landing page, launch film, demo data, Product Hunt listing |
| Coding agents | every app has its own MCP server behind one OwnWing gateway, signed in through OwnWing (`tools/agent/design/mcp.md` § 11) |

Accents and icons for the four new apps come from `ownwing-icons`, tuned beside the others.

## 14. Order of work

Each workstream is its own task in its own worktree, ends with its checks, its parity rows and a
commit, and ships on every platform it touches together.

| # | Workstream | Needs |
|---|---|---|
| A | Groundwork: app passwords and the setup profile (OwnWing), the Rust DAV layer, the sharing shape | — |
| B | Calendar and Reminders (server, web, iPhone) | A |
| C | Contacts (server, web, iPhone), the Photos link | A; birthdays once B is in |
| D | Notes (server, web, iPhone) | the sharing shape (A) |
| E | Files P2 → P6 (web, iPhone) | A for P5 |
| F | Photos: shared albums, the family library | the sharing shape (A) |
| G | OwnWing and the hub: storage, removal, App Attest, account switching, search across apps | A; each app's search answer |
| H | Android: the app's shell and OwnWing first, then each module as its web and iPhone side lands | A; B–G as they land |
| I | Mac and Windows sync apps on the shared engine | E's change stream and P5 |
| K | MCP: OwnWing's sign-in for agents, the gateway at `mcp.<domain>`, each app's own MCP server (`tools/agent/design/mcp.md`) | A; each app as it lands |
| L | Adaptive UI: extensions draw native screens from data, on the web, the iPhone and Android, with no app release (`tools/agent/design/adaptive-ui.md`) | K's extension contract |
| J | The launch: distribution, the public repository, the family run-through, translations, accessibility, security review, the launch kit | everything above |

After A, the workstreams B to I, K and L can run side by side (different files); J comes last.

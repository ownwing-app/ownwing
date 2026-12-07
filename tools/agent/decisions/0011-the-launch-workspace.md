# 0011 · The launch workspace: four new core apps, every device native

Date: 2026-12-03 · Status: accepted (owner's decision, 2026-12-03) · Amends: `tools/agent/design/ownwing.md`
§ Names (the core apps), the parity rule in `AGENTS.md` (an Android column)

OwnWing replaced Google Drive and Photos, but not what people reach for daily on their phones:
a calendar, reminders, contacts, notes. It ran on the web and an iPhone you built yourself, so
Android users, Mac and Windows file sync, and anyone without Xcode were left out. The owner wants
the whole of Google Workspace, Nextcloud and iCloud that matters at home, on every device, before
publishing OwnWing (Product Hunt). Off-site backup, email and video calls stay out: it is a local
cloud.

## Decision

- **Calendar, Reminders, Contacts and Notes join the core** beside OwnWing ID, Photos and Files.
  An option for password and office apps was considered and dropped: nothing opt-in is added.
- **One Rust DAV layer** (CalDAV, CardDAV, WebDAV) is built, not embedded (Radicale, RustiCal and
  Stalwart were weighed), so sharing, the family calendar, invitations inside the house and plain
  files work the OwnWing way. Calendar and Reminders are two apps on one server.
- **App passwords** come from OwnWing ID, one per device and scoped per app, for the clients that
  can't do OpenID Connect; no app keeps one, so the one-sign-in rule holds.
- **Every device is native:** the iPhone gets full Calendar, Reminders, Contacts and Notes modules
  and syncs the phone's own apps too; a **native Android app** (Kotlin, Jetpack Compose, no web
  views) has everything the iPhone has; native **Mac and Windows sync apps** share one Rust engine
  (File Provider, Cloud Files API).
- Parity covers the web, the iPhone and Android: a feature ships on all three or gets a dated
  "later" row.
- Distribution: the iPhone on the App Store (TestFlight first); the Mac on the Mac App Store and as
  a notarized download on GitHub; Android as an APK on GitHub and on F-Droid; Windows as an
  installer on GitHub; one release pipeline builds and signs them all. The public
  repository starts from a fresh history.

The full scope, the owner's choice on each question and the order of work: `tools/agent/design/workspace.md`.

## Consequences

- Two more platforms to keep in parity: every core feature and every extension with a phone
  module gains Android work; the extension generator and skills learn an Android module.
- The core's servers grow from three to six; each new one follows the configuration contract and
  the stack's rules (a profile, a Caddy site, backup and restore).
- `AGENTS.md`, `tools/agent/design/ownwing.md` § Names and `tools/agent/parity.md` change when the first new
  app or the Android app lands, in that change.

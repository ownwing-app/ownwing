# 0019 · Notifications: one feed in OwnWing, every app posts, every system shows it

Date: 2026-12-06 · Status: accepted (owner's request, 2026-12-06: "in all the apps we are missing
the notifications tab where notifications would come from all the apps in a central place, and
also in each app we will get a notifications tab for this single app") · Amends:
`packages/contracts/auth/README.md` (§ Notifications), `docs/extensions.md`, `tools/agent/trees/auth.md`

Nothing told a person that a backup failed, that someone shared a folder with them or that a
reminder was due, unless they opened the app. Each app could have grown its own list; then a
person would have six inboxes and no place to see them together.

## Decision

- **One feed, in OwnWing** (`apps/auth`, `notifications.rs`). It already knows every app and every
  person, holds the events, Home and the search, and every client already asks it. A person's
  notifications are a file of their own (`<data>/notifications/<sub>.json`, mode 600): at most 500,
  read ones older than 30 days and any older than 90 days dropped. Each one names its app, a kind,
  a title and body (in the person's language), a link into the app (a path on its address, made
  absolute like a search hit), read or not, its time, and optional actions (links too). The
  contract is `packages/contracts/notifications/README.md`; the central inbox is that list, a
  per-app place is the same list filtered by `app`. One server answer for every system.
- **Apps post to an internal route, never through the proxy.** `POST /internal/notifications` on
  OwnWing's service address. A core app sends the key to OwnWing's internal routes
  (`X-OwnWing-Internal-Key`, `/run/service/id`, `packages/crates/stack`), now mounted into every
  core app, and names itself (`app`, a core id). An extension holds no key of the stack: it is
  known by its network address, the address its manifest's `service` host resolves to on the
  stack's network (as `stack::proxy` knows the proxy), and posts only as itself, only the kinds its
  manifest's `notifications.kinds` declares. A person who turned an app off in Settings gets
  nothing from it (the post answers `{"kept":false}`). Posting with a `key` replaces that app's
  earlier notification with the same key (one "storage is low", not ten).
- **Each app's own Notifications place reads through its own server** on the web
  (`GET /api/notifications` on the app's address, the person from the app's session), which asks
  OwnWing's internal route for that person and that app only; so no app's page talks to another
  origin and nothing in the CSPs changes. An extension's server does the same with the SDK
  (`@ownwing/sdk/notify`, `ownwing::notify`). The phones and the Mac ask OwnWing directly
  (`/api/notifications?app=`) with their access token, as they do for search.
- **Push without keys we may not have.** Real APNs (an Apple key and the app's push entitlement)
  and FCM (a Firebase project and its `google-services.json`) need credentials tied to one
  developer account; an OwnWing install is self-hosted and many owners have neither. So nothing
  here depends on them: the iPhone and the Mac poll while open (every 60 s) and in background app
  refresh (`BGAppRefreshTask`), the Android app while open and with WorkManager every 15 minutes,
  and each shows a local notification (`UNUserNotificationCenter`, `NotificationManager`) for
  what's new since the last look; the web shows browser notifications (the Notification API) while
  an OwnWing page is open, after the person turned them on in the inbox (never asked on load). The
  per-app switch in Settings › Notifications (on the server) silences an app everywhere. When an
  install has the keys, a push sender can be added behind the same feed: the clients already show
  what the feed holds.
- **The same structure everywhere.** Home has a bell with the unread count opening the inbox
  (grouped by day, each row its app's mark, title, body, time; tap opens it and marks it read;
  Mark all as read; Clear); each app has a Notifications place (the web's sidebar, a tab or screen in
  each phone module, the Mac's sidebar) showing the same rows for that app; Settings ›
  Notifications lists every app with its switch. Android draws it in Material 3 Expressive, the
  Mac in its own frame.

## Consequences

- Every core app's container mounts `/run/service/id` (Photos and Notes did not).
- An extension that posts declares `notifications` in its manifest; one that doesn't is refused.
- Without push keys an alert can arrive up to the platform's background interval late (iPhone:
  when iOS grants a refresh; Android: about 15 minutes). The inbox itself is always current.

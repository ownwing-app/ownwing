# Notifications: one feed, every app posts, every system shows it

OwnWing (`apps/auth`, `server/src/notifications.rs`) keeps each person's notifications; every app
posts into it and every system shows it (`tools/agent/decisions/0019-notifications.md`). The central
inbox is the whole list; an app's own Notifications place is the same list for that app. Times are
milliseconds since 1970. Swift: `OwnWingCore/Notifications.swift`, decoded by
`Tests/CoreTests/NotificationsContractTests.swift`; Kotlin: `core/Notifications.kt`, decoded by
`ContractTests`. Fixtures: `list.json`, `settings.json` (printed by
`tools/scripts/agent/cargo.sh apps/auth/server test dump_fixtures_notifications -- --ignored --nocapture`).

## A notification

```
{"id":"n_…","app":"<client id>","kind":"<word>","title","body"?,"url"?,"time":<ms>,"read":bool,
 "actions"?:[{"id","title","url"}]}
```

- `id` OwnWing's own (`n_` + 16 letters); `app` the client id of the app that posted it (`photos`,
  `files`, `notes`, `calendar`, `reminders`, `contacts`, an extension's id) or `ownwing` for
  OwnWing's own (a new device, an agent connected).
- `kind` one short word the app chooses, lowercase, `.`, `-`, `_` allowed, at most 40
  (`backup.failed`, `share`, `reminder.due`, `round.done`): clients may pick an icon by it.
- `title` (≤ 120 characters) and `body` (≤ 500) already in the person's language.
- `url` where tapping it goes, **absolute** on the app's public origin (the app posts a path, OwnWing
  makes it absolute, as a search hit's): the phones open it in the native module the way they open a
  search hit. Absent: tapping only marks it read.
- `actions` at most three links, each opened the same way (`Try again`, `Open album`).

## The person's list (every client)

OwnWing's own answers come in its envelope, `{"ok":true,"data":…}` (an error `{"ok":false,"error"}`);
the internal routes and each app's relay answer the bare object.

```
GET https://<id host>/api/notifications?app=&since=&before=&limit=
      the browser session, or the phone's access token (Authorization: Bearer)
  → {"items":[…notifications, newest first],"unread":<int>,
     "apps":[{"app","name","url","color"?,"unread":<int>}],"next":<ms>|null}
```

- `app` one app's only (its Notifications place); absent: every app's (the inbox). `unread` counts
  what that view holds; `apps` names every app present in the person's notifications (its launcher
  name, address and colour, `ownwing` for OwnWing's own) with its unread count, in the launcher's
  order: badges and the group headings come from it.
- `limit` 0…100 (default 50; `0`: only the counts, for a badge). `before` the `next` of the last
  page (older ones); `since` only newer than that time (a client polling for what's new).
- Clients group the rows by day (Today, Yesterday, then the date) and show each row's app mark.

```
POST /api/notifications/read    {"ids"?:[…], "app"?}   → {"unread":<int>}   ids absent: all (of that app)
POST /api/notifications/clear   {"ids"?:[…], "app"?}   → {"unread":<int>}   removed for good
```

## Settings › Notifications

```
GET /api/notifications/settings
  → {"apps":[{"app","name","url","color"?,"on":bool}]}    every app the person may use, OwnWing's own first
PUT /api/notifications/settings {"app","on"}  → the same
```

An app turned off posts nothing for that person (the post answers `{"kept":false}`) and its earlier
notifications stay until cleared. Alerts on a device (browser notifications, the phones' local
notifications) are that device's own switch, asked politely (never on load) and kept on the device.

## Posting (the apps, server to server)

On OwnWing's service address only (`http://id:3000`, the stack's network), never through the proxy:

```
POST /internal/notifications
  {"sub","app"?,"kind","title","body"?,"url"?,"actions"?:[{"id","title","url"}],"key"?}
  → 201 {"id","kept":true} | 200 {"kept":false} (the person turned the app off, or has no such app)
  → 400 {"error"} a field out of bounds, 403 {"error":"forbidden"} not an app of the stack
```

- **A core app** sends `X-OwnWing-Internal-Key` (the key to OwnWing's internal routes,
  `/run/service/id`, `packages/crates/stack` `ServiceKey`) and names itself in `app` (a core client id).
- **An extension** holds no key: OwnWing knows it by the connection's address, which must be one its
  manifest's `service` host resolves to on the stack's network. It posts only as itself (`app`
  absent or its own id), only a `kind` its manifest declares (`"notifications": {"kinds":
  {"round.done": "When a round or a break ends"}}`).
- `sub` the person (`owner`, `u_…`); `url` and each action's `url` a path on the app's address (`/a/42`).
- `key` (optional, ≤ 80): a later post of the same app and key replaces the earlier one (marked unread
  again), so a state that repeats ("storage is low") stays one row.
- Kept per person: at most 500 (the oldest dropped), read ones 30 days, any 90 days.

To write the title in the person's language, ask first (cache it a few minutes):

```
GET /internal/notifications/person?sub=&app=     the same credentials
  → {"locale":"fr","on":true}    their chosen language, else the one their browser last asked OwnWing for, else "en"
```

## An app's own Notifications place (the web)

Each app's server answers its own page, same origin, with the person of its session, and relays to
OwnWing for that person and that app only (a core app with its key, an extension by its address):

```
GET  <app>/api/notifications?since=&before=&limit=   → the list above, for this app
POST <app>/api/notifications/read   {"ids"?}         → {"unread"}
POST <app>/api/notifications/clear  {"ids"?}         → {"unread"}

GET  /internal/notifications?sub=&app=&since=&before=&limit=   OwnWing's side of it
POST /internal/notifications/read   {"sub","app","ids"?}
POST /internal/notifications/clear  {"sub","app","ids"?}
```

Helpers: core Rust apps `stack::notify` (`packages/crates/stack`, feature `notify`): `Notifier::post`,
`::person`, `::list`, `::read`, `::clear`; extensions `@ownwing/sdk/notify` (`notify`,
`notificationsRoutes`) and `ownwing::notify` (`docs/extensions.md` § Notifications). The phones and
the Mac ask OwnWing's `/api/notifications?app=<id>` directly.

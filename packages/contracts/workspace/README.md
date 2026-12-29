# Across the apps: search, storage, today, export and erase

What every OwnWing app answers so OwnWing and Home can work across them
(`tools/agent/design/workspace.md` § 3.5, § 3.6, § 9). Photos and Files answer all of it; the other core
apps answer what applies to them (Calendar and Reminders `today`, `usage`, `export` and `erase`, Contacts `usage`, `export` and `erase`, every core app `search`; an extension `search` when its manifest says so). An app that
answers 404 to one of these simply has nothing there: OwnWing and the hub leave it out, and a
person never sees an error for an app that isn't installed. Swift: `OwnWingCore/Workspace.swift`,
decoded by `Tests/CoreTests/WorkspaceContractTests.swift`. Times are milliseconds since 1970.

## Search

```
GET <app>/api/search?q=<text>&limit=<1..50>     the person's own session (cookie, or Authorization: Bearer
                                                 <the session token from POST /api/auth/phone>)
  → {"app":"<client id>","items":[{"id","title","subtitle"?,"kind","url","date"?,"thumb"?}]}
```

- `id` a string, unique within the app; `title` what to show first; `subtitle` where it is or what
  it is ("Documents / Taxes", "Paris · 3 people"); `kind` one short word the app chooses (`folder`,
  `pdf`, `image`, `photo`, `video`, `event`, `reminder`, `note`, `contact`, …).
- `url` and `thumb` are **paths on the app's own address** (`/f/42`, `/t/42/s`): the client resolves
  them against the app's public origin (the launcher's `url`), so the same answer works on any
  domain. `thumb` needs the person's session for that app (a browser's cookie; the phone's module
  client).
- Best matches first, at most `limit` (default 20). An empty `q` answers no items.
- `date`, when there is one, is milliseconds since 1970 (Calendar: the event's start, a reminder's due).
- Photos and Files had a `/api/search` of their own before this one (their own screens: Files' nodes,
  Photos' binary timeline). They answer this shape whenever `limit` is in the query; their own
  screens never send it. Every other app answers this shape always.
- Fixtures, one per app: `packages/contracts/files/search-hits.json`, `photos/search-hits.json`,
  `notes/search.json`, `calendar/search.json`, `contacts/search.json`, Pomodoro's `extensions/pomodoro/contract/search.json`;
  the Swift (`WorkspaceContractTests`) and Kotlin (`ContractTests`) tests decode every one as this shape.

**Who is asked.** Every core app; an extension only when its manifest declares
`"search": {"path": "/api/search"}` (the path on its service, `/api/search` by default; OwnWing asks
`http://<service><path>`). An extension answers only what that person may see (their own things, the
shared ones their roles allow), never anyone else's: OwnWing always asks as one person, with that
person's own session. The SDKs carry the shape and a ranking that matches the core apps
(`@ownwing/sdk/search`, `ownwing::search`; `docs/extensions.md` § Search).

**One search for every system.** The web, the iPhone and Android all ask OwnWing, never each app
themselves, so the logic is written once:

```
GET https://<id host>/api/search?q=&limit=      the browser session, or the phone's access token (Authorization: Bearer)
  → {"groups":[{"app","name","url","items":[…the items, url absolute, thumb a path on OwnWing]}],"unavailable":["<app>"]}
```

OwnWing asks every web app the person may use (the launcher's list) that answers search, in
parallel, 4 s at most each (its sign-in included), with a session of theirs it gets the way the phone
does (an OwnWing token for that app, minted from the caller's own session, browser or phone, traded at
`POST <app>/api/auth/phone`; kept a few minutes, traded again on a 401). An app that answers 404 is left
out; one that fails or is too slow is named in `unavailable`. A hit's picture is
`/api/hub/thumb?app=&path=` on OwnWing (each app's cookie stays on its own site), fetched with the
same session or token. Clients ask from 2 characters, 250 ms after the typing stops, `limit=5`.
Fixture: `packages/contracts/auth/search.json`.

## A service call from OwnWing

Storage, export and erase are asked by OwnWing itself, about one person, server to server at the
application's `eventsUrl` (the Docker network), never by a browser:

```
X-OwnWing-Service: <token>
token payload = {"iss","sub":"<the person>","aud":"<the app's client id>","iat","exp","jti","evt":"usage"|"export"|"erase"}
```

The token is an event token (`packages/contracts/auth/README.md` § Events: same key, lifetime ≤ 300 s,
single-use `jti`); the app checks it exactly like an event, then that `evt` is the one this route
takes. Any other caller gets 401. Posted to `/auth/events`, such a token is an unknown `evt` and
ignored.

## Storage

```
GET <eventsUrl>/api/usage      X-OwnWing-Service (evt "usage")
  → {"app":"<client id>","bytes":<int>,"items"?:<int>}
```

What the person's data takes in this app (files, originals, thumbnails, its index), and how many
things it holds. A person the app never saw: `{"bytes":0,"items":0}`. Fixtures:
`packages/contracts/files/usage.json`, `packages/contracts/photos/usage.json`.

OwnWing adds them up (`packages/contracts/auth/storage.json`):

```
GET /api/account/storage                    the person's own (the browser session, or the phone's access token)
GET /api/admin/storage                      every person (admin)
GET /api/admin/people/<sub>/storage         one person (admin)
  → {"sub","total","quotaBytes":<int|null>,"over":bool,"apps":[{"app","name","bytes","items"?}],"unavailable":[]}
  /api/admin/storage → {"people":[…that, one per person]}
```

`quotaBytes` is a soft quota (set with `PATCH /api/admin/people/<sub> {quotaBytes}`): over it, the
person and the admins see it; nothing is refused.

## Export and erase (removing a person for good)

```
POST <eventsUrl>/api/export     X-OwnWing-Service (evt "export")
  → 200 application/zip         everything of theirs this app keeps, as they'd want it back
  → 204                         nothing to export
POST <eventsUrl>/api/erase      X-OwnWing-Service (evt "erase")
  → {"app":"<client id>","erased":true}   their data is gone from this app (idempotent)
```

OwnWing runs them (`packages/contracts/auth/README.md` § Removing a person for good): every app's export
first, each written to `<archive>/<username>-<YYYY-MM-DD>/<app>.zip` (`OWNWING_ID_ARCHIVE`); if one
fails, nothing is erased. Then every app's erase, then the person is removed. An app that answers
404 keeps nothing of people. The owner can never be erased. An export holds everything its erase
takes, things kept out of every list included (Files' Vault): the archive is the only copy left.

## Today (Calendar, Reminders)

```
GET <app>/api/today?days=<1..7>     the person's own session, as search
  → {"app":"<client id>","items":[{"id","title","kind":"event"|"reminder","url","subtitle"?,
       "start"?,"end"?,"allDay"?,"due"?,"color"?}]}
```

The hub's Today card: the next events from now to the end of `days` (default 1) days, the
reminders due by then (overdue ones too), not done. `start`/`end` for an event, `due` for a
reminder (absent: no time, today; with `allDay` the day it is for, from its start in the person's zone: late once that day is over), `color` its calendar or list `#RRGGBB`, `url` a path on the
app's address (the event or the reminder). Sorted by time. Fixture: `today.json`.

## Home

Above the apps, on every system's Home (`.claude/skills/ownwing-design/references/home.md`): **Today**,
from Calendar's and Reminders' `/api/today`, read by OwnWing as the person. Left out when neither app
is the person's or has anything. Nothing else: Home is minimal (2026-12-06).

```
GET https://<id host>/api/hub?tz=America/Toronto   (the device's zone, whose day it is)   the browser session, or the phone's access token
  → {"today":[…today items, url absolute, with "app"]}     by time (an event's start, a reminder's due)
```

Fixture: `packages/contracts/auth/hub.json`.

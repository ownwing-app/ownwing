# Across the apps: search, storage, today, export and erase

What every OwnWing app answers so OwnWing ID and the hub can work across them
(`tools/agent/design/workspace.md` § 3.5, § 3.6, § 9). Photos and Files answer all of it; the other core
apps answer what applies to them (Calendar and Reminders `today`, `usage`, `export` and `erase`, Contacts `usage`, `export` and `erase`, every app `search`). An app that
answers 404 to one of these simply has nothing there: OwnWing ID and the hub leave it out, and a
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
- Photos and Files had a `/api/search` of their own before this one (their own screens: Files' nodes,
  Photos' binary timeline). They answer this shape whenever `limit` is in the query; their own
  screens never send it. Every other app answers this shape always.
- Fixtures: `packages/contracts/files/search-hits.json`, `packages/contracts/photos/search-hits.json`.

OwnWing ID gathers them for its web top bar (the phone asks each module itself):

```
GET https://<id host>/api/search?q=&limit=      the browser session
  → {"groups":[{"app","name","url","items":[…the items, url and thumb made absolute]}],"unavailable":["<app>"]}
```

OwnWing ID asks every web app the person may use (the launcher's list), in parallel, 4 s each,
with a session of theirs it gets the way the phone does (an OwnWing token for that app, from the
person's own OwnWing ID session, traded at `POST <app>/api/auth/phone`; kept a few minutes, traded
again on a 401). An app that answers 404 is left out; one that fails is named in `unavailable`.
Fixture: `packages/contracts/auth/search.json`.

## A service call from OwnWing ID

Storage, export and erase are asked by OwnWing ID itself, about one person, server to server at the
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

OwnWing ID adds them up (`packages/contracts/auth/storage.json`):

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

OwnWing ID runs them (`packages/contracts/auth/README.md` § Removing a person for good): every app's export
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
reminder (absent: no time, today), `color` its calendar or list `#RRGGBB`, `url` a path on the
app's address (the event or the reminder). Sorted by time. Fixture: `today.json`.

## The hub

Above the apps, on the iPhone's hub and OwnWing ID's launcher (the web's `GET /api/hub`, which
asks the apps as the person, as search does): **Today** (`calendar` and `reminders`' `/api/today`),
a **quick note** (Notes: the web opens `<notes>/new`, a new note; the phone opens the Notes
module), **recent files** (Files' own `GET /api/recent`, the first four files) and a **Photos
memory** (Photos' own `GET /api/memories`, the first with a cover). Each card is left out when its
app isn't there, isn't the person's, or has nothing.

```
GET https://<id host>/api/hub        the browser session
  → {"today":[…today items, url absolute, with "app"],"recent":{app,name,url,items:[…search items]}|null,
     "memory":{app,name,url,cover,yearsAgo,place,count}|null,"note":"<notes>/new"|null}
```

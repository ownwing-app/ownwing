# Calendar and Reminders contract (`apps/calendar/server/src/api.rs`)

One server, two hosts: `calendar.<domain>` (OIDC client `calendar`) and `reminders.<domain>`
(client `reminders`); the host picks the client, the session cookie's audience and what
`/api/search` answers. Every other endpoint is the same on both hosts. Consumers: the web
(`apps/calendar/web/src/api.ts`) and the iPhone modules (`clients/ios/Packages/OwnWingCore/Sources/CalendarCore`,
`RemindersCore`, decoded by `clients/ios/Packages/OwnWingCore/Tests/CoreTests/CalendarContractTests.swift`; `tools/agent/parity.md`
§ Calendar, § Reminders). The fixtures are printed by the server's tests from made-up data
(`cargo test dump_fixtures -- --ignored --nocapture` in `apps/calendar/server`; `tools/agent/trees/calendar.md`).

## Rules

- Sign-in: OwnWing ID (`packages/contracts/auth`), `aud` = `calendar` or `reminders`, scopes `calendar` (own
  calendars and lists) and `shared` (what others share). The web signs in with OpenID Connect
  (code + PKCE) at `GET /auth/login?next=`, back at `GET /auth/callback`, and keeps the
  `calendar_session` cookie. The phone trades the app's OwnWing token at `POST /api/auth/phone
  {token}` → `{token, person}` and sends `Authorization: Bearer <token>`. `POST /api/logout`,
  `GET /auth/logout`, `GET /auth/account`, `GET /auth/apps`, `POST /auth/events` work as in Files
  (`packages/contracts/files/README.md`).
- Every request that changes something sends `X-Calendar: 1` (and, from a browser, the app's own
  Origin); without it: 403.
- Errors: a status and `{error}`, a sentence in the person's language (`error.json`). 401 sign in
  again; 403 not yours to change (a viewer, a subscription, holidays); 404 not here; 409 changed
  since you read it (the `etag` you sent didn't match); 400 a bad field.
- **Ids.** A calendar or list is `"<owner>/<slug>"` (`alex/home`; the family's owner is `_family`);
  an event or reminder is `"<owner>/<slug>/<name>"`, `name` being its file's name without `.ics`
  (`[A-Za-z0-9._@+=-]`, a UUID for anything made here). Each part is URL-encoded in paths.
  `_holidays` and `_birthdays` are the two read-only calendars made on the fly.
- **Times.** A timed moment is RFC 3339 in UTC (`2026-12-04T15:00:00Z`); an all-day date is
  `YYYY-MM-DD`; `end` is exclusive (an all-day event on the 4th ends on the 5th). `timeZone` is the
  IANA zone the event was written in (its repeats follow that zone's daylight saving), `null` =
  UTC. `created`, `updated` and `completedAt` are milliseconds since 1970.
- Add fields freely; renaming or removing one is breaking (`tools/agent/trees/contracts.md`).

## Shapes

**Calendar** (`calendars.json`): `{id, owner:{sub, username, name}, slug, name, color, kind, icon,
source, role, readonly, hidden, family, url, grants, ctag, count}`. `kind` ∈ `events`, `reminders`
(a reminders list). `source` ∈ `local`, `family`, `subscription`, `holidays`, `birthdays`. `role` ∈
`owner`, `editor`, `viewer` (yours, on it). `color` is `#rrggbb`; `icon` a list's symbol name or
`null`. `url`: a subscription's address, else `null`. `grants`: `[{grantee:{kind:"person"|"family",
sub}, role:"viewer"|"editor"}]` (the owner sees them; others get `[]`). `ctag` changes with any change
inside; `count`: its events, or a list's open reminders.

**Event** (`events.json` items; one per occurrence in the range asked): `{id, uid, calendar, title,
start, end, allDay, timeZone, location, notes, url, repeat, rrule, occurrence, exdates, alerts, organizer,
attendees, myStatus, busy, readonly, etag, created, updated}`.
`repeat`: `null` or `{freq: "daily"|"weekly"|"monthly"|"yearly", interval, byDay, byMonthDay,
byMonth, count, until}` (what the editors show; `byDay` like `["MO","2TU","-1FR"]`, the others `[]`
or `null`); `rrule` is the raw rule (`FREQ=WEEKLY;BYDAY=MO,WE`), the source of truth for rules the
editors can't show. `occurrence`: this occurrence's original start (its RECURRENCE-ID, same format
as `start`) for a repeating event, else `null`. `exdates`: the series' deleted occurrences (EXDATE),
written like `occurrence` (`[]` for the rest; Android's calendar sync mirrors them). `alerts`: `[{before: seconds}]` (900 = 15 minutes
before; 0 = at the time). `organizer`: `null` or `{sub, name}`; `attendees`: `[{sub, name, status}]`,
status ∈ `needs-action`, `accepted`, `declined`, `tentative` (people in the household). `myStatus`:
your answer when you are invited, else `null`. `busy`: counts in free/busy.

**Reminder** (`reminders.json` items): `{id, uid, list, title, notes, due, allDay, priority, flagged,
order, completed, completedAt, parent, assignee, repeat, rrule, url, etag, created, updated}`. `due`: `null`,
a date or a moment. `priority`: 0 none, 1 high, 5 medium, 9 low (iCalendar's numbers). `parent`: the
`uid` of the reminder it is a subtask of (same list), or `null`. `order`: its place in its list
when it was dragged there (1, 2, 3…; `X-APPLE-SORT-ORDER` in the `.ics`), else `null`: a list shows the
placed ones first, in that order, then the rest by due date. `assignee`: `null` or `{sub, name}`.

**Search** (`search.json`): `{app: "calendar"|"reminders", items:[{id, title, subtitle, kind:
"event"|"reminder", url, date}]}`, the shape every OwnWing app answers (`url` is a path on the app's
own host; `date` may be `null`).

## Endpoints

```
GET    /api/me                        me.json  {person, scopes, app: "calendar"|"reminders", theme, locale, dav:{url, username}, settings}
GET    /api/people                    people.json  {people:[{sub, username, name}]}  everyone in the household who has used it
GET    /api/settings · PUT {holidays?, birthdays?, weekStart?}   settings.json {holidays: "CA"|null, birthdays, weekStart: 0..6|null}
GET    /api/calendars                 calendars.json {calendars:[Calendar]}  yours, the family's, shared with you, _holidays, _birthdays
POST   /api/calendars {name, color, kind, icon?, family?}               Calendar
PATCH  /api/calendars/{owner}/{slug} {name?, color?, icon?, hidden?}    Calendar  (hidden is per person, any role)
DELETE /api/calendars/{owner}/{slug}                                    {ok}      (the owner; a shared one: leaves it)
PUT    /api/calendars/{owner}/{slug}/grants {grants:[Grant]}            Calendar  (the owner only)
GET    /api/calendars/{owner}/{slug}/export                             text/calendar (one VCALENDAR)
POST   /api/calendars/{owner}/{slug}/import  body: text/calendar        {imported, skipped}
POST   /api/subscriptions {url, name?, color?}                          Calendar (source subscription; webcal:// is read as https://; public addresses only, every redirect too: 400 otherwise)
POST   /api/calendars/{owner}/{slug}/refresh                            Calendar (a subscription, fetched now)

GET    /api/events?from&to[&calendars=id,id]  events.json {from, to, events:[Event]}  occurrences overlapping [from, to)
GET    /api/events/{owner}/{slug}/{name}      Event (the series itself: occurrence null)
POST   /api/events {calendar, title, start, end, allDay, timeZone?, location?, notes?, url?, rrule?, alerts?, attendees?:[sub], busy?}   Event
PATCH  /api/events/{owner}/{slug}/{name} {…those fields, etag?, occurrence?, scope?: "this"|"all", calendar?}   Event
       occurrence + scope "this": only that occurrence changes (an exception, RECURRENCE-ID); calendar: moves it
DELETE /api/events/{owner}/{slug}/{name}?occurrence=&scope=this|all   {ok}  (this = an EXDATE)
GET    /api/invitations                       invitations.json {invitations:[Event]}  events you're invited to and haven't answered
POST   /api/invitations/{owner}/{slug}/{name} {status: "accepted"|"declined"|"tentative"}   Event
GET    /api/freebusy?from&to&people=sub,sub   freebusy.json {people:[{sub, name, busy:[{start, end}]}]}
GET    /api/holidays?country=CA&year=2026     holidays.json {country, year, holidays:[{date, name}]}
GET    /api/countries                         {countries:[{code, name}]}  the holiday calendars it knows

GET    /api/reminders?list=id | ?smart=today|scheduled|flagged|completed|all   reminders.json {reminders:[Reminder]}
GET    /api/reminders/counts                  counts.json {today, scheduled, flagged, completed, all, lists:{id: open}}
POST   /api/reminders {list, title, notes?, due?, allDay?, priority?, flagged?, parent?, assignee?, rrule?, url?}   Reminder
POST   /api/reminders/reorder {ids: ["<owner>/<list>/<name>", …]}   {ok, changed}  (every reminder of one list, in the new order; sets each `order`, writing only those that changed)
PATCH  /api/reminders/{owner}/{slug}/{name} {…those fields, order?, completed?, list?, etag?}   Reminder (completing a repeating one moves its due on)
DELETE /api/reminders/{owner}/{slug}/{name}   {ok}  (its subtasks too)

GET    /api/search?q&limit                    search.json (events on calendar.<domain>, reminders on reminders.<domain>)
GET    /api/today?days=1..7&tz=               today.json (calendar.<domain>: the events from now to the end of `days` days, not
                                              yet over, all-day ones included) and today-reminders.json (reminders.<domain>: open
                                              reminders due by then, overdue too); the shared shape of `packages/contracts/workspace/README.md`
                                              § Today, `color` the calendar's or list's, `subtitle` the place or the list's name
```

OwnWing ID's service calls (`X-OwnWing-Service`, an event token whose `aud` is `calendar` or `reminders`;
`packages/contracts/workspace/README.md` § A service call), at the server's own address, never through a browser:

```
GET    /api/usage                             usage.json {app, bytes, items}  the .ics files of their own calendars (aud calendar)
                                              or lists (aud reminders), and how many events or reminders they hold
POST   /api/export                            application/zip, 204 when nothing: Calendars/<name>.ics (or Lists/) for each of
                                              their own, and Family copies/<name>.ics for what they made in the family's
                                              (marked `X-OWNWING-CREATED-BY`, or they organise it): copies, the family's stay
POST   /api/erase                             {app, erased: true}  their calendars and lists, index, sessions, settings and the
                                              grants that name them are gone, both apps at once; the family's and what others
                                              shared with them are never touched; idempotent; the owner is never erased (403)
```

Smart lists: **Today** = open reminders due today or before; **Scheduled** = open with a due date;
**Flagged** = open and flagged; **Completed**; **All** = every open one. Today's reminders also show
in Calendar's day view (`?smart=today`). "Today" is the server's `TZ`, or the `tz` query parameter
(an IANA zone) when the client sends one.

## CalDAV (the phones' and computers' own apps)

`/.well-known/caldav` → `/dav/`; principal `/dav/principals/<username>/`, calendar home
`/dav/calendars/<username>/`. HTTP Basic with an OwnWing ID app password (scope `calendar:read` or
`calendar:write`; `reminders:*` works too), checked at OwnWing ID's
`POST http://id:3000/internal/app-passwords/verify` and cached a minute. The home holds your
calendars and lists, the family's (`_family~<slug>`) and those shared with you (`<owner>~<slug>`);
each object is the same `.ics` file the API reads. The DAV layer is `packages/crates/dav`
(`packages/crates/dav/README.md`).

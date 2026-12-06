# Tree: Calendar and Reminders (`apps/calendar`)

Two apps, one server (`tools/agent/design/workspace.md` § 4): `calendar.<domain>` (client `calendar`) and
`reminders.<domain>` (client `reminders`), told apart by the request's host. The API is
`packages/contracts/calendar/README.md`; the DAV layer is `packages/crates/dav` (`packages/crates/dav/README.md`); rules in
`apps/calendar/AGENTS.md`.

**See it.** Browser: `cd apps/calendar/web && npm run build`, then `apps/calendar/scripts/dev-server.sh`
(127.0.0.1:8095, throwaway folders; `CALENDAR_RESET=1` starts empty), sign in with the cookie
`apps/calendar/scripts/dev-signin.sh [alex|sam]` prints (it trades a DEV-key token at
`/api/auth/phone`); Reminders is `http://127.0.0.1:8095/?app=reminders`. CalDAV needs OwnWing ID's
app passwords: a test stack (`tools/agent/trees/stack.md` § Testing it), or the server tests
(`server/src/tests.rs` `caldav_and_the_api_see_the_same_files`). iPhone: `OWNWING_DEV_CALENDAR_URL` +
`OWNWING_DEV_CALENDAR_TOKEN` (that cookie's value), `OWNWING_DEV_REMINDERS_URL` + `_TOKEN`, routes
`calendar/…` and `reminders/…` (`tools/scripts/agent/routes.sh`).

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A field on an event or reminder | `server/src/model.rs` (`event_json` / `reminder_json`, and `apply_event` / `apply_reminder` to write it into the `.ics`), `packages/contracts/calendar/README.md` + fixtures (`cargo test dump_fixtures -- --ignored --nocapture`), `web/src/api.ts`, `CalendarCore/Models.swift` (optional), `parity.md` | the `.ics` file is the truth: keep what you don't understand (`ical.rs` round-trips every property); a new property the phones don't know is an `X-OWNWING-*` |
| A new endpoint | `server/src/api.rs` (`router()`, a handler that runs the store in `blocking`), a test in `server/src/tests.rs`, the contract and a fixture, `web/src/api.ts`, `CalendarCore/CalendarAPI.swift` | writes need `X-Calendar: 1` (the `guard` middleware) |
| Repeat rules | `server/src/recur.rs` (expansion), `model.rs` `occurrences` (exceptions, EXDATE); web `web/src/repeat.tsx`; iPhone `CalendarCore/Repeat.swift` | expansion is in the event's own zone (DST); `rrule` stays the source of truth for rules the editors can't show |
| Who sees a calendar | `server/src/store.rs` `role` / `colls` (own, `_family`, grants), `davstore.rs` (the DAV home's `<owner>~<slug>` ids) | the same rule for the API and CalDAV: both go through `Store` |
| A smart list | `api.rs` `smart` (and `counts`), web `web/src/reminders/RemindersApp.tsx`, `RemindersCore/Reminders.swift` | the same rule on all three (`packages/contracts/calendar/README.md` § Smart lists) |
| The order of a list's reminders (drag to reorder) | `api.rs` `reorder_reminders_op` (`POST /api/reminders/reorder`, writes `order` through `change_reminder_op`) and the sort in `reminders_op`, `model.rs` (`order` ↔ `X-APPLE-SORT-ORDER`), web `reminders/data.ts` `reorder` + the handle in `RemindersApp.tsx` `Row`, iPhone `RemindersCore` `ReminderRules.moved` + `RemindersModel.reorder` + `.onMove` | smart lists never reorder (they sort by their own rule); a reminder moves with its subtasks |
| A holiday country | `server/src/holidays.rs` (`COUNTRIES`, `country_name`, the rules), its strings | names through `t()`; `cargo test known_dates` |
| Birthdays from Contacts | `api.rs` `Birthdays` (a trait), `contacts.rs` `ContactsBirthdays` (asks `GET /internal/birthdays` at `CALENDAR_CONTACTS_URL`, kept a minute), passed to `App::new` in `main.rs`; `NoBirthdays` in most tests | the Contacts server answers (`tools/agent/trees/contacts.md`); Calendar never reads another app's files; no Contacts means no birthdays |
| A CalDAV behaviour | `packages/crates/dav/src/lib.rs` (protocol), `apps/calendar/server/src/davstore.rs` (the store), tests in both | `packages/crates/dav` names no app; another DAV server (Contacts, Files) uses it too |
| A new MCP tool (agents, through the gateway; `calendar` and `reminders` tokens) | `server/src/mcp_tools.rs` `specs()` (name, description, input and output schema, annotations) and its method in `Tools::run`, calling the same `api.rs` `*_op` functions as the web, `packages/contracts/mcp/calendar.json` or `reminders.json` (`UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshots` in `apps/calendar/server`, review the diff), `mcp_tests.rs`, the parity row | a write passes `Some(&self.who.actor())` so the item says "Alice, through Claude Code" (`X-OWNWING-CHANGED-BY`, a person's next edit clears it); ids are `<owner>/<calendar>/<name>`; a read-only tool needs `read: true` or a read token is refused |
| OwnWing ID's service calls (`usage`, `export`, `erase`) and `/api/today` | `server/src/service.rs` (`App::service_caller` checks the event token, `aud` calendar or reminders), `api.rs` `today_op`, `tests.rs`/`mcp_tests.rs`, `packages/contracts/calendar/` fixtures (`today.json`, `today-reminders.json`, `usage.json`) | calendar answers the events side, reminders the lists side, erase takes both; the family's collections are never erased, the export holds copies of what the person made there |
| A dropdown, a date or a time in a form or Settings | web `web/src/controls.tsx` (`Select`, `DateField`, `TimeField`: the shell's `.menu`, no native `<select>` or date/time input), its look in `web/src/styles/calendar.css` § forms (`.form-group` / `.form-row` / `.drop-btn`, Files' grouped rows) | a menu inside a sheet needs `z-index` above the sheet (the `select-menu` / `pop-menu` classes have it) and `data-overlay-open` so Escape and the shortcuts leave it alone |
| A visible string | web `t("calendar.…")` / `t("reminders.…")`; server `lang.rs` `t("calendar.err.…")`; iPhone `t("ios.calendar.…")` / `t("ios.reminders.…")`; then `tools/scripts/i18n/i18n extract` | one web project for both apps: shared shell strings are `calendar.shell.*` |

Every change: `tools/scripts/agent/checks.sh calendar dav` (server tests, web lint and build), `swift` for
the phone, a `parity.md` row (§ Calendar, § Reminders).

## Files

| Path | What |
|---|---|
| `apps/calendar/server/src/store.rs` | where calendars live: `<users>/<owner>/Calendar/<slug>/` (`.collection.json` + `<name>.ics`), the family's owner `_family`; the per-owner index (`<data>/index/<owner>.db`: ranges, revisions, search) that follows the files; `calendar.db` (people, grants, hidden, settings, invitations); roles |
| `apps/calendar/server/src/ical.rs`, `recur.rs`, `model.rs` | iCalendar parse/write (lossless), RRULE expansion, events and reminders ↔ JSON |
| `apps/calendar/server/src/api.rs` | routes, sign-in (the SDK's `SignIn`, as Files), the JSON API, CalDAV at `/dav`, search |
| `apps/calendar/server/src/davstore.rs` | `dav::Store` on the same store |
| `apps/calendar/server/src/mcp.rs`, `mcp_tools.rs`, `mcp_tests.rs` | the MCP server at the internal `/mcp` for both apps (rmcp; the token's audience picks the tools): sign-in, tools, resources, prompts, subscriptions fed by `Store::changes`; its tests |
| `apps/calendar/server/src/service.rs` | OwnWing ID's service calls about a person: `usage`, `export`, `erase` |
| `apps/calendar/server/src/subs.rs`, `holidays.rs` | `.ics` import and subscriptions (split per UID, refreshed by the server); public holidays |
| `apps/calendar/server/src/{session,lang,config}.rs` | `calendar_session`, the person's language, the environment |
| `apps/calendar/web/src/` | one React app for both: `App.tsx` picks by `/api/me` `app`; `calendar/` (views, editor, sidebar), `reminders/`, `shell.tsx` (the shared frame), `api.ts`, `repeat.tsx`, `manage.tsx` (share, import, subscribe) |
| `apps/calendar/scripts/` | `dev-server.sh`, `dev-signin.sh` |
| `packages/crates/dav/` | the DAV layer (`packages/crates/dav/README.md`) |

iPhone: `clients/ios/Packages/OwnWingCore/Sources/CalendarCore`, `CalendarFeature`, `RemindersCore`,
`RemindersFeature`; decode tests `clients/ios/Packages/OwnWingCore/Tests/CoreTests/CalendarContractTests.swift`.

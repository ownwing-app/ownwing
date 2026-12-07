# Pomodoro contract

What Pomodoro's server answers its screens (the web, iPhone and Android renderers read them; `src/screens.ts`), the
platforms' live activity, and anything else that reads its JSON. The source of truth is `src/app.ts` (§ The JSON API),
`src/pomodoro.ts` (`State`), `src/timer.ts` (`Settings`, `Timer`, `Session`), `src/storage.ts` (`Task`) and
`src/live.ts`; the fixtures here are hand-written to that shape with made-up tasks. `test/app.test.ts` checks that a
real answer has exactly the fixture's keys, so the server and the fixtures can't drift apart; an iPhone module would
decode them in its own tests (`ios/Tests/`, when the extension has one).

Every instant is **epoch milliseconds** (a number), every length is milliseconds, except the settings' lengths, which
are minutes.

## Sign-in on the phone

`POST /api/auth/phone {token, deviceName}` (JSON only): `token` is a five-minute OwnWing token from OwnWing
ID's token exchange, audience `pomodoro`, `amr ["device"]`, no nonce. It needs the `use` role.

| Answer | Body |
|---|---|
| 200 | `auth-phone.json`: `session` is a bearer for every later request (`Authorization: Bearer <session>`), valid `expiresIn` seconds (a day at most) |
| 401 | `{ok: false, error}`: a bad, expired or replayed token; fetch a new one and try once more |
| 403 | `{ok: false, error}`: no `use` role in Pomodoro |
| 415 | not JSON |

A 401 from any later request means the session ended (a day passed, a `revoke` event, a restart):
the app exchanges a new OwnWing token once. `DELETE /api/session` ends it.

## The state

`GET /api/state?tz=<IANA zone>` answers `pomodoro.json`, everything a screen draws, with the timer settled up to
`now` (a round that ended while nobody looked is recorded, and the next one began):

- `settings`: `focus` (1–120), `short` (1–60), `long` (1–90) minutes; `longEvery` (2–12) focus rounds before a long
  break; `autoStartBreaks`, `autoStartFocus`; `dailyGoal` (1–24) pomodoros; `focusSound` (`white`, `pink`, `brown`,
  `tick` or null); `soundVolume` (0–1); `endSound`.
- `timer`: `phase` (`focus`, `short`, `long`), `status` (`idle`, `running`, `paused`), `startedAt` (when this round
  first ran, kept through pauses; null before it starts), `endsAt` (while running, else null), `remaining` (what is
  left now), `total` (its full length, extensions included: a ring's full circle), `round` (focus rounds done since the
  last long break; it equals `longEvery` during the long break and goes back to 0 after it), `taskId`, `next` (the
  phase after this one).
- `currentTask` (a `Task` or null), `tasks` (the open ones first, oldest first; then the completed ones, latest first).
- `today` `{pomodoros, focusMinutes, goal}` and `streak` `{current, best}` (days that reached the goal, in `tz`).

A `Task` is `{id, title (≤ 200), estimate (1–20 pomodoros), done (focus rounds completed on it), completed, notes
(≤ 2000), createdAt, completedAt}`.

`tz` is an IANA zone (the screens pass `env.timeZone`); without it the renderers' `X-OwnWing-Time-Zone` header is read,
and an unknown zone is UTC.

## Writes

Every write carries `X-OwnWing-UI: 1` (the renderers send it; a form on another site can't), else 403, and answers
the new state (`pomodoro.json`'s shape; 201 for a new task). Errors are `{ok: false, error}` with a sentence for a person.

| Request | Does |
|---|---|
| `POST /api/timer/start`, `pause`, `resume`, `toggle` | runs or pauses the current phase (`start` on a paused one resumes) |
| `POST /api/timer/skip` | ends it now: a focus round is recorded with its real time, not counted as a pomodoro; the next phase follows (running when its auto-start is on) |
| `POST /api/timer/reset` | back to the phase's full length, idle; focus time of a minute or more is recorded |
| `POST /api/timer/extend {minutes}` | 1–15 minutes (default 5) more, running, paused or idle; 400 otherwise |
| `POST /api/timer/phase {phase}` | that phase, idle at full length; 400 for another word |
| `POST /api/timer/task {id}` | the current task (`null`: none); 404 for no such open task |
| `PUT /api/settings {…}` | some settings, each checked; 400 `{ok: false, field, error}` for a bad value or an unknown key. An idle timer takes its new length |
| `POST /api/tasks {title, estimate?, notes?, current?}` | a new task (`current`: the timer works on it); 400 without a title |
| `GET /api/tasks/<id>` | one `Task`; 404 |
| `PATCH /api/tasks/<id> {title?, estimate?, notes?, completed?}` | changes it; 400, 404 |
| `POST /api/tasks/<id>/complete`, `/uncomplete` | completing the current task leaves the timer without one |
| `DELETE /api/tasks/<id>` | removes it; 404 |
| `POST /api/tasks/clear` | removes every completed task (their sessions stay in the history) |

## Stats and history

`GET /api/stats?tz=` answers `{zone, today, streak, days, weeks, tasks, totals}`: `days` the last 14 calendar days
(oldest first, `{day: "YYYY-MM-DD", pomodoros, focusMinutes}`), `weeks` the last 12 weeks starting on Monday (`{week,
pomodoros, focusMinutes}`), `tasks` the focus time of the 10 tasks with most (`{id, title, pomodoros, focusMinutes}`),
`totals` `{pomodoros, focusMinutes, days, tasksCompleted}`. A pomodoro is a focus round that ran to its end; focus
minutes count every focus round by the time it really ran.

`GET /api/history?tz=` answers `{zone, days}`: the sessions of the last 30 days, grouped by day, newest first, each
`{id, phase, startedAt, endedAt, focusMs, taskId, completed, taskTitle, ended}` (`ended`: `endedAt` as an ISO instant,
for the screens' date helpers). The person's file keeps the newest 20,000 sessions.

## The live document

`GET /api/live` (the manifest's `ui.live`; `packages/contracts/ui/README.md` § 2.2) answers `live.json`: with the
timer idle, `{version: 1, activity: null, alerts: []}`; running or paused, the activity (its `id` is the same for one
round, through pauses), its counter (`until` `endsAt`, `base` what is left, `total`), three controls (running: Pause,
Skip, +5 min; paused: Resume, Skip, Reset), the focus sound while focusing; while running, the alert at its end and,
when auto-start chains rounds, the next ones (at most 8), and `refreshAt` its end. It is validated with the SDK's
`serveLive` before it leaves.

## Search

`GET /api/search?q=<text>&limit=<1..50>` (the manifest's `search`; the session like every `/api/*` route, 401 without one) is
OwnWing's Home search asking as the person (`packages/contracts/workspace/README.md` § Search): `search.json` is
`{app: "pomodoro", items}`, the person's own tasks matching by title or notes, best match first, never another
person's. `subtitle` is "done / estimate", `kind` `task`, `url` a path on Pomodoro's address that opens the task's form,
`date` its creation. An empty `q` answers no items.

## Notifications

Pomodoro posts into OwnWing's notifications (`packages/contracts/notifications/README.md`; the manifest's
`notifications.kinds`) from its server, to OwnWing's service address with no key (`@ownwing/sdk/notify`):
`round.done` when a focus round or a break runs to its end (not a skip or a reset), in the person's language, with the
live alerts' words (`Focus done` / `Break's over`, then what comes next), `url` `/` (its home) and `key` `round` (one row
that comes back unread, not one per round). A round that ended while the server was stopped (more than five minutes
ago) is recorded, never announced. The person is named by their OwnWing `sub`, kept in their file at sign-in.

Its own Notifications place (the web renderer's; the phones ask OwnWing directly) reads through Pomodoro, for the
session's person and Pomodoro only (`notificationsRoutes`); the session like every `/api/*` route, writes with
`X-OwnWing-UI: 1`:

| Request | Answers |
|---|---|
| `GET /api/notifications?since=&before=&limit=` | OwnWing's list for this app: `{items, unread, apps, next}` |
| `POST /api/notifications/read {ids?}` | `{unread}`; no `ids`: all of Pomodoro's |
| `POST /api/notifications/clear {ids?}` | `{unread}`; removed for good |

502 `{error}` when OwnWing doesn't answer.

## The screens

`GET /api/ui/home` (the manifest's `ui.entry`: the Timer, Tasks, Stats and Settings tabs), `/api/ui/idle` (an ambient
screen), `/api/ui/accessory` (the manifest's `ui.accessory`), `/api/ui/history`, `/api/ui/tasks/new` (`?current=1`: the
new task becomes the current one), `/api/ui/tasks/pick` and `/api/ui/tasks/<id>`: screen documents
(`application/vnd.ownwing.ui+json`, packages/contracts/ui/README.md) in the person's language, built per request;
`GET /api/ui/events` is their event stream (`changed`, for this person's changes only, a round's end included). They
read and write the routes above, so nothing here is separate data.

# Health: what the phone sends an extension

An extension can read some of the health data a person's phone holds (Apple Health), once the person says yes on
that phone. OwnWing's app does the reading, for every extension the same way; the extension only declares what it
reads and answers one POST. Why it is built like this: `tools/agent/decisions/0023-health.md`.

## The manifest

```json
"health": { "path": "/api/health", "read": ["activeEnergy", "steps", "workouts"] }
```

`path` is on the extension's own address. `read` names at least one of:

| Kind | What a day has | Fields |
|---|---|---|
| `activeEnergy` | energy burned moving, workouts included | `activeKcal` |
| `restingEnergy` | energy burned at rest | `restingKcal` |
| `steps` | steps | `steps` |
| `workouts` | the workouts that started that day | `workouts` |
| `weight` | the day's last weigh-in | `weightKg` |
| `bodyFat` | the day's last body fat reading | `bodyFatPct` |

It needs `ui`: the phones send it for the extensions they draw. OwnWing passes it on in `/api/apps` as `health`
(`packages/contracts/auth/apps.json`), and `./ownwing ext add` says what it reads. Nothing is ever written to the
phone's health data.

## The person's yes

The first time they open the extension, the app lists what it reads and asks (Connect, or Not now); then the
system's own sheet lets them allow or refuse each kind. Settings › Health turns it off again. The choice is this
phone's and this account's: another phone asks again. Off stops the sending; what was sent stays with the
extension, which has its own way to remove it.

The system never tells an app that a kind was refused: it looks like a day without data.

## The post

`POST <path>` with the person's session (`Authorization: Bearer`, as every screen's), `X-OwnWing-UI: 1` and
`X-OwnWing-Time-Zone`. Body: `day.json` here.

- `source`: `apple-health`. `timeZone`: the phone's, which decides where a day starts.
- `days`: at most 92, oldest first. **A day replaces what was sent before for it**, whole.
- A field that is absent has no data (or was refused, or isn't in `read`). `workouts` is there, maybe empty, when
  the manifest reads them.
- Energies and steps are the system's own totals: a watch and a phone that counted the same walk count once.
  `activeKcal` already includes the workouts': never add `workouts[].kcal` to it.
- `workouts[].type`: `running`, `walking`, `hiking`, `cycling`, `swimming`, `strength`, `core`, `hiit`, `yoga`,
  `pilates`, `rowing`, `elliptical`, `stairs`, `dance`, `football`, `basketball`, `tennis`, `martialArts`,
  `climbing`, or `other`. `kcal` may be absent.

Answer any 2xx. On anything else the phone sends the same days again next time.

## When

When the app comes to the front (at most every ten minutes), after Connect, on Sync now, and in background app
refresh, when the system allows it. The first post has the last 90 days; the next ones start two days before the
last that worked, for a watch that synced late. The system keeps health data closed while the phone is locked:
nothing is sent then, and nothing is overwritten with an empty day.

## Rules for an extension

- Read the least you need, and say in your own screens what you do with it.
- Take the username from the session, never from the body; check every number (a person can edit their data).
- Your fixtures and tests use this folder's `day.json`.

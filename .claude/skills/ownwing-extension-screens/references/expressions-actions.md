# Expressions and actions

## Expressions

A string property starting with `=` is evaluated by every renderer to the same value (718 shared test
vectors, plus 104 for the duration helpers, `packages/contracts/ui/vectors.json`). No assignment, no loops except the list helpers, no I/O, a step budget.
In code `expr("…")` (SDK) parses at once and throws with the position; the validator does the same for every string.

```
=state.query                         the roots: state, data, status, params, env, form, value (a field's own), event, result, box, item, index
='/api/tasks/' + task.id             + joins strings (null is "")
=not isEmpty(data.tasks) and state.tab == 'open'     and / or / not (also && || !), == != < <= > >=, ?? (coalesce)
=if(task.done, 'checkCircle', 'circle')     only the chosen side runs
=filter(data.tasks, t => t.due != null)     lambdas: x => …, (x, i) => …; they see the roots too, and shadow them
={value: l.id, label: l.name}  =[1, 2, 3]   map and list literals
=task.tags[0]   =data.week.days[env.index]  missing keys and out-of-range indexes are null, never an error
```

Truthiness: null, `false`, `0`, `""`, `[]`, `{}` are falsy. Numbers are doubles; strings count code points;
dates are ISO strings (`2026-03-07`, `2026-03-07T15:30:00` local, `2026-03-07T15:30:00Z` instants).
Nothing throws: a bad type gives null (a warning in the log), division by zero gives null.

| Group | Helpers |
|---|---|
| logic, types | `if` `coalesce` `type` `isEmpty` `bool` `str` `num` |
| numbers | `abs` `floor` `ceil` `trunc` `round(x, d)` `pow` `min` `max` `clamp` `sum` `avg` `fixed(x, d)` `padStart` |
| strings | `len` `upper` `lower` `trim` `contains` `startsWith` `endsWith` `split` `replace` `join` `indexOf` `slice` |
| lists | `first` `last` `at` `slice` `sort(list, f?)` `reverse` `unique` `flatten` `range` `filter` `map` `find` `findIndex` `some` `every` `count` `groupBy` `append` `remove` `removeAt` `setAt` `sum` `avg` `min` `max` |
| maps | `get` `set` `keys` `values` `entries` `merge` |
| dates | `today` `now` `date` `instant` `toLocal` `day` `week` `month` `year` `hour` `minute` `weekday` `days` `minutes` `addDays` `addMonths` `addMinutes` `diffDays` `diffMinutes` `startOfWeek` `startOfMonth` `endOfMonth` `daysInMonth` `monthGrid` `sameDay` `compareDates` |
| formatting (person's language and zone) | `formatDate(d, 'date' \| 'dateLong' \| 'time' \| 'weekdayShort' \| …)` `formatNumber(x, {style: 'percent' \| 'currency', currency: 'EUR', maxDecimals: 1})` `formatRelative(d)` |
| maths and parsing (revision 3) | `sqrt` `sin` `cos` `atan2` `pi()` (radians; `env.decimal`), `parseNumber(text, decimal?)`, `parseDuration(text)` (milliseconds, null when unreadable), `urlEncode(text)` |
| durations (milliseconds) | `formatDuration(ms, 'auto' \| 'hms' \| 'hm' \| 'ms' \| 'compact')` (rounds down, hours past 24 stay hours, negative is 0) `durationSince(t)` (ms from `t` to `now()`) |

Exact signatures, edge cases and the budget: `packages/contracts/ui/README.md` § 8; `packages/contracts/ui/helpers.json` lists every helper and its arity.
Hand-check one: `evaluate("addDays(today(), 1)", {}, {locale: "en-US", timeZone: "Europe/Paris", now: "2026-03-07T15:30:00Z"})`.

## Actions

The only side effects. Where a property takes actions it takes one or a list, run in order, each waiting for the one before;
a failure stops the list and goes to the nearest `catch`, else a toast with the server's `error` string. Every action takes `if`.

| `act.` | Does |
|---|---|
| `http({method, path, body, then, catch, refresh, busy, replace, stepUp, reason, encoding})` | calls the extension (`path` on its address). 2xx: `refresh` (`true`: every source, or names) then `then`, with `result.status` and `result.body`. `replace: true` draws the answer (a screen) in place. `busy: "saving"` sets a state flag while it runs. `encoding: "multipart"` uploads `file`/`photo` fields. One at a time per block |
| `navigate(to, present?)` | push (default), `"sheet"`, `"fullScreen"` or `"replace"`; `to`'s query becomes `params` |
| `back()` | closes the sheet, else pops |
| `set(path, value)` / `set({a: 1, b: 2})` | state; with `animate: {type: "spring", duration: 300}` the change animates. A drag's `change` runs it synchronously |
| `refresh(sources?)`, `more(source)` | read sources again; the next page |
| `open(url)` | an `https://` address in the browser |
| `share({text, url, title})`, `copy(text, toast?)` | share sheet, clipboard |
| `haptic(style)` | `selection`, `success`, `warning`, `error`, `light`, `medium`, `heavy` (nothing on the web) |
| `confirm({title, message, confirm, role, then, stepUp, reason})` | asks first; destructive things go through it. `stepUp: true`: Face ID / the passkey / a fresh sign-in before it runs (the server then checks the step-up token: `ownwing-extension-signin`) |
| `toast(message, style?, {action, duration})` | a short message; `action: {label, action}` (revision 3) is one button in it, such as Undo |
| `download({path, mode, filename, stepUp, reason, progress})` | a file from the extension, saved or shared (revision 3) |
| `capture(field)` | opens a photo field's camera or scanner at once (revision 3) |
| `scroll({to: "block-id", anchor})` | scrolls to a block with that `id` |

Optimistic update (tick a set, instantly, undone on failure):

```ts
onTap: [
  act.set("done.s1", "=not state.done.s1"),
  act.http({ method: "PATCH", path: "/api/sets/s1", body: { done: "=state.done.s1" },
             catch: [act.set("done.s1", "=not state.done.s1"), act.toast("Couldn't save", "error")] }),
]
```

A server's answer to a failed `http` is `{ok: false, error: "<sentence in the person's language>"}`; the default toast shows
`error`. 401 renews the session once; 403 `{"stepUp": true}` asks for a step-up and retries once. Offline, a write fails at once.

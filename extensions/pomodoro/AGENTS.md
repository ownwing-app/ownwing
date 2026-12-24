# Pomodoro (the example extension): agent guide

Pomodoro is the template `./ownwing ext new` copies: a change here reaches every extension made after
it. It is an *adaptive* extension: it describes its screens as data (`src/screens.ts`, the SDK's builders) and the
web, iPhone and Android apps draw them natively; it has no web UI code and no iPhone package of its own. It shows
every part an extension can have: sign-in, a role, events, per-person storage, a JSON API, screens with tabs, charts,
forms and sheets, an ambient screen, an accessory, a live activity with alerts, keyboard shortcuts, an MCP server and
Home search. Change it with its test (`tools/scripts/agent/test-ext-new.sh`, the `ext-new` checks area). The repo's
rules are in the root `AGENTS.md`; its own skill is `pomodoro-dev` (`.agents/skills/`: what its screens keep); the core's are
`ownwing-extension-new`, `ownwing-extension-screens` and `ownwing-extension-signin`.

The server is the truth: `src/timer.ts` is a pure state machine (`settle`, `apply`), `src/pomodoro.ts` the one
service layer every route, the live document and the MCP tools call (read, settle up to now, change, write, tell),
and one `setTimeout` per person moves a timer on at the end of a round so open screens see the next one begin.

## Common changes

| The change | Where, in order | Watch for |
|---|---|---|
| Something every new extension should get | `extensions/pomodoro/src/*`, its tests, `tools/scripts/ext-new.py` if a name must be renamed (and the text it writes), `tools/templates/extension-ios` for the optional compiled phone module (`--ios`) | run `tools/scripts/agent/checks.sh pomodoro ext-new`; the generator renames by pattern |
| Sign-in, the role, events | `src/app.ts` § 1–3 with `@ownwing/sdk`; the role is `use` (`ROLE`, the manifest's `auth.roles`) | keep every sign-in test in `test/app.test.ts` |
| A timer rule (what a skip records, when the long break comes, auto-start) | `src/timer.ts` (pure: no clock, no files), `test/timer.test.ts` | every instant is passed in; `settle` before anything else; keep the chain bounded (`MAX_CHAIN`) |
| A setting | `Settings`, `DEFAULT_SETTINGS`, `LIMITS` in `src/timer.ts`, `normalizeSettings` in `src/storage.ts`, `checkSettings` in `src/pomodoro.ts`, the Settings tab in `src/screens.ts` (`settingsFromData` keys), `contract/pomodoro.json` | the API refuses an unknown key; an idle timer takes a new length (`resize`) |
| The JSON API (state, timer, tasks, stats, history) | `src/app.ts` § The JSON API, `src/pomodoro.ts` (the service), `src/stats.ts`, `contract/pomodoro.json` + `contract/README.md`, the shape test | every write needs `X-OwnWing-UI: 1` and answers the new state; days are in the person's zone (`?tz=`, else the `X-OwnWing-Time-Zone` header, else UTC) |
| Per-person data | `src/storage.ts`: `<users>/<usr>/Pomodoro/pomodoro.json` | keep the username check, the write-then-rename and `normalize` (a hand-edited file never breaks the app) |
| A screen, or what is on it | `src/screens.ts` (builders from `@ownwing/sdk/ui`), its route under `/api/ui/` in `src/app.ts`, `test/app.test.ts` (every screen validated in four languages: no errors, no warnings) | a screen is built per request in the person's language (`t.t`), and `serve()` refuses an invalid one; text inside an expression goes through `lit()`; a `repeat` key reads the repeat's own name; a value from the server (the phase) is drawn from `data`, not copied into state |
| The timer tab's layout | `timerTab` in `src/screens.ts`: a card with `phasePicker()`, `ring()`, `pieces()` (the rounds as joined puzzle pieces, `path`) and `controls()`; beside it (`split`, from 900 points wide) or under it `todayCard()`, the current task and the next ones; in the card the ring stands beside the rest only on a phone on its side (landscape and under 500 tall). +5 min is a `secondary` toolbar item of `homeScreen` | sizes come from `env.width`/`env.height` with a `coalesce` for older renderers; `page()` is every tab's column: 1,160 wide in two columns, else 760 |
| The idle screen (a desk clock) | `idleScreen` in `src/screens.ts`, `ring()` (the `timer` block's `size` and `ring`), `dots()` | `ambient` (README § 2.3): dark by default whatever the app's appearance, its sun button switches it to light (the renderers'); ink and ink2 for words, the accent only for the ring |
| The accessory bar | `accessoryScreen` in `src/screens.ts`, the manifest's `ui.accessory` | hidden when idle (its body's `if`); one line, 52 points at most |
| The live activity and its alerts | `src/live.ts` (`liveDocument`), `GET /api/live` in `src/app.ts` (`serveLive`), the manifest's `ui.live`, `contract/live.json` | plain data in the person's language, no expressions; ≤ 3 controls, each a path of the API; the activity id stays the same for one round (pause and resume included) |
| Keyboard shortcuts | `shortcuts()` in `src/screens.ts` | single keys only fire with no text field on the screen; check them with `parseShortcut`; never the same key twice |
| The web renderer it serves | `config.webDir` (`POMODORO_WEB`), `webRenderer` in `src/app.ts` (`entry`, `accessory`, `live`), `Dockerfile` (its `web` stage builds `packages/sdk/react`), `npm run web` | one prebuilt renderer for every extension: change it in `packages/sdk/react` (`tools/agent/trees/ui.md`) |
| The frame: top bar, title, the avatar and its menu | not Pomodoro's: the web renderer draws it (`packages/sdk/react`, `ownwing-design` `references/app-shell.md`) | change the renderer for every extension, never one extension's frame |
| The page that can't be a screen (sign-in refused, no access) | `src/pages.ts` (`problemPage`), `src/app.ts` § 1 | it is drawn before anyone is signed in |
| An MCP tool or resource for coding agents | `src/mcp.ts` (`ownwingTool`, one per action; the resource `ownwing://pomodoro/task/<id>`), the service it calls (`src/pomodoro.ts`, whose `onChange` feeds subscriptions), `test/mcp.test.ts`; the path is the manifest's `mcp.path`, mounted in `src/app.ts` | the gateway's token is checked by `@ownwing/sdk/mcp` (audience, `act`, `access`): never take a person's own session there; a write tool needs `access: "write"`; `docs/extensions.md` § Your extension in coding agents |
| What OwnWing's Home search finds in it | `src/app.ts` (`GET /api/search`, with `rank`, `searchQuery`, `searchAnswer` from `@ownwing/sdk/search`), the manifest's `search`, `contract/search.json` + `contract/README.md`, `test/app.test.ts` (§ search) | only the person's own tasks; `url` opens the task's form on Pomodoro's address; `docs/extensions.md` § Search |
| The icon | `icon.svg` (the `ownwing-icons` skill: a pink tile, a white stopwatch outlined in ink, a yellow wedge), the manifest's `launcher.color` | a changed icon needs `./ownwing ext remove pomodoro` and `ext add` |
| Its words | `t("pomodoro.<what>", …)`, then `tools/scripts/i18n/i18n extract` | the generator re-extracts under the new id; a number in a sentence is a placeholder `replace`d in the expression, formatted with `formatNumber` |
| Its listing (the feature graphic, six captioned screenshots on the web, iPhone and Android, light and dark, the descriptions, what's new) | `store/listing.json`, then `tools/scripts/app-listing/make.sh extensions/pomodoro` (the ownwing-app-listing skill; its demo data is `scripts/demo-data.mjs`) | a change to `src/screens.ts`, `src/live.ts`, the demo data, the icon or the manifest makes it stale (`pomodoro-listing` fails); a new version needs a new `whatsNew`; the generator doesn't copy `store/` |

## See it

```sh
tools/scripts/agent/checks.sh pomodoro ext-new
npm run web && npm run build
./ownwing ext preview pomodoro                # prints OWNWING_ID_ISSUER and OWNWING_ID_PUBLIC_KEY, and serves http://127.0.0.1:8788
PORT=3999 POMODORO_DATA=$(mktemp -d) POMODORO_USERS=$(mktemp -d) POMODORO_WEB=web OWNWING_ID_ISSUER=… OWNWING_ID_PUBLIC_KEY=… node dist/server.js   # then open the preview
```

The preview signs in for you and draws the screens exactly as the apps do (`?entry=/api/ui/idle` opens the idle
screen, `?entry=/api/ui/home?tab=stats` a tab); `tools/scripts/agent/mac.sh sim --route ext/pomodoro` is the iPhone's
view (`tools/agent/trees/ui.md`).

Realistic data for screenshots: `node scripts/demo-data.mjs <users dir> alice preview` writes a running focus round
(9 min in) on a named task, five tasks, two weeks of history and a five-day streak, relative to now (the preview signs
in as `preview`). Screenshots of every platform are in `docs/screenshots/pomodoro/` (`<system>-<screen>-<theme>.webp`).

- **iPhone**: `.agents/dev.json` tunnels port 3999 to the simulator. Start the server on `PORT=3999` with the preview's
  key, trade a device token for a session at `/api/auth/phone` (as `packages/sdk/react/preview/serve.mjs` does; the
  subject is `owner` or `u_` and ten letters), then `OWNWING_DEV_EXT_URL=http://localhost:3999
  OWNWING_DEV_EXT_TOKEN=<session> OWNWING_DEV_EXT_ENTRY=/api/ui/home?tab=stats OWNWING_DEV_EXT_COLOR=#EE5596
  OWNWING_DEV_EXT_ACCESSORY=/api/ui/accessory OWNWING_DEV_EXT_LIVE=/api/live tools/scripts/agent/mac.sh sim --route ext/pomodoro [--dark]`;
  `OWNWING_DEV_ORIENTATION=landscape` turns the app on its side (the picture comes out rotated: turn it upright).
- **Android**: `node scripts/screens-fixtures.mjs http://127.0.0.1:3999 <session>
  ../../clients/android/app/src/test/resources/pomodoro` dumps the screens and their data, then
  `tools/scripts/agent/android.sh recordPaparazziDebug --tests 'app.ownwing.adaptive.Pomodoro*'` draws them
  (`PomodoroShotsTest`: the tabs and the idle screen, portrait and landscape, light and dark).

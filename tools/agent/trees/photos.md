# Tree: Photos (`apps/photos`)

Each person's photo library on the plain files in `<users>/<username>/Photos`: every action changes the
real files (a network share and Files see it). Was Photos: the crate, `PHOTOS_*` / `PHOTOS_*`, the `photos` /
`photos-ml` containers, the `photos_session` cookie, the iPhone route prefix `photos/` and
`ModuleID.photos.rawValue` keep the name. Rules: `apps/photos/AGENTS.md`; API: `packages/contracts/photos/README.md`;
records `PRODUCT.md`, `docs/` (decisions 0001–0006).

**See it.** Never against a real library. `apps/photos/scripts/make-test-library.sh` once, then
`apps/photos/scripts/test-server.sh` (127.0.0.1:8097, serves the built web: `cd web && npm run build`
first; or `npm run dev` on :5178, proxied to 8097). Sign in with the cookie `node
apps/photos/scripts/dev-signin.mjs` prints (set it for 127.0.0.1). iPhone: `tools/scripts/agent/mac.sh sim
--route photos/home` signs in by itself while `photos-test` runs; routes `photos/<home|library|memories|people|more>`,
`photos/more/<people|places|albums|folders|desk|similar|settings|backup|favorites|…>`,
`photos/library/<viewer|viewer-info|viewer-edit|select>` (`tools/scripts/agent/routes.sh`).

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A field on a photo (Info) | `server/src/api.rs` `asset` (built with `json!`); `packages/contracts/photos/asset.json` (hand-edited, made-up values); `web/src/api.ts`, `viewer/Viewer.tsx` (Info panel); `PhotosCore/Models.swift` `Asset` (optional), `PhotosFeature/Viewer/InfoSheet.swift`; `parity.md` | fixtures are captured from the test server then scrubbed (README § Fixtures): never commit real values |
| A new collection or timeline view (like Favorites) | `api.rs` `timeline` (`match view.as_str()`) + `status` counts; `web/src/App.tsx` route, `shell.tsx` nav; `PhotosFeature/Shell/PhotosApp.swift` `PhotosCollection` (+ `title`), More list | the timeline is binary (`write_record`, 32-byte records, parsed in `web/src/api.ts` and `PhotosCore/Timeline.swift`); its ETag is the catalogue `generation` + the query |
| Anything that changes the catalogue | the handler, then `ctx.bump()` (`scan.rs`) | without `bump()` every client keeps its cached timeline (ETag 304: web `api.ts` timeline fetch, iPhone `PhotosModel.timeline`) |
| A file operation (move, rename, metadata) | `server/src/fileops.rs` (call `ctx.expect(rel)` before touching a file so the watcher doesn't re-index it), a route in `api.rs`; `web/src/actions.tsx`; `PhotosCore/PhotosAPI.swift`, `PhotosFeature/Actions/{ActionsHost,Sheets}.swift`; `scripts/e2e-fileops.py` | test on the reflinked test library only |
| A setting | server-side: `api.rs` `SettingsBody` + `settings_get`/`settings_set`, `packages/contracts/photos/settings.json`; per device: `web/src/prefs.ts`, `PhotosFeature/Theme/PhotosTheme.swift` `PhotosPrefs` keys; screens `web/src/pages/Settings.tsx`, `PhotosFeature/Screens/SettingsScreen.swift` | sections are in the iPhone's order (comment in `Settings.tsx`) |
| Search words or chips | `server/src/query.rs` `parse` (`Chip`), labels through `lang::t`; `web/src/pages/Search.tsx`; `PhotosFeature/Screens/SearchScreen.swift` | chips are matched by code, the label is translated |
| Desk / Review reasons | `server/src/{sorter,learn}.rs`, `reasons.rs` (translate stored English when sent, after `blocking(..).await`); `web/src/pages/{Desk,Review}.tsx`; `PhotosCore/Desk.swift`, `Screens/DeskScreens.swift` | spawn_blocking has no task-local language |
| Phone backup / Free up space | `server/src/backup.rs` (+ `backup/tests.rs`), `packages/contracts/photos/backup_*.json`; `PhotosCore/Backup/`, `PhotosFeature/Backup/`; `scripts/backup-test-server.sh` + `e2e-backup.py` | ADR `docs/decisions/0006-phone-backup.md`; never free what the server doesn't confirm it holds |
| Shared albums, the family library, backup rules for it | gateway side `server/src/spaces.rs` (+ the `family_library_shared_albums_and_rules` test in `gateway.rs`, real libraries on sockets); a library's side `server/src/family.rs` (`/api/family/auto`, `/api/internal/*`); `packages/contracts/photos/{shared_*,sharing_people,family*}.json`; `web/src/pages/Together.tsx`; `PhotosCore/Together.swift`, `PhotosFeature/Screens/TogetherScreens.swift` | a library never reads another's files: the gateway orders export/ingest; family ids carry `0x80000000`; design in `tools/agent/design/multi-user.md` § Family and shared albums |
| Smart features (search, faces) | `server/src/{ml,people,memories,dupes,quality}.rs`, `ml/` (`photos-ml`) | GPU work stays serialised |
| What another service of the stack reads (Contacts links its contacts to people) | `server/src/gateway.rs` `internal` + `internal_allowed` (`/internal/<sub>/…`, an allow-list: people, one person, a face crop, naming a person), `api.rs` `face_crop` (`?format=jpeg`) | only with Photos' internal key (`Gateway::internal_key`, `/run/service/photos`: Contacts holds it; else 403): never add a route here that changes anything else; Caddy blocks `/internal/` |
| The frame: top bar, sidebar, search, avatar menu, phone header and tab bar | `web/src/shell.tsx` (places: `tabs()` + `moreGroups()`, the sidebar's groups), `styles/shell.css` (the frame's look, the same in every app: edit `docs/brand/system/shell.css` and run `docs/brand/system/assets.mjs`), `index.html` (sets `data-sidebar` before the first paint) | the same in every app: `.claude/skills/ownwing-design/references/app-shell.md`; a new place goes in the sidebar and the iPhone's More, never the top bar |
| A new MCP tool (or a change to one) | `server/src/mcp/tools.rs`: a `Def` in `defs()` (name, words for an agent, `write`, hints, input and output schema) and its arm in `Api::run` (call the web API's own route through `Api::json`, never a library's files); `server/src/agent.rs` when the tool needs something a route doesn't answer (private photos and hidden people stay out there); regenerate `packages/contracts/mcp/photos.json`: `DEV_ARGS="-e MCP_SNAPSHOT_OUT=/data/photos-mcp.json" scripts/dev.sh cargo test --release mcp`, then copy `<PHOTOS_DEV_HOME>/data/photos-mcp.json` over it; a test in `server/src/mcp/tests.rs` (read can't write, another person's id, private) | the contract test fails until the snapshot is regenerated, on purpose; a tool takes and returns ids, never a path; ids of family photos have `FAMILY_BIT`; `parity.md` row stays "n/a: server side" |
| A notification (a shared album changed, a backup refused for room) | `server/src/notify.rs` (`album_changed`, `backup_failed`, `relay`; words `photos.notify.…`), called from `spaces.rs` (`POST …/items`) and `gateway.rs` `serve_person` (a 507 on `/api/backup/assets`); tests in `notify.rs` and `gateway.rs` | it is the gateway that posts (it holds sessions and the key); a library process never does. A stuck backup is told at most every 10 minutes (`Gateway::told`) |
| A visible string | web `t("photos.<area>.<what>", "English")`; server pages `i18n.rs` (app `photos-server`), API errors `lang::t`; iPhone `t("ios.photos.…")`; `tools/scripts/i18n/i18n extract` | machine-matched strings (backup protocol errors) stay English |

Checks: `scripts/dev.sh cargo test --release` (image `photos-dev:1`), `cd web && npm run lint && npm run build`.

## MCP (coding agents)

Photos serves its own MCP server (`tools/agent/design/mcp.md` § 4; the OwnWing MCP gateway, `apps/mcp`, calls it at
`http://photos:8080/mcp` with an app token and namespaces it `photos_*`). **The split:** the MCP server lives in
Photos' gateway (`server/src/mcp.rs`, `rmcp`, the version `apps/mcp` uses), not in each library process. The
gateway already routes every web call to the right library, the family library and the shared albums
(`gateway.rs` `serve_person`, which `answer` now calls too); a tool builds the web API's own request and runs it
through that, so scopes, validation and events are the web's and a library needs no MCP of its own. What only a
library can answer lives in `server/src/agent.rs` behind `/api/internal/agent/*` (gateway only): the photos an
agent may see, and the history it leaves.

- **Auth:** `Authorization: Bearer <app token>` (`ownwing_id.rs` `check_agent`): audience `photos`, `act` (the agent) and
  `access` `read|write` required, 401 otherwise; `read` can call no tool that changes anything (`Def::write`). The token is
  not single use (the MCP gateway reuses one for its 120 s).
- **Never reachable:** `private` photos (ID documents, cards) and hidden people: `agent.rs` `summaries` answers only
  `private=0` photos, the search and timeline records' private bit is dropped, an album made from an id that fails
  that is refused; asking for one is "not found", like another person's id (`get_photo`, `trash`… take ids of the
  person's own library, or the family library's when they take part in it; a shared album's photos are copies in an
  album store, listed as items, not photos of the person's library).
- **Who did it:** the tool call runs under `mcp::ACTOR`; `gateway.rs` `proxy_with` hands the agent's name to the library
  (`x-photos-actor`, vouched by the secret), `agent::record` notes every change in the library's `activity` table, and
  `GET /api/ops` entries say `by` ("Claude Code"); a shared album's items say `via` (`spaces.rs`).
- **Resources** `ownwing://photos/{photo,album,shared_album,person}/<id>` (a photo: metadata and its thumbnail as a
  resource of its own, `…/<id>/thumbnail`; an agent reaches Photos only through MCP, so there is no link to hand out
  and never a path), **prompts** `make_album_of_last_summer`, `who_is_in_these_photos`, **subscriptions** to a resource
  (the person's library `/api/events` stream; any change notifies each subscribed resource).
- **Limits:** a search returns at most 100 photos a page, a list call at most 200, an album task at most 500 photos,
  an id list at most 200; the gateway (`apps/mcp`) adds the text and rate limits.
- **Gaps:** worded search covers the person's own library only (the family library by dates: `space`); a shared
  album's photo itself is not readable (its items are listed); subscriptions watch the person's own library.

Test: `server/src/mcp/tests.rs` (real libraries behind the real gateway, a real MCP client); test folders need
`PHOTOS_ALLOW_NON_BTRFS` (the tests set it).

## Files

| Path | What |
|---|---|
| `server/src/api.rs` | router + every handler, binary timeline `write_record`, ETags |
| `server/src/gateway.rs` | `photos gateway` (ADR 0006): one `photos serve` per person behind one sign-in; `photos verify-copy` checks a copied library |
| `server/src/{ownwing_id,auth,signin,page,shares}.rs` | token checks, OIDC (`/auth/login`, `/auth/callback`, `/api/auth/phone`, events), `photos_session`, share passwords, error page |
| `server/src/{scan,watch,library,exif,dates}.rs` | catalogue from the files; watcher (polls: inotify is blocked on the share root) |
| `server/src/{fileops,edit,thumbs,vips,media}.rs` | real-file changes, non-destructive edits, thumbnails (s/m/l/p), HEIC, video proxy |
| `server/src/{ml,people,memories,query,sorter,learn,dupes,quality,private}.rs` | search (SigLIP2), faces, memories, query parsing, Desk sorter, near-duplicates, private |
| `server/src/{mcp.rs,mcp/tools.rs,mcp/tests.rs,agent.rs}` | the MCP server at the gateway's `/mcp`, its tools, tests; the library's side of it (what an agent may see, the activity it leaves) |
| `server/src/{db.rs,schema.sql}` | SQLite catalogue |
| `server/src/{i18n,lang,reasons}.rs`, `server/locales/` | the server's words in the person's language (gateway's `x-photos-locale`, else `Accept-Language`) |
| `server/src/backup.rs` | phone backup `/api/backup/*` |
| `ml/` | `photos-ml`: OpenVINO (SigLIP2, Marian fr/ar→en, SCRFD+ArcFace) |
| `web/src/` | React 19 + Vite PWA: `api.ts`, `grid/` (`layout.ts` = iPhone `GridLayout.swift`, keep in step), `viewer/`, `pages/`, `tools/i18n/` |
| `scripts/` | test library, test server :8097, review server :8098, backup test server :8096, e2e scripts |

Media URLs the iPhone uses: `/t/{key}/{s|m|l|p}`, `/api/full/{id}`, `/api/video/{id}?hevc=1`, `/api/face/{id}`.
Deploy: in the stack, `./ownwing update` (services `photos`, `photos-ml`). Memory: `photos-app`, `multi-user`.

# Photos contract (Photos in code)

Routes: `apps/photos/server/src/api.rs` (router near the top). Responses are built with `json!()`
in each handler, so the handler is the source of truth. Auth: OwnWing ID (`packages/contracts/auth/README.md`);
`POST /api/auth/phone {token, deviceName?}` with the app's OwnWing token (`aud` = its client id, `PHOTOS_CLIENT_ID`, default `photos`; from OwnWing ID's token exchange) answers `{"ok":true}`
and sets `photos_session`; native clients send it as a `Cookie` header. The body must be sent as
`Content-Type: application/json` (otherwise 415; the same for `POST /auth/events`). The cookie's
`Max-Age` is the session's real life: 24 hours behind the gateway (OwnWing ID vouches for a person
at sign-in), 400 days for a library on its own (test servers). A 401 means: get a new OwnWing token,
exchange again. Errors are `{"error": "…"}` with a 4xx/5xx status; a 5xx says only that something went
wrong (the detail is in the server's log).
A browser's write (POST, PATCH, PUT, DELETE with an `Origin` or `Sec-Fetch-Site`) must come from
Photos' own origin and send `X-Photos: 1`; native clients send neither header and are unaffected.

Swift: `clients/ios/Packages/OwnWingCore/Sources/PhotosCore` (`PhotosAPI` has one method per route; models in
`Models.swift`, `Collections.swift`, `Desk.swift`, bodies in `Requests.swift`). Tests:
`Tests/CoreTests/Photos*.swift` decode every fixture here and check each method's method, path and body.

## People (ADR 0006)

Behind `photos gateway` (`server/src/gateway.rs`) each OwnWing person has their own library process;
the API below is the same for each. The gateway answers `/auth/*`, `/api/auth/phone`, `/api/logout`,
`/api/session` and `POST /auth/events` (OwnWing ID's events: `revoke` ends a person's sessions,
`logout` only those signed in from that OwnWing ID session (the sign-in token's `sid`), `prefs`
keeps their light or dark, any other `evt` (or a `logout` without `sid`) is answered `{ok}` and
ignored, never taken for a revoke) itself. A library on its own (`photos serve`) answers `/auth/events` the same for the owner.
New public-link tokens of a person's library start with `<sub>~` (the owner's stay plain); the
gateway keeps every link's token and answers 404 for a `<sub>~` token it doesn't know, without
starting that library. Signed out, the gateway serves the app shell only (`/`, `/index.html`,
`/assets/*`, `/icons/*`, `/sw.js`, `/manifest.webmanifest`; any other page gets the shell; `/api/*`,
`/t/*`, `/map/*` and anything but GET/HEAD answer 401). A role without `purge` gets 403 on
`POST /api/trash/empty` and on `POST /api/settings` with fewer `trash_days` than now (raising it,
or keeping it, is anyone's), without `links` 403 on `POST /api/shares`;
someone with no `library` scope gets 403 everywhere but the shared albums they are in. Settings'
`library.path` names the person's folder (`<PHOTOS_USERS_LABEL>/<username>/Photos`; the owner's: `PHOTOS_LIBRARY_LABEL`).

## Family and shared albums (behind the gateway; `server/src/spaces.rs`, `family.rs`)

Design: `tools/agent/design/multi-user.md` § Family and shared albums. `GET /api/session` adds
`user.sub`, `sharing` (the `shared` scope) and `family` (`library` + `shared`) (`session.json`).

- **The family library**: `GET /api/timeline?view=library|favorites|videos|live&space=family|both`
  (binary, as below): family photos carry the high bit of their id (`0x80000000`); every per-photo
  route and `ids` list takes them as they are. `GET /api/family` → `{photos, videos}`
  (`family.json`); `POST /api/family/move {ids, to: "family"|"personal"}` → `{moved}`
  (`family_move.json`), moves files. `GET|POST /api/family/auto {on, home: {lat, lon, radius_m} |
  null, people: [person id]}` → the rules as saved (`family_auto.json`; radius 10–50 000 m).
- **Shared albums**: `GET /api/shared-albums` → `{albums: [{id, name, owner: {sub, name}, role:
  owner|editor|viewer, count, cover, color, from, to, updated_at}]}` (`shared_albums.json`);
  `POST /api/shared-albums {name, grants?}` → `{id}`; `GET /api/shared-albums/{id}` → `{id, name,
  owner, role, grants: [grant], items: [{id, added_by, added_at}], names: {sub: name}}`
  (`shared_album.json`); `PATCH {name}`, `DELETE` (owner); `POST|DELETE …/grants` with a grant /
  `{grantee}` (owner) → the album; `POST …/leave`; `POST …/items {ids}` (owner, contributors:
  copies of their photos, family ids too) → `{added}`; `DELETE …/items {ids}` (what you added; the
  owner anything) → `{removed}`; media `…/timeline`, `…/t/{key}/{size}`, `…/full/{id}`,
  `…/video/{id}`, `…/original/{id}` (ids are the album's). Someone not in it gets 404; a viewer
  adding, or anyone but the owner changing grants, 403. A grant is OwnWing's sharing shape:
  `{"grantee": {"kind": "person"|"family", "sub": "u_…"|"_family"}, "role": "viewer"|"editor"}`.
  `GET /api/sharing/people` → `{people: [{sub, name, username}]}` (`sharing_people.json`).
## Across the apps (search, storage, export, erase)

The shapes are `packages/contracts/workspace/README.md`'s; here is only what Photos puts in them.

- `GET /api/search?q=&limit=` (the person's session): with `limit` in the query, the shared JSON
  hits (`search-hits.json`), the same search as Photos' own, best first, at most `limit` (1..50,
  default 20; empty `q`: no items). `id` is the photo's id, `title` its file name (else its caption),
  `subtitle` `YYYY-MM-DD · place, country` (the place's French or Arabic name in those languages;
  no place: the day only), `kind` `photo` or `video`, `date` when it was taken (ms, UTC), `url`
  `/search?q=<q>&photo=<id>` (the photo open over the same search on the web), `thumb` `/t/<key>/s`.
  Without `limit`, the binary answer below, unchanged.
- `GET /api/usage`, `POST /api/export`, `POST /api/erase` with `X-OwnWing-Service` (evt `usage`,
  `export`, `erase`): answered by the gateway for any person. Usage (`usage.json`) counts their
  library folder, their data (catalogue, thumbnails) and app data (trash, originals); `items` their
  photos and videos. Export is a ZIP (stored, ZIP64) of their Photos folder's files as they are,
  under `Photos/`; 204 when it holds none. Erase stops their library and deletes its folder, their
  data and app data, their sessions, public links and profile; the owner: 403. A library on its own
  answers for the owner only (anyone else: 0/0, 204, erased). Without a valid token for that route: 401.

## For coding agents (MCP)

Photos' own MCP server, at the gateway's `/mcp` (stack network only; `packages/contracts/mcp/photos.json` is its tool
list, tested). Two additive fields come from it, for web and phone to ignore: an `GET /api/ops` entry made by
an agent has `by` (the agent's name), and a shared album's `items[]` has `via` when an agent added the photo.
`/api/internal/agent/*` and the `x-photos-actor` header are the gateway's, never a client's.

## Binary and streams

- `GET /api/timeline?view=…` and `GET /api/search?q=…[&sort=date]` answer a **binary** list, 32
  bytes per photo, little-endian: `u32 id, u64 thumb key, i64 taken (local wall-clock s), u16 w,
  u16 h, u16 duration s, u8 flags, u8 flags2, u32 avg colour`. flags: 1 video, 2 live, 4 favorite,
  8 archived, 16 trashed, 32 no thumb, 64 undated, 128 RAW stack; flags2: 1 screenshot, 2 private.
  Views: library (default), favorites, archive, videos, live, trash, private, missing, pets,
  `person&person=`, `album&album=`, `folder&folder=`, `similar&id=`, `range&from=&to=`,
  `bbox&s=&n=&w=&e=`. The timeline sends a weak ETag (304 on `If-None-Match`). Search adds headers
  `x-search-count`, `x-search-lang`, `x-search-translated` (percent-encoded), `x-search-read`
  (percent-encoded JSON `{chips: [{kind, label, source, code?, year?, year_to?, month?, season?}], rest}`; `label` is the English text, `code` + values let a client word `when`/`kind` chips in the person's language: when `today yesterday this_week last_week this_month last_month year years month season`, kind `video favorite screenshot live`, `season` `summer winter spring autumn`, `month` 1..12).
- `GET /api/events`: Server-Sent Events, `event: change` / `data: <generation>`, sent at once and
  on every change; `:` keep-alives every 20 s (`events.txt`).
- Media: `/t/{key16hex}/{s|m|l|p}`, `/api/full/{id}`, `/api/original/{id}`,
  `/api/video/{id}?hevc=1` (202 `{"preparing":true}` + Retry-After while a proxy is prepared),
  `/api/face/{id}` (WebP), `/map/{path}` (basemap files), and the share-link variants under
  `/api/public/{token}/…` (`t/{key}/{size}`, `full/{id}`, `video/{id}`, `original/{id}`).
  Every media answer carries `X-Content-Type-Options: nosniff` and `Content-Security-Policy:
  sandbox; default-src 'none'`. A library file's `Content-Type` comes from its extension (jpg,
  png, gif, webp, avif, bmp, heic, heif, tif, dng; mp4, mov, m4v, 3gp, avi, mkv, webm), never from
  its contents; any other name is `application/octet-stream` with `Content-Disposition:
  attachment`. A file that is a symlink, or that resolves outside the library, answers 404.
  A link with `allow_download: false`: `original/{id}` is 403, `full/{id}` is a JPEG made again
  with no metadata (no EXIF, place, dates, XMP or ICC profile), `video/{id}` only ever the H.264
  copy (202 `{"preparing":true}` while it is made), never the original file.
- `POST /api/asset/{id}/edit/preview[?small=1]` with an edit body answers `image/jpeg`.
- Editors render their preview on the device: `edit/preview` with `{}` once for the base image (upright,
  unedited), then everything local; Save sends the edit once. `edit-golden.json` holds reference vectors
  from the server's renderer (`apps/photos/server/src/edit.rs`, test `edit::tests::golden_vectors`, which
  also fails when the file is stale): per edit, the levels, the 256-entry tone LUT and the per-pixel
  output for fixed colours and positions. Web (`apps/photos/web/src/viewer/editMath.test.ts`) and Swift ports must
  match within 1. Regenerate: `DEV_ARGS="-e EDIT_GOLDEN_OUT=/data/edit-golden.json" scripts/dev.sh cargo
  test --release golden_vectors` in `apps/photos`, then copy `<PHOTOS_DEV_HOME>/data/edit-golden.json` here.

## JSON routes

| Route | Body | Answer (fixture) | Swift |
|---|---|---|---|
| GET /api/session | | `session.json`: `{signed_in}`, and once signed in `theme` (`system`, `light` or `dark`: the person's OwnWing setting, from the OwnWing token's `theme` at sign-in and the `prefs` event after), `locale` (their OwnWing language as a BCP 47 tag, null = automatic; from the token's `locale` claim at sign-in and the `prefs` event after) and `user {name, username}` | `session()` |
| POST /api/auth/phone | `{token, deviceName?}` | `{ok}` + cookie | `signIn(ownwingToken:deviceName:)` |
| POST /api/logout | | `{ok}` | `signOut()` |
| GET /api/status | | `status.json` | `status()` |
| POST /api/thumbhashes | `{ids}` ≤2000 | `thumbhashes.json` (id → base64) | `thumbhashes(_:)` |
| POST /api/assets/brief | `{ids}` ≤1000 | `assets_brief.json` | `briefs(_:)` |
| GET /api/daylabels | | `daylabels.json` (day → place) | `dayLabels()` |
| GET /api/home | | `home.json` | `home()` |
| GET /api/asset/{id} | | `asset.json`, `asset_trashed.json` | `asset(_:)` |
| GET /api/asset/{id}/lines | | `asset_lines.json` | `lines(_:)` |
| GET /api/similar | | `similar.json` | `similarGroups()`, `resolveSimilar(_:keep:)` |
| POST /api/assets/flags | `{ids, favorite?, archived?, private?}` | `{changed}` | `setFlags`, `setFavorite`, `setArchived`, `setPrivate` |
| POST /api/assets/trash | `{ids}` | `batch_trash.json` | `trash(_:)` |
| POST /api/assets/restore | `{ids}` | `{restored, batch}` | `restore(_:)` |
| POST /api/trash/empty | | `{deleted}` | `emptyTrash()` |
| POST /api/assets/move | `{ids, folder}` | `{moved, batch}` | `move(_:to:)` |
| POST /api/assets/meta | `{ids, taken_local?, tz?, shift_secs?, gps?, clear_gps?, description?, rotate?}` | `{changed, batch}` | `changeMeta(_:_:)`, `rotate(_:quarterTurns:)` |
| POST /api/asset/{id}/rename | `{name}` | `batch_rename.json` | `rename(_:to:)` |
| GET /api/asset/{id}/edit | | `edit.json`, `edit_none.json` | `edit(_:)` |
| POST /api/asset/{id}/edit | edit | `{path}` | `saveEdit(_:_:)` |
| POST /api/asset/{id}/revert | | `{ok}` | `revertEdit(_:)` |
| GET /api/ops | | `ops.json` | `ops()` |
| POST /api/ops/undo | `{batch}` | `{undone}` | `undo(batch:)` |
| GET /api/folders?path= | | `folders.json` | `folders(_:)` |
| POST /api/folders | `{path}` | `{path}` | `createFolder(_:)` |
| GET /api/albums | | `albums.json` | `albums()` |
| POST /api/albums | `{name, description?, ids?}` | `{id}` | `createAlbum(name:description:ids:)` |
| GET /api/albums/{id} | | `album.json` | `album(_:)` |
| PATCH /api/albums/{id} | `{name?, description?, cover_asset_id?}` | `{ok}` | `updateAlbum(_:_:)` |
| DELETE /api/albums/{id} | | `{ok}` | `deleteAlbum(_:)` |
| POST / DELETE /api/albums/{id}/assets | `{ids}` | `{added}` / `{removed}` | `addToAlbum`, `removeFromAlbum` |
| GET /api/people | | `people.json` | `people()` |
| GET /api/people/{id} | | `person.json` | `person(_:)` |
| PATCH /api/people/{id} | `{name?, hidden?, cover_face_id?}` | `{ok}` | `updatePerson`, `renamePerson`, `setPersonHidden`, `setPersonCover` |
| POST /api/people/merge | `{ids, into}` | `{ok}` | `mergePeople(_:into:)` |
| GET /api/people/suggestions | | `people_suggestions.json` | `peopleSuggestions()` |
| POST /api/people/not-same | `{a, b}` | `{ok}` | `notSamePerson(_:_:)` |
| GET /api/people/{id}/maybe | | `people_maybe.json` | `maybeFaces(_:)` |
| POST /api/faces/{id}/assign | `{person_id}` (null = nobody) or `{name}` | `{person_id}` | `assignFace(_:to:)`, `assignFace(_:newPersonNamed:)` |
| POST /api/faces/{id}/not | `{person_id}` | `{ok}` | `faceIsNot(_:person:)` |
| GET /api/face/{id}[?format=jpeg] | | a square crop of the face: a cached WebP, or with `format=jpeg` a JPEG (what a contact's photo in Contacts needs) | web `<img>`, Contacts |
| GET /api/map | | `map.json` (`[id, lat, lon, key, taken]`) | `mapPoints()` |
| GET /api/memories | | `memories.json` | `onThisDay()` |
| GET /api/memories/feed | | `memories_feed.json` | `memories()` |
| GET /api/sorter | | `sorter.json` | `sorter()` |
| POST /api/sorter | `{mode}` | `{ok}` | `setSorterMode(_:)` |
| POST /api/sorter/plan | `{ids?}` or `{folder?}` (dry run) | `sorter_plan.json` | `sorterPlan(_:)` |
| POST /api/sorter/file | `{ids, category?}` | `{moved, batch}` | `fileSorted(_:)` |
| GET /api/sorter/review | | `sorter_review.json` | `sorterReview()` |
| GET /api/shares | | `shares.json` | `shares()` |
| POST /api/shares | `{title?, album_id?, ids?, password?, expires_days?, allow_download?}` | `share_created.json` | `createShare(_:)` |
| DELETE /api/shares/{id} | | `{ok}` | `deleteShare(_:)` |
| GET /api/public/{token} | | `public_share.json`, `public_share_locked.json` | `publicShare(_:)` |
| GET /api/public/{token}/timeline | | binary | `publicTimeline(_:)` |
| GET /api/settings | | `settings.json` (no device list: signed-in devices are OwnWing ID's) | `settings()` |
| POST /api/settings | `{trash_days?, nightly_hour?}` (1–365, the apps offer 7/14/30/60/90; 0–23, default 1) | `{ok}`; 403 (nothing saved) when fewer `trash_days` than now come from a role without `purge` | `updateSettings(_:)` |
| POST /api/settings/rescan | | `{started}` | `rescan()` |
| GET /api/backup | | `backup.json` | `backupOverview()` |
| POST /api/backup/devices | `{install_id, name, model?}` | `backup_device.json` | `registerBackupDevice(installID:name:model:)` |
| PATCH /api/backup/devices/{id} | `{name?, paused?}` | `backup_device.json` | `updateBackupDevice(_:name:paused:)` |
| DELETE /api/backup/devices/{id} | | `{ok}` | `forgetBackupDevice(_:)` |
| POST /api/backup/devices/{id}/report | `{state, pending, pending_bytes, issues, current?}` | `backup_report.json` | `reportBackup(_:_:)` |
| POST /api/backup/check | `{device, items: [{key, sha256?, name?, taken?, w?, h?, kind?}]}` ≤500 | `backup_check.json` | `checkBackup(device:items:)` |
| POST /api/backup/assets | `{device, key, taken?, tz?, lat?, lon?, favorite, resources: [{role, name, size, sha256}], again?}` | `backup_asset.json`, `backup_asset_have.json` | `beginBackup(_:)` |
| GET /api/backup/assets/{id} | | `backup_asset_done.json` | `backupAsset(_:)` |
| PUT /api/backup/uploads/{upload}/{n} | chunk bytes + `Content-Digest: sha-256=:…:` | `backup_chunk.json` | `uploadChunk(…)`, `chunkRequest(…)` |
| GET /api/backup/devices/{id}/gone | | `backup_gone.json` | `backupGone(device:)` |
| POST /api/backup/verify | `{device, items: [{key, files: [{role, size, sha256}]}]}` ≤500, 1–5 files each | `backup_verify.json` | `verifyBackup(device:items:)` |

Not in the Swift client on purpose: `GET /auth/login?next=[&prompt&max_age]` and
`/auth/callback?code&state&iss` (the browser's OwnWing ID sign-in: OpenID Connect code + PKCE, the
code redeemed server to server at `OWNWING_ID_TOKEN_URL`; packages/contracts/auth § OpenID Connect), `GET /auth/account`,
`GET /auth/apps` and `GET /auth/logout` (302 to `<OWNWING_ID_URL>/account`, to `<OWNWING_ID_URL>/` (the launcher) and to `<OWNWING_ID_URL>/oauth/logout?client_id=<client>&post_logout_redirect_uri=<PHOTOS_PUBLIC_URL>`:
the web app's account link, All apps and sign-out, so it never names OwnWing ID's address) and `POST /api/public/{token}/unlock` (a visitor's password cookie for a share page:
`ps_<16 hex of blake3(token)>`, `Path=/api/public/<token>`, `HttpOnly`, `Secure` on the real site,
30 days; wrong passwords lock out that client on that link only, 429 after five).

## Phone backup

`/api/backup/*` (`apps/photos/server/src/backup.rs`, `apps/photos/docs/decisions/0006-phone-backup.md`).
The stack's other services reach a person's people through the gateway's `/internal/<sub>/<api path>` (only with the key to Photos' internal routes in `X-OwnWing-Internal-Key`, which Contacts holds: else 403 `{error:"forbidden"}`; Caddy never routes it): `GET /api/people`, `GET`/`PATCH /api/people/{id}`, `GET /api/face/{id}`, read as that person. Contacts uses it to link a contact to a person (`packages/contracts/contacts/README.md`).

Every route needs the `library` scope behind the gateway; a person without a library of their own
gets 403. Each person's photos go to their own library, because each library is its own process.
A device registers once per install. Then, per photo:

1. `check`: `have`, `likely` or `missing`. `have` means the SHA-256 is in the library or was
   backed up before. `likely` means a library photo has the same capture second and size.
2. A manifest of the photo's files. Roles: `photo`, `live_video`, `video`, `raw`, `render`, each
   with its own extension.
3. Chunks of `chunk_size`, in any order, each with its own `Content-Digest`.

The server finishes the photo by itself when the last chunk arrives:
- it checks the whole file's SHA-256 and the real file type;
- it fills a date or place only when the file has none;
- it renames every file with one shared stem into `Camera Uploads/<device>/YYYY/MM`;
- it hands them to the sorter.

Asset states: `receiving` → `verifying` → `placed` (in the inbox) → `filed` (sorter) → `done`
(catalogued, `asset_id` set), or `failed` (send the manifest again to restart). Refusals:
- 400: a bad name or body;
- 413: too big;
- 422: a damaged chunk;
- 423: paused in Photos;
- 429: busy, with `Retry-After`;
- 507: the server is full, or the quota is used up.

Free up space (iOS) asks `verify` right before deleting from the phone. Unlike `check`, it answers
only from what the library holds now: per file, `held` is true when a catalogued file of a photo
that is not in Photos' trash has that SHA-256 and size (or is the file the server stored for that
upload after filling a missing date or place), and the file on disk still has the size and
modification time its hash was taken at. A hash that was only ever backed up, this device's own
key, or a likely match never count. `held` keeps the order of `files`.

`gone` lists the photos this device backed up that the library no longer holds, one entry per key:
`why` is `trash` (in Photos' trash; `asset` is the library photo to restore), `deleted` (the trash
was emptied) or `missing` (the file went away outside Photos). A key is not gone while any of its
uploads leads to a present photo, or a present file has the bytes it sent. Photos set aside as
duplicates are never listed. A manifest with `again: true` (the phone's "Back up again") is sent
afresh when its earlier copy is gone; without it backup stays one-way and `check` keeps answering
`have` for a photo deleted in Photos.

`GET /api/asset/{id}` answers `backup: {device, at}` for photos the backup sent. The fixtures were
captured from `scripts/e2e-backup.py` against `scripts/backup-test-server.sh` and given round
numbers. `backup_asset_done.json` and the busy device in `backup.json` follow the handler's code.

## Fixtures

Captured from the test server (`scripts/test-server.sh`, :8097) with read-only calls, then every
personal value replaced (names, places, paths, captions, read text, coordinates, thumbnail keys,
tokens) keeping keys, types and nesting; arrays cut to 2–3 items. The test library had no albums,
places, memories list, sorter log, merge suggestions or review queue, so `albums.json`,
`album.json`, the `place` objects, `memories.json`, `sorter.json`'s `recent`,
`people_suggestions.json`, `people_maybe.json` and `sorter_review.json` items are written to the
handlers' code. Never commit the owner's real catalogue.

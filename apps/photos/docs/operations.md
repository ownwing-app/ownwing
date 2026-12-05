# Operations

## Everyday

| Need | Do |
|---|---|
| Update after code changes | `./ownwing update` at the repo root (the stack) |
| Logs | `./ownwing logs photos` · `./ownwing logs photos-ml` |
| Status (counts, queues, guard) | the masthead's working dot, or `GET /api/status` |
| Restart | `docker compose restart photos photos-ml` at the repo root |

Both containers restart by themselves after a reboot (`restart: unless-stopped`). If the library's
drive is mounted late, the app waits for it and never treats an empty mount as "everything deleted".

## Where things live

| What | Where (the stack's variables, `docs/configuration.md`) |
|---|---|
| The photos (the truth) | `<users>/<username>/Photos` for everyone, the owner included (`/photos` in the container) |
| Trash, kept originals, catalogue backups | `PHOTOS_APPDATA` (`/appdata`): `{trash,originals,db-backups}`, `libraries/<sub>/` for everyone but the owner |
| Catalogue and thumbnails | `PHOTOS_DATA` (`/data`): `catalog.db`, `thumbs/`, `video/`, `full/`; `gateway/`, `libraries/<sub>/` |
| Models | `PHOTOS_MODELS`: `ov/`, `faces/`, `hf/`, `ocr/`, `geo/`, `map/` (§ ML models) |

## Scheduled work (inside the app)

- Daily at the hour set in Settings (01:00 by default; or at the next start if the server was off):
  catalogue backup → full rescan → empty trash older than the retention set in Settings (30 days) → prune metadata backups older than 30 days → forget assets missing for
  30 days → queue video proxies.
- Continuously: new files → thumbnails → places → embeddings → faces → people.

## Backups and restore

- Catalogue (favorites, albums, people, op log): `<PHOTOS_APPDATA>/db-backups/catalog-YYYY-MM-DD.db`
  (14 daily, 8 Sundays), plus a copy before every bulk action of 50+ photos.
  Restore: `docker compose stop photos` (repo root), copy the backup over `<PHOTOS_DATA>/catalog.db`
  (delete `catalog.db-wal` and `catalog.db-shm`), `docker compose start photos`. The startup scan
  reconciles anything that changed on disk since.
- Photos themselves: the app's trash, and whatever snapshots or backups the server keeps of the
  people's folders (Btrfs snapshots are a good fit).
- Edits: originals in `<PHOTOS_APPDATA>/originals/<asset>/` (Revert in the editor).
- Thumbnails, previews, proxies, embeddings, faces are derived; delete `data/thumbs` etc. to rebuild.

## Settings

Account menu (the avatar, top right; the same on the web and the iPhone) → Settings. In order:
Browsing (on this device: the page Photos opens on, the default view of photo lists, the greeting),
Library (counts, a manual full rescan, space used), Phone backup (→ the Backup page), Sorter (its
mode), Trash and upkeep (on the server, kv table: `trash_days` 7/14/30/60/90, 30 by default;
`nightly_hour`, 01:00 by default), Sharing (copy or turn off links), Appearance (the accent, on this
device), About. Light or dark, motion on the iPhone, the passcode and the signed-in devices are
OwnWing ID's (Your OwnWing account); Photos keeps each person's light or dark from OwnWing ID (the
token's `theme` at sign-in, the `prefs` event after) and serves it in `/api/session`.

## Sign-in (OwnWing ID)

The browser uses OpenID Connect (authorization code + PKCE): `GET /auth/login?next=`
keeps a state, a nonce and the PKCE verifier in the `ow_state` cookie and sends the browser to
`OWNWING_ID_URL/oauth/authorize`; `GET /auth/callback?code&state&iss` checks the state and the issuer,
redeems the code server to server at `OWNWING_ID_TOKEN_URL` (default `http://id:3000/oauth/token`,
over the shared Docker network) and verifies the ID token (an OwnWing token, its nonce this browser's) before it
starts a `photos_session`; the iPhone posts Photos' OwnWing token (from OwnWing ID's token exchange) to
`POST /api/auth/phone` (JSON only). One flow, `server/src/signin.rs`, used by the gateway (sessions in `gateway.db`, 24 h, the
cookie's Max-Age too; spent token ids are kept there, so a restart can't replay one) and by a
library on its own (test servers: owner only, sessions in its catalogue); behind the gateway a
library has no sign-in routes. Signed out, the gateway serves only the app shell. Checks:
server/src/ownwing_id.rs, packages/contracts/auth/README.md. Env: `OWNWING_ID_PUBLIC_KEY` (from the stack's
`.env`), `OWNWING_ID_ISSUER`, `OWNWING_ID_URL`, `OWNWING_ID_TOKEN_URL`, `PHOTOS_PUBLIC_URL`, `PHOTOS_CLIENT_ID` (the client id and token audience:
`photos` by default). The web app's account
link, All apps and Sign out go through the server (`GET /auth/account`, `GET /auth/apps`,
`GET /auth/logout`), which sends the browser to `OWNWING_ID_URL/account`, `OWNWING_ID_URL/` and
`OWNWING_ID_URL/oauth/logout?client_id=<client>&post_logout_redirect_uri=<PHOTOS_PUBLIC_URL>`. Test and review servers trust a dev
key instead: `node scripts/dev-signin.mjs [base-url]` prints a session cookie.

## Serving media safely

Library files are opened with `O_NOFOLLOW` and served only when the opened file really lies inside
the library (`library::open_inside`; thumbnails, full JPEGs, video proxies and the sorter read the
same way), with a `Content-Type` from the extension (`media::content_type`), `nosniff` and a
sandbox CSP. A share link with downloads off sends a JPEG made again without metadata
(`data/shared/`) and the H.264 copy of videos, never an original. Share passwords: a cookie per
link (`Path=/api/public/<token>`), wrong guesses throttled per link and client address (the
gateway passes the client's address, from the proxy's `X-Real-IP`). A person's library
is started for a public link only when `gateway.db` knows the link (noted as it is made, read from
the catalogues at start).

## Memories

`GET /api/memories/feed` (server/src/memories.rs) builds the Memories page in one pass over the
catalogue: on this day, trips (days whose photos sit more than 80 km from home, home being the most
common place), seasons, years and the people seen most; "moments" (sunsets, snow, the sea…) come from
the image model and are cached for six hours. Everything else is cached until the library changes.
Screenshots, memes, documents and To review never become memories.

## The sorter (Desk)

Photos files every new upload in `Camera Uploads` (2 min after it is complete). Mode: Settings → Sorter or the Desk (Files uploads /
Shadow / Paused). Each batch is on the Desk with undo; log: `./ownwing logs photos | grep sorter`. The
deployment's `scripts/boot-check.sh` flags a file left in `Camera Uploads` for over 30 min. Thresholds: `PHOTOS_SORT_TEMP`,
`PHOTOS_SORT_MIN_CONF` (see docs/decisions/0002-sorter.md).

## ML models

Kept in `PHOTOS_MODELS` (not in the images; default `<data>/photos/models`):
- `ov/siglip2/` SigLIP2 so400m as OpenVINO IR. Rebuild: `ml/Dockerfile.convert` image +
  `python3 bakeoff.py convert siglip2` (see ml/bakeoff/bakeoff.py).
- `faces/det_10g.onnx`, `faces/w600k_r50.onnx` from InsightFace buffalo_l (v0.7 release).
- `hf/` Helsinki-NLP opus-mt-fr-en and opus-mt-ar-en (downloaded once; the service runs offline).
- Files' AI (`tools/agent/design/drive.md` § AI as built), in the same folder:
  - `text/multilingual-e5-small/`: `intfloat/multilingual-e5-small` (MIT), downloaded once
    (`huggingface-cli download intfloat/multilingual-e5-small --local-dir text/multilingual-e5-small`).
    Without it, Files' search by meaning, OCR and similar files are off.
  - `llm/qwen3-4b-int4-ov/`: `OpenVINO/Qwen3-4B-int4-ov` (Apache-2.0, about 2.5 GB), the same way. Used only
    with a GPU (`compose.gpu.yaml`, `DEVICE=GPU`): Files' ask your files and summaries.
- `geo/places.tsv`: `scripts/build-places.py`. `map/`: `world.pmtiles`, `local.pmtiles`,
  `assets/` (fonts, sprites); rebuild with the pinned `protomaps/go-pmtiles:v1.31.2` image (see
  `regions.geojson`, generated from the photos' GPS cells).

**Licences.** The models are third-party and are not covered by OwnWing's MIT licence; each keeps its
own terms. InsightFace buffalo_l (the faces) is for research and personal use only: fine for a
family's own library, not for a product or a service you sell. SigLIP2 is Apache 2.0, the
Helsinki-NLP opus-mt models are CC BY 4.0, `intfloat/multilingual-e5-small` is MIT and Qwen3-4B is
Apache 2.0. The models are optional: without them Photos still works, minus search by meaning,
faces and translation.

## Known limits

- Apps that index the same folder by path (Nextcloud's scanner, for one) cannot see moves: a rename
  or move done here looks to them like a delete plus a new file.
- Burst stacks are not grouped yet (RAW+JPEG pairs are).
- A damaged file (an empty MP4, a MOV with a broken moov atom) has no thumbnail; it stays listed.


## Smart features: commands and switches (2026-11-28)
- `photos learn`: train the sorter's probe now and print what it measured (0005). It also trains
  nightly and 20 s after photos are filed.
- `photos ocr-gate`: how many photos the OCR gate would read (dry run; needs photos-ml).
- `PHOTOS_BACKFILL=1` (the photos service's environment): work through the existing library at once instead of only at night
  (01:00 to 07:00) or while the 1-minute load is under 2. New photos never wait.
- photos-ml runs two processes: the search side (query text tower INT8, translation, kept an hour)
  and a picture worker (SigLIP2 image tower, faces, OCR) started per batch and stopped 5 min after
  the last one, which gives the GPU driver's memory back. `IDLE_GPU_SECONDS`, `IDLE_CPU_SECONDS`.
- `scripts/ml-bench.sh LABEL` (WAIT_UNLOAD=330 to also measure memory after unloading) writes
  docs/perf/<date>-LABEL.json.
- `analysis(asset_id, stage, version, ok)`: one row per photo and stage (embed, faces, ocr); ok 2 =
  skipped by its gate. Raising EMBED_V / FACES_V / OCR_V in ml.rs re-runs only that stage.

## Phone backup (since 2026-11-30)

The OwnWing iPhone app backs up the camera roll itself (Photos › Backup; `docs/decisions/0006-phone-backup.md`).

- Uploads are staged in `<library>/.photos-incoming/` (hidden, same volume), then placed in
  `Camera Uploads/<device>/YYYY/MM/` and filed by the sorter at once. If the sorter is paused or
  in shadow mode, they wait in the inbox.
- Settings › Phone backup on the web lists every phone, with Pause, Rename and Forget.
- Limits: a free-space floor of 20 GiB (`kv backup_free_floor`, in bytes) and an optional quota
  (`kv backup_quota_bytes`). The chunk size is 16 MiB (`PHOTOS_BACKUP_CHUNK` or
  `kv backup_chunk_size`).
- The nightly job removes uploads left unfinished for a week. Library files get a SHA-256 for
  the phone's dedupe: new and changed files at scan time, older ones in slices from the job loop.
- **Moving from another uploader** (Nextcloud, Google Photos' folder sync, …):
  1. Deploy.
  2. On the iPhone: Photos › Backup › Back up everything. Photos the other uploader already put in
     the library are recognised and not sent again.
  3. When "All … backed up" shows, turn off the other app's auto upload.
- Testing: `scripts/backup-test-server.sh` starts a throwaway reflink copy of the test library on
  :8096, then `python3 scripts/e2e-backup.py`. To test people, run `scripts/backup-test-server.sh
  gateway` and `python3 scripts/e2e-backup.py --gateway`; `scripts/dev-signin.mjs` takes
  `--sub/--usr/--scope`. Rebuild first (`scripts/dev.sh cargo build
  --release`): the target folder is shared with other branches.

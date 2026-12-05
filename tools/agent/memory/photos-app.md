---
name: photos-app
description: "Photos in apps/photos: Rust + React PWA on the plain files in each person's <users>/<name>/Photos, OpenVINO ML on the GPU, a built-in sorter, phone backup; test on copies only"
metadata:
  type: project
---

Named Photos, then Photos (2026-11-26), Photos again in the UI since 2026-12-01; the crate, the
`PHOTOS_*` / `PHOTOS_*` variables, and the
`photos_session` cookie keep their names. Built 2026-11-25/26 at the owner's request (Immich and
Nextcloud Memories were rejected). In the stack: services `photos` (Rust, `photos gateway` runs one
library process per person) and `photos-ml` (OpenVINO, internal network; an Intel GPU with
`compose.gpu.yaml`). Design: the suite's Calm Console look and motion (frame, floating pills, left
column, sliding black indicators, GSAP blur reveals, View Transitions), a yellow default accent
with dark ink. PRODUCT.md / DESIGN.md / .impeccable/ in `apps/photos`.

Key facts:
- Every action changes the real files; trash, originals and db-backups live beside the library on
  the same filesystem (reflinks; `<users>/.ownwing/photos` in the stack). Catalogue and thumbnails
  are in `<data>/photos/`.
- Some NAS systems' ACLs deny inotify on a share's root: the watcher watches subfolders and polls
  the root.
- ML: SigLIP2 so400m (bake-off winner, `apps/photos/docs/decisions/0001-search-model.md`), Marian
  fr/ar→en query translation, InsightFace buffalo_l faces. GPU work must stay serialised (concurrent
  compile + inference deadlocked the GPU plugin); the service has a watchdog.
- The built-in sorter is the only sorter (kv `sorter_mode=active`); never run a second one beside it
  (two sorters would race). Watch the Desk / To review on early uploads.
- Phone backup is Photos' own (since 2026-11-30): the phone sends to `/api/backup/*`, files land in
  `Camera Uploads/<device>/YYYY/MM`, and the sorter files them at once. Edited versions are the
  default, ProRAW DNGs are kept, and backup is one-way. The destination is per library, so each
  person's library has its own inbox. ADR `apps/photos/docs/decisions/0006-phone-backup.md`.
- Sign-in is OwnWing ID only (`server/src/signin.rs`): OpenID Connect code + PKCE on the web, the
  code redeemed at `OWNWING_ID_TOKEN_URL`; `POST /api/auth/phone` for the phone's OwnWing token. Photos has
  no password, passcode or passkey of its own; share-link passwords are the only passwords it keeps.
- Test safely: `apps/photos/scripts/make-test-library.sh` (reflink copy) + `apps/photos/scripts/test-server.sh` (:8097) +
  `apps/photos/scripts/e2e-fileops.py`; `apps/photos/scripts/review-server.sh` (:8098) is a read-only look at a real catalogue.

**Why:** one app with everything, working on plain files, with design quality matching the rest of the suite.
**How to apply:** change the repo, run checks (cargo test, npm run lint/build, e2e), commit; never
edit only a deployed copy, never test on a real library. Related: [[multi-user]], [[files]].

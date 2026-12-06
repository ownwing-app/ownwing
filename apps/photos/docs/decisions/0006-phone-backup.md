# 0006 Phone backup in Luma, replacing Nextcloud's auto-upload

Date: 2026-11-30. Status: accepted.

The owner asked for the OwnWing iPhone app's Luma module to back up the camera roll to the NAS
by itself, so that Nextcloud is no longer needed for photos. The brief had three parts:
- a secure, fast protocol;
- a smooth experience;
- a real Backup menu, modelled on iCloud Photos, Google Photos and Nextcloud.

## Decisions

### Where files land

Files go to the library's own inbox, in a folder per device:
`Camera Uploads/<device name>/YYYY/MM/`. From there the sorter files them at once, into
`Camera/YYYY/YYYY-MM`, `Screenshots/YYYY` and the other folders, exactly as it files uploads today.
There is no 2-minute settle, because the server wrote the file itself and knows it is complete.

The multi-user design (`tools/agent/decisions/0006-multi-user.md`, `tools/agent/design/multi-user.md`) gives
each person their own library process behind `photos gateway`, at `<users>/<name>/Photos`. Each process has its own inbox, sorter,
catalogue, staging and quota. The destination is therefore never a hard-coded owner path. It is
always "the library this request reached":
- until the owner's library moves, uploads go to `<library>/Camera Uploads/<iPhone>/…`;
- after the move, they follow with no change.

### iPhone edits

The default is **Edited only**, as Google Photos does: the photo as Photos shows it. The owner
chose this on 2026-11-30. Settings offers **Original** instead.

Two kinds of file are always kept:
- A ProRAW DNG is always sent, because it is the original. When it was edited, the rendered
  version goes beside it with the same name stem, and Luma stacks the RAW under it.
- A Live Photo always keeps its motion.

### Whose library

Every backup goes to the signed-in person's own library, never a shared folder.
- **Process isolation:** the gateway passes each request to that person's library process, which
  writes only under its own root.
- **Scope:** behind the gateway, every `/api/backup/*` route needs the person's `library` scope.
  Someone whose OwnWing role has no library of their own gets 403, and the phone says "Your
  OwnWing role has no library to back up to".
- **Sign-out:** signing out of OwnWing on the phone turns backup off and forgets the last person's
  local state, so the next person starts from scratch, into their own library.

The multi-user work first built a smaller backup (phase 5: `/api/backup/check` and `/upload`,
`PhotoBackup.swift`). This design replaced it so that there is only one. Two of its parts were kept:
- the `library` scope check;
- the reset on sign-out.

### Backup is one-way

Deleting a photo on the phone never deletes it on the NAS. Every hash ever backed up is
remembered, so a photo deleted in Luma is not sent again either.

A photo edited on the phone after it was backed up is not sent again: its first version is on
the NAS.

## Protocol (`/api/backup/*`, `server/src/backup.rs`)

Every route sits behind Luma's session cookie, which the phone gets from OwnWing ID
(`packages/contracts/auth`). The shapes are in `packages/contracts/photos/backup*.json`.

1. **Device.** `POST /api/backup/devices {install_id, name, model}`. Registering is idempotent on
   `install_id`. The phone keeps the id in the keychain, so a reinstall is the same device.
2. **Dedupe before sending.** `POST /api/backup/check` takes up to 500 items and answers per key:
   - `have`: the SHA-256 is in the library (`file.sha256`), or it was ever backed up
     (`backup_hash`), or this device already sent that key;
   - `likely`: a library photo has the same capture second and pixel size. A whole-quarter-hour
     time zone shift also counts when the name stem agrees. This recognises the Nextcloud-era
     copies, which carry dated names, without sending their bytes. A likely match is claimed
     only while the library has at least as many photos in that slot as the phone (bursts);
   - `missing`.

   The phone checks these cheap fingerprints first, and exports and hashes only the misses.
3. **Manifest.** `POST /api/backup/assets` describes one photo's files (`photo`, `live_video`,
   `video`, `raw`, `render`), each with its size and SHA-256. The server then:
   - validates names, which become a base name with an allowed extension for their role;
   - checks space, the quota and the per-device limit;
   - creates a sparse staging file for each file.

   Sending the same manifest again answers which chunks are still missing, so it doubles as the
   resume call.
4. **Chunks.** `PUT /api/backup/uploads/{upload}/{n}`. Chunks are 16 MiB by default, arrive in
   any order, and are written with `pwrite` at their offset. Each chunk carries an RFC 9530
   `Content-Digest: sha-256=:…:`, so a damaged chunk is refused (422) and only that chunk is
   sent again. A bitmap records which chunks arrived.

   Because the order does not matter, the phone hands every chunk of a photo to iOS's background
   session at once, and iOS uploads them while the app is suspended or closed.
5. **Completion.** When the last chunk arrives, the server finishes the photo by itself, so the
   phone never has to wake up to commit:
   - it checks each file whole: size, SHA-256, and its real type from its first bytes, which
     must agree with the extension;
   - it fills a date or a place only when the file has none (exiftool, never overwriting);
   - it renames every file, with one shared free name stem (Live and RAW pairs stay together),
     into `Camera Uploads/<device>/YYYY/MM` with `renameat2(RENAME_NOREPLACE)`, then fsyncs.

   The staging folder is `<library>/.luma-incoming/`. It sits on the same Btrfs subvolume, so
   the rename is atomic, and it is hidden, so the scanner and the sorter skip it. The sorter's
   `file_now` then files the photo, and the watcher indexes it.

   States: `receiving` → `verifying` → `placed` (in the inbox) → `filed` (sorter) → `done`
   (catalogued). Once catalogued, a favorite on the phone becomes a Luma favorite, and
   `asset.backup` says which device sent the photo.

### Limits

- 3 chunk writes at once, because the library is on HDDs.
- 2 whole-file checks at once; past that the server answers 429 with `Retry-After`.
- 200 photos in flight per device.
- A free-space floor (20 GiB by default) and an optional quota (`kv backup_quota_bytes`, for
  the multi-user quotas). Either one answers 507.
- Pausing a device from Luma answers 423.
- Files are capped at 50 GiB.
- Unfinished uploads are collected after a week by the nightly job.

### Dedupe needs SHA-256

The phone can compute SHA-256 (CryptoKit) but not BLAKE3, so `file` gained a `sha256` column.
The scan computes it in the same read as the BLAKE3, and older files are backfilled in slices of
about 2 GB per job loop.

### Rejected

- **Apple's built-in resumable uploads** (the IETF draft that URLSession has spoken since
  iOS 17). They need 104 interim responses, which neither nginx (NPM) nor hyper pass through.
- **tus.** A dependency for no gain over the small protocol above.
- **One request per photo.** Large videos would start over after any interruption, and
  background sessions retry whole requests.

## iPhone (`clients/ios/Packages/HomeCore/Sources/PhotosFeature/Backup/`)

`PhotosBackup` exists once per app and stays alive in background launches.

**Finding work.** The PhotoKit persistent change token means later passes only look at photos
that were inserted or updated. The whole library is looked at again only on the first pass, when
the token is too old, or when the scope changes (kinds, start date, albums).

**Storage.** A SQLite store keeps one row per photo and per chunk.

**Uploads.** Two background `URLSession`s carry the chunk files, because the cellular switch is
fixed per session: one for Wi-Fi only, one for Wi-Fi or mobile data. Both set
`allowsConstrainedNetworkAccess = false`, so Low Data Mode always holds them.

**When passes run:**
- on foreground;
- when the photo library changes;
- when the network changes;
- in a `BGProcessingTask`, which needs external power when "only while charging" is on;
- in a `BGAppRefreshTask`;
- for "Back up now", in a `BGContinuedProcessingTask` with the system's progress (iOS 26).

**What is checked before each pass:**
- Low Power Mode;
- charging;
- a pause set from Luma;
- space on the NAS.

**Retries** back off: 30 s, 2 min, 10 min, 1 h, then every 6 h.

The pure rules live in `PhotosCore/Backup/BackupRules.swift` and are tested on Linux:
- settings;
- the gate, which gives the status line's wording;
- the planner (which files to send, under which names);
- chunk ranges;
- retries;
- status text.

## Free up space (added 2026-11-30)

The owner wants to stop depending on Nextcloud and to clear backed-up photos off the phone in one
quick action, as Google Photos' "Free up space" does. iOS only: it deletes from the iPhone's own
photo library, which a browser can't reach.

**Where.** A floating "Free up 2.4 GB" button on Luma's Home, Library and Backup pages (touch and
hold: hide until more is backed up), and a row in Luma › Backup. Both open one sheet: how many
photos and videos, the space freed, a strip of thumbnails, keep the last 7/30/90 days or
favorites, what stays and why, and one big "Delete N items from this iPhone".

**What may go.** Safety is the point, so the phone's own record ("done") only picks candidates:
- skipped, failed, queued or partial (uploading, verifying) photos never go;
- every file backup would send for the photo with today's settings (the edited render or the
  original, the Live Photo's video, the ProRAW DNG and its render) must be read **from the phone**,
  never from iCloud, and hashed (SHA-256, streamed, cached per photo and modification date);
- `POST /api/backup/verify` must say the library holds each of those files **now**;
- a Live Photo goes only when its video is held too.

The button's number is an estimate from the record; the sheet checks every photo, and the big
button checks them all once more (fresh PhotoKit state, fresh hashes, a fresh answer) right before
`PHAssetChangeRequest.deleteAssets`. iOS then asks for its own confirmation, and the photos stay
in Recently Deleted for 30 days. The sheet says so, and that iCloud Photos (when on) removes them
from the person's other devices too. Rules: `PhotosCore/Backup/FreeUpRules.swift` (tested on Linux);
engine `PhotosFeature/Backup/FreeUp.swift`.

**Why a new endpoint.** `check` answers `have` for a hash that was *ever* backed up (`backup_hash`
outlives a photo trashed in Luma), for a key this device sent, and `likely` without any bytes: all
right for "don't send it twice", all wrong for "safe to delete". `verify` answers per file from
what the library holds now:
- a catalogued file of a photo that is `present` (not trashed, not missing) with that SHA-256 and
  size;
- or the file the server stored for that upload after filling a missing date or place (its bytes
  differ from the phone's; `backup_upload.stored_sha256`, schema v14, records what it wrote);
- and on disk the file still has the size and modification time its hash was taken at.

A photo that is placed but not catalogued yet is not held; it can be freed a minute later.

## Deleted in Luma (added 2026-11-30)

A photo deleted in Luma after it was backed up stayed "backed up" on the phone, and Free up space
kept offering it while `verify` (rightly) refused it. `GET /api/backup/devices/{id}/gone` lists
the keys this device backed up that the library no longer holds (`trash` with the asset to
restore, `deleted`, `missing`); a key is not gone while any of its uploads leads to a present
photo or a present file has its bytes, or while it is being sent again. The phone shows them as
"Deleted in Luma", never frees them, and offers:
- **Back up again**: what is still in Luma's trash is restored there (no duplicate upload); the
  rest is sent again with `again: true` on the manifest, which makes the server ignore copies that
  are no longer in the library;
- **Delete from iPhone too**: `PHAssetChangeRequest.deleteAssets` (iOS confirms; Recently Deleted).

Backup stays one-way otherwise: `check` still answers `have` for a photo deleted in Luma, so
"Check everything again" never re-sends it by itself.

## Needs a look, with fixes (added 2026-11-30)

The owner asked for ways to fix what did not go through, not only Retry. The phone keeps the last
error's words, and `PhotosCore/Backup/BackupIssues.swift` reads a kind from them (only in iCloud, no
longer on the iPhone, damaged, refused by the NAS, too big, NAS full, paused in Luma, couldn't
reach the NAS). Needs a look groups photos by kind, says what happened, and offers fixes per photo
(the Fix menu, swipes) or for the whole group:
- try again now;
- back up the original instead (a per-photo override of "Edited", for a render the NAS refused);
- open Photos, which downloads an iCloud-only original;
- resume backup (paused in Luma);
- don't back up this one: it stays skipped through rescans and "Check everything again", listed
  under Skipped by you with Back up to bring it back;
- remove from the list (deleted from the phone).

On the Backup page, Activity (Free up space, On this iPhone with its count, Needs a look) now sits
right under the status card.

## Settings, and the apps they borrow from

**iCloud Photos** ("Set up and use iCloud Photos", support.apple.com/108782):
- one switch;
- Cellular Data and Unlimited Updates;
- a status line under the Library ("Uploading 312 items", "Paused: Low Power Mode") with Pause
  for a day and Resume;
- automatic pauses on Low Power Mode and Low Data Mode.

**Google Photos backup** ("Back up photos & videos", support.google.com/photos/answer/6193313;
"Free up space", answer/6128858):
- backup on or off, backup quality;
- mobile data use, with videos over mobile data separate;
- device folders;
- the progress ring around the avatar;
- a backed-up badge on each photo;
- Free up space.

**Nextcloud iOS auto-upload** (Settings › Auto upload):
- photos and videos each with "Wi-Fi only";
- "back up the whole camera roll" or only new photos;
- the destination folder with year/month subfolders;
- Live Photos.

**What Luma › Backup took from them:**
- From iCloud: one switch, a calm status card, timed pauses (an hour, until tomorrow, until
  resumed), and automatic waits for Low Power and Low Data Mode.
- From Google: the ring around the account button, a badge on each photo ("On this iPhone"),
  videos on mobile data as a separate switch, and Free up space (above).
- From Nextcloud: "Everything" or "Only new photos from today" on first run, the destination
  shown ("Photos › Camera Uploads › <iPhone>"), and photos and videos as separate switches.
- Added:
  - albums to include;
  - a start date;
  - edited or original;
  - only while charging;
  - a "Needs a look" list with Retry;
  - photo access shown and fixable (limited library);
  - check everything again;
  - forget this iPhone.

The web shows every phone that backs up into the library under Settings › Phone backup, with
Pause/Resume, Rename and Forget. Info shows "Backed up from <device>".

## Tests

- 17 Rust tests in `server/src/backup/tests.rs`, covering the protocol, names and types,
  damage, resume, collisions, Live pairs, metadata fill, the sorter hand-off, limits, dedupe,
  cleanup and HTTP.
- `scripts/e2e-backup.py` runs against `scripts/backup-test-server.sh`, a throwaway reflink copy
  of the test library on :8096.
- Contract fixtures, plus Swift decode and route tests, and Linux tests of the rules.
- `HomeUITests/BackupSettingsUITests` runs in demo mode (`HOME_DEV_BACKUP_DEMO`).

## Owner steps

1. Deploy.
2. On the iPhone: Luma › Backup › Back up this iPhone › Back up everything. Photos that
   Nextcloud already uploaded are recognised and not sent again.
3. Once the first pass is done, turn off auto-upload in the Nextcloud app. While both run, a
   double upload is just set aside in `Duplicates/`.

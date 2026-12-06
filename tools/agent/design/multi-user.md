# Multi-user OwnWing: design and phases

Decision record: `tools/agent/decisions/0006-multi-user.md`. Progress is tracked at the end of this file.

## Context

Today OwnWing (then OwnWingLab) has exactly one person. OwnWing ID mints every token with `sub: "owner"`, and
every app (Photos and two that are extensions now) refuses any other subject. None of them
records who is signed in: Photos' sessions carry no user id. All the data is one partition: one
Photos library (`<old photos share>`), one set of books. The owner wants the family to
have private accounts: the owner is admin, gives each person apps and roles, and each person sees
only their own photos and data, with phone backup into their own library.

Owner's answers (2026-11-30):
- **Storage:** a new `Users` share at `<users>/<name>/`. The owner's photos move there
  too, so everyone is laid out the same way.
- **Files:** a native Files module, built in a later phase. Nextcloud stays as it is meanwhile.
- **Account types:** Admin (more than one allowed), Member, Child (restricted), Guest.
- **Passcode sign-in:** a username field. The page shows no names. Passkeys need no username.

## Guiding decisions (go into ADR 0006)

1. **One partition per person, enforced at the storage boundary.** Isolation doesn't rely on a
   `WHERE user_id = …` that some handler might forget:
   - **Photos:** one library process per person.
   - **An app on Postgres** (now an extension): one database per person.
   - **An app with no personal data** (at most a saved layout) uses scopes rather than partitions.
     An extension's own part of this design lives in its `.agents/design/` (`tools/agent/extensions.md`).
   - **The owner's partition is today's data, in place.** The owner keeps `sub: "owner"`
     forever, so no catalogue, database or token data is rewritten.
2. **OwnWing ID owns identity and access; the apps enforce it.**
   - Tokens carry who the person is and what they may do in that one app.
   - A person without access to an app never gets a token for it.
3. **Admins manage accounts, not other people's data.** No app gives an admin a view into
   another person's library or data. ADR 0006 will say plainly that the server's root user still
   can see everything on disk.
4. **Revocation is pushed and backed up.**
   - OwnWing ID signs a `revoke` event for each app, so the app drops that person's sessions
     right away.
   - App sessions also re-check with OwnWing ID every 24 h, silently on the web and through the
     existing 401 → re-mint path on iOS. A missed push is covered within a day.

## Identity model and the OwnWing token (`packages/contracts/auth/README.md`)

**Users store:** `data/users.json`, mode 600, the same atomic JSON pattern as `devices.json`.
Each user has:
- `sub`: `"owner"`, or `u_<10 base32>` for everyone else; never reused. Usernames are never reused either: a removed person's folders keep their name.
- `username`, `name`, and `kind`: admin | member | child | guest.
- `status`: invited | active | suspended | removed.
- `passcodeHash` (scrypt).
- `apps`: a map from app to role id.
- `quota?`, and the times it was created and last changed.

**OwnWing ID's passkeys, phones and browsers** each belong to a `sub`. Its passkeys are
discoverable: the WebAuthn user handle identifies the person, so Face ID needs no username.

**Roles** live in `data/roles.json`. A role is a named bundle of one app's scopes. There are
built-in presets, and admins can create custom roles from the scope checkboxes:

| App | Scopes | Presets |
|---|---|---|
| photos | `library`, `purge`, `links`, `shared` | Own library (library, purge, links, shared) · Child (library, shared) · Shared only (shared) |
| files (later) | `files`, `share` | Own files |

An extension declares its own scopes and presets in its manifest (`auth.roles`, `auth.presets`);
the ones only an admin account may be given are its `auth.adminOnly` (`tools/agent/design/extensions.md`).

**OwnWing token claims** about the person:
- `sub`: `"owner"` or a `u_…` id.
- `name`, `usr` (the username) and `kind`.
- `scope`: space-separated, for this audience only, never empty.

Verifiers:
- Accept `^(owner|u_[a-z2-7]{10})$` for `sub` and require `scope`.
- A token with no `scope` is accepted only when `sub` is `"owner"`, and it gets every scope. A
  cleanup step in phase 7 removes this.
- Each app keeps refusing any `sub` other than `"owner"` until its own phase lands.

**Event tokens:** `{iss, sub, aud, iat, exp, jti, evt:"revoke"}`, with no `amr` and no `nonce`.
- Verifiers refuse them as sign-in tokens.
- They are POSTed to each app's internal `/auth/events`. The address comes from `OWNWING_ID_EVENTS`,
  e.g. `photos=http://photos:8080`.
- A small outbox retries delivery.
- They are sent on suspend, on remove, on reset, and on role or app changes. After a role or app
  change the person signs in again silently and gets the new scopes.

**OwnWing ID refusals:**
- `/oauth/authorize` for an app the person doesn't have shows "You don't have <App>. Ask <admin>."
- A token exchange for such an app answers 403. Suspended people can't sign in or get tokens.

**First start:** a new install has nobody. Its one-time setup link (printed in the log, 15 min)
opens the setup page for the owner (admin, `sub: "owner"`; `apps/auth/server/src/setup.rs`, owner's
decision 2026-11-30). Passcodes live only in `users.json`, hashed.

**Break-glass:** `docker compose exec id ownwing-id reset <username>` prints a one-time setup link.
The owner runs it.

## Storage layout on the server

```
<users>/                     a new shared folder (the owner creates it on the NAS), owned by uid 1000
  <username>/Photos/                Photos library root; "Camera Uploads/" is its backup inbox
  <username>/Files/                 native Files module (later phase)
  <username>/<App folder>/          an extension's per-person folder (its manifest's storage.perPerson)
  _family/Photos/                   shared family space (phase 7)
<docker>/photos/data/libraries/<sub>/       per-library catalogue + thumbnails (owner keeps today's data/)
<backups>/Photos app/libraries/<sub>/       trash, originals, db-backups (owner keeps today's paths)
an app's databases: one per person on its database server on the SSD (the owner keeps today's)
```

An app's own files (owner's answers, 2026-11-30): each person's go in their `<users>/<name>/<App folder>/`,
the owner's too; backups stay on the server for family members (an app may send the owner's off-site).

- Family members get no NAS or SMB accounts. Every access goes through the apps, which enforce
  isolation.
- Quotas: each user folder can become a Btrfs subvolume with a qgroup limit (the owner runs that
  with sudo). The apps also show usage and soft limits.
- **Moving the owner's photos** (the owner's choice) is a step in phase 4, done with the owner at
  deploy time:
  1. Rehearse it on the test library first.
  2. Pause the sorter and Nextcloud's auto-upload.
  3. `cp -a --reflink=always` within the same pool, which is instant and uses no extra space.
  4. Check counts plus blake3 against Photos' `file.file_hash`.
  5. Point the owner's library at `<users>/<owner>/Photos`. The catalogue stores paths
     relative to the root (`rel_path`), so no rewrite is needed.
  6. The owner updates the Nextcloud and bindfs mount with sudo.
  7. `<old photos share>` stays read-only for 14 days, then the owner deletes it.

## Per-app design

**An app with scopes and no partitions** (now an extension; its part is in its own
`.agents/design/`): the session names the person and their scopes, a scope guard sits on each
route group, saved preferences are per person, grants are tied to the session's `sub`, and web
and iOS hide what the scopes don't allow.

**Photos** (one library per person, behind a gateway in the same binary):
- `photos gateway` is what the proxy points at, at `photos.example.com`. It:
  - owns sign-in (`ownwing_id.rs`) and a sessions table with `sub`;
  - starts one child `photos serve` per library on a unix socket;
  - proxies requests to the child with an internal header that only the gateway can set;
  - routes public share tokens, which gain a library prefix.
- Children run today's code almost unchanged. The `Owner` extractor trusts the gateway's
  header. Today's statics stay per-process, so they stay per-library.
- A child library is created the first time a person with `library` signs in.
- One `photos-ml` is shared. Each library's data sits under the `/data` it mounts.
- Thumbnails `/t/{key}` are isolated because each process has its own data dir.
- This was chosen over a multi-library process (63 handlers, about 10 statics, every background
  thread) for stronger isolation and smaller changes.
- Files: `apps/photos/server/src/{main,api,auth,ownwing_id}.rs`, a new `gateway.rs`, and the
  compose service.

**Phone backup into your own library:** one design, Photos'
(`apps/photos/docs/decisions/0006-phone-backup.md`, PR #2 rebuilt on this branch):
- **Server:** `/api/backup/*` in each library process, behind the `library` scope. Photos land in
  that library's `Camera Uploads/<device>/YYYY/MM` and the sorter files them at once.
- **Transfer:**
  - a content-hash dedupe check, which also recognises the Nextcloud-era copies;
  - chunks in any order, each with its own digest;
  - a whole-file check and an atomic placement.
- **iOS:** Photos › Backup, with background `URLSession`s, `BGProcessingTask`, and
  `BGContinuedProcessingTask` for Back up now. Signing out of OwnWing turns it off and forgets the
  last person's state.

**An app on Postgres** (one database per person, one deployment) (now an extension; its part is in its own `.agents/design/`):
the tenant comes from the request's session or token, a process fails closed without one, and
files resolve inside the person's folder.

## OwnWing ID web (id.example.com)

- **Redesigned in the OwnWing iOS look** (memory `ownwing-design-language`):
  - a grey shell, white cards with 24 px continuous corners, black primary pills and the black
    "where you are" marker;
  - no frosted surfaces and no colour glow;
  - GSAP-style rises.
- **Sign-in:** the apps strip is removed. "Sign in with Face ID / Touch ID" comes first; "Use a
  passcode" opens username plus passcode, and the browser remembers the last username.
- **Account page:**
  - my apps, each linked;
  - passkeys;
  - the merged "Signed-in devices" list from the other session;
  - change passcode;
  - recent activity.
- **People** (admins only):
  - a list with status, apps and storage use;
  - Create → an invite link plus a QR code, valid 72 h and single-use;
  - Edit name, kind, and per-app role (presets or custom);
  - Roles editor, Suspend/Resume, and Reset sign-in (a new setup link; it can also sign out
    every device);
  - Remove, only after Suspend: export to `<archive>/Users/<name>-<date>/` first, then
    delete the app partitions, then tombstone the `sub`;
  - an Audit log.
  - The last admin can't be demoted or removed.
- **First sign-in from an invite:** set the passcode (8+ characters), then offer Face ID or
  Touch ID, then show "Your apps".
- **Child accounts:** they can't remove passkeys or phones or change their passcode; an admin
  does recovery. They get no Photos `purge`/`links`, and only what each app's roles give a child.
- **Audit:** `data/audit.jsonl`, append-only and rotated monthly. It records sign-ins (including
  failures, with method, IP and device), token mints per app (rolled up), and every admin action.

## iOS

- **Account:** OwnWing ID's account view (`/api/account`) has `user {sub, name, username, kind}`
  and `apps {<id>: scopes}`. The hub, `connectAll` and the launcher show only the modules the person
  has; the module registry is `ModuleID.allCases` in `AppModel`.
- **Sign-in screen:** username plus passcode, and a hint about setting up from an invite.
- **Keychain:** items are namespaced by `sub`, ready for switching later. Signing out clears the
  `URLCache` and image caches.
- **Settings:**
  - an account card showing who is signed in and their apps;
  - People, for admins: native list, create, share the invite link, edit roles, suspend, reset;
  - Signed-in devices, building on the other session's `SettingsView` work.
- **Extension modules:** hide what the person's scopes don't allow.
- **Photos module:** a Backup section (phase 5).
- **Account switching** (phase 7): several accounts on one phone, switched behind Face ID, each
  with its own keychain namespace and caches.

## Phases

Each phase finishes with:
- its checks passing (the `AGENTS.md` table, plus `swift test` in OwnWingCore and the iOS CI
  workflow when iOS changes);
- `parity.md`, contracts and Swift fixtures updated in the same commit;
- a commit and a push to `claude/multi-user-b080ed`.

One PR is opened after phase 1 and grows phase by phase; every phase can be deployed on its own.
Deploying is a separate step, done when the owner asks, with OwnWing ID's signing key backed up
and its public key checked unchanged.

0. **Design.** Merge `origin/main`. Write `tools/agent/decisions/0006-multi-user.md` and
   `tools/agent/design/multi-user.md` (this plan, expanded), an `tools/agent/memory/multi-user.md` entry,
   and the `tools/agent/trees/auth.md` update.
1. **OwnWing ID identity core** (server). Before touching `apps/auth`, merge `origin/main` with
   the other session's browsers and passkey-devices work.
   - users and roles stores, plus the owner migration;
   - per-user passcode, passkeys, phones and browsers;
   - the person's claims in the OwnWing token, and no token for an app they don't have;
   - event tokens with the outbox, the audit log, and the `reset` CLI;
   - the contract plus regenerated vectors;
   - all four verifiers read the new claims but still allow only `owner`;
   - Swift: the `account` model decodes `user`/`apps`.
2. **OwnWing ID web and admin.** The redesign, the clean sign-in, the account page, People,
   Roles, Audit, and the invite flow. iOS: account card, username sign-in, People for admins.
3. **Scope-only roles** in the app without partitions (now an extension): scoped sessions, guards,
   per-person preferences, admin-only scopes, the step-up unlock, the `/auth/events` receiver, and
   the 24 h re-check. Web and iOS hide what isn't allowed.
4. **Photos per-person libraries.** The gateway and children, provisioning, the events receiver,
   per-library storage use, then **the owner's photo move** (rehearsed on the test library).
5. **Phone backup.** The upload API and the iOS background backup into the person's own library.
6. **Per-person databases and folders in the app on Postgres** (now an extension; its part is in
   its own `.agents/design/`), then **the owner's document move** (rehearsed on a restored copy).
7. **Living together:**
   - Photos shared albums between people and the `_family` space;
   - quotas in the admin UI;
   - export and delete;
   - iPhone account switching;
   - removing the no-scope token acceptance.
8. **Native Files module.** Its own ADR, on `<users>/<name>/Files`, web and iOS.

## Verification

- **OwnWing ID:** `cargo test`. The tests cover:
  - two users with separate passkeys, phones and browsers;
  - scopes minted per app, and no token for an app the person doesn't have;
  - suspended people refused, events signed and delivered, the last-admin guard.
- **The token contract:** the vectors are regenerated, and the vector tests in all four suites
  pass, including the no-scope and event-token cases.
- **Browser:** Playwright against a dev OwnWing ID:
  1. the admin creates Sara and opens the invite;
  2. Sara sets a passcode and signs in, sees only her apps, and the People page is refused;
  3. the admin suspends Sara and her session ends.
- **Isolation:** apps run against dev keys (`apps/photos/scripts/dev-signin.mjs`, an extension's
  fake OwnWing ID) with two subjects:
  - Photos on test libraries only: Sara can't reach the owner's assets, thumbnails or share tokens;
  - the app on Postgres with two test databases: no rows cross, and restore doesn't touch the other tenant;
  - the scope-only app: a viewer gets 403 on what their scopes don't allow.
- **iOS:** `swift test` for OwnWingCore on Linux, the iOS workflow on CI, and simulator screens on
  the Mac (one simulator, taking turns).
- **Live steps** happen only on the owner's go, one phase at a time:
  - check the OwnWing ID public key is unchanged;
  - deploy the apps before OwnWing ID whenever the claims change.

## Progress

- 2026-11-30 · Phase 0: design approved, ADR 0006 written.
- 2026-11-30 · Phase 1 (server): people, kinds, roles and scopes, per-person passcode, passkeys,
  phones and browsers, the person's token claims + events with outbox, audit log, setup links, admin
  API, `ownwing-id reset`/`people`; contract + vectors; the three apps verify them and still let
  in only the owner; Swift decodes `user`/`apps`. Not deployed. Deploy order: the three apps, then
  OwnWing ID (its first start creates `users.json` for the owner).
- 2026-11-30 · Phase 2: OwnWing ID web in the OwnWing look (calm console: grey shell, white 24 px cards,
  black pills, one accent card, no glass): sign-in without the apps strip (passkey first, or username +
  passcode), invite/reset page, "not your app" page, account page (your apps, passkeys, devices,
  passcode, activity), People (add + QR invite, kinds, apps and roles, pause, sign-in links, remove),
  roles editor, activity log. A re-sign-in replaces the browser's record. iOS: username sign-in,
  "Signed in as" card, only the person's modules, cache wipe on sign-out. Checked in Chromium (light
  and dark, 1440 and 390 px) against a dev OwnWing ID with two people. iOS People manager and
  passcode change: iOS later. Not deployed.
- 2026-11-30 · Phase 3: scope-only roles in the app without partitions (now an extension; its
  progress note moved to its own `.agents/design/`).
- 2026-11-30 · Phase 4: Photos per-person libraries. `photos gateway` signs people in (`gateway.db`),
  starts one `photos serve` per person on a Unix socket (owner: today's paths; others:
  `<users>/<username>/Photos`, data `/data/libraries/<sub>`, trash `/appdata/libraries/<sub>`,
  ML paths prefixed), proxies with the person's scopes, routes public links by token prefix, takes
  revoke events, re-checks every 24 h. `purge` and `links` enforced. A new person's sorter is active.
  `photos verify-copy` + a move script (since removed) for the owner's move (rehearsed on a reflinked test
  copy: 260/260 by content; a damaged copy fails). Checked with the real binary on test copies: two
  libraries isolated (owner 226 photos, Sara 1; Sara's requests for the owner's thumbnails 404,
  forged headers 401). Not tested: the sorter with photos-ml for a person (the live ML service only
  reads the live data folder). Deploy needs, in order: the owner makes the `Users` share on the NAS;
  deploy Photos (owner's existing Photos sessions sign in again silently); OwnWing ID
  `OWNWING_ID_MULTIUSER_APPS=…,photos` and `OWNWING_ID_EVENTS=…,photos=http://photos:8080`; then the photo move
  with Photos stopped.
- 2026-11-30 · Phase 5: phone backup. First built here as `/api/backup/check` and `/upload` with
  `PhotoBackup.swift`. PR #2 replaced it with Photos' fuller design, which is now the only one
  (`apps/photos/docs/decisions/0006-phone-backup.md`).
  - It keeps this phase's `library` scope check and the reset on sign-out.
  - `scripts/backup-test-server.sh gateway` with `scripts/e2e-backup.py --gateway` checks the
    result: Sara's photo lands only in her own library, the owner's library is untouched, and a
    person without a library gets 403.
  - Not yet run on a phone. CI builds the app and runs the Backup UI tests.
- 2026-11-30 · Phase 6: per-person databases and folders in the app on Postgres (now an extension; its part is in its own `.agents/design/`).

## Deploy runbook (phases 1–6, on the owner's go)

Each step is separate; check the live app after each. Back up OwnWing ID's `secrets/` and `data/`
first, and check its public key is unchanged after every OwnWing ID deploy.

1. **The Users share.** The owner makes the NAS shared folder `Users` on the data volume
   (`<users>`, owned by uid 1000 like the other shares), and `<users>/<owner>/`.
2. **The three apps, still owner-only toward OwnWing ID** (`OWNWING_ID_MULTIUSER_APPS` empty): the scope-only
   app (old sessions are the owner's and re-check through OwnWing ID once), Photos (`photos gateway`; the
   owner's Photos sessions sign in again silently), the app on Postgres (its gateway; the owner's
   sessions and tokens keep working). Check each signs the owner in, web and iPhone.
3. **OwnWing ID** (its first start makes `data/users.json` with the owner). Check: the owner signs
   in, People lists only them, apps open.
4. **Let people into the apps**: in OwnWing ID's compose, `OWNWING_ID_MULTIUSER_APPS=<app>,photos,<app>`
   and `OWNWING_ID_EVENTS=<app>=http://<its container>:3000,photos=http://photos:8080,…`;
   `docker compose up -d`. Invite a test person, check they see only their own, pause them, check
   every app drops them.
5. **The owner's photos** (with Photos stopped): a reflink copy of `<old photos share>` to
   `<users>/<owner>/Photos`, checked with `photos verify-copy`; then Photos' `/photos` → the new folder,
   start it (its scan should find nothing new or missing), update Nextcloud's mount; keep
   `<old photos share>` read-only 14 days. **Done 2026-11-30**, with the whole layout: `Users` became a
   real NAS shared folder (snapshots every 4 h, 30 days); Photos → `<users>/<owner>/Photos` (11,147 files
   checked by content; Photos' scan: 0 new, moved or missing), Documents and Archive →
   `<users>/<owner>/Files/` (every file checked by SHA-256); Nextcloud retired instead of re-pointed.
   The data volume now holds `Users` (people) and `Backups` (system data) only; the old shares, their
   snapshots and `Users.old` were deleted the same day at the owner's request.
6. **The owner's documents in the app on Postgres** (with it stopped): copied into
   `<users>/<owner>/<App folder>/`, checked, then its paths switched; the old folder kept 14 days
   (its own `.agents/design/`).
7. **The iPhone**: the iOS workflow's build; sign in with username + passcode; turn on Photos ›
   Settings › Backup on a family member's phone and watch the first photos land in their library.

## Family and shared albums (Photos, phase 7; built 2026-12-03)

Sharing crosses partitions on purpose, through explicit records (ADR 0006), and still never makes
one library read another's files or catalogue. The gateway runs two more libraries, each an ordinary
`photos serve` with its own catalogue, thumbnails and trash (`apps/photos/server/src/spaces.rs`):

- **`_family`**: the family library, `<users>/_family/Photos` (data `<PHOTOS_PEOPLE_DATA>/_family`).
  The family is everyone with Photos' `library` and `shared` scopes (a guest's "Shared only" role is
  not). Everyone in it sees and changes it like their own: `GET /api/timeline?space=family|both`
  answers its photos with the high bit of their id set, and every per-photo route with such an id
  goes to `_family` (`/api/asset/{id}…`, `/api/full|original|video/{id}`, the `ids` of
  `/api/assets/{flags,trash,restore,meta}`, split per library); `/t/{key}` falls back to it. No
  public links from it (its scope `links` is dropped). The clients' Personal / Family / Both is only
  the `space` of the Library timeline.
- **`_shared`**: the shared albums' store, `<users>/_family/Shared Albums/<album id>/`. Who may see or
  add is kept in `gateway.db` (`shared_album`, `shared_grant` in OwnWing's sharing shape
  `{"grantee":{"kind":"person"|"family","sub"},"role":"viewer"|"editor"}`, `shared_left`,
  `shared_item` = who added what). Each shared album is an album of `_shared` with an internal
  link; a member's view (`/api/shared-albums/{id}/timeline|t|full|video|original`) is that link's
  public routes, so the store confines it to the album. Roles: the owner (who made it, needs a
  library) everything; `editor` (contributor) adds from their own library or the family's and
  removes what they added; `viewer` looks. A family grant counts for whoever is in the family;
  leaving records `shared_left`, so a family grant doesn't bring them back.
- **Moving and copying** is the libraries' own work, ordered by the gateway with internal calls
  (`x-photos-internal`, stripped from every client request; `/api/internal/*` from a client is 404):
  the source library copies (reflink, else copy) or moves its files into a folder of the other
  library (`POST /api/internal/export {ids, dest, move}`), which reads them into its catalogue at
  once (`POST /api/internal/ingest {paths, album?}`). Moving into the family puts files in
  `_family/Photos/<username>/`; back, in `<username>/Photos/Family/`. Shared albums hold copies: a
  contributor's own photo stays theirs.
- **Added by itself**: each person's rules live in their own library (`kv family_auto`,
  `GET|POST /api/family/auto {on, home: {lat, lon, radius_m}?, people}`; `family.rs`). Every minute
  the gateway asks each running library which photos its phone backed up since the rules were turned
  on now go to the family (`/api/internal/family-due`): taken within the radius of home, or with one
  of the chosen People in them once their faces were read (until then it waits). Each photo is
  decided once (`family_checked`).
- **Not done yet**: a person Photos hasn't seen (never signed in to it) can't be invited
  (`GET /api/sharing/people` lists the gateway's `person` table); a guest's web page for shared albums
  (the gateway's API serves guests; the web shell still shows "Nothing here for you yet"); undo for a
  family photo's trash in Both (the toast's Undo reaches the person's library).

## Not built yet (phase 7–8, each its own task)

Built 2026-12-03 (`packages/contracts/workspace/README.md`): storage per person with a soft quota, removing
a person for good (each app's export into `OWNWING_ID_ARCHIVE`, then each app's erase; in Photos the
family library and the shared albums keep what they hold, only the grants naming the person go),
account switching on a shared iPhone.

- Retire the no-scope fallback (a token without `scope` accepted for the owner); every token
  OwnWing ID mints carries `scope`. A few lines in each verifier and vector cases.
- The native Files module (its own ADR), on `<users>/<username>/Files`.


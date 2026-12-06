# Files contract (Files in code: `apps/files/server/src/api.rs`)

What the Files server answers, for the web (`apps/files/web/src/api.ts`) and the iPhone module
(`clients/ios/Packages/OwnWingCore/Sources/FilesCore`, decoded by `Tests/CoreTests/FilesContractTests.swift`; `tools/agent/parity.md`). The fixtures here are real answers of a
dev server (`apps/files/scripts/dev-server.sh` + `seed-demo.mjs`, made-up files), not hand-written.

## Rules

- Sign-in: OwnWing ID (`packages/contracts/auth`), `aud` = the app's client id (`FILES_CLIENT_ID`, default
  `files`), scopes `files share links shared`. The web
  signs in with OpenID Connect (code + PKCE): `GET /auth/login?next=[&prompt&max_age]`
  → `<OWNWING_ID_URL>/oauth/authorize`, back at `GET /auth/callback?code&state&iss`, the code redeemed
  server to server at `OWNWING_ID_TOKEN_URL`, and keeps the `files_session` cookie; the phone trades
  Files' OwnWing token (from OwnWing ID's token exchange) at `POST /api/auth/phone {token}` → `{token, person}` and sends `Authorization: Bearer <token>`.
- Every request that changes something sends `X-Files: 1` (and, from a browser, Files' own Origin);
  without it: 403.
- Errors: a status and `{error}` with a sentence people can read, in the person's language (their `locale`, else `Accept-Language`, else English) (`error.json`). 401 = sign in again
  (silently through OwnWing ID); 403 = no drive in your role, or a change to a read-only item (a
  read-only app folder) or to an app's own top folder; 404 = not here (or another person's id);
  409 = a name taken / in the trash; 413 = an upload over 50 GB, or a ZIP over its limits; 507 = drive or server full.
- My Drive (`"root"`) is the person's folder `<users>/<username>/` (`location` in `me.json`, named
  with `FILES_USERS_LABEL`). At its top, names starting with `.` `#` `@` (the app's `.files/`, a NAS's `#recycle`) are never listed
  and can't be made (400).
- Ids are per person (each has their own index): the same number means different items for two people.
  `"root"` names My Drive (id 1). Times are milliseconds since 1970.
- Add fields freely; renaming or removing one is breaking (`tools/agent/trees/contracts.md`).

## Across the apps (search, storage, export, erase)

The shapes are `packages/contracts/workspace/README.md`'s; here is only what Files puts in them.

- `GET /api/search?q=&limit=`: with `limit` in the query, the shared hits (`search-hits.json`), the
  same search as Files' own, folders first, at most `limit` (1..50); empty `q`: no items. `id` the
  node's id as a string, `title` its name, `subtitle` the folder it is in, `kind` the node's,
  `date` its `mtime`, `url` `/drive/<id>` for a folder or `/drive/<parent>?open=<id>` (the folder,
  with the file open), `thumb` `/t/<id>/s?v=<ver>` when it has one.
- `GET /api/usage`, `POST /api/export`, `POST /api/erase` (`X-OwnWing-Service`): the person's whole
  home but Photos' folder (Photos counts, exports and erases it): `usage.json` counts its files and
  Files' own thumbnails and index; the export is a ZIP of what is at the top of the home (not
  `.files/`); the erase removes the whole home `<users>/<username>/` and Files' folder for them, and
  ends their sessions. Someone Files never saw: 0 bytes, 204, erased. The owner: 403.
- `logout` events (`packages/contracts/auth` § Events) end only the sessions signed in from that OwnWing ID
  session (the sign-in token's `sid`).

## Node (`children.json` items)

`{id, parent, name, folder, size, mtime, added, kind, mime, starred, color?, emoji?, trashed_at?,
opened_at?, ver, thumb, app?, readonly?}`; lists outside a folder add `folderName` (the folder it is in; `null` for an
item inside a trashed folder). `kind` ∈ folder image video audio pdf doc sheet slides text code archive
other. `ver` changes with the content (cache key for files and thumbnails). `thumb`: `/t/{id}/{s|m|l}`
answers a WebP (320, 720, 2048 px).
`app` (an app's id): the item is an app folder at the top of My Drive, or inside it. The app
folders are Photos' `Photos` (`app: "photos"`, built in) and those the server's `OWNWING_APP_FOLDERS`
lists (`<id>=<Folder>[:ro]`, comma-separated: an extension's per-person folder; `apps/files/README.md`).
`readonly: true` (a `:ro` app folder and everything in it): open, download, ZIP, star, colour and copy
out only; new folders, uploads, rename, move, trash and restore into it answer 403. The app folders
themselves can't be renamed, moved or trashed (403); what is inside one that isn't read-only can. An
extension's folder name can't be taken at the top by anything else, in any case (409).

## Endpoints

```
GET    /api/me                                     me.json
GET    /api/events                                 server-sent events: {"type":"hello"} then {"type":"changed","folders":[ids]} (0 = trash)
GET    /api/nodes/{id|root}/children?offset&limit  children.json (ETag; 2000 a page, `total` says how many)
GET    /api/nodes/{id}                             details-folder.json ({node, path, where, contents?})
POST   /api/nodes {parent?, name, keep?}           {node}   keep: "name (2)" when taken, else 409
POST   /api/nodes {parent?, dirs:[…]}              {node}   makes (or reuses) folders one inside the other
PATCH  /api/nodes/{id} {name?, starred?, color?, emoji?}   {node}   color ∈ red orange yellow green teal blue iris pink grey | null
POST   /api/nodes/{id}/opened                      {ok}     (Recent)
POST   /api/nodes/move {ids, parent}               {items}  names taken become "name (2)"
POST   /api/nodes/copy {ids, parent}               {items}
POST   /api/nodes/trash {ids}                      {ok, ids}
GET    /api/recent · /api/starred · /api/trash     recent.json · starred.json · trash.json ({items})
GET    /api/search?q&type&after&before&in&minSize&starred   search.json (500 at most)
POST   /api/trash/restore {ids}                    {items}  back where they were (My Drive if that folder is gone)
DELETE /api/trash/{id} · DELETE /api/trash         {ok} · {deleted}
POST   /api/uploads {parent, name, size, mtime?, dirs?, conflict?: keep|replace}   upload-new.json
PUT    /api/uploads/{id}/{n}   body = chunk n (Content-Digest: sha-256=:<b64>:)    {done:false} | upload-done.json
GET    /api/uploads/{id}                           {id, size, chunk, chunks, received, node?}  (resume)
DELETE /api/uploads/{id}                           {ok}
GET    /api/files/{id}?download=1                  the file (Range, ETag; inline only for safe types)
GET    /api/zip?ids=1,2                            a ZIP, streamed. Each id once; `root` only on its own (else 400);
                                                   at most 100,000 files and folders and 50 GB, else 413 {error}
                                                   before anything is sent
GET    /api/zip?ids=1,2&check=1                    {items, bytes}, or the 413 the download would get (the web asks first)
POST   /api/logout                                 {ok}   ends the app's session; the web then goes to
GET    /auth/logout                                302    <OWNWING_ID_URL>/oauth/logout?client_id=<client>
                                                   &post_logout_redirect_uri=<FILES_PUBLIC_URL>&state=signedout
                                                   (OwnWing-wide), back on the signed-out card (`/?state=signedout`)
GET    /auth/account                               302    <OWNWING_ID_URL>/account (the person's OwnWing account)
GET    /auth/apps                                  302    <OWNWING_ID_URL>/ (OwnWing ID's launcher: All apps)
POST   /auth/events {token}                        {ok}   OwnWing ID's events: revoke (ends the person's sessions),
                                                   prefs (their light or dark); any other evt is ignored
```

`theme` in `me.json` (`system|light|dark`) is the person's light or dark at OwnWing ID: from the OwnWing
token's `theme` claim at each sign-in, then from `prefs` events. Files has no switch of its own; the page
paints first from `localStorage['ownwing-theme']`, then applies it. Files keeps no list of sessions (since
2026-11-30 `sessions` is gone from `me.json`): devices and sessions are the OwnWing account's.

`locale` in `me.json` is the person's language at OwnWing ID, a BCP 47 tag (`fr`, `zh-Hans-CN`), `null` =
automatic (the browser's own): from the OwnWing token's `locale` claim at each sign-in (no claim = automatic),
then from `prefs` events (`""` = automatic; an event without `locale` keeps it). The web app follows it
(`web/src/i18n`); the server words its own sign-in error pages in it, else `Accept-Language`, else English.
A new field: nothing breaks for the iPhone, which follows its own language until it opts in (`tools/agent/parity.md`).

Uploads: chunks of `chunk` bytes (16 MiB), any order, three at a time; the last one places the file
(never over another: `conflict: "replace"` puts it in place of the old file, which keeps its id and
whose content becomes an earlier version, § Phase 3).

## Sharing (P2: `share.rs`, `links.rs`, `activity.rs`)

A grant is the suite's shape (`tools/agent/design/workspace.md` § 3.4): `{"grantee":{"kind":"person"|"family","sub":"…"},"role":"viewer"|"editor"}`
(the family's `sub` is `_family`). People are everyone who has signed in to Files (`people.json`); the
family is every account that isn't a guest (the OwnWing token's `kind`). A shared item is reached only
under `/api/shared/{key}/…`, `key` = the grant's id or `family` (the family space, `<users>/_family/Files`):
the owner's space rooted at the item, every id checked to be the item or inside it (else 404), a revoked
grant 404 at once. In a view, `"root"` is the shared item; its node has `parent: null`; a viewer's nodes
are `readonly: true`; the owner's stars are not shown. Scopes: `share` to give grants, `links` to make
links, `shared` (or `files`) to see what is shared.

```
GET    /api/people                                 people.json  {people:[{sub,username,name,family}], family}
GET    /api/nodes/{id}/sharing                     sharing.json {grants, links, canShare, canLink} (own item)
POST   /api/nodes/{id}/grants {grantee, role}      grant.json   {grant} (again: changes the role); not My Drive (400)
PATCH  /api/grants/{id} {role} · DELETE /api/grants/{id}   {grant} · {ok}   (the owner only, else 404)
GET    /api/nodes/{id}/activity                    activity.json {items:[{id, at, node, item, who:{sub?,name,link?}, what, detail?}]}
                                                   what ∈ upload request folder rename move trash restore version share unshare link unlink
GET    /api/shared                                 shared.json  {items:[{id, role, owner, node, sharedAt, shortcut, viaFamily}], family}
                                                   each item once (an editor's grant first)
PUT · DELETE /api/shared/{key}/shortcut            {ok, shortcut}
GET    /api/shared/{key}/nodes/{id|root}/children  shared-children.json, family-children.json  (+ role, downloads)
GET    /api/shared/{key}/nodes/{id|root}           {node, path, role, owner}
GET    /api/shared/{key}/nodes/{id|root}/activity  {items}
GET    /api/shared/family/nodes/{id}/sharing       {grants: [], links, canShare: false, canLink}
GET    /api/shared/{key}/files/{id}?download=1 · /t/{id}/{s|m|l} · /zip?ids=   as for one's own
POST   /api/shared/{key}/nodes {parent?, name}     editor only (403 for a viewer)
PATCH  /api/shared/{key}/nodes/{id} {name}         editor; not the shared item itself (403)
POST   /api/shared/{key}/nodes/trash {ids}         editor; into the owner's trash; not the shared item (403)
POST   /api/shared/{key}/uploads {parent?, name, size, mtime?, dirs?, conflict?}   editor; the owner's quota
PUT    /api/shared/{key}/uploads/{id}/{n} · GET /api/shared/{key}/uploads/{id}
GET    /api/links                                  links.json   {links} (one's own, and the family space's)
POST   /api/links {node, space?: "family", kind: view|request, expiresAt?, password?, downloads?}
                                                   link-new.json {link} with `url` (…/s/<token>) and `token`, shown
                                                   this once (only a hash is kept); a request needs a folder
PATCH  /api/links/{id} {expiresAt?|null, password?|null, downloads?} · DELETE /api/links/{id}
```

Links' public side, no session (the page is `/s/<token>`, the web app's `PublicPage.tsx`): only from a
client in `FILES_LINK_NETWORKS` (the proxy's `X-Real-IP`, believed from `OWNWING_PROXY_HOST` only; default the home network's private ranges and the
tailnet, `docs/configuration.md`), else 403; expired 410; a password: `locked: true` and 401 until
`POST /api/public/{token}/unlock {password}` (wrong: 401, then 429 after five from one address) sets a
cookie for that link's path, a day.

```
GET    /api/public/{token}                         public-request.json {link:{kind, downloads, expiresAt, password}, owner, title, node, locked}
POST   /api/public/{token}/unlock {password}       {ok}
GET    /api/public/{token}/nodes/{id|root}/children   a view link (a request: 403)
GET    /api/public/{token}/files/{id}?download=1   downloads off: inline previews only (images, PDF, text, audio, video), else 403
GET    /api/public/{token}/t/{id}/{size} · /zip?ids=   (zip: 403 when downloads are off)
POST   /api/public/{token}/uploads {name, size, mtime?, from?}   a file request: into its folder, "keep both"
PUT    /api/public/{token}/uploads/{id}/{n}        {done} (never the placed node)
```

Events: `/api/events` also carries `{"type":"shared"}` (a grant to this person came or went: reconnect to
follow the new one) and `{"type":"changed","shared":<key>,"folders":[ids]}` for a shared folder's changes.

## Phase 3: versions, comments, tags, words inside files, Office previews, the Vault

Node fields: `tags?` (its tags, as typed; absent when none) and `vault?: true` (the person's Vault folder).

```
GET    /api/nodes/{id}/versions                     versions.json  {items:[{id, size, mtime, created, by?, keep}], keepDays, max}
PATCH  /api/nodes/{id}/versions/{vid} {keep}        {version}      keep forever (or not)
DELETE /api/nodes/{id}/versions/{vid}               {ok}
POST   /api/nodes/{id}/versions/{vid}/restore       {node}         the version comes back; the current content becomes a version
GET    /api/nodes/{id}/versions/{vid}/file          the version's bytes (attachment)
PUT    /api/nodes/{id}/content  body = the text     {node}         text, Markdown and code saved in place (UTF-8, 5 MB at most;
       If-Match: "<ver>"                                           415 another kind; 409 changed since that ver); keeps a version
GET    /api/nodes/{id}/comments                     comments.json  {items:[{id, body, created, author:{sub, name, username}, mine}]}
POST   /api/nodes/{id}/comments {body}              {comment}      1 to 4,000 characters
DELETE /api/nodes/{id}/comments/{cid}               {ok}           only the author (else 403)
GET    /api/tags                                    tags.json      {items:[{tag, count}]}  the person's tags, A to Z
PUT    /api/nodes/{id}/tags {tags:[…]}              {node}         all its tags (20 at most, 1 to 40 characters; one per case)
GET    /api/search?…&tag=<tag>                      search.json    carrying that tag (any case)
GET    /api/nodes/{id}/preview                      preview-docx.json · preview-xlsx.json · preview-pptx.json (ETag)
GET    /api/nodes/{id}/preview/media?name=          a slide's picture (PNG, JPEG, GIF from the archive's media folder)
GET    /api/vault                                   vault.json     {node|null, open, until|null (ms), openMinutes}
POST   /api/vault                                   vault.json     makes it ("Vault" at the top of My Drive); 409 when there is one
POST   /api/vault/unlock   X-OwnWing-Step-Up: <tok> vault.json     the phone's fresh check opens it on this session
POST   /api/vault/lock                              vault.json     closes it on this session
```

- **Versions** are kept whenever Files replaces a file's content: an upload with `conflict: "replace"`
  (the file keeps its id, star, tags and comments; nothing goes to the trash), a text saved, a version
  put back. They are reflinks in `<username>/.files/versions/<vid>`, kept 30 days and at most 100 per
  file unless `keep`, and go when the file is deleted for good. A change made outside Files has none.
- **Words inside files**: PDF, plain text, Markdown and the Office kinds below are read into the person's
  own FTS5 index (`doc_text` in `index.db`): an upload or a save at once (16 MB or less), the rest by the
  scanner's pass after each full scan. `q` in search matches a name with every word, or the file's words
  (each a prefix); such a hit carries `snippet`, the passage with each match between U+0002 and U+0003
  (the clients bold it) (`search-content.json`).
- **Office previews** (`.docx .xlsx .pptx .odt .ods .odp`, 64 MB at most) are read on the server into
  `{node, preview:{kind: doc|sheet|slides, format, blocks?, sheets?, slides?, truncated}}`. A block is
  `{type: heading, level 1–6, runs}`, `{type: paragraph, runs}`, `{type: item, ordered, level, runs}` or
  `{type: table, rows: [[text]]}`; a run `{text, bold?, italic?}`. A sheet `{name, rows: [[text]] (the first
  200, 40 columns, as wide as the widest), totalRows}`; a slide `{n, title?, blocks, images:[{name, url}]}`.
  415 for another kind, 422 when the file can't be read. No scripts, no conversion: only text and the
  archive's own pictures leave it.
- **The Vault** is a gate, not encryption: its files are plain files on the server. Anything inside it
  answers 423 until the session has had a fresh OwnWing ID check within 10 minutes: a web sign-in
  (`/auth/login?prompt=login&next=/vault`: the ID token's `auth_time`), or on the phone a step-up token
  (`acr` bio or passcode, at most 60 s old, the session's own person; packages/contracts/auth § Step-up) at
  `/api/vault/unlock` (403 when not fresh). It is never in Recent, Starred, search or the words index,
  and keeps its name and place (403 to rename, move or trash it). It and what's in it are never
  shared or linked (403), and no request under `/api/shared/…` or `/api/public/…` reaches into a Vault,
  open or not: an item moved into one drops out of Shared with me and its links stop.

## Phase 4: AI (`apps/files/server/src/ai/`, design `tools/agent/design/drive.md` § AI as built)

The models are `photos-ml`'s (`FILES_ML_URL`); the fixtures come from the deterministic stand-in
(`FILES_ML_URL=fake-gpu`, `dump_p4_fixtures` in `server/src/tests/p4.rs`), so their scores and
answers are made up. Everything is per person; the Vault is never read.

```
GET    /api/ai                                     ai-status.json  {on, ml, gpu, total, indexed, running, types:[{type, count}], sensitive}
PUT    /api/ai {on}                                ai-status.json  Settings › Search & AI: on or off for this person
POST   /api/ai/rebuild                             ai-status.json  forgets every vector, type and flag; indexes again in the background
GET    /api/search?…&meaning=false&doctype=&sensitive=true
                                                   search-meaning.json  items gain match (words | meaning | both), doctype?, sensitive?
GET    /api/nodes/{id}/ai                          ai-node.json    {indexed, sensitive:[id|iban|card], ocr, doctype?, summary?}
GET    /api/nodes/{id}/similar                     similar.json    {items:[node + similarity (0–1), copy]}  exact copies first
GET    /api/ai/duplicates                          duplicates.json {groups:[{kind: copies|similar, wasted, items}], wasted}
GET    /api/ai/tips                                tips.json       {largest:[node], duplicates:{groups, wasted}, oldDownloads:{items, bytes}, installers:{items, bytes}, trash:{items, bytes}}
GET    /api/ai/suggestions                         suggestions.json {items:[{item: node, folder:{id|null, name, path, new}, why: meaning|type}]}
POST   /api/ai/suggestions/{id}/accept {folder?|name?}  {node}     moves it (into `folder`, or the folder `name` at the top, made when missing)
POST   /api/ai/suggestions/{id}/dismiss            {ok}            not suggested again
POST   /api/ai/ask {question}                      ask.json        {answer, sources:[{n, id, name, kind, folderName, passage}]}   GPU only
POST   /api/nodes/{id}/summary                     {summary, cached}                                                         GPU only
```

- **Search by meaning**: when the models are there and `q` isn't empty, `/api/search` blends the words
  search with the nearest passages and pictures by reciprocal-rank fusion; every item says `match`.
  A meaning-only hit carries the passage that matched as `snippet` (no U+0002/U+0003 marks).
  `meaning=false` (or the models away, or AI off) is the words search alone, without `match`. Filters
  apply to both. The cross-app hits (`limit`) keep their shape.
- **Text in scans**: pictures (JPEG, PNG, WebP, GIF, BMP, TIFF up to 30 MB, not in Photos' folder) and
  PDFs without words (their first 5 pages) go through OCR into the words index, so `q` finds them.
- **Types** (`doctype`): invoice, receipt, contract, id, payslip, tax, statement, letter, manual,
  screenshot, photo. **The guard** (`sensitive`): `id` (an identity document), `iban`, `card`;
  checked by rules on the server; a flagged file is never given to the language model.
- **Ask and summaries** need a GPU with the local model (`gpu` in the status): otherwise 409
  `{error, needs: "gpu"}` (`ask-needs-gpu.json`). A summary is kept per content version; a flagged
  file's is refused (403); a file without words is 422.

## Phase 5: WebDAV and earlier days

**WebDAV** (`apps/files/server/src/webdav.rs`, the protocol in `packages/crates/dav`) is not a JSON contract:
`https://files.<domain>/dav/` is the person's drive for Finder, Windows Explorer, rclone and Linux file
managers, Class 1 and 2 (`PROPFIND` depth 0 and 1, `GET` with ranges, `PUT` streamed up to 50 GB,
`MKCOL`, `DELETE` to the trash, `COPY`, `MOVE`, `LOCK`/`UNLOCK` with timeouts and tokens, `PROPPATCH` of
the modified time: `getlastmodified`, Windows' `Win32LastModifiedTime`, and `X-OC-Mtime` on `PUT`).
`Authorization: Basic` with an OwnWing ID app password for `files` (read: lists and downloads; write:
everything), never a cookie. It sees what the web shows: the Vault, `.files/` and the hidden top-level
names are never listed (404), read-only managed folders refuse changes (403), app folders keep their
names and places. A `PUT` over a file keeps what it had as an earlier version (`via: "WebDAV (<app
password name>)"`); activity names the way in: "Alice, through WebDAV (Laptop)".

**Earlier days** come from filesystem snapshots (`FILES_SNAPSHOTS`, `snapshots.rs`): off unless the
owner shows read-only snapshots of the Users share to Files.

```
GET    /api/nodes/{id}/snapshots                     snapshots.json         {enabled, days:[{day "2026-12-01", snapshot, items}]} newest first, only days this folder existed;
                                                     snapshots-off.json     {enabled:false, days:[]} when the server has none: clients show nothing
GET    /api/nodes/{id}/snapshots/{snapshot}          snapshot-day.json      {day, snapshot, items:[{name, folder, size, mtime, state: missing|changed|same}]} against the folder now
POST   /api/nodes/{id}/snapshots/{snapshot}/restore  snapshot-restore.json  {names?:[…]} → {day, restored, replaced, skipped}
```

- A restore **never deletes**: what the day had and the folder lacks is copied back (folders with what
  they held); a file that changed is replaced by the day's copy and what it had becomes an earlier
  version; what the folder has and the day hadn't stays. `names` limits it to those items of this
  folder. Read-only folders, the Vault, hidden names and anything that isn't a file or folder are skipped;
  activity notes `snapshot` with the day as `detail`.
- `snapshot` is the folder's name in `FILES_SNAPSHOTS`, taken only from the list (404 otherwise); the day
  is read from it (`YYYY-MM-DD` or `YYYYMMDD`), the latest snapshot of a day wins. 404 with nothing
  configured, 409 for a folder in the trash, 423 in a closed Vault.

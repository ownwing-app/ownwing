# Drive (working name **Files**): design and phases

Status: **approved by the owner** (2026-11-30), with the recommended answer to each question in § 11. Decision record:
`tools/agent/decisions/0007-drive.md`. Builds on ADR 0006 (multi-user). **Since 2026-11-30 (owner's
request) My Drive is the person's whole folder, `<users>/<username>/`**, not the
`Files/` folder ADR 0006 reserved: Photos, extensions' app folders, Documents and Archive all show in Files.
See § Progress.

The owner's brief (2026-11-30): a Google Drive and iCloud Drive alternative in the suite's
design system, on each person's own folder, web first, then the iPhone module once the web is
verified. Later the same day: **full AI features, as in Photos** (search and the rest), and every
feature the big products have that we are missing. The long-term goal is a full Google Workspace
and iCloud alternative with fast, reliable apps.

## 1. The name

Proposed: **Files**, Latin for a strongbox or chest, and the root of "archive". Four letters ending
in *a*, like Photos; it says "safe place for your things" without saying "drive" or "cloud". It
would live at `files.example.com`, with app id `files` in OwnWing ID and `FilesCore` / `FilesFeature` on
iOS.

Other names, if the owner prefers:
- **Cove:** a sheltered place.

The accent follows the one-accent-per-module rule (memory `ownwing-design-language`). Photos is
yellow and other apps already orange and cyan, so Files takes **iris blue**: about
`oklch(0.58 0.19 268)`→`oklch(0.50 0.21 270)`, with white ink. It is tuned beside the others in
light and dark during the build.

## 2. What the big products do, and where it lands here

Researched from Google Drive (including its 2026 Gemini features: Ask Gemini in Drive, AI Overviews,
Organize my files), iCloud Drive and the iOS 26 Files app, Dropbox and Nextcloud Hub 26. "P" is the
phase below.

| Feature | Google Drive | iCloud Drive | Dropbox | Nextcloud | Files |
|---|---|---|---|---|---|
| My Drive: folders, plain files | ✅ | ✅ | ✅ | ✅ | P1, real files on disk |
| Upload files and whole folders, drag and drop | ✅ | ✅ | ✅ | ✅ | P1 |
| Resumable chunked uploads, huge files | ✅ | ✅ | ✅ | ✅ (chunking v2) | P1, Photos' backup protocol, 50 GB a file |
| Download a file; a folder or selection as a zip | ✅ | ✅ | ✅ | ✅ | P1, zip streamed, nothing staged |
| Grid and list views, sort, multi-select, rename, move, copy | ✅ | ✅ | ✅ | ✅ | P1 |
| Recent, Starred, Trash with restore, auto-empty after 30 days | ✅ | ✅ (Recently Deleted, 30 days) | ✅ | ✅ | P1 |
| Previews: images, PDF, video, audio, text and code | ✅ | ✅ (Quick Look) | ✅ | ✅ | P1 |
| Details pane, storage use and quota | ✅ | ✅ | ✅ | ✅ | P1; quota P1 soft, hard with Btrfs qgroups |
| Keyboard shortcuts | ✅ | Finder | ✅ | some | P1 |
| Folder colours and emoji, tags | colours | ✅ (iOS 26 colours and emoji, Finder tags) | — | tags | P1 colour and emoji; P3 tags |
| Live updates when something changes elsewhere | ✅ | ✅ | ✅ | ✅ | P1, one server event stream |
| Share with family: viewer, editor | ✅ | ✅ (shared folders) | ✅ | ✅ | P2 |
| Shared with me, shortcuts to shared items | ✅ | ✅ | ✅ | ✅ | P2 |
| A shared space owned by the family, not one person | ✅ (shared drives) | — | ✅ (team folders) | ✅ (group folders) | P2, `_family/Files` |
| Public links: expiry, password, download off | ✅ (expiry for Workspace) | ✅ | ✅ | ✅ | P2, LAN and tailnet only |
| File requests: an upload-only link | ✅ (Forms) | — | ✅ | ✅ (file drop) | P2 |
| Activity: who did what to a file | ✅ | — | ✅ | ✅ | P2 |
| Read-only view of an app's managed documents, Photos' library | — | ✅ (one iCloud) | — | ✅ (external storage) | P2 |
| File versions: list, restore, keep forever | ✅ (100 or 30 days) | Mac only | ✅ (Rewind too) | ✅ | P3 |
| Comments on a file | ✅ | — | ✅ | ✅ | P3 |
| Content search: words inside PDFs and documents | ✅ | ✅ (Spotlight) | ✅ | ✅ (full-text app) | P3 |
| Search filters: type, owner, date, size, location | ✅ | partly | ✅ | partly | P1 names and filters; P3 content |
| Office documents previewed | ✅ | ✅ | ✅ | ✅ (Office app) | P3, light: read on the server into JSON, drawn natively (no conversion, no office suite) |
| Text and Markdown edited in place | Docs | TextEdit | Paper | ✅ (Text) | P3 |
| A private folder behind a fresh Face ID | — | — | ✅ (Vault) | E2EE folders | P3, OwnWing ID step-up |
| File locking while someone edits | ✅ | — | ✅ | ✅ | P5 (WebDAV locks) |
| **AI** search by meaning ("the lease for the flat", "photo of the boiler label") | ✅ (Gemini) | partly (Spotlight) | ✅ (Dash) | ✅ (Context Chat) | P4, on the server's own GPU |
| **AI** text in scanned PDFs and images (OCR) | ✅ | ✅ (Live Text) | ✅ | ✅ | P4, Photos' PaddleOCR |
| **AI** ask a question about your files, with sources | ✅ (Ask Gemini) | — | ✅ (Dash) | ✅ (Assistant) | P4, a local model |
| **AI** summary of a document or folder | ✅ (AI Overviews) | — | ✅ | ✅ | P4 |
| **AI** organize suggestions | ✅ (Organize my files) | — | — | flows | P4, a Desk like Photos' |
| **AI** document types (invoice, contract, ID, payslip…), duplicates, similar files | partly | — | partly | partly | P4 |
| **AI** sensitive-file guard (IDs, cards, IBAN) | DLP (admins) | — | — | — | P4, Photos' private rules |
| **AI** spoken words in audio and video searchable | ✅ (transcripts) | — | ✅ | — | P4b |
| Send a file to an app's inbox, a photo to Photos | — | — | — | — | P4, unique to Home |
| Storage tips: largest files, duplicates, old downloads | ✅ | ✅ ("Recommendations") | ✅ | — | P4 |
| WebDAV: Finder, Windows Explorer, rclone | — | — | — | ✅ | P5, revocable app tokens |
| Desktop sync | ✅ (stream or mirror) | ✅ (Desktop & Documents) | ✅ | ✅ | P5: rclone bisync guide now; native Mac app later |
| Restore a folder to an earlier day | — | — | ✅ (Rewind) | — | P5, from Btrfs snapshots the owner schedules |
| iPhone: browse, preview, upload, share sheet | ✅ | ✅ | ✅ | ✅ | P6 |
| iPhone Files app provider, offline "keep downloaded", optimise storage | ✅ | ✅ | ✅ | ✅ | P6, File Provider extension |
| Scan documents to PDF | ✅ | ✅ (Notes, Files) | ✅ | ✅ | P6, VisionKit |
| End-to-end encryption | — (client-side for Enterprise) | ✅ (Advanced Data Protection) | — | ✅ | **No**: same as ADR 0006, the server's root can read the disk; AI and search need the server to read files |
| Docs, Sheets, Slides editors | ✅ | Pages, Numbers | Paper | Office | Later: their own apps in the Workspace roadmap, opened from Files |

## 3. Architecture

```
browser ──https──▶ proxy ──▶ files:8080  (one Rust process, axum)
                              │  sessions, grants, links          /data/files.db         (SSD)
                              │  per person: index, thumbnails    /data/spaces/<sub>/    (SSD)
                              │  per person: the files            /users/<username>/ (HDD, the Users share)
                              │  per person: trash, versions,     /users/<username>/.files/ (never listed)
                              │              upload staging
                              └──▶ photos-ml (P4: text, OCR, captions, embeddings, the local model)
```

### Per-person processes, or one process with scoped spaces

Photos runs one process per person behind a gateway (ADR 0006). For Files the proposal is **one
process, where every request works inside a `Space`**:
- A `Space` is a person's index database (its own SQLite file) plus an open directory handle on
  their folder (`Users/<username>/`).
- Every file operation goes through `Space::open(relative)`, built on `openat2` with
  `RESOLVE_BENEATH | RESOLVE_NO_MAGICLINKS`. The kernel itself refuses `..`, absolute paths and
  symlinks that lead out of the folder.
- Handlers never see a path string or a global database. An axum extractor builds the `Space`
  from the session, so there is no `WHERE owner = …` to forget and no shared table of files.

This keeps ADR 0006's rule ("isolation at the storage boundary, not a filter") and is the better
fit for a drive, for three reasons:
- **Sharing is core here, not a later extra.** Family sharing, Shared with me and a family space
  all cross people. With one process, a grant is just a `Space` rooted at the shared folder with
  a role (viewer or editor). With a process per person, every shared listing, preview and upload
  would be proxied into someone else's process, and the gateway would need to know about files.
- **Photos chose processes because of its existing code** (63 handlers, about 10 statics, background
  threads all assuming one library). Files starts fresh, so the scoping can be designed in from
  the first line.
- **Files is light.** No search index is held in memory per person (the ML side stays in
  `photos-ml`). A process per person would mostly cost memory and startup time.

The alternative stays open if the owner prefers sameness with Photos: the Photos gateway pattern
(`gateway.rs`), with grants handled by the gateway forwarding a "shared root + role" header to the
owner's process.

### Storage layout

```
<users>/<username>/                 the person's My Drive (since 2026-11-30; was …/Files/ before):
                                           Documents/, Archive/, Photos/ (Photos' library), an extension's app folder (read-only when managed)
<users>/<username>/.files/trash/     trashed items (a rename: instant, same Btrfs volume)
<users>/<username>/.files/versions/  earlier versions (P3), kept as reflinks
<users>/<username>/.files/uploads/   unfinished uploads (sparse staging files)
<users>/_family/Files/              the family space (P2)
<docker>/files/data/files.db          sessions, people seen, grants, links, app tokens
<docker>/files/data/spaces/<sub>/    index.db (the catalogue), thumbs/, text/ (P3 extracted text)
```

- **Trash, versions and uploads sit in `.files/`,** which Files never lists, scans, zips or lets a
  name reach: at My Drive's top level every name starting with `.`, `#` or `@` (`.files`, a NAS's
  `#recycle`, `@eaDir`) is the server's, and can't be made there either. Moving to the trash is a rename on the same filesystem. A per-person Btrfs qgroup on
  `Users/<username>` counts it all, like Google counting trash toward the quota.
- **One quota per person across Photos, Files and the extensions' app folders,** like an iCloud plan. OwnWing ID's
  `quota` field gives the number. Files refuses an upload that would pass it, and a Btrfs qgroup
  the owner sets with sudo makes it a hard limit.
- **The disk is the truth; the index is a cache.** An item's identity is its id in the index. A
  rename made in Files keeps the id, so stars, shares and versions follow it. A change made outside
  Files (the owner over SMB, rclone) is found by the watcher: inotify on the person's subfolders,
  plus a poll, because ugacl denies inotify on share roots (memory `nas-storage`). A rename outside
  Files is matched by inode number, so stars and shares survive it too.

### The index (per person, `index.db`)

- `node`: id, parent, name, kind, size, mtime, inode, mime, blake3 (computed lazily), change
  counter, starred, colour, emoji, trashed_at and where it came from, last opened, added_by,
  thumbhash.
- `activity`: who, what and when, per node.
- `upload`: the manifest, the chunks received and the state.
- `version` (P3), `comment` (P3), `text` (an FTS5 table: names now, contents in P3), `chunk_vec`
  (P4 embeddings), `doc` (P4 type, summary, flags).

Names are unique per folder, ignoring case, inside Files: "Keep both" makes `name (2).ext`, so
Finder and Windows clients over WebDAV never meet two names that differ only by case. Odd names
already on disk are shown as they are.

### Fast

- **Listings come from SQLite, never from `readdir`.** They are keyset-paginated (a 50,000-item
  folder streams in pages) with an ETag per folder (its change counter), so revisiting a folder
  costs a 304.
- **The web keeps every folder it has seen in memory,** shows it instantly, then revalidates, and
  prefetches a folder on hover. One server-sent event stream (`/api/events`) pushes changes, so
  open views update live: another tab, the phone, an upload finishing, an outside edit.
- **Virtualised list and grid,** in the same hand-rolled, worker-laid-out way as Photos' grid.
- **Thumbnails** use libvips (Photos' `vips.rs`, including HEIC) for images, the first page for
  PDFs and a frame for videos (ffmpeg, already in Photos' image); Office files get a light preview
  read on the server (P3, owner's choice 2026-12-03: no conversion). They are WebP files keyed by content version, cached as immutable, with
  thumbhash placeholders.
- **Optimistic actions with an undo toast** (Sonner), like Photos: move, rename, trash and star
  happen at once in the UI, and the server confirms or rolls back.
- **Uploads use Photos' phone-backup protocol** (`apps/photos/server/src/backup.rs`). The client
  sends a manifest, then 16 MiB chunks in any order (three at a time), each with its own
  `Content-Digest`, written with `pwrite` into a sparse staging file. The whole file is checked,
  then atomically renamed into place, never overwriting. A dropped connection resumes from the
  chunks still missing. The iPhone module reuses the same client code later.
- **Downloads** serve `Range` requests (video seeking, resumable downloads). A folder or selection
  is streamed as a ZIP64 archive, stored without compression for media, with nothing staged on
  disk.

### Stack (the repo's conventions)

- **Server:** Rust with axum, rusqlite (WAL), tokio and rustix (`openat2`), plus Photos' libvips
  bindings. `ownwing_id.rs` is copied from Photos, and the auth `vectors.json` runs in its tests.
- **Web:** React 19 with Vite as a PWA, GSAP, Radix (dialog, dropdown, popover), Sonner, Vaul and
  Geist, at the same versions as Photos. PDF previews use pdf.js bundled locally (no CDN). Text and
  code use CodeMirror 6, read-only in P1 and editable in P3.
- **Contracts:** `packages/contracts/files/` holds the fixtures, hand-written to the handlers like Photos'.
- **Deploy:** the stack's `files` service (`compose.yaml`), no host port: read-only root,
  `cap_drop: ALL`, mounts `<users>` (create_host_path false) and its data folder; Caddy serves
  `files.<domain>` → `files:8080`.

## 4. OwnWing ID

- **An application:** `files`, a public OpenID Connect client (code + PKCE) with the redirect URI
  `https://files.example.com/auth/callback`; `aud: "files"` in `packages/contracts/auth/README.md`.
- **An entry in `users.rs` `APPS`:** `files`, "Files", "Files", with these scopes:
  - `files`: their own drive;
  - `share`: share with family members and the family space;
  - `links`: public links and file requests;
  - `shared`: see what others share with them.
- **Built-in roles:**
  - Own drive (`files.drive`): all four scopes;
  - Child drive (`files.child`): `files`, `share`, `shared`;
  - Shared only (`files.shared`): `shared`.
- **`kind_allows`:** a child never gets `links`, and a guest only gets `shared`. Guests' default
  role gains `files.shared`.
- The People manager and the account page list apps from `APPS`, so they pick Files up with no
  other change.
- **Files is multi-user from day one.** It goes into `OWNWING_ID_MULTIUSER_APPS=…,files` and
  `OWNWING_ID_EVENTS=…,files=http://files:8080` at deploy. Until then, OwnWing ID lets only the owner
  in, as for every app.
- **Revoke events** (`POST /auth/events`) end a person's sessions and app tokens. Sessions are
  re-checked every 24 h. Grants and links made by a paused person stop answering while they are
  paused.
- **A small OwnWing ID addition for sharing pickers:** `GET /api/directory?app=files`, answered
  with the OwnWing ID cookie or the phone's OwnWing ID access token. It returns `[{sub, username, name, kind}]`
  for the active people who have that app: names only, never data, and only to people who are
  signed in. The sign-in page still shows no names.

## 5. App folders in the same Users share

Since 2026-11-30 each app's folder is a plain top-level folder of My Drive (the owner's request),
marked by name (`names::app_folder`) with `app` on every node inside it: Photos' (Files' own
knowledge, a core app) and each extension's `storage.perPerson` folder, which Files learns from
`OWNWING_APP_FOLDERS` (`<id>=<Folder>[:ro]`, written by `./ownwing` from the manifests; 2026-12-03).
- **A managed app folder is read-only in Files** (`:ro`, the manifest's `storage.managed`): its
  app's database names the files by relative path (and may read an inbox inside it), so a rename,
  move or delete from Files would break the app. Browse, preview, download, star, ZIP and copy out
  are fine; new folders, uploads, rename, move (in or out), trash and restore-into are refused (403,
  `Space::writable`) and the web hides them with a "Managed by <app>" note. Same rule for every
  person.
- **`Photos/` and an unmanaged app folder stay fully usable.** Photos' watcher and scan follow files
  moved or deleted outside it, and Files' trash can bring them back; the web notes that changes show
  in Photos too. Every app folder keeps its name and place (`Space::not_app_root`), and a new
  top-level folder can't take its name (the app makes it for each person).
- Later (P2): "Open in Photos" on each photo.
- **Hand-offs go the other way, and are explicit (P4):** "Send to <app>" drops a file into an app's
  inbox, which the app already imports, and "Add to Photos" moves a photo into Photos'
  `Camera Uploads`, which the sorter files.
- **The owner's other shares** (`<documents share>`, `Media`, `Archive`) can appear as owner-only
  Locations: Documents and Archive read-write, Media read-only. Files could then take over
  Nextcloud's job over time. **This is a question for the owner.**
- The storage page shows one bar per person: Photos · Files · each app folder · Trash and versions, out of
  their quota, like iCloud's storage bar.

## 6. AI (P4), on the server like Photos'

Everything runs on the server. No file, text or question leaves it (owner's rule). The work goes to
**`photos-ml`**, which already holds SigLIP2, Marian fr/ar→en, PaddleOCR and Florence-2 and owns the
GPU lock, so Files never competes with Photos for the Arc iGPU. Files joins Photos' internal Docker
network and sends bytes, because `photos-ml` mounts only Photos' data. Renaming the service to
`home-ml` is a later, cosmetic step.

| Feature | How |
|---|---|
| **Text out of every file** | PDF text layer, docx, xlsx, pptx and odt (XML in a zip, parsed in Rust), Markdown, code, email (.eml), subtitles. A scanned PDF or an image goes through PaddleOCR (Latin and Arabic, Photos' ADR 0003). Stored per person in `text/` and FTS5. |
| **Search by meaning** | Documents are cut into chunks and embedded by a multilingual text model on the CPU, with candidates EmbeddingGemma-300M, multilingual-e5-base and bge-m3, chosen by a bake-off on fictional FR/EN/AR documents like Photos' ADR 0001. Images are embedded by SigLIP2, so "photo of the boiler label" finds it. Results blend full-text and vector rank (reciprocal-rank fusion). |
| **Questions in plain language become chips** | A rules parser like Photos' `query.rs` (no model, instant): type ("pdf", "factures", "photos"), when ("le mois dernier", "2025"), who ("partagé par Sara"), where (folder names) and size ("plus de 1 Go"). The rest goes to search by meaning. |
| **Ask Files** | Questions answered from the person's own files, each answer citing the files it used: "When does my lease end?", "Total of the Hydro bills in 2026". Retrieval uses the search above. Generation uses a small instruction model through OpenVINO GenAI on the iGPU (candidates Qwen3-4B and Gemma-3-4B in INT4, about 3 GB, loaded on use and released when idle like Photos' GPU worker). It only ever sees the asking person's files and the ones shared with them. |
| **Summaries** | A document's summary in the details pane, and a folder's overview, from the same model, cached per content version. |
| **Captions for images** | Florence-2, as in Photos' ADR 0004, so image files are found by what they show. |
| **Document types** | Invoice, receipt, contract, ID, payslip, tax form, manual, statement, photo, screenshot. Zero-shot on embeddings first, then a classifier that learns from the person's own folders (Photos' ADR 0005 method). Types become filters and chips. |
| **Organize suggestions** | An inbox-like Desk, as in Photos: files left in My Drive's root or a chosen inbox get a suggested folder (nearest folder by meaning, plus the learned classifier). One tap accepts. Files never moves anything silently. |
| **Duplicates and similar files** | Exact copies by blake3, near-duplicates (images by SigLIP2, documents by embedding and text overlap), and "More like this". These feed storage tips. |
| **Sensitive-file guard** | Photos' private rules (machine-readable passport zone, IBAN, Luhn-valid card numbers, identity words in FR/EN/AR) flag a file. A flagged file can't get a public link without a second confirmation, is kept out of Ask Files answers for anyone it's shared with, and can be moved to the Private folder in one tap. |
| **Hand-offs** | A file typed as an app takes it (a receipt, an invoice) offers "Send to <app>". Photos dropped in Files offer "Add to Photos". |
| **Storage tips** | Largest files, duplicates, old installers and downloads, big videos already in Photos. |
| **Spoken words (P4b)** | Whisper-small through OpenVINO on the CPU, at night, for audio and video, so meetings and voice notes become searchable. |

Compute follows Photos' habits: new files at once (seconds each), the backlog only in the night
window, everything gated (no OCR on a file with a text layer, no captions on documents). A
person can switch AI off for their own space in Settings.

### AI as built (P4, 2026-12-03)

What phase 4 ships, and where it differs from the plan above.

**One ML service: `photos-ml`.** Files sends it bytes and text over the internal `photos` network
(`FILES_ML_URL`, `http://photos-ml:8000`; empty: the model-backed features are off and say so).
`photos-ml` already owns the GPU lock, OCR and SigLIP2, so a second service would compete for the
same iGPU and duplicate the picture worker. Files' own routes are `/files/*` in `ml/app.py`. Files
never reaches `photos-ml`'s `/data` (Photos' thumbnails), and `photos-ml` never reads a drive.

| Piece | Model, where | Why |
|---|---|---|
| Words of documents → vectors | `multilingual-e5-small` (118 M, MIT, 384-d, FR/EN/AR among ~100), PyTorch on the CPU in the search process | small enough to sit beside SigLIP2's text tower; e5's `query:`/`passage:` pair fits retrieval. The bake-off against EmbeddingGemma-300M and bge-m3 (§ 6) is still to run: the model id is stored with every vector, so a switch re-embeds by itself |
| Pictures → vectors | SigLIP2 so400m (Photos' ADR 0001), the picture worker | the same space as Photos' search: "photo of the boiler label" |
| Text in scans | PP-OCRv5 (Photos' ADR 0003), the picture worker; a scanned PDF's first 5 pages rendered by `pdftoppm` in Files | the words go into the person's FTS5 index (`doc_text`) like any document's |
| Ask your files, summaries | **Qwen3-4B INT4** (`OpenVINO/Qwen3-4B-int4-ov`, Apache-2.0, ~2.5 GB) through OpenVINO GenAI, **on the GPU only**, in the picture worker (loaded on use, given back when the worker stops after `IDLE_GPU_SECONDS`) | 4 B in INT4 answers well in French and English on an Arc iGPU; on a CPU it is too slow to be pleasant, so without a GPU the feature says "needs a GPU" (workspace § 7) |

`photos-ml`'s `/health` says what it can do: `files.text` (the embedder's files are there), `files.llm`
(`DEVICE=GPU` and the model's files are there). Files reads it (cached 30 s) for its status and the
GPU gate.

**Per person, in `index.db`** (`ai/mod.rs` `SCHEMA`): `ai_seen` (per file: size, mtime, inode, the
model id, the document type, the sensitive flags, the content hash, whether OCR ran), `ai_vec`
(vectors: `doc` passages of ~800 characters with their text, `img` one per picture; f32 blobs),
`ai_summary` (per content version), `ai_dismissed` (organise suggestions turned down); `kv`
`ai=off` turns it all off for that person. Nothing is shared between people; the Vault is never read
(its rows are dropped when a file moves in); Photos' own folder is left to Photos for pictures.

**The indexing pass** (`ai/index.rs`) runs after the words index: when a space opens, after each
housekeeping round, after an upload or a save (the web's, a WebDAV `PUT`, the iPhone's
Files app and share sheet, which use the web's resumable uploads), and on Rebuild. It takes the files whose size, mtime,
inode or model id moved, 32 at a time, writes each file's row when done (so a restart resumes where
it stopped), and reports progress (`GET /api/ai`). One pass per person at a time. Without `photos-ml`
the rules (types, the guard, duplicates) still run, and the vectors follow when it comes back.

**Search** blends: the words search (names, FTS5) and the meaning search (cosine over the person's
vectors, the query embedded both as e5 `query:` and through SigLIP2's text tower, with Photos'
FR/AR→EN translation) are merged by reciprocal-rank fusion (k = 60); each item says `match`:
`words`, `meaning` or `both`. Filters apply to both lists. The cross-app hits keep their shape.
`meaning=0` turns it off for one query; it is off when `photos-ml` is away.

**Rules, no model, in Rust** (`ai/insight.rs`): document types (invoice, receipt, contract, ID,
payslip, tax, statement, letter, manual, screenshot, photo) from the name and the words, in FR, EN and
AR; the sensitive-file guard (a passport's machine-readable zone, a valid IBAN, a Luhn-valid card
number with a card word, two identity words: Photos' `private.rs`) flags a file, a filter shows them,
and a flagged file is never sent to the language model nor answered to an agent's `ask`;
duplicates by blake3 (only files whose size matches another's are hashed) and near duplicates by
vectors; storage tips (largest files, duplicates' wasted bytes, old downloads, old installers, the
trash); organise suggestions for files at the top of My Drive and in Downloads (the nearest folder
by meaning, else the folder named for its type, else a new one), accepted one by one or dismissed.
Files never moves anything by itself.

**Ask and summaries** (`ai/ask.rs`): the question's best passages (meaning, then words), at most 6,
from the asking person's own files only (no shared items, no Vault, no flagged file), go to the
local model with the instruction to answer only from them and cite `[n]`; the answer comes back with
its sources (id, name, folder). Summaries are cached per content version. Without a GPU both answer
409 `{needs: "gpu"}` and the screens say so.

**Agents (MCP):** `search` blends meaning (`meaning: false` for words only), `find_similar`,
`document_types` and `ask` (refused without a GPU).

**Not yet:** the embedding bake-off; the night window for the backlog (the pass runs at once, 32
files at a time); captions for drive pictures; a second confirmation before a flagged file gets a
public link; the learned classifier for types and folders (Photos' ADR 0005); a folder's overview;
spoken words (P4b); the natural-language chips parser.

## 7. Security

- **Path traversal:** the API speaks item ids, never paths. Names are checked: NFC normalised, no
  `/`, NUL or control characters, not `.` or `..`, at most 255 bytes. Every open goes through
  `openat2(RESOLVE_BENEATH)` on the person's root handle. Folder uploads check each segment of
  their relative path. ZIP downloads skip symlinks.
- **Isolation:** a `Space` comes only from the session's `sub`. Ids are per person, so another
  person's id 5 is simply a different item or nothing at all. Grants are rows in `files.db` that
  yield a narrower `Space`, and are checked on every request: a revoked grant answers 404 at once.
- **User content served safely:** Files serves files people uploaded, so an HTML or SVG file must
  never run as the app. Downloads go out as `attachment` with `nosniff`. Inline previews only for
  safe types (raster images, PDF, audio, video, plain text). Every file response also carries
  `Content-Security-Policy: sandbox` and the app's own CSP is strict. A separate content host
  (`files-content.example.com`) is the next step if a preview type ever needs scripts.
- **CSRF:** the session cookie is `HttpOnly; Secure; SameSite=Lax`. Every request that changes
  something must send `X-Files: 1` and pass an `Origin` check (a cross-site form can do neither).
- **Share tokens:** 256-bit random, stored as blake3 hashes. Passwords use argon2 (as Photos does),
  with a short-lived unlock cookie for each link. Links are rate-limited, expiry is enforced on the
  server, and links answer only on the LAN and tailnet (no public name, as for every OwnWing app).
  "Download off" hides the download buttons and serves previews only. It can't stop a screenshot,
  and the UI says so.
- **App tokens for WebDAV (P5):** made in Settings after an OwnWing ID step-up, shown once, stored
  hashed, each named and revocable, and ended by revoke events.
  Built 2026-12-03 on OwnWing ID's **app passwords** (`packages/contracts/auth/README.md` § App passwords, made in
  OwnWing ID, not in Files' Settings): `/dav/` checks them at OwnWing ID (cached a minute), read passwords can't
  write, activity names the password. Earlier days (Rewind) read the snapshots the owner shows Files
  (`FILES_SNAPSHOTS_DIR`) and are off without them.
- **Private folder (P3):** opening it needs an OwnWing ID re-confirmation (`prompt=login`, as for
  any app's sensitive actions), kept for 10 minutes. It is left out of Recent, search and AI for
  everyone, the owner included.

## 8. The web app

In the OwnWing look, from Photos' `DESIGN.md` and the suite's design records:
- a grey shell with white 24 px cards, black pills and the sliding black "where you are" marker;
- one iris accent card a screen; light, dark and system appearance;
- GSAP rises and View Transitions;
- French greetings ("Bonsoir, Alice");
- no glass.

The `impeccable`, `apple-design` and `emil-design-eng` skills guide the polish.

- **Left column:**
  - Home: a greeting, suggested files, the storage card, and the Desk once P4 lands;
  - My Drive, Shared with me, Family, Recent, Starred, Private and Trash;
  - "From your apps": Photos and the extensions' app folders;
  - Storage.
- **Top bar:**
  - search with chips;
  - a black "New" pill with Upload files, Upload folder, New folder, and later New text file;
  - a grid / list toggle.
- **Browsing:** breadcrumbs, and a details pane (preview, info, sharing, activity, versions,
  summary).
  - Drop files anywhere to upload. Drag items onto a folder or a breadcrumb to move them.
  - Right-click and the "…" menu offer the same actions.
- **Uploads:** a tray at the bottom right shows progress, speed, resume and retry. Leaving the
  page while something is uploading asks first.
- **Previews:** a full-screen viewer with arrow keys between files and Space for a Quick Look like
  Finder's.
- **Keyboard:**
  - `/` search · Space quick look · Enter open · `n` new folder · `u` upload;
  - F2 or `r` rename · `s` star · Delete trash · ⌘C / ⌘X / ⌘V copy, cut and paste between
    folders · ⌘A select all · Shift-click a range · ⌘Z undo;
  - `g r` / `g s` / `g t` Recent, Starred, Trash · `v` grid or list · `i` details · `?` the
    shortcut sheet.
- **On a phone-width browser:** a bottom bar, long-press to select, and Vaul sheets (the
  `mobile-native` skill).

## 9. API sketch (`packages/contracts/files/`)

```
GET    /api/me                                  person, scopes, quota, usage
GET    /api/nodes/{id}/children?after&sort&limit   ETag; id "root", "family", "photos", an app folder's id
GET    /api/nodes/{id}                          details (path for display, breadcrumbs)
POST   /api/nodes {parent, name}                new folder
PATCH  /api/nodes/{id} {name?, parent?, starred?, colour?, emoji?}
POST   /api/nodes/copy {ids, parent}            POST /api/nodes/trash {ids}   POST /api/trash/restore {ids}
DELETE /api/trash (empty) · DELETE /api/trash/{id}
GET    /api/recent · /api/starred · /api/trash · /api/search?q&type&after&before&owner&in
POST   /api/uploads {parent, name, size, sha256?, mtime, conflict}   PUT /api/uploads/{id}/{n}   GET /api/uploads/{id}
GET    /api/files/{id}?v= (Range)   GET /api/zip?ids=   GET /t/{id}/{ver}/{s|m|l}
GET    /api/events (SSE)
P2: /api/grants, /api/shared, /api/links, /api/public/{token}/…, /api/activity/{id}
P3: /api/nodes/{id}/versions, /comments, PUT /api/files/{id} (text save, makes a version)
P4: /api/ask, /api/nodes/{id}/summary, /api/desk, /api/insights
P5: /dav/…  (WebDAV, app tokens)
```

## 10. Phases

Each phase finishes the same way:
- its checks pass (the server's `cargo test`, the web's lint and build, Playwright in light and
  dark at desktop and phone width);
- contracts and `parity.md` are updated;
- it is committed and pushed to `claude/drive-web-931fd0`.

One PR is opened after P1 and grows with each phase. Deploying is a separate step with the owner.

0. **Design (this file) and ADR 0007,** approved by the owner.
1. **MVP, web:**
   - **Server:** the Space, the index and the watcher; folders, upload, download and zip;
     move, copy and rename; trash with a 30-day auto-empty; Recent, Starred, colours and emoji;
     name search and filters; thumbnails; quotas; the event stream.
   - **OwnWing ID:** the app entry, its roles and the client.
   - **Web:** every P1 screen.
   - **Ops and docs:** deploy files, an apps-row tile, `tools/agent/trees/files.md`, `AGENTS.md`,
     `INDEX.md` and `parity.md`.
   - **Tests:** two people kept apart, traversal and symlink escapes, resumable uploads, conflicts.
2. **Sharing:** grants to family members (viewer, editor), Shared with me and shortcuts, the
   family space, public links and file requests, the OwnWing ID directory, activity, and "From
   your apps".
3. **Versions and content:**
   - versions with restore and keep forever, comments and tags;
   - text extraction with content search, light Office previews (read in Rust into JSON, drawn
     natively; no office suite, no PDF conversion: the owner's choice, 2026-12-03);
   - text and Markdown editing, and the Private folder (the Vault).
4. **AI:** everything in section 6. The embedding and local-model bake-offs come first, written
   up as Files ADRs.
   - P4b: spoken words.
5. **Sync and recovery:** WebDAV with app tokens (Finder, Explorer, rclone), an rclone bisync
   guide, and Rewind from Btrfs snapshots (the owner installs the snapshot timer).
6. **iPhone module:** started only after the web is verified, at the owner's go.
   - Browse, preview (Quick Look), upload, and the share-sheet extension.
   - The File Provider extension: Files in the Files app, Keep Downloaded, eviction like Optimise
     Storage, and background uploads with Photos' uploader.
   - Scanning documents (VisionKit), and Ask Files.

## 11. Questions for the owner

1. **The name:** Files (or Cove, Stashly, or another).
2. **Architecture:** one process with scoped spaces (recommended), or a process per person like
   Photos.
3. **Your existing shares** (Documents, Archive, and Media read-only) as owner-only Locations in
   your Files, so that it can replace Nextcloud over time?
4. **AI on the iGPU:** Files shares `photos-ml`, and gains a small local language model (about 3 GB,
   loaded on use) for Ask Files and summaries. Is that OK?

## Owner's answers (2026-11-30)

The name Files; one process with scoped spaces; the owner's Documents and Archive (read-write) and
Media (read-only) as owner-only Locations, so Files can take over from Nextcloud in time; AI on
`photos-ml` with a small local model.

## Progress

- 2026-12-03 · **Phase 2, sharing** (web and iPhone together): grants in `files.db` (`share.rs`), every shared access
  a `View` (the owner's space rooted at the shared item, reads beneath a handle on it), Shared with me with
  shortcuts, the family space (`Space::open_family`), links and file requests (`links.rs`; home network and
  tailnet only through `FILES_LINK_NETWORKS`), activity in each space's index (`activity.rs`), live shared
  changes on `/api/events`. Not yet: "Read-only view of an app's managed documents" beyond what P1 shows,
  the OwnWing ID directory (people are those who have signed in to Files), per-person quotas from OwnWing ID.

- 2026-11-30 · Phase 0: research and this design written; approved by the owner.
- 2026-11-30 · Phase 1 (web), deployed the same day (status.md): `apps/files` (server, web, deploy files), OwnWing ID's app
  entry and roles, an apps-row tile, `packages/contracts/files`. Differences from the plan above, for now:
  - Outside changes are found when a folder is opened (its mtime moved) and by a full scan at start and
    every 15 minutes, instead of inotify; a move outside Files keeps its id by inode in either case.
  - Text and code are shown as plain text with line numbers (CodeMirror comes with editing, P3).
  - Quotas: `FILES_QUOTA_GB` (one soft limit for everyone) and the server's free space; the per-person
    figure from OwnWing ID's People comes with P2.
  - Tests: 15 server tests; `web/scripts/e2e.mjs` (folder, picker and dropped uploads, Quick Look,
    rename, star, trash and Undo, multi-select move, ZIP, search, a second person who sees nothing) and
    `web/scripts/shots.mjs` (light and dark, 1440 and 390 px) against `apps/files/scripts/dev-server.sh`.
- 2026-11-30 · **My Drive is the whole `Users/<username>/` folder** (owner's request, after the data volume
  became Users and Backups only): the owner's `Files/Documents` and `Files/Archive` moved up a level
  and `Files/` went away. Hidden at the top: `.`, `#`, `@` names. a managed app folder read-only,
  `Photos/` Photos' (§ 5). An index from the `Files/` days re-points its root and keeps ids and stars of what
  is still there. 19 server tests.
- 2026-11-30 · **The iPhone module** (owner: "create the files mobile app now after it's stable on the
  web"): `FilesCore` (API, models, rules; 10 contract tests on Linux) and `FilesFeature` (the web's places
  as tabs, list and grid, crumbs, the viewer, uploads from Photos and Files, every action with Undo, the
  Home tile), registered as `ModuleID.files` (raw value `files`). Not yet on the phone: whole-folder uploads, folder ZIPs,
  multi-select, search's date and starred filters, a File Provider (P5).
- 2026-12-03 · **Phase 3, web and iPhone** (`packages/contracts/files/README.md` § Phase 3): versions (reflinks in
  `.files/versions/`; Replace keeps the file's id), comments, tags, the words inside PDFs, text and Office
  files in search (a per-person FTS5 index the scanner keeps), light Office previews read in Rust,
  text and Markdown edited in place (CodeMirror; a native editor on the phone), and the Vault (the
  "Private" folder: a fresh OwnWing ID check, 10 minutes, a lock not encryption). Server tests in
  `server/src/tests/p3.rs`.
- 2026-12-03 · **Phase 6 on the iPhone**: OwnWing in the Files app (`clients/ios/FileProvider`, a replicated File
  Provider on the session the app holds, shared through a keychain group; `FilesCore/Provider.swift` has the
  rules, change tracking from listings and the link, tested on Linux), scan documents to PDF (VisionKit),
  "Save to OwnWing" in the share sheet (`clients/ios/ShareExtension`), whole-folder uploads, and "Through <tool>"
  on versions; every Files "iOS later" row is done except AI (P4) and WebDAV (P5), which are not P6. One
  `FilesTransfer` sends files for the app, the provider and the share sheet. Needs App Groups and
  Keychain Sharing on the Apple team (a free Apple ID can't); written without a Mac in reach, so the
  extension targets were not compiled yet.
- 2026-12-03 · **Phase 4, AI, web and iPhone** (§ 6 "AI as built", `packages/contracts/files/README.md` § Phase 4): search by
  meaning blended with words, OCR of pictures and scanned PDFs into the words index, document types, the
  sensitive-file guard, duplicates and similar files, storage tips, organise suggestions, ask your files and
  summaries on a GPU (Qwen3-4B INT4), Settings › Search & AI; all on `photos-ml`, the MCP server's `search`,
  `find_similar`, `document_types` and `ask`. Server tests in `server/src/tests/p4.rs` with a deterministic
  stand-in for the models. Not yet: § 6 "Not yet".

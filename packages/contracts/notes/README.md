# Notes contract (Notes in code: `apps/notes/server/src/api.rs`)

What the Notes server answers, for the web (`apps/notes/web/src/api.ts`) and the iPhone module
(`clients/ios/Packages/OwnWingCore/Sources/NotesCore`, decoded by `Tests/CoreTests/NotesContractTests.swift`;
`tools/agent/parity.md` § Notes). The fixtures here are made-up notes in the server's own shapes (the
server's tests build the same answers: `apps/notes/server/src/tests.rs`).

## Rules

- Sign-in: OwnWing ID (`packages/contracts/auth`), `aud` = the app's client id (`NOTES_CLIENT_ID`, default
  `notes`), scopes `notes share shared`. The web signs in with OpenID Connect like Files
  (`GET /auth/login?next=[&prompt&max_age]`, `GET /auth/callback`), keeps the `notes_session`
  cookie; the phone trades Notes' OwnWing token at `POST /api/auth/phone {token}` → `{token, person}`
  and sends `Authorization: Bearer <token>`. OwnWing ID's events: `POST /auth/events {token}`.
- OwnWing ID's service calls about one person (`packages/contracts/workspace/README.md` § A service call),
  with `X-OwnWing-Service: <event token>` (no session, no `X-Notes`; anything else: 401):
  `GET /api/usage` → `{app:"notes", bytes, items}` (notes' documents, versions, attachments; fixture
  `usage.json`; a person never seen: zeros); `POST /api/export` → a ZIP of everything they own (each
  note as `.md` and `.json` blocks, folders as folders, the trash in `Trash/`, versions in
  `<note>.versions/`, `attachments/`; locked notes included, it is their own archive) or 204;
  `POST /api/erase` → `{app:"notes", erased:true}`: their library, sessions, what they own and every
  grant naming them are gone; notes others own and shared with them stay. The hub's quick note opens
  `<notes>/new`, a page that creates a note and opens it.
- Every request that changes something sends `X-Notes: 1` (and, from a browser, Notes' own Origin);
  without it: 403.
- Errors: a status and `{error}` in the person's language; a locked note answers 403
  `{error, stepUp: true}` until the session is unlocked (§ Locked notes). 401 = sign in again;
  403 = not allowed (a viewer writing, no `notes` scope); 404 = not here, or not shared with you.
- Ids are random strings (`n_…` notes, `f_…` folders, `a_…` attachments, `v_…` versions), unique
  across the install. Times are milliseconds since 1970.
- Add fields freely; renaming or removing one is breaking (`tools/agent/trees/contracts.md`).

## Shapes

**Folder** (`folders.json`): `{id, parent, name, count, createdAt, updatedAt, role, shared, owner?}`.
`parent` null = at the top. `role` ∈ `owner editor viewer`; `shared`: it has grants; `owner`
(`{sub, name}`) only on a folder someone else shared with you.

**Note summary** (`notes.json` items): `{id, folder, title, snippet, tags, pinned, locked, createdAt,
updatedAt, trashedAt?, thumb?, role, shared, owner?, words}`. A locked note's `snippet` is `""` and has
no `thumb` (`thumb`: an attachment id, the first image). `tags`: the `#words` in the text, lowercase.

**Note** (`note.json`): a summary plus `doc` (the whole Yjs document, base64 of a v1 update; its
XML fragment is `default`, ProseMirror/TipTap node names) and `blocks` (the same content as plain
blocks, below), `version` (base64 of the document's state vector).

**Block**: what the phone edits, what exports and imports read. One of:

```
{"type":"paragraph", "runs":[Run]}
{"type":"heading", "level":1|2|3, "runs":[Run]}
{"type":"bullet"|"ordered", "indent":0…, "runs":[Run]}      a list item (consecutive ones form a list)
{"type":"check", "checked":bool, "indent":0…, "runs":[Run]} a checklist item
{"type":"quote", "runs":[Run]}
{"type":"code", "language":"", "text":"…"}
{"type":"divider"}
{"type":"image", "attachment":"a_…", "name":"…"}
{"type":"file", "attachment":"a_…", "name":"…", "size":123, "mime":"…"}
{"type":"table", "rows":[["cell","cell"],["…","…"]]}         the first row is the header
Run: {"text":"…", "bold"?, "italic"?, "underline"?, "strike"?, "code"?: true, "color"?: "#RRGGBB", "link"?: "https://…"}
```

**Grant** (the suite's sharing shape): `{"grantee":{"kind":"person"|"family","sub":"…"},"role":"viewer"|"editor"}`.
`family` (sub `"family"`) is everyone in the household with Notes. A folder's grants reach every
note and folder inside it.

## Endpoints

```
GET    /api/me                                  me.json  {person, scopes, theme, locale, storage:{used, notes, attachments, versions}, trashDays}
GET    /api/folders                             folders.json  {folders:[Folder]}  (yours, then shared with you)
POST   /api/folders {name, parent?}             {folder}
PATCH  /api/folders/{id} {name?, parent?}       {folder}      (a folder can't move inside itself: 400)
DELETE /api/folders/{id}                        {ok}          its notes and folders go to the trash
GET    /api/notes?view&folder&tag               notes.json {notes:[summary]}
         view: all (default, not trashed) · pinned · recent (30 most recent) · trash · shared (with you) · locked
POST   /api/notes {folder?, blocks?, markdown?} {note}  a new note (empty, from blocks or from Markdown)
GET    /api/notes/{id}                          note.json
PATCH  /api/notes/{id} {folder?, pinned?, locked?}   {note: summary}   unlocking (locked:false) needs an unlocked session
PUT    /api/notes/{id}/blocks {base?, blocks}  note.json   the phone's edit: a three-way merge (§ Merging)
POST   /api/notes/{id}/update                   body: a Yjs v1 update (application/octet-stream) → {version}
POST   /api/notes/{id}/trash · /restore         {ok}
DELETE /api/notes/{id}                          {ok}   for good (from the trash)
DELETE /api/trash                               {deleted}
GET    /api/notes/{id}/versions                 versions.json {versions:[{id, createdAt, by:{sub,name}, title, words}]}
GET    /api/notes/{id}/versions/{v}             {version:{id, createdAt, by, title, words}, blocks}
POST   /api/notes/{id}/versions                 {version}   keep this moment now
POST   /api/notes/{id}/versions/{v}/restore     note.json   (the current text is kept as a version first)
GET    /api/notes/{id}/export?format=md|pdf     the note as a file
GET    /api/folders/{id}/export?format=md|pdf   md: a ZIP of Markdown files (folders inside as folders); pdf: one PDF
GET    /api/shares/{note|folder}/{id}           shares.json {grants:[Grant], people:[{sub, username, name}]}
PUT    /api/shares/{note|folder}/{id} {grants}  {grants}    owner only, needs `share` in their scopes
GET    /api/tags                                {tags:[{tag, count}]}
GET    /api/search?q&limit                      search.json {app:"notes", items:[{id, title, subtitle, kind:"note", url, date}]}
POST   /api/attachments?note={id}               body: the file; headers Content-Type, X-Filename (percent-encoded) → {attachment:{id, name, mime, size}}
GET    /api/attachments/{id}                    the file (with the note's access)
POST   /api/import?format=keep|enex|markdown[&folder]   body: a Keep Takeout ZIP or note .json, an .enex, a .md or a ZIP of Markdown folders → {imported, folders, notes:[ids]}
POST   /api/unlock                              {ok, until}  with X-OwnWing-Step-Up (the phone) or a fresh web sign-in
GET    /api/notes/{id}/live                     WebSocket (§ Live editing)
```

## Live editing (`/api/notes/{id}/live`)

One WebSocket per open note, JSON text frames; Yjs updates and awareness updates are base64.

```
server → {"type":"hello", "doc":b64, "you":"<conn>", "role":"owner|editor|viewer", "peers":[Peer]}
client → {"type":"update", "update":b64}                  a Yjs v1 update (a viewer's is refused)
server → {"type":"update", "update":b64, "from":"<conn>"} to everyone else in the note
server → {"type":"saved", "at":ms, "version":b64}         to the sender, once it is on disk
client → {"type":"awareness", "update":b64}               y-protocols awareness (cursors, names)
server → {"type":"awareness", "update":b64, "from":"<conn>"}
server → {"type":"peers", "peers":[Peer]}                 who is here, on every join and leave
server → {"type":"error", "error":"…"}
Peer: {"id":"<conn>", "sub", "name", "color":"#RRGGBB", "client"?: <Yjs clientID, once known>}
```

After `hello`, a client that edited offline sends its whole state as one update: Yjs merges it.
Clients that leave are dropped from awareness by `peers` (their `client` id).

## Merging the phone's edits (`PUT /api/notes/{id}/blocks`)

The phone has no Yjs: it keeps the blocks it last saw (`base`) and sends them with its own. The
server diffs `base` → `blocks` by top-level item (a paragraph, a heading, a whole list, a table…),
finds the `base` items in the current document, and applies only the phone's changes there as
Yjs operations: whatever others changed elsewhere stays, an item both changed takes the phone's
version. Without `base`, the blocks replace the content.

## Locked notes

Locking hides a note behind a fresh OwnWing ID check. It is **not encryption**: the server can read
its database. A locked note's content (`GET`, `blocks`, `update`, `live`, versions, export, its
attachments) answers 403 `{stepUp:true}` until the session is unlocked for 10 minutes: on the web by
signing in again at OwnWing ID (`/auth/login?prompt=login&max_age=0&next=…`, then `POST /api/unlock`);
on the phone by `POST /api/unlock` with `X-OwnWing-Step-Up: <step-up token for "notes">` (Face ID).

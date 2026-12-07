# Tree: Notes (`apps/notes`)

Notes: folders, rich text, live editing together, versions, sharing, locked notes, import and
export (`tools/agent/design/workspace.md` § 6). Rust axum server + React/Vite web, the iPhone's NotesCore
and NotesFeature. Contract `packages/contracts/notes/README.md`, rules `apps/notes/AGENTS.md`.

**See it.** Browser: `cd apps/notes/web && npm run build`, then `apps/notes/scripts/dev-server.sh`
(127.0.0.1:8098, a throwaway data folder; `NOTES_RESET=1` starts empty), sign in with the cookie
`node apps/notes/scripts/dev-signin.mjs http://127.0.0.1:8098` prints (`npm run dev` in `web/` proxies
to 8098). iPhone: `OWNWING_DEV_NOTES_URL` + `OWNWING_DEV_NOTES_TOKEN` (that cookie's value), routes
`notes/…` (`tools/scripts/agent/routes.sh`); `mac.sh sim` tunnels 8098; routes `notes/home|recent|all|first|typing|versions|share|folder|move|newfolder|locked-note|settings|search|trash|quick`.
Checks: `tools/scripts/agent/checks.sh notes` (`tools/scripts/agent/cargo.sh apps/notes/server test`, web lint and build).

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A new kind of block (a TipTap node) | web `apps/notes/web/src/Editor.tsx` (the extension), server `doc.rs` (`read_node`, `write_group`), `md.rs`, `pdf.rs`, `packages/contracts/notes/README.md` § Block and `note.json`; iPhone `NotesCore/Models.swift` `NotesBlock`, `NotesFeature/Editor/NoteEditor.swift`; `tests.rs` `blocks_round_trip_through_the_yjs_document` | node and attribute names are TipTap's: the server reads the Yjs XML tree the web writes. An unknown block reaches the phone as nothing |
| A new mark (formatting) | web `Editor.tsx`; `doc.rs` `Run`, `runs_of_nodes`, `attrs_of`; `md.rs`; Swift `NotesRun` | y-prosemirror keeps a mark as a text attribute named after it (`--hash` suffix for overlapping marks) |
| A new MCP tool (agents, through the gateway) | `server/src/mcp.rs` `specs()` (name, description, input and output schema, annotations) and its method in `Tools`, call the same `api.rs` functions as the web (`access`, `change_note_of`, `set_shares`…), `packages/contracts/mcp/notes.json` (`UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshot` in `apps/notes/server`, review the diff), `mcp_tests.rs`, the Notes row in `tools/agent/parity.md` | start every id tool with `open()`/`open_for_write()` (a locked note is `not_found`); write through `edit()` (the live room, the actor "Alice, through Claude Code"); a tool that only reads needs `read: true`, or a read token is refused |
| A new endpoint | `api.rs` `router()` and the handler (reads through `access()`, writes check `can_write`, locked notes `ensure_open`), `packages/contracts/notes/README.md` + a fixture, `web/src/api.ts`, `NotesCore/NotesAPI.swift`, `tests.rs` | writes need `X-Notes`; the iPhone decodes the fixture in `Tests/CoreTests/NotesContractTests.swift` |
| A change to how notes merge | `doc.rs` `apply_blocks` (the phone, restores), `live.rs` `Room::change` | every change goes through the room: never write `note.doc` directly |
| Sharing rules | `store.rs` `Directory` (`role_on`, `shared_with`), `api.rs` `access`, `put_shares` | a folder's grant reaches what is inside; only the owner shares; `family` is everyone with Notes |
| Locked notes | `api.rs` `ensure_open`, `unlock`; `session.rs` (`auth_time`, `unlocked_until`); web `NotePage.tsx`; iPhone the lock in `Editor/` | not encryption: say so |
| An import format | `import.rs` (a function returning `Imported`), `api.rs` `import_notes`, the web's import dialog | attachments are `#<n>` in the blocks until stored |
| A notification (a note or folder shared with someone) | `server/src/notify.rs` (`shared`, words `notes.notify.…`), called from `api.rs` `set_shares` for the grants that are new; the page's relay `/api/notifications*` in `notify.rs`; tests `server/src/tests/notices.rs` | background post (`App::notify`); a role change or a re-save tells nobody |
| A visible string | web `t("notes.<area>.<what>", "English")`; server `lang.rs` `t(...)`; iPhone `t("ios.notes.…")`; then `tools/scripts/i18n/i18n extract` | |
| The stack | `compose.yaml` (profile `notes`), `Caddyfile`, `ownwing` (`NOTES_DATA`, backup of `notes/` DBs and `notes-attachments.tar.gz`), OwnWing `env.rs` `APPS`, `users.rs` `CORE` | |

## Files

| Path | What |
|---|---|
| `server/src/doc.rs` | the Yjs document ↔ blocks, `apply_blocks` (three-way merge), digest (title, snippet, tags, words) |
| `server/src/live.rs` | rooms: one per open note, the WebSocket protocol, peers and colours |
| `server/src/store.rs` | a person's `Library` (schema, versions, FTS5 search, trash, usage) and the `Directory` (owners, grants) |
| `server/src/api.rs` | routes, `access`, locked notes, sharing, search, attachments, import/export, OIDC sign-in, events |
| `server/src/service.rs` | OwnWing's service calls about a person: `usage`, `export`, `erase` (`X-OwnWing-Service`, `ownwing_id.rs` `check_service`) |
| `server/src/mcp.rs`, `mcp_tests.rs` | Notes' own MCP server at `/mcp` (rmcp): tools, resources, prompts, subscriptions; the agent's exchanged token |
| `server/src/{md,pdf,import}.rs` | Markdown in and out, the plain PDF, Keep / Evernote / Markdown imports |
| `server/src/{ownwing_id,session,lang,page,names,config,i18n}.rs`, `server/locales/` | sign-in pieces copied from Files (`i18n.rs` is generated) |
| `server/src/tests.rs` | CRUD, merges, sharing, locks, search, import, export, phone sign-in |
| `web/src/{api,live,store,actions}.ts(x)` | typed client, the live socket provider, state, optimistic actions |
| `web/src/{Editor,Blocks,Dialogs,shell}.tsx`, `pages/` | the TipTap editor, read-only blocks (versions), share/import/version dialogs, the frame, pages |
| `scripts/` | `dev-server.sh`, `dev-signin.mjs` |

iPhone: `clients/ios/Packages/OwnWingCore/Sources/NotesCore` (models, `NotesAPI`, `NotesOutbox`, rules) and
`NotesFeature` (shell, lists, block editor, sheets).

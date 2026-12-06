# Notes (`apps/notes`)

Notes is OwnWing's notes app (`tools/agent/design/workspace.md` § 6): a Rust axum server (`server/`) and a
React/Vite web app (`web/`), signed in by OwnWing ID like Files. The map, common changes and how to
see it: `tools/agent/trees/notes.md`. The API: `packages/contracts/notes/README.md`.

Rules that hold here:

- **One note, one Yjs document.** The content is a Yjs document (yrs on the server, `yjs` +
  TipTap's Collaboration on the web), fragment `default`, TipTap's node and mark names. Everything
  that changes a note goes through its room (`live.rs` `Room::change`): live updates, the phone's
  blocks (`doc::apply_blocks`, a three-way merge by top-level item), version restores. Never write
  a note's `doc` column any other way, or live editors lose the change.
- **The phone has no Yjs.** It edits plain blocks and sends `{base, blocks}`; the server merges.
  A new node type on the web needs its block in `doc.rs` (read and write), `md.rs`, `pdf.rs`, the
  contract and the Swift `NotesBlock`, or the phone drops it to a paragraph.
- **One library per person**: `<data>/people/<sub>/notes.db` and `attachments/`; `<data>/notes.db`
  keeps sessions, owners and grants. Ids are random and global; `access()` in `api.rs` decides every
  read and write (owner, or a grant on the note or a folder above it).
- **Locked notes are a gate, not encryption.** Say so wherever the lock shows.
- Writes need `X-Notes: 1`; every string is `t("notes.…", "English")` (server: `lang.rs`).

# 0007 · Arca: OwnWing's own drive

Date: 2026-11-30 · Status: accepted (owner's decision, 2026-11-30) · Builds on: 0002, 0006

ADR 0006 reserved `<users>/<username>/Files/` for a native Files module. The owner asked
for a Google Drive and iCloud Drive alternative in the suite's design system, web first
and the iPhone module after, with full AI features as in Luma. Design, feature matrix and phases:
`tools/agent/design/drive.md`.

## Decisions

- **A new app, `apps/files`:** a Rust (axum, SQLite) server and a React and Vite web app, like
  Luma (ADR 0002). It lives at `files.example.com`, with app id `arca` in OwnWing
  ID and an iris-blue accent.
- **Plain files are the truth.** My Drive is the person's `<users>/<username>/Files/`,
  usable by any tool. *Amended 2026-11-30 (owner's request): My Drive is the whole
  `<users>/<username>/` folder, so Photos, an app's own folder, Documents and Archive all show; `.arca/`
  and other top-level `.`/`#`/`@` names are hidden, and an app's own folder is read-only.* The index on the SSD is a cache, rebuilt from the disk and kept in step by a
  watcher; outside renames are matched by inode.
  - Trash, versions and unfinished uploads sit beside it in `Users/<username>/.arca/`, so a
    per-person Btrfs qgroup counts them and moving to the trash is a rename.
- **One process, scoped spaces, not a process per person.** Each request works inside a `Space`:
  that person's own index database and a directory handle on their folder. Every open goes through
  `openat2(RESOLVE_BENEATH)`, so the kernel refuses escapes, and there is no shared files table to
  filter.
  - Sharing (grants to family, the family space, links) is a narrower `Space` with a role. This
    keeps ADR 0006's "isolation at the storage boundary" without proxying between processes.
- **OwnWing ID:**
  - scopes `files`, `share`, `links` and `shared`;
  - roles Own drive, Child drive (no links) and Shared only (guests);
  - multi-user from day one;
  - revoke events and a 24 h re-check;
  - a new names-only `/api/directory` for the share picker.
- **Other apps' folders are read-only in Arca.** Photos and other apps' documents are browsable;
  the apps' own processes stay the only writers. *Amended 2026-11-30: only an app that names its
  files itself is read-only (an extension's manifest `storage.managed` since 2026-12-03); Photos is fully usable (Luma follows outside changes), its folder keeping its name and place.* Hand-offs ("Send to <app>", "Add to
  Luma") go through those apps' inboxes.
- **AI on the server only,** through the existing `luma-ml` service and its GPU lock: OCR, captions,
  multilingual embeddings, and a small local language model for Ask Arca and summaries. No file or
  question leaves the server.
- **User content never runs as the app:** downloads go out as attachments, with a sandbox CSP on
  every file response, inline previews only for safe types, and CSRF blocked by a custom header
  plus an Origin check.
- **No end-to-end encryption.** As in ADR 0006, the server's root can read the disk, and search and AI
  need the server to read the files.

## Consequences

- OwnWing ID gains an app entry, its roles, a client and a directory endpoint, and its deploy
  adds `arca` to `HOME_ID_MULTIUSER_APPS` and `HOME_ID_EVENTS`.
- `luma-ml` gains document endpoints (bytes in, text, vectors and answers out) and becomes a
  shared Home service. A rename to `home-ml` is left for later.
- The iPhone module waits for the web to be verified. It reuses Luma's upload protocol and adds a
  File Provider extension.

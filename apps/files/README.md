# Files

OwnWing's drive (called **Files** in the code: this folder, the crate, the `FILES_*` variables, the
image and the container keep that name): a Google Drive / iCloud Drive alternative on your own
server, in the look of Photos, part of OwnWing, your agentic private cloud. Each person signs in with OwnWing and gets their own
drive: their whole folder `<users>/<username>/` (Documents, Archive, the Photos library, the
extensions' app folders), plain files that any other tool can use too.

- `server/`: Rust (axum, SQLite). `files serve`.
- `web/`: React + Vite.
- `Dockerfile`: the image the OwnWing stack builds (service `files`, `https://files.<domain>`;
  its variables are set in the repo root's `compose.yaml`, read in `server/src/config.rs`).
- App folders: a top-level folder another app keeps in each home keeps its name and place there.
  Photos' `Photos` is built in; the others come from `OWNWING_APP_FOLDERS`, read at start:
  comma-separated `<id>=<Folder>[:ro]` (e.g. `recipes=Recipes:ro,pomodoro=Pomodoro`; `./ownwing` writes it
  from the added extensions' manifests, `storage.perPerson`, `:ro` when `storage.managed`). Unset or
  empty: none; an entry that isn't one (a bad id or folder name, Photos', one listed twice) is left
  out with a warning in the log. Nothing else can take such a name at the top (any case), and the
  folder can't be renamed, moved or trashed; a `:ro` one is read-only inside (open, download, star,
  copy out; no upload, new folder, rename, move or trash).
- `scripts/`: the dev server, the dev sign-in, demo data; `env.sh` holds this machine's settings
  (`FILES_DEV_HOME`, default `~/.cache/ownwing/files-dev`).

What it does today: My Drive, folders, uploads of files and whole folders (resumable, drag and drop),
downloads and ZIPs, previews (pictures, HEIC, video, audio, PDF, text and code, light Office
documents), a text and Markdown editor, Recent, Starred, Trash with Undo and a 30-day auto-empty,
rename, move, copy, colours, emoji and tags on folders and files, comments, search by name with
filters and inside documents, list and grid, storage use, keyboard shortcuts, light and dark. Sharing
with people, the family and public links (`share.rs`, `links.rs`), versions with restore
(`versions.rs`), the Vault, an AI layer on your own hardware (`ai/`: search by meaning, ask, tidy),
Rewind from the filesystem's own snapshots (`snapshots.rs`), WebDAV with app passwords (`webdav.rs`, for Finder, Explorer and rclone),
and an MCP server for coding agents (`mcp/`, behind the gateway). The iPhone and Android apps are
native (`FilesCore`, the Android `files` module), and the Mac app keeps Files in Finder and the Windows app
and Explorer (`clients/desktop`). The design, with each phase's status: `../../tools/agent/design/drive.md`.

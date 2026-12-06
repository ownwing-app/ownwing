# Per-person storage and the launcher

Read when the extension keeps files per person, or its launcher tile is wrong.

- `storage.perPerson: "<Folder>"` in the manifest: write only `/users/<usr>/<Folder>/…`; validate
  `usr` with `^[a-z][a-z0-9-]{1,23}$` before building a path; create the folder on first write;
  write a temp file then rename. Shared app data lives in `/data`.
- That folder is an app folder in Files: kept at the top of each person's home, never taken,
  renamed, moved or trashed there. `storage.managed: true` when your database records the files in
  it by path: Files then shows it read-only (`OWNWING_APP_FOLDERS`, written by `./ownwing`;
  `tools/agent/design/extensions.md`).
- The launcher tile comes from the manifest (`launcher.icon`, `color`, `order`): OwnWing ID serves
  the icon at `/icons/ext/<id>.svg` and lists you in `GET https://<id host>/api/apps` for everyone
  with a role in your app. Nothing to call from your server. The icon's style: `ownwing-icons`.

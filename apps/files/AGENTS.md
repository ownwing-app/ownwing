# Files: agent notes

OwnWing's drive (ADR `../../tools/agent/decisions/0007-drive.md`, design and phases
`../../tools/agent/design/drive.md`). Part of the OwnWing monorepo: start at `../../tools/agent/INDEX.md`; the
map of this app is `../../tools/agent/trees/files.md` (its **Common changes** table says where each kind of change lives); the API is `../../packages/contracts/files/README.md`.

- **Names.** People see "Files" ("OwnWing Files" where it stands alone). The folder (`apps/files`) and
  the iPhone module (`FilesCore`, `FilesFeature`) use the new name since 2026-12-01; the code keeps
  Files for the crate and binary (`files`), `FILES_*` variables, the `files` container, the `files_session` cookie, the
  `X-Files` header. The client id and token audience come from `FILES_CLIENT_ID` (default `files`).
- **Each person's drive is their whole folder** `<users>/<username>/` (plain files; no `Files/`
  level); trash, unfinished uploads and earlier versions (`versions/`, P3) in its `.files/`, which is never listed
  (top-level `.`/`#`/`@` names belong to the server: a NAS's `#recycle`, `@eaDir`). The index on fast
  storage is a cache.
- **App folders** (`names::AppFolders`): Photos' `Photos/` (built in) and those `OWNWING_APP_FOLDERS`
  lists (`<id>=<Folder>[:ro]`, `README.md`) keep their name and place (`Space::not_app_root`,
  `top_name_ok`); a `:ro` one (its app's database names its files by path) is read-only in Files:
  every change goes through `Space::writable`. Files never names an extension: the list is data.
- **Isolation is a `Space`** (`server/src/space.rs`): the person's own index and an `openat2` handle
  on their folder with `RESOLVE_BENEATH`. Never reach a file any other way; never build a path from a
  request; never add a table shared by people. Sharing (P2: `share.rs`, `links.rs`) keeps grants and links in
  `files.db` and reaches a shared item only through `share::View`: the owner's space rooted at the item,
  every id checked to be in it, reads beneath a handle on it. A space's
  folders (`<username>`, `.files`, `trash`, `uploads`) are made with `mkdirat` and opened through the
  handle above with `RESOLVE_NO_SYMLINKS`, never by path: a symlinked `.files` is refused (2026-11-30 audit).
- **Thumbnails see every drive**, so their decoders stay few: no ImageMagick in libvips (removed, and
  its `policy.xml` denies everything; both Dockerfiles), libvips's untrusted loaders blocked for
  pictures, poppler only for files that start like a PDF, ffmpeg for video (and BMP).
- **No machine in the code.** Paths, addresses, ids and the time zone come from the environment
  (the stack's `compose.yaml` sets them, `server/src/config.rs` reads them); the scripts read them through `scripts/env.sh` (the
  environment, else the repo-root `local/env/files.env`, git-ignored). No default names a real
  machine, person or host.
- **Test only on throwaway folders, never people's real folders**: `scripts/dev-server.sh`
  (127.0.0.1:8099, `<FILES_DEV_HOME>/run`) with the DEV key (`scripts/dev-signin.mjs`),
  `scripts/seed-demo.mjs <folder of made-up files>`, then `web/scripts/e2e.mjs` and
  `web/scripts/shots.mjs <out>`.
- **Account matters are OwnWing's** (2026-11-30): no theme switch, no session list, no security
  page here. Light or dark comes from the OwnWing token (`theme`) and `prefs` events (`/auth/events`
  ignores any other `evt`, never treating it as a revoke); Sign out ends the app's session, then
  `GET /auth/logout` sends the browser to
  `<OWNWING_ID_URL>/oauth/logout?client_id=<client>&post_logout_redirect_uri=<FILES_PUBLIC_URL>&state=signedout`
  (back on the signed-out card; `?signedout` still shows it too). The account and All apps links
  are `GET /auth/account` and `GET /auth/apps`: the web app never names OwnWing's address.
- **Web sign-in is OpenID Connect** (code + PKCE; `api.rs` `login`/`callback`,
  `ownwing_id.rs` `Pending`/`redeem`): the state, nonce and PKCE verifier ride in the `ow_state` cookie,
  the code is redeemed server to server at `OWNWING_ID_TOKEN_URL` (default
  `http://id:3000/oauth/token`, plain HTTP on the shared network), the ID token is an OwnWing token
  checked with that nonce. The phone trades the app's OwnWing token (from OwnWing's token exchange)
  at `POST /api/auth/phone`. The avatar menu (Settings, Keyboard shortcuts, Your OwnWing account,
  Sign out; at the foot of the left column, bottom left) is the only way to them; the left column and
  the tab bar hold only New, places and storage.
- **MCP** (`server/src/mcp/`, design `../../tools/agent/design/mcp.md`): Files' own tools for coding agents, at `/mcp`
  (internal; the gateway calls it with the exchanged token: `OwnWingId::check_agent`, `act` and `access`, its
  `jti` not spent). Agents act as the person through the same `Space`, `ops`, `versions`, `share` and `links`
  functions; the Vault is never listed and answers "not found"; writes name "<person>, through <agent>". The tool
  list is snapshotted in `../../packages/contracts/mcp/files.json` (Common changes: "A new MCP tool").
- **WebDAV** (`server/src/webdav.rs`, protocol in `../../packages/crates/dav`): `/OwnWing/` (Finder names the drive after it) with Basic and an OwnWing app password for `files`
  (never a cookie; `OWNWING_ID_APP_PASSWORDS_URL`), through the person's `Space` like the web: the Vault, `.files/` and
  hidden top-level names are never reachable, `:ro` app folders refuse changes, a `PUT` over a file keeps a version, a
  `DELETE` goes to the trash. `packages/crates/dav` is a path dependency (`/crates` in the dev image and the Dockerfile).
- **Earlier days** (`server/src/snapshots.rs`): from `FILES_SNAPSHOTS` (read-only snapshots of the Users share); off when unset. Restores never delete.
- Checks: `scripts/dev.sh cargo test --release` (server, in the pinned `files-dev:1` image) and
  `cd web && npm run lint && npm run build`.
- An API change updates `../../packages/contracts/files/` and `../../tools/agent/parity.md` in the same commit (the
  iPhone module, `FilesCore` / `FilesFeature` in `clients/ios/Packages/OwnWingCore`, decodes the fixtures; see `tools/agent/trees/ios.md` § Files).
- Deploying (`./ownwing update` on an install) is a separate step with the owner.

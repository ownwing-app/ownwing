# Calendar and Reminders: agent notes

Two OwnWing apps on one server (`../../tools/agent/design/workspace.md` § 4). The map of this app is
`../../tools/agent/trees/calendar.md` (its **Common changes** table says where each kind of change lives);
the API is `../../packages/contracts/calendar/README.md`; CalDAV is `../../packages/crates/dav`.

- **Names.** People see "Calendar" and "Reminders". The folder, crate and container are `calendar`
  for both; the clients are `calendar` and `reminders`; the cookie `calendar_session`, the header
  `X-Calendar`, the variables `CALENDAR_*` (and `REMINDERS_PUBLIC_URL`).
- **The files are the truth.** Every event and reminder is a plain `.ics` file in
  `<users>/<owner>/Calendar/<calendar>/`; the family's are in `<users>/_family/Calendar/`. The
  indexes in `<data>/index/` are caches that follow the files (a file changed by something else is
  read again). Writing a file keeps every property it doesn't understand: the phones' own
  (`X-APPLE-*`) survive an edit on the web.
- **No link is followed** below `<users>/<owner>`: the store reaches folders and files by handles
  (`server/src/nofollow.rs`: `openat2(RESOLVE_NO_SYMLINKS)`, `O_NOFOLLOW`), so a link someone makes
  over SMB (a calendar or list folder, an `.ics`, the whole folder) is simply not there. New file access
  goes through it, never `std::fs` on a joined path.
- **One rule for who sees what**, in `server/src/store.rs` (`role`, `colls`): your own, the
  family's (members edit, guests view), and grants (a person or the family, viewer or editor; the
  owner sets them). The JSON API and CalDAV both go through it.
- **CalDAV** signs in with OwnWing ID's app passwords only (`packages/crates/dav` `AppPasswords`, cached a
  minute); the web and the phones' modules sign in with OpenID Connect like Files. No password of
  our own, ever.
- **MCP and OwnWing ID's service calls** (`server/src/mcp.rs`, `mcp_tools.rs`, `service.rs`): one `/mcp`
  serves both apps, the exchanged token's audience (`calendar` or `reminders`) picks the tools; every
  tool calls the same `api.rs` `*_op` the web does, and an agent's change is recorded as "Alice, through
  Claude Code" (`X-OWNWING-CHANGED-BY`). `/api/usage`, `/api/export`, `/api/erase` (event-token
  `X-OwnWing-Service`) never touch the family's collections or what others shared.
- **No machine in the code**: addresses and folders come from the environment (`server/src/config.rs`).
- **Test only on throwaway folders**: `scripts/dev-server.sh` and the server tests.
- Checks: `tools/scripts/agent/checks.sh calendar dav auth mcp` (the server's `cargo test` with `packages/crates/dav` and
  `packages/sdk/rust`, the web's lint and build).
- An API change updates `../../packages/contracts/calendar/` and `../../tools/agent/parity.md` (§ Calendar,
  § Reminders) in the same commit.

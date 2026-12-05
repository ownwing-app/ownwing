# Contacts: agent notes

One OwnWing app (`../../tools/agent/design/workspace.md` § 5). The map of this app is
`../../tools/agent/trees/contacts.md` (its **Common changes** table says where each kind of change lives);
the API is `../../packages/contracts/contacts/README.md`; CardDAV is `../../packages/crates/dav`.

- **Names.** People see "Contacts". The folder, crate and container are `contacts`; the client and
  cookie `contacts_session`, the header `X-Contacts`, the variables `CONTACTS_*`.
- **The files are the truth.** Every contact is a plain `.vcf` (vCard 3.0) in
  `<users>/<owner>/Contacts/<book>/`; the family's are in `<users>/_family/Contacts/`. The indexes in
  `<data>/index/` are caches that follow the files (a file changed by something else is read again).
  Writing a card keeps every line it doesn't understand: the phones' own (`X-ABUID`, `X-APPLE-*`,
  `X-ABLabel` groups) survive an edit on the web. What only OwnWing knows is an `X-OWNWING-*` line
  (`X-OWNWING-FAVORITE`, `X-OWNWING-PHOTOS-PERSON`); a group is a `CATEGORIES` label.
- **One rule for who sees what**, in `server/src/store.rs` (`role`, `colls`): your own books, the
  family's (members edit, guests view), and grants (a person or the family, viewer or editor; the owner
  sets them). The JSON API and CardDAV both go through it.
- **CardDAV** signs in with OwnWing ID's app passwords only (`packages/crates/dav` `AppPasswords`, cached a
  minute); the web and the phone's module sign in with OpenID Connect like Files. No password of our own.
- **Other apps, on the service network only.** `GET /internal/birthdays` (Calendar's Birthdays calendar)
  is refused when a forwarded address is on the request, and Caddy answers 404 for `/internal/`. Photos'
  people and faces come from Photos' gateway `/internal/<sub>/…` (a short allow-list, `server/src/photos.rs`):
  a contact stores a Photos person's id; no Photos running means the link is hidden, never an error.
- **MCP and OwnWing ID's service calls** (`server/src/mcp.rs`, `mcp_tools.rs`, `service.rs`): `/mcp` serves
  the exchanged token's tools (audience `contacts`); every tool calls the same `api.rs` `*_op` the web does,
  and an agent's change is recorded as "Alice, through Claude Code" (`X-OWNWING-CHANGED-BY`). `/api/usage`,
  `/api/export`, `/api/erase` (event-token `X-OwnWing-Service`) never touch the family's books or what
  others shared.
- **No machine in the code**: addresses and folders come from the environment (`server/src/config.rs`).
- **Test only on throwaway folders**: `scripts/dev-server.sh` and the server tests.
- Checks: `tools/scripts/agent/checks.sh contacts dav auth mcp` (the server's `cargo test` with `packages/crates/dav` and
  `packages/sdk/rust`, the web's lint and build).
- An API change updates `../../packages/contracts/contacts/` and `../../tools/agent/parity.md` (§ Contacts) in the same commit.

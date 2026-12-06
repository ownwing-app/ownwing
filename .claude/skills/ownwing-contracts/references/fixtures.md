# How each app's fixtures are made

Read when refreshing or adding a fixture. Never with real data.

| App | Fixtures | How |
|---|---|---|
| Files | `packages/contracts/files/` | real answers of `apps/files/scripts/dev-server.sh` on made-up files (`seed-demo.mjs`), signed in with `node apps/files/scripts/dev-signin.mjs`; save the JSON with `curl` |
| Photos | `packages/contracts/photos/` | hand-written to the handler's `json!`; the real catalogue is private, never committed |
| OwnWing ID | `packages/contracts/auth/` | `tools/scripts/agent/cargo.sh apps/auth/server test dump_fixtures -- --ignored --nocapture` prints `FIXTURE <file> <json>` lines; write each to `packages/contracts/auth/<file>` |
| An extension | `extensions/<id>/contract/` (Pomodoro: `extensions/pomodoro/contract/pomodoro.json`) | as its `contract/README.md` says: hand-written, or real answers of its dev server on sample data saved by a script of its own; Pomodoro's are hand-written and a shape test keeps them equal to a real answer |

- A hand-written fixture: edit only the fields you changed.
- Keep made-up people (Alice, `example.com`) and no install's hosts, paths or names.
- Update the contract README's field list if it has one.

# Tree: contracts and web ↔ iOS sync

`packages/contracts/<app>/` (an extension's: `extensions/<id>/contract/`) holds what each server answers; the
Swift tests (`clients/ios/Packages/OwnWingCore/Tests/CoreTests`, an extension's `extensions/<id>/ios/Tests`)
decode every file. A response change updates its fixture, the Swift model and `tools/agent/parity.md` in
the same commit. Skill: `ownwing-contracts`.

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| Add a field | the server (same service the web uses) → the fixture → the Swift model (optional) → the web's type → `parity.md` | adding is free; Swift decoders are lenient on purpose |
| Rename or remove a field | ship the iPhone change first, or keep the old field for a release | breaking: installed phones still decode the old shape |
| An endpoint the iPhone calls | the route, a fixture, `<M>Core/<M>API.swift` + model, a decode test | the same service layer as the web's route (an extension's guide says its own) |
| Refresh fixtures | per app, table below | never commit real data (names, places, paths, tokens) |
| A token or claim | `packages/contracts/auth/README.md`, `cargo run --bin vectors` (in `apps/auth/server`) → `vectors.json`; every verifier's tests | `tools/agent/trees/auth.md` |
| The adaptive UI's spec: a block, an action, a helper | `tools/agent/trees/ui.md` | `packages/contracts/ui/` is a spec, not a server's answers |
| Logic both sides run (Photos' grid layout, Files' `fixed` rule, the upload protocol; an extension's in its own `.agents/parity.md`) | name it in `parity.md`; change both ports together | a change to one side is mirrored on the other |

## Per app

| App | Source of truth | Fixtures come from | Swift decode tests |
|---|---|---|---|
| Photos | `apps/photos/server/src/api.rs` (`json!`) | the test server, then scrubbed by hand (`packages/contracts/photos/README.md` § Fixtures); binary timeline in that README | `PhotosContractTests.swift`, `PhotosTests.swift` |
| Files | `apps/files/server/src/api.rs` | real answers of the dev server (`dev-server.sh` + `seed-demo.mjs`), curled with the dev cookie | `FilesContractTests.swift` |
| OwnWing | `apps/auth/server/src/{api,oidc,flows}.rs` | `cargo test dump_fixtures -- --ignored --nocapture` prints them (`FIXTURE <file> <json>`) | `OwnWingIDOIDCTests.swift`, `OwnWingIDPeopleTests.swift` |
| Notifications (OwnWing's feed) | `apps/auth/server/src/notifications.rs` | `cargo test dump_fixtures_notifications -- --ignored --nocapture` → `packages/contracts/notifications/` | `NotificationsContractTests.swift`; Android `ContractTests` |
| An extension | its server's types | its `extensions/<id>/contract/` (hand-written or printed, as its `contract/README.md` says; Pomodoro: `extensions/pomodoro/contract/pomodoro.json`) | its package's `Tests/` |

Envelopes: the Rust apps a status and `{error}` in the person's language (an extension's own in its
`contract/README.md`). A source whose shape is unknown fails alone (`Source<T>.failure`), never the screen.

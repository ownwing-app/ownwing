---
name: ownwing-contracts
description: "Changes what an OwnWing server answers end to end: server through the shared service layer, JSON fixture in packages/contracts/<app>/, Swift model and decoder test, web types, parity row, and packages/contracts/auth/vectors.json for tokens. Use when adding, renaming or removing a field, adding an endpoint the iPhone calls, changing a response or error shape, refreshing fixtures, or when a Swift contract test fails to decode (OwnWing ID, Photos, Files, an extension)."
---

# OwnWing contracts: change a response shape

One server, two clients: the web app and the iPhone read the same answers. A shape change is **one
commit**: server, fixture, Swift model (and the web's types), decoder test, `tools/agent/parity.md`.

## Change a response

1. **Decide if it breaks.** A new field is safe (Swift decoders treat it as optional). Renaming or
   removing a field, or changing its type, breaks installed phones: ship the iOS change first, or
   keep the old field next to the new one for a release.
2. **Change the server through the service layer the web uses** (never a second path for the
   phone) and its own test:
   - Photos, Files: `apps/photos/server/src/api.rs`, `apps/files/server/src/api.rs`.
   - OwnWing ID: `apps/auth/server/src/api.rs`, `oidc.rs`, `flows.rs`.
   - An extension: its server through its own domain layer (Pomodoro: `extensions/pomodoro/src/app.ts`, its service `extensions/pomodoro/src/pomodoro.ts`);
     its own guide names it.
3. **The web's types** if it reads the field (Files `apps/files/web/src/api.ts`; an
   extension's own client types). If the web should show it, it does.
4. **Refresh the fixture** the way that app makes them, never from real data:
   [references/fixtures.md](references/fixtures.md). OwnWing ID's are generated:
   ```bash
   tools/scripts/agent/cargo.sh apps/auth/server test dump_fixtures -- --ignored --nocapture   # FIXTURE <file> <json> → packages/contracts/auth/<file>
   ```
5. **The Swift model**, new fields optional unless always present: core apps in
   `clients/ios/Packages/OwnWingCore/Sources/<App>Core/` (`FilesCore/Models.swift`, `PhotosCore/Models.swift`;
   OwnWing ID in `OwnWingCore/OwnWingID*.swift`); an
   extension's in `extensions/<id>/ios/Sources/`. Lenient: an unknown shape fails one part, never
   the whole screen (a per-part wrapper such as a `Source<T>` that holds a failure as a value).
6. **Decode it in a test**: core fixtures in `clients/ios/Packages/OwnWingCore/Tests/CoreTests/`
   (`Fixtures.data("<app>", "<file>")`: `FilesContractTests.swift`, `PhotosContractTests.swift`,
   `OwnWingIDOIDCTests.swift`, `OwnWingIDPeopleTests.swift`); an extension's in its
   package's `Tests/` (`extensions/<id>/ios/Tests/<Type>Tests/`). A new fixture file joins
   the test's list of every fixture; a new field gets an assertion on its value.
7. **`tools/agent/parity.md`** (an extension's: `extensions/<id>/.agents/parity.md`): ✅ on both sides, or a dated "⏳ iOS later (YYYY-MM-DD)" / "⏳ web later";
   a field feeding logic both sides compute is named "Shared logic" in the row.
8. Check, then commit with `ownwing-workflow`:
   ```bash
   tools/scripts/agent/checks.sh <app> swift          # the server and web, then every Swift decoder
   python3 tools/scripts/agent/docs-paths.py          # if a contract README or agent doc changed
   ```

## Change the token or sign-in shape

`packages/contracts/auth/vectors.json` is run by every verifier (OwnWing ID, Photos, Files,
the extensions that verify tokens themselves, the three SDKs). Never edit it by hand: change `apps/auth/server/src/bin/vectors.rs`
(or the claims in `apps/auth/server/src/token.rs`), then from the repo root:

```bash
tools/scripts/agent/cargo.sh apps/auth/server run -q --bin vectors > packages/contracts/auth/vectors.json
tools/scripts/agent/checks.sh auth photos files pomodoro sdk swift   # + each extension's own area
```

CI's `ownwing-id.yml` fails if the committed file differs. A new claim or rule lands in each
`ownwing_id.rs` / `ownwing-id.ts` and each SDK in the same change (`tools/agent/trees/auth.md`); the server side
is `ownwing-id`.

## Read when

- `tools/agent/trees/contracts.md`: per app, the source of truth, how fixtures are made, the rules.
- The app's contract README (`packages/contracts/auth/README.md`, `packages/contracts/photos/README.md`,
  `packages/contracts/files/README.md`, an extension's
  `extensions/<id>/contract/README.md` such as `extensions/pomodoro/contract/README.md`): its
  field list, to update with the shape.
- The app's tree (`tools/agent/trees/<app>.md`) only for where the handler lives.

## Don'ts

- Don't change a fixture without the server, or the server without the fixture.
- Don't capture fixtures from a live install: its answers hold real people, hosts and files.
- Don't rename a field the shipped phone reads without a release of overlap.
- Don't add a phone-only endpoint that bypasses the web's service functions.
- Core `packages/contracts/` never names an extension; an extension's shapes live in its own `contract/`.

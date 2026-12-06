# Tree: the desktop apps (`clients/desktop/`), Mac and Windows sync

One Rust engine, two native shells (`tools/agent/design/workspace.md` § 10). The engine signs in with
OwnWing ID (client id ownwing-desktop, a native public client: the system browser, code + PKCE), follows
Files' change stream, keeps a SQLite mirror and plans the sync; the Mac app is a SwiftUI menu-bar app
with a File Provider, the Windows app a tray icon on the Cloud Files API. User docs: `docs/mac.md`,
`docs/windows.md`.

**See it.** Engine: `tools/scripts/agent/cargo.sh desktop test --workspace` (the fake OwnWing ID and Files in
`clients/desktop/engine/src/fake.rs`, a real temp folder). Windows: `clients/desktop/scripts/windows.sh` cross-compiles
`OwnWing.exe` in Docker (MinGW); running it needs a Windows 10 1809+ PC. Mac: `clients/desktop/scripts/mac.sh`
builds the engine, generates the project and builds it unsigned on the Mac (`MAC_HOST` or
`local/scripts/mac-hosts`); running it needs a signed build (`docs/mac.md`). Against a dev stack:
sign in at its OwnWing ID (the app asks for the address).

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A Files call the engine needs | `clients/desktop/engine/src/files.rs`, the fake's route in `fake.rs`, a test in `tests.rs` | the fake speaks `packages/contracts/files/README.md`: keep it honest (status codes, `X-Files`, ETags) |
| A sync rule (what wins, conflicts, deletes) | `clients/desktop/engine/src/planner.rs` (the table at the top), `engine.rs` `execute`, `tests.rs` (`plan_*` and an end-to-end test) | paths compare without case (Files, the Mac and Windows all do); a placeholder's size is never an edit |
| A method for the Mac | `clients/desktop/engine/src/ffi.rs` `call` (and its table), `clients/desktop/mac/Shared/Engine.swift` callers | JSON in and out; a file's bytes go through paths, never JSON |
| A menu item or setting (Mac) | `clients/desktop/mac/App/OwnWingApp.swift` `AppModel` + `MenuView` | strings through `t("desktop.…", "English")` (`Shared/Words.swift`) |
| Finder behaviour (enumeration, versions, conflicts) | `clients/desktop/mac/FileProvider/FileProviderExtension.swift` | the working set's anchors are the engine's change numbers (`db.rs` `seq`); the app signals `.workingSet` after each change |
| A tray item or setting (Windows) | `clients/desktop/windows/src/tray.rs` `show_menu` | strings through `t()` in `clients/desktop/windows/src/words.rs` |
| Placeholders, hydration, pinning (Windows) | `clients/desktop/windows/src/cf.rs` (`CfSide`, `fetch_data`) | identities are Files ids; hydration chunks stay multiples of 4 KiB |
| The desktop client at OwnWing ID | `apps/auth/server/src/applications.rs` (`DESKTOP`, `desktop()`), `oidc.rs` `code_grant` (its device session), `oidc_test.rs` | `packages/contracts/auth/README.md` § The desktop apps |
| Signing, bundle ids, the App Store build | `clients/desktop/mac/Base.xcconfig`, `clients/desktop/mac/Config.example.xcconfig`, `clients/desktop/mac/project.yml` | an install's team id goes in the git-ignored `Config.xcconfig` |

Every change: `tools/scripts/agent/checks.sh desktop` (engine and Windows-side tests, the Windows cross-compile).

## Files

| Path | What |
|---|---|
| `clients/desktop/engine/src/auth.rs` | PKCE, the sign-in URL and callback check, `Account` (refresh under a lock, token exchange, revoke), `SecretStore` |
| `clients/desktop/engine/src/files.rs` | Files' API: session by exchange, listings with ETags, SSE, ranged downloads, chunked uploads with digests and resume |
| `clients/desktop/engine/src/db.rs` | SQLite: `remote` (the mirror, `seq` change numbers), `gone`, `folders` (ETags), `synced` (the base), `uploads`, `settings` |
| `clients/desktop/engine/src/planner.rs` | remote × synced × local → actions |
| `clients/desktop/engine/src/engine.rs` | refresh (full with ETags, or the folders the stream named), `sync_once`, `execute`, the File Provider's item calls |
| `clients/desktop/engine/src/mirror.rs` | a plain folder as the local side (the tests) |
| `clients/desktop/engine/src/app.rs`, `ffi.rs`, `clients/desktop/engine/include/ownwing_sync.h` | what both apps hold (`Client`), the C ABI |
| `clients/desktop/windows/src/` | `tray.rs`, `cf.rs`, `cred.rs` (Credential Manager), `signin.rs` (loopback), `words.rs` (catalogs embedded by `build.rs`, tested) |
| `clients/desktop/mac/` | `project.yml` (XcodeGen), `App/` (menu bar), `FileProvider/` (the extension), `Shared/` (engine wrapper, keychain, words; `Locales/` is bundled, `Tests/` tests the lookup), `clients/desktop/mac/scripts/build-engine.sh` |
| `clients/desktop/scripts/` | `windows.sh` (cross-compile in Docker), `mac.sh` (build on the Mac) |

## Not yet

- Windows: no Explorer navigation-pane entry yet (`StorageProviderSyncRootManager`), no installer or
  updater, local changes found by a 15 s scan (no `ReadDirectoryChangesW`), renames are delete + new.
- Mac: Sparkle for the GitHub build, notarization and the release pipeline (`tools/agent/design/workspace.md` § 12).
- Uploads send one chunk at a time (Files takes three at once).

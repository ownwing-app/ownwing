# Tree: the Windows app (`clients/desktop/`), Windows sync

One Rust engine and the Windows shell (`tools/agent/design/workspace.md` § 10). The engine signs in with
OwnWing (client id ownwing-desktop, a native public client: the system browser, code + PKCE, a loopback
redirect), follows Files' change stream, keeps a SQLite mirror and plans the sync; the Windows app is a
tray icon on the Cloud Files API. User docs: `docs/windows.md`.

The Mac has the full OwnWing app instead (decision 0018: the iPhone's code in a native macOS target,
`clients/ios`, `tools/agent/trees/ios.md` § The Mac); Finder's OwnWing is the iPhone's File Provider built
for macOS. The Rust engine is Windows' only.

**See it.** Engine: `tools/scripts/agent/cargo.sh desktop test --workspace` (the fake OwnWing and Files in
`clients/desktop/engine/src/fake.rs`, a real temp folder). Windows: `clients/desktop/scripts/windows.sh` cross-compiles
`OwnWing.exe` in Docker (MinGW); running it needs a Windows 10 1809+ PC. Against a dev stack: sign in at
its OwnWing (the app asks for the address).

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A Files call the engine needs | `clients/desktop/engine/src/files.rs`, the fake's route in `fake.rs`, a test in `tests.rs` | the fake speaks `packages/contracts/files/README.md`: keep it honest (status codes, `X-Files`, ETags) |
| A sync rule (what wins, conflicts, deletes) | `clients/desktop/engine/src/planner.rs` (the table at the top), `engine.rs` `execute`, `tests.rs` (`plan_*` and an end-to-end test) | paths compare without case (Files and Windows both do); a placeholder's size is never an edit |
| A tray item or setting (Windows) | `clients/desktop/windows/src/tray.rs` `show_menu` | strings through `t()` in `clients/desktop/windows/src/words.rs` |
| Placeholders, hydration, pinning (Windows) | `clients/desktop/windows/src/cf.rs` (`CfSide`, `fetch_data`) | identities are Files ids; hydration chunks stay multiples of 4 KiB |
| The desktop client at OwnWing | `apps/auth/server/src/applications.rs` (`DESKTOP`, `desktop()`), `oidc.rs` `code_grant` (its device session), `oidc_test.rs` | `packages/contracts/auth/README.md` § The Windows app |

Every change: `tools/scripts/agent/checks.sh desktop` (engine and Windows-side tests, the Windows cross-compile).

## Files

| Path | What |
|---|---|
| `clients/desktop/engine/src/auth.rs` | PKCE, the sign-in URL and callback check, `Account` (refresh under a lock, token exchange, revoke), `SecretStore` |
| `clients/desktop/engine/src/files.rs` | Files' API: session by exchange, listings with ETags, SSE, ranged downloads, chunked uploads with digests and resume |
| `clients/desktop/engine/src/db.rs` | SQLite: `remote` (the mirror), `folders` (ETags), `synced` (the base), `uploads`, `settings` |
| `clients/desktop/engine/src/planner.rs` | remote × synced × local → actions |
| `clients/desktop/engine/src/engine.rs` | refresh (full with ETags, or the folders the stream named), `sync_once`, `execute` |
| `clients/desktop/engine/src/mirror.rs` | a plain folder as the local side (the tests) |
| `clients/desktop/engine/src/app.rs` | what the app holds (`Client`) |
| `clients/desktop/windows/src/` | `tray.rs`, `cf.rs`, `cred.rs` (Credential Manager), `signin.rs` (loopback), `words.rs` (catalogs embedded by `build.rs`, tested) |
| `clients/desktop/scripts/windows.sh` | the cross-compile in Docker |

## Not yet

- Windows: no Explorer navigation-pane entry yet (`StorageProviderSyncRootManager`), no installer or
  updater, local changes found by a 15 s scan (no `ReadDirectoryChangesW`), renames are delete + new.
- A full Windows app (Home, every app, the extensions, Settings) like the Mac's: not started; what it
  would take is in decision 0018's follow-ups.
- Uploads send one chunk at a time (Files takes three at once).

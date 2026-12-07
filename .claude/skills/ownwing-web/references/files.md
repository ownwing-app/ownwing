# Files (`apps/files`, the drive)

Read when working on Files. The file map and rules are in `tools/agent/trees/files.md` and
`apps/files/AGENTS.md`; this is the layout and the dev loop.

- Rust `server/`: every file reached through a person's `Space` in `space.rs`, never a path built
  from a request; `api.rs` routes and the `X-Files` CSRF guard. React + Vite `web/src/` (typed
  client `apps/files/web/src/api.ts`).
- App folders: `Photos/` and each added extension's per-person folder (`OWNWING_APP_FOLDERS`, read-only
  when its manifest says `storage.managed`) keep their place at the top of a home (`apps/files/AGENTS.md`).
- Fixtures in `packages/contracts/files/` are real answers of the dev server on made-up files:
  `ownwing-contracts`.

## Dev loop (throwaway folders only)

```bash
cd apps/files
scripts/dev-server.sh                         # 127.0.0.1:8099
node scripts/dev-signin.mjs                   # a session with the DEV key
node scripts/seed-demo.mjs <folder of made-up files>
cd web && npm run dev                         # Vite proxies to :8099
node scripts/e2e.mjs; node scripts/shots.mjs <out>    # from web/
```

## Checks

`scripts/dev.sh cargo test --release` (in `apps/files`; tests in `server/src/tests.rs`),
`cd web && npm run lint && npm run build`; or `tools/scripts/agent/checks.sh files`.

# Photos (`apps/photos`)

Read when working on Photos. The file map and rules are in `tools/agent/trees/photos.md` and
`apps/photos/AGENTS.md`; this is the layout and the dev loop.

- Rust `server/` (handlers in `api.rs`, sign-in in `signin.rs` + `ownwing_id.rs`, the per-person
  `gateway.rs`), React 19 + Vite `web/src/` (`api.ts` typed client, `grid/`, `viewer/`, `pages/`),
  `ml/` (OpenVINO; GPU work stays serialised).
- Fixtures in `packages/contracts/photos/` are hand-written to the handler's `json!` (the real catalogue is
  private, never committed): `ownwing-contracts`.

## Dev loop

**Never test on a real library: every action changes real files.**

```bash
cd apps/photos
scripts/make-test-library.sh                  # reflinked scratch copy (once)
scripts/dev.sh cargo build --release && scripts/test-server.sh   # 127.0.0.1:8097
node scripts/dev-signin.mjs                   # a session cookie with the DEV key
cd web && npm run dev                         # Vite proxies /api, /t, /auth to :8097
python3 scripts/e2e-fileops.py                # file operations end to end
```

Phone backup: `apps/photos/scripts/backup-test-server.sh` (:8096) +
`apps/photos/scripts/e2e-backup.py`.

## Checks

`scripts/dev.sh cargo test --release` (in `apps/photos`), `cd web && npm run lint && npm run build`;
or `tools/scripts/agent/checks.sh photos`.

# Photos: agent notes

Part of the OwnWing monorepo: start at `../../tools/agent/INDEX.md`; the map of this app is
`../../tools/agent/trees/photos.md` (its **Common changes** table says where each kind of change lives). The product and design records are `PRODUCT.md` and `DESIGN.md`
(+ `.impeccable/`); architecture, operations and decisions are in `docs/`.

- **Names.** People see "Photos" ("OwnWing Photos" where it stands alone). The folder (`apps/photos`) and
  the iPhone module (`PhotosCore`, `PhotosFeature`) use the new name since 2026-12-01; the code keeps
  Photos for the crate, `PHOTOS_*` / `PHOTOS_*` variables, the `photos` / `photos-ml` containers, the
  `photos_session` cookie. The client id and token audience come from `PHOTOS_CLIENT_ID` (default
  `photos`).
- **Never test against a real library.** Every action changes people's real files. Develop and test
  against the reflinked test library (`scripts/make-test-library.sh`, `scripts/test-server.sh` on
  :8097) or throwaway copies, never a live library or a person's folder.
- **No machine in the code.** Paths, addresses, ids and the time zone come from the environment
  (the stack's `compose.yaml` sets them); the scripts read them through `scripts/env.sh` (the
  environment, else the repo-root `local/env/photos.env`, git-ignored). No default names a real
  machine, person or host.
- Rust builds run in the pinned dev image: `scripts/dev.sh cargo test --release`.
- An API change updates `../../packages/contracts/photos/` and the Swift client in
  `../../clients/ios/Packages/OwnWingCore/Sources/PhotosCore` in the same commit (`tools/agent/parity.md`).
- GPU work in `ml/` must stay serialised (concurrent compile + inference deadlocked the GPU plugin).
  The GPU is optional: the stack's `compose.gpu.yaml` adds it; without it everything runs on CPU.
- **People (ADR 0006).** Deployed, `photos` runs `photos gateway` (`server/src/gateway.rs`): one sign-in in
  front of one `photos serve` per person, each with its own library, catalogue, thumbnails, trash and
  sessions (isolation is the process and its paths). The owner's library is `/photos`; anyone else's
  `/users/<username>/Photos`. A library on its own (`photos serve`, test servers) lets only the owner
  in. Test the gateway against reflinked copies only.
- **Web sign-in is OpenID Connect** (code + PKCE; `server/src/signin.rs`,
  `ownwing_id.rs` `Pending`/`redeem`): the code is redeemed server to server at `OWNWING_ID_TOKEN_URL`
  (default `http://id:3000/oauth/token`), the ID token is an OwnWing token checked with the nonce
  from the `ow_state` cookie. The web app reaches OwnWing ID's account and sign-out through
  `GET /auth/account`, `GET /auth/apps` (its launcher) and `GET /auth/logout`, so it never names
  OwnWing ID's address. The phone
  posts the app's OwnWing token (from OwnWing ID's token exchange) to `POST /api/auth/phone`; test
  servers sign in through it (`scripts/dev-signin.mjs`). A coding agent's token (`act`) never signs
  in there: it is for `/mcp` alone.
- **A browser's write comes from Photos' own page** (`auth.rs` `cross_site`, run by the gateway, or by
  a library on its own): a POST, PATCH, PUT or DELETE that carries `Origin` or `Sec-Fetch-Site` needs
  Photos' own origin and `X-Photos: 1`, which `web/src/api.ts` (`SAME_APP`) sends; a new `fetch` that
  writes sends it too. The phone apps send neither header and pass. Every answer carries a CSP
  (`api.rs` `APP_CSP`: its own scripts only, so the theme is `web/public/theme.js`, never an inline
  script; no framing by another site); media keep their sandbox.

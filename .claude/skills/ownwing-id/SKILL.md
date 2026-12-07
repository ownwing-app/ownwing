---
name: ownwing-id
description: "Changes OwnWing's sign-in (apps/auth, the `id` service), the one sign-in for every OwnWing app and the phones: its OIDC provider (PKCE, refresh, token exchange, consent), sign-in flows, applications, people, roles, scopes, events, step-up, the outpost, the launcher, its web UI. Use when a task touches apps/auth or packages/contracts/auth/, a token claim, scope, role, SSO, OIDC or step-up rule, the audit log, or says sign-in, OwnWing account, passkeys, ownwing-id. An app's own side of sign-in: ownwing-web, ownwing-ios, ownwing-extension-signin."
---

# OwnWing's sign-in (apps/auth)

One small Rust binary (axum) with JSON files, no database, built on authentik's *architecture*:
flows of stages, policies, applications, sessions, an outpost, an admin. Every app trusts it through
the **OwnWing token** (Ed25519 JWS) it signs and they verify.

## Change it

1. Find the contract § your change touches in `packages/contracts/auth/README.md` (OwnWing token, OpenID
   Connect, Sign-in flows, The iPhone, Step-up, Events, Applications and groups, The launcher,
   Protected sites, Keys); read only that §. If a client can see the change, edit it in the same
   commit.
2. Find the file: `tools/agent/trees/auth.md`, or [references/server-map.md](references/server-map.md)
   (job → file in `apps/auth/server/src/`, and the web UI). A rule lives once (a policy, a scope
   limit, a freshness window) and both the web and the phone paths call it.
3. Write the test first where you can (`oidc_test.rs` / `flows_test.rs` drive a real server), then:
   ```bash
   tools/scripts/agent/cargo.sh apps/auth/server test --all-targets      # or: test <name filter>
   ```
4. **A response shape changed** (account, apps, people, flows, tokens, step-up): `ownwing-contracts`
   (its `dump_fixtures` command writes `packages/contracts/auth/`, then the Swift models
   `clients/ios/Packages/OwnWingCore/Sources/OwnWingCore/OwnWingID*.swift`).
5. **The token spec changed** (a claim, a verification step): `ownwing-contracts` § Change the
   token or sign-in shape (regenerate `packages/contracts/auth/vectors.json`, run every verifier).
6. **A scope or built-in role** for a core app: `CORE` in `users.rs`, the scope table in the
   contract, then the app's own check (`ownwing-web`). An extension's: its manifest's
   `auth.roles` / `auth.presets` (`ownwing-extension-signin`).
7. **The web UI** (`apps/auth/web/src/`): `cd apps/auth/web && npm run lint && npm run build`, or
   `tools/scripts/agent/checks.sh auth` (server tests too). Its look: `ownwing-design`.
8. **The phone sees it** (account, people, step-up, the launcher): `ownwing-ios`; a gap gets a dated
   row in `tools/agent/parity.md` § OwnWing.
9. Finish with `ownwing-workflow`. Deploying is separate (`ownwing-deploy` checks the JWKS key).

## Hard rules

- **The signing key never changes.** Every app pins its public half (`OWNWING_ID_PUBLIC_KEY`); a new
  key signs every browser and phone out. Never delete, regenerate, "repair" or rotate
  `secrets/signing_key` (in the stack `<data>/secrets/id/signing_key`). Tests use temp folders and
  fixed test keys, never a real `data/` or `secrets/`.
- **Wire names stay** (`packages/contracts/auth/README.md`, top): the "OwnWing token", `X-OwnWing-Step-Up`,
  `/api/auth/phone`, `ownwing-id`, `OWNWING_ID_*`, `ownwing://auth/callback`, `ownwing-stepup:v1`,
  `/.ownwing-auth/`, `X-OwnWingLab-*`, cookies.
- **A core app's client id is its name**: `photos`, `files` (`users::CORE`, `key`); an
  extension's is its manifest's `id`. Look a core app up with `users::core(id)`.
- **`data/applications.json` is the only source of applications.** Configuration seeds it once;
  extensions follow their manifests on every start; no env lists of clients.
- **Only one sign-in**, one code path per check for web and phone. A token-exchange token never
  counts as a fresh check (no `acr`).
- **Claims change → apps first**: deploy the apps that must accept a new claim before OwnWing
  issues it. `packages/contracts/auth/vectors.json` stays byte-identical unless the token spec changes.
- The outpost never guards OwnWing itself, nor the proxy's own admin page.

## Don'ts

- Don't edit `packages/contracts/auth/vectors.json` or the fixtures by hand; generate them.
- Don't return or log passcodes, TOTP secrets, refresh tokens or their hashes; passcodes are scrypt
  hashes in `users.json` and nothing else.
- Don't let identification reveal whether a username exists, or loosen lockout windows into
  something that can lock the owner out (`tools/agent/design/sso.md` § Policies).
- Don't accept a step-up older than its window (60 s for apps, 120 s for OwnWing's own admin
  changes) or from another session; an extension's Face ID gate may take `acr` "bio" only.
- Don't add a redirect URI pattern: redirect and sign-out addresses match exactly.
- Don't point a test or dev server at a live install's `data/id/`; a whole stack: a throwaway one
  (`ownwing-stack`, `tools/agent/trees/stack.md` § Testing).

## Read when

- [references/server-map.md](references/server-map.md): which file does what.
- `tools/agent/design/sso.md`: *why* (flows, policies, guarantees, what was not taken from authentik);
  `tools/agent/memory/ownwing-id.md`; people and partitions: `tools/agent/design/multi-user.md`.
- `apps/auth/README.md` (§ Configuration, § Protecting a site, § Operate): running and configuring it.

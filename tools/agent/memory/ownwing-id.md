---
name: ownwing-id
description: OwnWing ID at id.<domain> is the only sign-in for every app and the iPhone (an OIDC provider, authentik's architecture); its own host, no per-app passwords, nothing but SSO
metadata:
  type: project
---

Every OwnWing app signs in through OwnWing ID (`apps/auth`, `https://id.<domain>`, stack service `id`): Touch ID / Face ID passkeys bound to that host, or a username and passcode (plus a two-step code for those who turned one on). It is an OpenID Connect provider built on authentik's architecture (owner, 2026-11-30): web apps use code + PKCE and verify the ID token (an Ed25519 OwnWing token, always scoped); the iPhone runs the native flow, keeps a rotating refresh token and gets module tokens by exchange; the proxy's `auth_request` / `forward_auth` puts other sites on the server behind it. Since 2026-12-01 (owner: "rely only on SSO … no notion of the old sign-in") nothing else remains: no device tokens, no front-channel tokens, no `X-OwnWing-Confirmed`. Design: `tools/agent/design/sso.md`; spec: `packages/contracts/auth/README.md`.

**Why:** the owner asked for one login everywhere with Face ID, chose a separate host over reusing an existing app's, chose to remove each app's own password (no fallback), then asked for it to be authentik-like and the only sign-in left.
**How to apply:**
- Never reintroduce a per-app password or passkey sign-in; new apps become OwnWing ID clients (`tools/agent/trees/auth.md`).
- If OwnWing ID is down, nobody can sign in anywhere new: treat it as critical (it holds `secrets/signing_key`; back it up with the others).
- Labels follow the device: Touch ID on a Mac, Face ID on an iPhone (owner's request).
- An app's extra lock in front of its most powerful screens (a terminal, a remote screen) may stay, but it asks OwnWing ID (owner's decision, 2026-11-30), never keys or a passcode of the app's own. Web: re-confirmed at OwnWing ID (`prompt=login`) recently; phone: a step-up token (`acr` "bio" when only Face ID will do, ≤ 60 s old). An actions unlock is an OwnWing ID re-confirmation too.
- Never add a sign-in path beside the flows and the OIDC provider, and never a header that claims a fresh check: a fresh check is a step-up token. The applications live only in `data/applications.json` (OwnWing ID › Apps).
- The signing key must keep its public key across any deploy: back up `secrets/` and `data/` first, check JWKS `x` after.
Related: [[photos-app]], [[files]], [[multi-user]].

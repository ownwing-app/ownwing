# 0008 · OwnWing ID: an authentik-inspired single sign-on

Date: 2026-11-30 · Status: accepted (owner, 2026-12-01) · Amends: 0003, 0006, memory `home-id`

The owner asked: "let's rebuild our SSO to make it more secure and well made, let's make it get
inspired by authentik". Design and comparison: `tools/agent/design/sso.md`.

## Decisions

- **Take authentik's architecture, not its software.** OwnWing ID stays one Rust binary with JSON
  files (no Postgres, Redis or worker). Flows are code, not a database the UI edits: two flows and one
  owner don't need a flow designer.
- **Sign-in is a flow of stages** run by one executor (`flows.rs`): identification, passcode or
  passkey, a TOTP code after a passcode for people who turned it on, login. A check fixed once is
  fixed everywhere.
- **Applications are registered** (`data/applications.json`): exact redirect URIs, sign-out
  addresses, client type, token lifetimes, consent, readiness for more people, events address.
  A proxy application is a site OwnWing ID guards through Nginx Proxy Manager's `auth_request`
  (the outpost).
- **OwnWing ID is an OpenID Connect provider**: authorization code + PKCE (S256, required), discovery,
  refresh tokens that rotate with reuse detection, token exchange for the phone's modules. **The ID
  token is a Home token**, so every app verifies one kind of token.
- **It is the only sign-in.** Luma, Arca and the other apps sign in on the web with code +
  PKCE (public clients) and sign out through `/oauth/logout`; none has a password, passcode, passkey
  or TOTP of its own. The phone signs in with the native flow + PKCE, keeps a rotating refresh token
  and gets each module's Home token by token exchange. Sensitive actions need a fresh sign-in on the
  web (`prompt=login`, `auth_time`) and a step-up token on the phone (`X-Home-Step-Up`).
- **Policies:** a per-account lockout with backoff (1 → 15 minutes) kept across restarts, only on the
  passcode and code stages (a passkey still signs in); the global ceiling is high enough that nobody
  can use it to lock everyone out.
- **Sessions own their tokens**: signing a browser or phone out ends its refresh and access tokens.
  Home tokens carry `sid`; per-session `logout` events go only to apps that opt in.
- **Groups** give their members app roles, within what their kind allows.

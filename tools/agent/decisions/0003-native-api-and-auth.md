# 0003 · How the iPhone talks to each server

Date: 2026-11-29 · Status: accepted

The phone signs in once, to OwnWing ID (`packages/contracts/auth/README.md`, `apps/auth`): the native flow
with PKCE, then a rotating refresh token in the keychain. For each module it gets that module's
Home token by token exchange and trades it at the module's own endpoint for the module's
credential:

| Module | Trade | Credential | Why |
|---|---|---|---|
| Luma | `POST /api/auth/home` | `photos_session` cookie | the web's own session; when it ends the phone trades a new Home token silently |
| Arca | `POST /api/auth/home` | Arca session as `Authorization: Bearer`, re-checked with OwnWing ID daily | same server path as the web |
| An app that is an extension since | its own phone endpoint | a long-lived device token, or its web session cookie | whichever its web sign-in allows; an extension's guide names its own |

- `APIClient` sends cookies by hand (`httpShouldSetCookies = false`), one jar per module in the
  keychain, so servers never see each other's cookies. Renewed cookies are kept.
- Sensitive actions send an OwnWing ID step-up token in `X-Home-Step-Up` (`acr` "bio" for Face ID,
  or "passcode"; `auth_time` ≤ 60 s). Face ID is proven with the phone's OwnWing ID key in the
  Secure Enclave (Associated Domains can't be verified for a private domain).
- TLS: the servers use a private root CA (Caddy's local CA in the stack); the iPhone trusts it through the
  installed profile. The app does no certificate pinning or trust overrides.

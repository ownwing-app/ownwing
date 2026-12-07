---
name: ownwing-extension-signin
description: "Adds sign-in, roles and permissions to an OwnWing extension with OwnWing through the SDK (TypeScript @ownwing/sdk or Rust ownwing-sdk): login and callback, the app's session, manifest roles, revoke/prefs/logout events, step-up, the phone's /api/auth/phone exchange, per-person storage. Use when adding or fixing login, logout, a 401/403, a role check, an events endpoint, a Face ID or re-auth gate, or per-user data in an extension, or choosing between the SDKs."
---

# Sign-in and permissions in an extension

OwnWing is the only sign-in. An extension never keeps a password, passcode or token scheme: it
trades OwnWing's code for a short-lived **OwnWing token**, checks it with the SDK, and starts its
own session. `extensions/pomodoro/src/app.ts` has every piece below, working; its test
`extensions/pomodoro/test/app.test.ts` covers every refusal worth testing.

## Web sign-in

1. Config from the stack's env: `OWNWING_ID_ISSUER`, `OWNWING_ID_URL`, `OWNWING_ID_TOKEN_URL`
   (`http://id:3000/oauth/token`, on the stack's network), `OWNWING_ID_PUBLIC_KEY`. No key: every
   sign-in fails closed (500); check `signIn.ready`. SDK calls per language:
   [references/sdks.md](references/sdks.md).
2. `GET /auth/login?next=`: `begin(safeNext(next))`, set the state cookie (`STATE_COOKIE`'s name,
   path `/auth`, max-age 600, HttpOnly, Secure, SameSite=Lax); 302 to `url`.
3. `GET /auth/callback`: read *and clear* the state cookie, `finish(...)`; on `relogin` redirect
   there; check the role; start **your own** session (random id, cookie, at most 24 h: a silent
   `/auth/login` re-checks with OwnWing daily); 302 to `r.next` (already `safeNext`).
4. `POST /auth/logout`: end your session, then 303 to `logoutUrl()` (signs out of OwnWing too).
5. Everything else: no session → `/auth/login?next=<path>` for pages, 401 JSON for APIs. Refuse
   non-GET requests whose `Origin` isn't your own address.

The callback must match the manifest's `auth.redirect`, and the public URL its host (OwnWing
registers `https://<host>.<domain>` + `auth.redirect`, with the published port when not 443).

## Roles

The token's `scope` is the person's roles **in your app**, space-separated (`"view edit"`; the admin
page shows `<id>.view`). From the manifest: `auth.roles` (name → label), `presets` (named sets),
`adminOnly` (never for non-admins), `defaultRoles` per account kind (`admin member child guest`; a
guest gets nothing). Check at sign-in (no role → 403 page, no session) **and** on every action, from
the session's copy (`hasScope` / `has_scope`). A role change sends `revoke`; the next visit signs in
again silently with the new scope.

## Events (`POST /auth/events`, manifest `auth.events`)

JSON only (415 otherwise), `{token}`; verify with your client id as audience and the same
`ReplayCache`; then `revoke` → end every session of `sub`; `prefs` → set `theme` (and `locale`) on
their sessions; `logout` → end the session `sid` (only apps marked `sessionLogout` get it); anything
else → 200 and ignore. Bad token → 401. OwnWing retries for 24 h.

## Test

`testIssuer(issuer)` (from `@ownwing/sdk/testing`) makes a throwaway key (`publicKey` goes in
`OWNWING_ID_PUBLIC_KEY`) and `sign(claims)` tokens. Pass `fetch` to `SignIn` for a fake token endpoint
that checks the code, client id and PKCE verifier and answers
`{id_token: id.sign({aud, nonce, auth_time, …})}`; drive `/auth/login` → `/auth/callback` with the
`ow_state` cookie. `npm test`; SDK changes: `tools/scripts/agent/checks.sh sdk`.

## Read when

- [references/sdks.md](references/sdks.md): TypeScript vs Rust calls side by side, depending on the SDK.
- [references/step-up-and-phone.md](references/step-up-and-phone.md): a re-auth or Face ID gate,
  or the phone's `/api/auth/phone` exchange (only with a native module).
- [references/storage-and-launcher.md](references/storage-and-launcher.md): per-person files
  under `/users/<username>`, the launcher tile.
- Home search: the manifest's `search` and `GET /api/search` (the person's own session, only what they may see), built
  with `@ownwing/sdk/search` / `ownwing::search`: `docs/extensions.md` § Search.
- Notifications: the manifest's `notifications.kinds`, a post to OwnWing's `http://id:3000/internal/notifications`
  by address with no key, for a person's `sub` (keep it at sign-in), in their language (`notify(sub, (locale) => …)`),
  and the `/api/notifications` relay for its own place (the session's person only), built with
  `@ownwing/sdk/notify` / `ownwing::notify`: `docs/extensions.md` § Notifications.
- The contract: `packages/contracts/auth/README.md` §§ OwnWing token, A web app, Step-up, Events;
  `packages/sdk/README.md`; tutorial `docs/extensions.md` §§ 2–5, 8. A whole new extension:
  `ownwing-extension-new`.

## Don'ts

- Don't skip the issuer, nonce or replay checks, or reuse a token: each `jti` is single use.
- Don't take an event as a sign-in, or an unknown event as a revoke.
- Don't trust `next` without `safeNext`, or a username in a path without the pattern.
- Don't keep sessions longer than a day, or keep acting on roles after a `revoke`.

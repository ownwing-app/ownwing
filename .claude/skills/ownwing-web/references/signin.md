# A core web app's sign-in with OwnWing ID

Read when touching an app's login, callback, session, logout or events. The contract:
`packages/contracts/auth/README.md` § A web app. Changes to the token itself: `ownwing-id`.

- `/auth/login` keeps state, nonce and PKCE verifier in the `ow_state` cookie, then redirects to
  OwnWing ID's `/oauth/authorize`.
- `/auth/callback` redeems the code at `OWNWING_ID_TOKEN_URL` and verifies the ID token with the nonce
  and `OWNWING_ID_PUBLIC_KEY` (missing key = fail closed).
- The phone trades an OwnWing token at `/api/auth/phone`.
- `revoke` / `prefs` events arrive at `/auth/events`.
- The browser never calls OwnWing ID's address directly: Photos and Files go through their own
  `/auth/account` (OwnWing ID's `/account`), `/auth/apps` (its launcher, `/`) and `/auth/logout`.
- Where it lives: Photos `server/src/signin.rs` + `ownwing_id.rs`; Files `server/src/` (its tree).
- Never add an app-local password, passcode, passkey or token scheme.

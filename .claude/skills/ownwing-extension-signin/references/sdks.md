# The SDKs side by side

Read when writing sign-in code or choosing between TypeScript and Rust. What each SDK has:
`packages/sdk/README.md`.

| | TypeScript `@ownwing/sdk` (`packages/sdk/typescript/src`) | Rust `ownwing-sdk`, crate `ownwing` (`packages/sdk/rust/src`) |
|---|---|---|
| config from env | `configFromEnv(env, {clientId, publicUrl})` | `signin::Config::from_env(client_id, public_url)` |
| login | `new SignIn({...cfg, replay}).begin(next, {prompt?})` → `{url, cookie}` | `Pending::new(next)`, `sign_in.authorize_url(&p, &Fresh)`, `p.cookie_value()` |
| callback | `signIn.finish({code, state, iss, error}, cookie)` → `{ok, claims, next}` | `Pending::from_cookie`, `p.same_state`, `sign_in.finish(code, &p, now)` |
| logout | `signIn.logoutUrl()` | `sign_in.logout_url()` |
| any token | `verifyOwnWingToken(t, {publicKey, issuer, audience, nonce, replay})` | `token::verify_token(key, iss, aud, t, nonce, now, spent)` |
| events | `verifyOwnWingEvent` + `eventAction` | `token::verify_event` + `Event::action` |
| roles | `hasScope(claims, "edit")`, `scopesOf` | `claims.has_scope("edit")` |
| step-up | `isFreshStepUp(claims, now, bioOnly)` | `claims.is_fresh_step_up(now, bio_only)` |
| tests | `testIssuer()` from `@ownwing/sdk/testing` | sign with `ed25519_dalek::SigningKey` (`packages/sdk/rust/tests/signin.rs`) |

Depending on it: in this repo depend on the folder (`"file:../../packages/sdk/typescript"`; Rust
`path = "../../../packages/sdk/rust"` from a crate one level down) and give Docker the SDK as a build context
(Pomodoro's Dockerfile and `additional_contexts`). Outside it, the published package.

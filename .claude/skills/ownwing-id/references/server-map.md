# Where a change goes in OwnWing ID

Read when locating code in `apps/auth`. The full tree with its rules: `tools/agent/trees/auth.md`.

## Server (`apps/auth/server/src/`)

| Job | File |
|---|---|
| Routes, the account API, the launcher, `X-OwnWing-Step-Up` on admin calls | `api.rs` |
| `/oauth/*`, discovery, consent; refresh families, reuse detection | `oidc.rs`; `grants.rs` |
| Flows `authentication`, `native`, `stepup` and their stages; `step_up_ok` | `flows.rs` |
| Lockout, throttling; two-step codes | `policy.rs`; `totp.rs` |
| The token format (claims, signing, events) | `token.rs`; vectors in `bin/vectors.rs` |
| Applications: seeds, the phone (`ownwing-ios`), protected sites, the proxy snippet | `applications.rs`, configuration in `env.rs` |
| Extensions' manifests → application, roles (`auth.roles`), presets (`auth.presets`) | `extensions.rs`, schema `extensions/schema/ownwing-extension.schema.json` |
| Core apps' scopes, built-in roles, kind limits (`CORE`); people, groups; `LOCALES` | `users.rs` |
| The admin API (people, groups, roles, apps) | `admin.rs` |
| Events to the apps (outbox, retries); the audit log | `events.rs`; `audit.rs` |
| Protected sites | `outpost.rs` (+ the `Caddyfile` snippet `ownwing_protect`) |
| The server's words in the person's language (`t("id", "English", &[])`, the request's language; catalogs in `apps/auth/server/locales/`) | `lang.rs`; `i18n.rs` is a generated copy (ownwing-i18n) |
| Sessions, passkeys, signing key, first-run setup | `browsers.rs`, `devices.rs`, `passkeys.rs`, `keys.rs`, `setup.rs`, `session.rs` |
| End-to-end tests over HTTP | `flows_test.rs`, `oidc_test.rs` (unit tests sit in each module) |

## Web UI (React + Vite, `apps/auth/web/src/`)

`SignIn.tsx`, `Setup.tsx`, `Welcome.tsx`, `Denied.tsx`, `Consent.tsx`, `Account.tsx`, `People.tsx`,
`Applications.tsx`, `Activity.tsx`, the Settings shell `Settings.tsx` (sidebar and groups,
`router.ts`), `Server.tsx`, shared `ui.tsx`, `theme.ts`, `styles.css`; launcher marks `marks.tsx`
(style: `ownwing-icons`). The design: `ownwing-design`.

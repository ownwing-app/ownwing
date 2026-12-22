# Tree: OwnWing (`apps/auth`) and sign-in everywhere

One sign-in for every OwnWing app at `https://ownwing.<domain>`: an OpenID Connect provider built on
authentik's architecture (flows of stages, policies, applications, sessions, an outpost, an admin).
Wire names keep "Home": the OwnWing token, `X-OwnWing-Step-Up`, `OWNWING_ID_*`, the binary `ownwing-id`.
Design `tools/agent/design/sso.md`; spec + vectors `packages/contracts/auth/README.md`; people and partitions
`tools/agent/design/multi-user.md` (ADR 0006); skill `ownwing-id`. Memory: `ownwing-id`, `multi-user`.

**See it.** A throwaway stack (`tools/agent/trees/stack.md` § Testing it): `https://ownwing.ownwing.localhost:18443`,
the owner made from `./ownwing setup-link`. Web alone: `cd apps/auth/web && DEV_PROXY=<a running OwnWing> npm run dev`.
iPhone: routes `server`, `signin`, `signin-face`, `hub`, `hub/search-<text>`, `hub/people`, `stepup`,
`settings/<profile|security|passkeys|two-step|devices|app-passwords|agents|sync|people|person-<sub>|groups|activity|sso|appearance|language|server|app-<id>>`,
`settings/two-step/setup`, `settings/app-passwords/add`, `settings/groups/group-<id|first|new>`, `settings/sso/sso-<app|site|role>-<id>`
(`tools/scripts/agent/routes.sh`); Settings reads `packages/contracts/auth/{account,people,catalog,activity,groups,applications,totp,apps,app-passwords,agents}.json`
through `OWNWING_DEV_*` (`clients/ios/scripts/dev-sim.sh` passes them), `OWNWING_DEV_ADMIN=1` shows the admin groups.

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A scope or role for a core app | `server/src/users.rs` `CORE` (`scopes`, `roles`, `defaults` per kind, `child_never`, `guest`); the app's own check (its `ownwing_id.rs` / `ownwing-id-flow.ts`); `packages/contracts/auth/README.md` | an extension's roles come from its manifest (`server/src/extensions.rs`), never code |
| A token claim | `server/src/token.rs` `Claims`; minted in `api.rs` `mint` and `flows.rs`; spec in `packages/contracts/auth/README.md`; `cargo run --bin vectors` → `vectors.json`; every verifier: `apps/{photos,files}/server/src/ownwing_id.rs`, each extension's verifier (`tools/agent/extensions.md`), `packages/sdk/rust/src/token.rs`, `packages/sdk/typescript/src/token.ts`, `packages/sdk/swift/Sources/OwnWingSDK/OwnWingToken.swift` | deploy the apps before OwnWing; rerun every app's tests |
| A field in the account view | `api.rs` `account` (`/api/account`); `cargo test dump_fixtures -- --ignored --nocapture` → `packages/contracts/auth/account.json`; `web/src/api.ts`; `OwnWingCore/OwnWingIDAccount.swift`; `parity.md` | fixtures are printed, not hand-written |
| A place or Settings page (web + iPhone) | `web/src/places.ts` `placeGroups` (the sidebar, tab bar and More), `Settings.tsx` `route()`, its rows in `search.tsx` `rows()`, the page in `Account.tsx` / `People.tsx` / `Applications.tsx`; API in `api.rs` (`/api/account/*`) or `admin.rs` (`/api/admin/*`); iPhone `clients/ios/OwnWing/App/SettingsView.swift` `SettingsPage` (+ `dev`), `SettingsPages.swift` | Apple Settings structure: the `ownwing-design` skill |
| People, groups, roles admin | `server/src/{users,admin}.rs`; `web/src/People.tsx`, `Applications.tsx`; iPhone `clients/ios/OwnWing/App/{PeopleView,GroupsView,SingleSignOnView}.swift`; `packages/contracts/auth/{people,catalog,groups,applications,app-secret}.json` | usernames are never reused; the same groups, rows and words on both |
| Two-step codes | `server/src/{totp,api}.rs` (`/api/account/totp*`); web `Account.tsx` `TotpSheet`; iPhone `clients/ios/OwnWing/App/TwoStepView.swift`; `packages/contracts/auth/totp.json` | turning them off needs a fresh sign-in (the phone: a step-up) |
| A sign-in stage or policy | `server/src/{flows,policy,totp,passkeys}.rs`, `flows_test.rs`; `web/src/SignIn.tsx`; iPhone `OwnWingCore/OwnWingIDOIDC.swift` (native flow) | `packages/contracts/auth/flow.json` from `dump_fixtures` |
| An extension's MCP server in the registry and on the consent screen | manifest `mcp` (`server/src/extensions.rs` `validate`, `parse` → `Manifest.mcp`; `extensions/schema/ownwing-extension.schema.json`; `ownwing` `manifest_problems`), `env.rs` (`SeedApp.mcp` = `http://<service><path>`), `agents.rs` `mcp_apps` and `grantable`; test `agents_test.rs` | read from the loaded manifests, so removing an extension drops it at once; the SDK side is `packages/sdk/*` (`@ownwing/sdk/mcp`, `ownwing::agent`) |
| An event to the apps | `server/src/events.rs` (`revoke`, `prefs`, `logout`); each app's `/auth/events` handler (unknown `evt` ignored, never a revoke) | events are signed OwnWing tokens; apps verify them with the same key |
| Step-up rules | `server/src/flows.rs` (`stepup`), `OwnWingCore/OwnWingIDStepUp.swift`, `clients/ios/OwnWing/App/StepUpKey.swift`; the app's `fresh_step_up` / `isStepUp` | an extension's Face ID gate takes only `acr` "bio" |
| A core app or its address | `server/src/env.rs` `APPS`, `users.rs` `CORE` (its `key` is the client id), `applications.rs` (seed) | the registry (`data/applications.json`) is seeded on first start only |
| App passwords, the setup profile, the apps' internal check | `server/src/app_passwords.rs` (+ `app_passwords_test.rs`), routes merged in `api.rs`; web `web/src/AppPasswords.tsx`; iPhone `OwnWingCore/OwnWingIDAppPasswords.swift`, `clients/ios/OwnWing/App/AppPasswordsView.swift`; `packages/contracts/auth/app-passwords.json` | `/internal/app-passwords/verify` only with OwnWing's internal key (`AppState::internal_key`, `/run/service/id`; else 403), and never through Caddy (404); the letters are shown once |
| Coding agents (MCP): registration, the consent page, the agent's token, the gateway's exchange, registry and audit, connected agents | `server/src/agents.rs` (+ `agents_test.rs`), hooks in `oidc.rs` (`authorize`, `token`, `revoke`, `exchange_grant`), the `mcp` application in `applications.rs` (`gateway`); web `web/src/Agents.tsx` (`/agent`, `/security/agents`); iPhone `OwnWingCore/OwnWingIDAgents.swift`, `clients/ios/OwnWing/App/AgentsView.swift`; `packages/contracts/auth/agents.json` | agents live in `data/agents.json`, never the registry; the agent's token is a JWS but not an OwnWing token; `/internal/mcp/*` and `/mcp` refuse what came through the proxy (`session::from_outside`: the peer is `OWNWING_PROXY_HOST`, or it carries a forwarded address) |
| Home (the start page, the same screen as the phones' hub) | `web/src/Home.tsx` (greeting, search, Today, tiles), its styles in `styles.css` § Home; the spec `.claude/skills/ownwing-design/references/home.md`; screenshots `web/scripts/home-shots.mjs <dir>` (after `npm run build`; the fixtures, no server) | the phones draw the same screen (`clients/ios/OwnWing/App/HubView.swift`, Android `app/HubScreen.kt`): change all three together |
| Across the apps: search (every system's), Home's Today, storage and quota, removing a person for good | `server/src/workspace.rs` (`search_url`: who is asked; + `workspace_test.rs` with fake apps; `dump_fixtures_workspace` prints `search.json`, `hub.json`); web `web/src/workspace.tsx` (wired into `Home.tsx`, `search.tsx`, `Account.tsx`, `People.tsx`); each app's side `packages/contracts/workspace/README.md`; an extension's `search` in its manifest (`server/src/extensions.rs`); iPhone `OwnWingCore/Workspace.swift`, Android `core/Workspace.kt` | `/api/search`, `/api/hub` and `/api/hub/thumb` take the browser session or the phone's access token (`Asker::of`); asks apps as the person (a session traded at `/api/auth/phone`, 4 s per app) or as OwnWing (`X-OwnWing-Service`, at `eventsUrl` only); a 404 means "nothing here", never an error |
| Notifications: the feed, posting, an app's own place, Settings › Notifications | `server/src/notifications.rs` (store, `/api/notifications*`, `/internal/notifications*`, `own()` for OwnWing's own: `new_device`, `agent_connected`) + `notifications_test.rs` (`dump_fixtures_notifications` prints `packages/contracts/notifications/{list,settings}.json`); a manifest's `notifications.kinds` (`extensions.rs`, `NotifySeed`); the apps' helper `packages/crates/stack/src/notify.rs`; web, iPhone, Android and the screens: `packages/contracts/notifications/README.md`, `.claude/skills/ownwing-design/references/notifications.md` | an extension is known by its address (its manifest's `service` host resolved on the stack's network), never through the proxy; a core app by OwnWing's internal key; posts are in the person's language (`/internal/notifications/person`) |
| Health: what an extension reads of the phone's health data (a new kind, the block's rules) | `Health` and `HEALTH_KINDS` in `server/src/extensions.rs`, `launcher()` in `applications.rs` (`health` on `/api/apps`), `extensions/schema/ownwing-extension.schema.json`, `ownwing` (`ext_health`, the manifest check), `packages/contracts/health/README.md`; the phone's side: `tools/agent/trees/ios.md` | OwnWing only passes the block on: the data goes from the phone to the extension |
| A new MCP tool (or a change to one) in OwnWing's own MCP server | `server/src/mcp.rs` (`defs()` the tool and its schemas, `run()` its code through the web's function in `admin.rs`, never a second copy), `mcp_test.rs` (admin, `access` write and the secret check), `tools/scripts/agent/cargo.sh apps/auth/server test dump_mcp_contract -- --ignored` → `packages/contracts/mcp/id.json`; `packages/contracts/auth/README.md` § OwnWing's own MCP server; `tools/agent/parity.md` | admin tools need the `admin` scope, the agent's switch and an admin person now; a change needs `access` write and a fresh sign-in (else `step_up_required`: no step-up inside MCP); the audit names the agent via `admin::Via`; never return a hash, code or token |
| A new route that changes something, a cookie-free endpoint, the pages' Content-Security-Policy | `server/src/api.rs` `same_origin` / `from_here` (browsers: `Sec-Fetch-Site: same-origin` or OwnWing's `Origin`, JSON bodies), `cookieless` (OAuth endpoints, `/mcp`, `/internal/*`), `CSP`; `page.rs` `csp()` for the server's own pages; test `oidc_test.rs` `changes_come_only_from_ownwing_ids_own_pages` | test helpers send `Origin` like a browser; a raw request with the cookie and no `Origin` is refused |
| A visible string | web `t("id", "English")` (`web/src/i18n/`), server `lang.rs` `t(...)` for API errors and `page.rs`; `tools/scripts/i18n/i18n extract` | operator text (config errors, CLI, OAuth protocol errors) stays English |

## Files

| Where | What |
|---|---|
| `server/src/api.rs` | routes, the account API, the launcher (`/api/apps`), `mint` |
| `server/src/{flows,policy,totp}.rs` | flow executor (`authentication`, `native`, `stepup`) and stages; lockout; RFC 6238 |
| `server/src/{oidc,grants,applications,extensions}.rs` | `/oauth/*`, discovery, consent; refresh-token families; the applications registry; manifests |
| `server/src/outpost.rs` | protected sites (`auth_request` / `forward_auth`); `apps/auth/README.md` § Protecting a site |
| `server/src/{token,session,passkeys,devices,browsers,keys,setup}.rs` | Ed25519 OwnWing tokens, the cookie, WebAuthn, sessions, the signing key, the setup link |
| `server/src/{users,admin,audit,events,env}.rs` | people, kinds, roles, groups, scopes (`CORE`); admin API; audit; events; configuration |
| `server/src/{lang,i18n,page}.rs`, `server/locales/` | the server's words (`i18n.rs` a generated copy of `packages/sdk/rust/src/i18n.rs`) |
| `server/src/{flows_test,oidc_test}.rs` | HTTP tests; `dump_fixtures` (ignored) prints `packages/contracts/auth/*.json` |
| `web/src/` | `Home` (the start page); `SignIn`, `Setup`, `Welcome`, `Denied`, `Consent` (brand pages); the frame (`ownwing-design` app-shell): `shell.tsx` (top bar, sidebar and its peek, account menu, phone header, tab bar, More), `places.ts`, `search.tsx`, `look.ts` (sidebar open/closed), `motion.ts` (the indicator), `icons.tsx` (generated by `web/scripts/gen-icons.mjs`); `Settings.tsx` + `router.ts` (frame + routes; `/` is Home), `Account`, `People`, `Applications`, `Activity`, `Server`; `tools/i18n/` |
| `clients/ios/Packages/OwnWingCore/Sources/OwnWingCore/{OwnWingID,OwnWingIDAccount,OwnWingIDOIDC,OwnWingIDStepUp,PKCE}.swift`, `clients/ios/OwnWing/App/{AppModel,Lock,StepUpKey,FaceSignIn}.swift` | the phone: native flow + PKCE, rotating refresh token, module tokens by exchange, step-up; Face ID lock. `OwnWingIDLiveTests` runs against `OWNWING_ID_LIVE_URL` |
| an extension's `dev/` (if it has one) | a fake OwnWing for its dev stack |

Rules:
- Checks: `tools/scripts/agent/cargo.sh apps/auth/server test` (mounts the repo so `packages/contracts/` resolves);
  `cd apps/auth/web && npm run lint && npm run build`.
- Every verifier runs `packages/contracts/auth/vectors.json`; a spec change regenerates it (`cargo run --bin vectors`).
- Apps take `OWNWING_ID_PUBLIC_KEY`; a missing key fails closed.
- A fresh check: web `prompt=login` + `auth_time`; phone a step-up token (`X-OwnWing-Step-Up`, `acr`, `auth_time` ≤ 60 s).
- Native passkeys can't serve a private domain, so the phone signs in with the passcode once and
  Face ID after that (`FaceSignIn.swift`, `/api/account/verify`).
- No passcode in any file: scrypt hashes in `data/users.json`; the owner comes from a one-time setup
  link (`ownwing-id setup-link`, `ownwing-id recover`).

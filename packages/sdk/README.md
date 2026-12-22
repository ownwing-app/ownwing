# OwnWing SDK

Optional helpers for extensions (`tools/agent/design/extensions.md`). You can sign in with OwnWing
using any OpenID Connect library; these do exactly what OwnWing's own apps do, and they pass the
contract's test vectors (`packages/contracts/auth/vectors.json`).

| | Verify OwnWing tokens | Events | Web sign-in (PKCE, state, nonce, code exchange) | Step-up | Test helpers |
|---|---|---|---|---|---|
| [`typescript/`](typescript) `@ownwing/sdk` | `verifyOwnWingToken` | `verifyOwnWingEvent`, `eventAction` | `SignIn` (`begin`, `finish`, `logoutUrl`) | `isFreshStepUp` | `@ownwing/sdk/testing`: `testIssuer()` |
| [`rust/`](rust) `ownwing-sdk` (crate `ownwing`) | `token::verify_token` | `token::verify_event`, `Event::action` | `signin::SignIn` (`authorize_url`, `finish`, `logout_url`) | `Claims::is_fresh_step_up` | |
| [`swift/`](swift) `OwnWingSDK` | `OwnWingToken.verify`, `OwnWingToken.decode` | `OwnWingEvent.verify` | (the phone signs in through the OwnWing app) | `StepUp`, `OwnWingExchange` | |

What "verify" means, in every language (packages/contracts/auth/README.md § Verifying): alg `EdDSA` and a
strict Ed25519 signature; no `evt`; `iss`; `sub` is `owner` or `u_` + ten base32 characters;
`scope` present and well formed; `aud` is your client id; `iat - 60 ≤ now < exp` and
`exp - iat ≤ 300`; `auth_time ≤ iat`; `amr` present; the `jti` spent (single use); then the web's
`nonce` (and never `amr ["device"]`), or the phone's `amr ["device"]` with no nonce.

## MCP: an extension for coding agents

An extension's MCP server (manifest `mcp`; `tools/agent/design/mcp.md` § 5, `docs/extensions.md` § 11) sits behind
OwnWing's MCP gateway, which calls it with a token it trades OwnWing for. The helpers build on the
official MCP SDKs, which you install yourself:

| | Verify the gateway's token (audience, `act`, `access`) | Tools with OwnWing's naming and annotations | Subscriptions fed from your events | Test helpers |
|---|---|---|---|---|
| TypeScript `@ownwing/sdk/mcp` (on `@modelcontextprotocol/sdk`, `zod`) | `verifyAgentToken`, `bearerToken` | `ownwingTool`, `ToolError`, `resourceUri`, `reportAudit` | `Subscriptions`, `createMcpHandler` (sessions, 401, per-person) | `testAgentToken(issuer, …)` in `@ownwing/sdk/testing` |
| Rust `ownwing::agent`, and with feature `mcp` `ownwing::mcp` (on `rmcp` 3) | `agent::verify_agent_token`, `mcp::authenticate` | `mcp::tool_annotations`, `guard`, `ok`, `fail`, `agent_of` | `mcp::Subscriptions` | `packages/sdk/rust/tests/mcp.rs` |

The gateway's token is an OwnWing token for your app (`amr ["device"]`, two minutes) with `act` and
`access`; unlike a sign-in token it is shown many times, so these verifiers never spend its `jti`. A token without `act` or
`access` (a person's own) is refused. Swift has no MCP helpers: MCP servers are server-side.

## Search: the Home search

An extension that sets the manifest's `search` answers OwnWing's `GET <path>?q=&limit=` as the person
(`packages/contracts/workspace/README.md` § Search, `docs/extensions.md` § Search). Both SDKs have the same pieces, with the
same clamping and ranking order:

| | TypeScript `@ownwing/sdk/search` | Rust `ownwing::search` |
|---|---|---|
| Types | `SearchHit`, `SearchAnswer` | `SearchHit`, `SearchAnswer` (serde) |
| The request | `searchQuery(url \| URL \| URLSearchParams)` → `{q, limit}` (q trimmed, 200 characters; limit 1..50, default 20) | `SearchQuery::from_query("q=…&limit=…")`, `SearchQuery::new` |
| The answer | `searchAnswer(app, hits, limit)`: drops malformed hits, cuts to the limit | `answer(app, hits, limit)` |
| Ranking | `rank(items, q, fields)`: title starts with it, a title word starts with it, title contains it, another field contains it; accents and case ignored; stable | `rank(items, q, \|item\| vec![title, …])` |

## Notifications: OwnWing's feed

An extension that sets the manifest's `notifications.kinds` posts into OwnWing's feed from its server, to
`http://id:3000/internal/notifications` with no key (OwnWing knows it by its address), and relays its own
Notifications place (`packages/contracts/notifications/README.md`, `docs/extensions.md` § Notifications). Both SDKs
have the same pieces:

| | TypeScript `@ownwing/sdk/notify` | Rust `ownwing::notify` (feature `notify`; blocking, ureq) |
|---|---|---|
| The client | `notifier({ownwing?, fetch?})` (`OWNWING_ID_INTERNAL_URL`, else `http://id:3000`) | `Notifier::from_env()`, `Notifier::new(url)` |
| The person | `person(sub)` → `{locale, on}` or null (kept five minutes) | `person(sub)` → `Option<Person>` |
| Post | `post(sub, {kind, title, body?, url?, actions?, key?})` → kept (`NotifyError` on a refusal) | `post(sub, &Notification::new(kind, title).body(…).url(…).key(…))` → `Result<bool, NotifyError>` |
| Post in their language | `notify(sub, (locale) => n)`: skipped when they turned the app off; never throws (logs) | `notify(sub, \|locale\| n)`: the same |
| Its own place | `notificationsRoutes(n)` → `(req, sub) => Response \| null`: `GET /api/notifications`, `POST …/read`, `…/clear`, for that person only | `relay(sub, Relay::List(ListQuery::from_query(q)) \| Relay::Read(ids) \| Relay::Clear(ids))` → `(status, JSON)`; `Relay::ids(&body)` |

The web renderer's frame draws the Notifications place when the manifest has `notifications`
(`webRenderer({…, notifications: true})`, `packages/sdk/react/src/ui/notifications.tsx`).

## Adaptive UI: screens as data

An extension describes its screens as JSON documents and OwnWing's web, iPhone and Android apps draw them natively
(`packages/contracts/ui/README.md`, `docs/extensions.md` § 9, the `ownwing-extension-screens` skill). The SDKs build and check them:

| | TypeScript `@ownwing/sdk/ui` (browser-safe, no dependencies) | Rust `ownwing::ui` (feature `ui`) |
|---|---|---|
| Build | a typed builder per block (`vstack`, `list`, `row`, `form`, `field`, `chart`, `when`, `switchOn`…), per action (`act.http`, `act.navigate`, `act.set`, `act.confirm`…), `screen({...})`, `expr("…")` (parses at once) | `ScreenDocument`, `Block` and a builder per block and action (`vstack`, `row`, `Action::http`…), `expr()` |
| Check | `validate(doc)` (= `validateDocument`: the JSON Schema, every expression, ids, accessibility, limits; `{ok, errors, warnings}` with a JSON Pointer path and a message, near misses say "did you mean …"), `formatProblems`, `assertValid` | `validate_document(&Value)`: the same |
| Answer | `serve(doc)`: a `Response` with `application/vnd.ownwing.ui+json`, the document validated first (an invalid one throws `ScreenInvalid` with every problem) | `MEDIA_TYPE`, `ScreenDocument::to_json` |
| Compute | `evaluate(src, scope, env)`, `parse` (passes every case of `packages/contracts/ui/vectors.json`) | `parse_expression` (syntax and arity only: the Rust side never computes) |
| Web | `@ownwing/sdk/ui/host` (Node): `webRenderer({dir, entry, app, notifications?})` (`app.languages`: the manifest's; without it the screens are in English, with a notice for someone who chose another language), `.handle(req, {person, locale, theme})` serves OwnWing's prebuilt web renderer (`packages/sdk/react`'s build) at the extension's root, so it has no web code; `.csp` is its Content-Security-Policy (its own scripts and connections, plus `mapStyle`'s origin and `connect`), to give the extension's other answers too | |

The block and action property types of the TypeScript builders are generated from the schema's own tables
(`python3 packages/contracts/ui/schema.py` writes `schema.json` and `src/ui/blocks.generated.ts`), so they can't drift. A coding
agent that can't run code validates a document with the gateway's MCP tool `ownwing_validate_screen` (`docs/mcp.md`).

## Languages

Every SDK reads the person's language: the OIDC `locale` claim (a BCP 47 tag, absent = automatic)
and the `locale` of a `prefs` event (`""` = automatic). Speaking it is the translation runtime,
the same flat JSON catalogs and ICU messages everywhere (the ownwing-i18n skill, `tools/i18n/`):

- TypeScript `@ownwing/sdk/i18n` (no dependencies, browser-safe): `negotiate(claim, parseAcceptLanguage(h))`,
  `translator(code, catalog).t("id", "English", vars)`, `LOCALES`, Intl helpers. Apps that can't
  import the SDK get a verbatim copy from `tools/scripts/i18n/i18n build`.
- Rust `ownwing::i18n`: `Messages::load(dir)`, its `negotiate(claim, &asked)` (among the languages it loaded), `accept_language`, `translator(code).t(...)`.
- Swift: Foundation and String Catalogs (`.xcstrings`); `OwnWingToken.Claims.locale`, `OwnWingEvent.prefs(sub:theme:locale:)`.

## Where it came from

Extracted from the apps, which already did all of this:

- TypeScript: the sign-in of the first Next.js app on OwnWing (its token check and its code flow).
- Rust: Photos' `apps/photos/server/src/ownwing_id.rs` and `signin.rs`, with the checks Photos left
  out (`auth_time`, `amr`, `jti` length) added.
- Swift: the token rules, plus the step-up rules of `clients/ios/Packages/OwnWingCore/Sources/OwnWingCore/OwnWingStepUp.swift`
  and `OwnWingIDStepUp.swift`. The iPhone module protocol is **not** here: it is `OwnWingModule` in
  [`clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/OwnWingModule.swift`](../../clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/OwnWingModule.swift),
  and getting a step-up token on the phone is `OwnWingStepUp.token(for:reason:bioOnly:)` in OwnWingCore.

The apps don't use the SDK yet (a follow-up: same code, one copy).

## Checks

```sh
cd packages/sdk/typescript && npm ci && npm test
tools/scripts/agent/cargo.sh packages/sdk/rust test --all-features
tools/scripts/agent/swift.sh --package packages/sdk/swift test      # swift:6.2-noble; swift-crypto on Linux, CryptoKit on Apple
tools/scripts/agent/checks.sh sdk                          # all three
```

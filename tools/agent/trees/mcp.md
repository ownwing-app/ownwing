# Tree: the MCP gateway (`apps/mcp`)

One MCP server for coding agents at `mcp.<domain>`, in front of every app's own `/mcp`. Rust, axum,
the official SDK `rmcp` (3.x; streamable HTTP server for the agent, client for each app). Holds no
data. Design `tools/agent/design/mcp.md` (§ 1, 2, 4, 6, 8); user docs `docs/mcp.md`; the guide
`apps/mcp/AGENTS.md`. The local stdio bridge is `clients/installer/bin/mcp-bridge.mjs` (`npx ownwing mcp`).

**See it.** `tools/scripts/agent/checks.sh mcp` runs the gateway against fake apps (real `rmcp` servers) and a
fake OwnWing, in process; `cd clients/installer && node --test` the bridge. By hand: run the server with
`OWNWING_ID_PUBLIC_KEY`, `OWNWING_MCP_PUBLIC_URL` and a registry (`apps/mcp/AGENTS.md` § The contract with
OwnWing), then the MCP Inspector against `/mcp` with a token from OwnWing.

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A limit or a new setting | `server/src/config.rs` (`Config::from_env`), `limits.rs`, `.env.example`, `docs/configuration.md` (§ MCP gateway), `compose.yaml` `mcp` environment, `docs/mcp.md` | `tools/scripts/agent/config-docs.py` fails without the doc row |
| What the agent's token must carry | `server/src/auth.rs` `verify` (`aud` = the public URL, `scope` has `mcp`, `client_id`/`act` name the agent), its tests in `server/src/tests.rs` | the 401 challenge points at `/.well-known/oauth-protected-resource`; a token for another resource is 401, one without `mcp` is 403 |
| How the apps are found, tokens exchanged, introspected, calls audited | `server/src/id.rs` (`Id` trait, `HttpId`), `core.rs` (`granted`, `app_token`, `conn`) | the fake OwnWing in `tests.rs` is the contract in code; change both with OwnWing's side (`apps/auth`) |
| Routing, namespacing, an error code | `server/src/gateway.rs` (`split`, `routed_call`, `fail_result`, the handler methods) | tools and prompts are `<app>_<name>` (longest granted app id that prefixes), resources `ownwing://<app>/…`; errors are tool errors with `structuredContent.error.code` |
| A gateway tool (`ownwing_*`) | `server/src/tools.rs` (`defs`, `run`), its test in `tests.rs`, then `UPDATE_MCP_SNAPSHOT=1 tools/scripts/agent/cargo.sh apps/mcp/server test the_gateway_tool_list` (rewrites `packages/contracts/mcp/gateway.json`; the test fails on a stale file) | built only from the apps' tools, never their data; the tool names and arguments it calls are the apps' contract (`apps/mcp/AGENTS.md`). `ownwing_validate_screen` calls no app: it runs `ownwing::ui::validate_document` (`packages/sdk/rust`, feature `ui`; the image gets the SDK as the `sdk` build context in `compose.yaml`) |
| An app going down / coming back | `core.rs` `mark_down`, `conn`, `list_changed` | the agent's sessions get `list_changed`; the log line says which app and why |
| Caddy, the profile, the image | `Caddyfile` (`mcp` site; `handle /mcp*` in snippet `site` refuses it on every other host), `compose.yaml` `mcp`, `apps/mcp/Dockerfile`, `ownwing` (`load`, `init`, `print_urls`) | no data folder: nothing to back up |
| The stdio bridge | `clients/installer/bin/mcp-bridge.mjs`, `clients/installer/test/mcp-bridge.test.mjs`, `clients/installer/bin/ownwing.mjs` (`mcp`) | every session on a machine is its own bridge on one saved sign-in: a refresh happens only inside `TokenStore.locked` (a refresh token used twice ends the sign-in); stdout is the MCP channel: messages for a person go to stderr; no dependencies |

## Files

| Path | What |
|---|---|
| `apps/mcp/server/src/main.rs` | the router: `/.well-known/oauth-protected-resource`, `/healthz`, `/mcp` (rmcp's `StreamableHttpService` behind `auth::guard`) |
| `auth.rs` | token verification, the `Agent`, the challenge |
| `core.rs` | registry cache, per-app tokens, sessions with the apps (`Conn`, `Relay`), subscriptions, audit |
| `gateway.rs` | the MCP server the agent sees (`ServerHandler`) |
| `tools.rs` | `ownwing_search`, `ownwing_today`, `ownwing_whoami`, `ownwing_validate_screen` (no app: the SDK's `ownwing::ui` validator) |
| `id.rs`, `limits.rs`, `config.rs` | OwnWing's client; text cut, rate limit; environment |
| `tests.rs` | fake apps, fake OwnWing, the scenarios |

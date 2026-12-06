# MCP gateway: agent notes

OwnWing's single MCP server (`tools/agent/design/mcp.md`; map `../../tools/agent/trees/mcp.md`, whose **Common
changes** table says where each kind of change lives; user docs `../../docs/mcp.md`). Part of the
monorepo: start at `../../AGENTS.md`.

## Common changes

See `../../tools/agent/trees/mcp.md` § Common changes (a change to routing, limits, auth, a gateway tool, the stack
files or the bridge, with its files in order).

## See it

`tools/scripts/agent/checks.sh mcp` (or `tools/scripts/agent/cargo.sh apps/mcp/server test`): in-process fake apps and a
fake OwnWing ID. The bridge: `cd clients/installer && node --test`.

## Rules

- **No data, no secrets.** The gateway stores nothing; it holds OwnWing ID's public key and the
  agents' tokens in memory only. Never log a token.
- **Apps are never named in code**, apart from the four ids the gateway tools look for
  (`calendar`, `reminders`, `files`, `notes`, only to call a tool when the app has it). The apps come
  from OwnWing ID's registry.
- **Errors an agent reads** are tool errors (`isError`) with a stable code in
  `structuredContent.error.code`: `rate_limited`, `too_large`, `not_found`, `app_unavailable`, `timeout`,
  `app_error`, `invalid_arguments`. A protocol error is for what cannot be routed at all.
- **The SDK moves fast** (`rmcp` 3.x): read its source in the cargo registry (`~/.cache/ownwing-agent/cargo-home`)
  when an API differs from what you remember; tests are the contract.

## The contract with OwnWing ID

The gateway codes against these; OwnWing ID (`apps/auth`) provides them:

- **The agent's access token** (JWS, EdDSA, `iss` OwnWing ID, one hour): `aud` = the gateway's public address
  (`OWNWING_MCP_PUBLIC_URL`, with or without `/mcp`), `client_id` `ag_…`, `scope` like `mcp photos:read id:admin`,
  `act {sub:"agent:<client id>", name}`. Verified locally (signature, `iss`, `aud`, `exp`, `mcp` scope), then
  **introspected** (`POST OWNWING_MCP_INTROSPECT_URL`, default `http://id:3000/oauth/introspect`): a disconnected
  agent is 401, and the scopes it answers (the grant as it is now) replace the token's.
- **The gateway's client credentials**: HTTP Basic `mcp:<secret>` (`OWNWING_MCP_CLIENT_ID`) on the introspection and the
  token exchange; the secret is the file `OWNWING_MCP_CLIENT_SECRET_FILE` (`secrets/id/mcp_client_secret`, made by
  `./ownwing init`, mounted by compose.yaml).
- **`GET OWNWING_MCP_REGISTRY_URL`** (default `http://id:3000/internal/mcp/apps`, stack network only), Bearer the
  agent's token → `{ok, data:{apps:[{id, name, core, mcp}]}}`: the apps this agent was given, each with `mcp`, the
  app's own MCP endpoint on the stack's network (absent: left out; an extension's is `http://<service><mcp.path>` from its manifest). OwnWing ID itself is listed as `id` for an
  `id:admin` agent.
- **`POST OWNWING_ID_TOKEN_URL`** token exchange (Basic as above): `grant_type=urn:ietf:params:oauth:grant-type:token-exchange`,
  `subject_token` (the agent's token), `subject_token_type=urn:ietf:params:oauth:token-type:access_token`,
  `audience=<app id>` (`ownwing-id` for OwnWing ID itself), `scope=<the agent's <app>:… words>` → `{access_token, expires_in: 120}`:
  an OwnWing token for that app with `access` `read|write` and `act`. Cached until 30 s before it expires.
- **`POST OWNWING_MCP_AUDIT_URL`** (default `http://id:3000/internal/mcp/audit`), Bearer the agent's token,
  `{sub, agent, app, tool, targets[], result}`; `tool` is `resources/read` or `prompts/<name>` for those.

## What each app's `/mcp` must provide

Streamable HTTP MCP (rmcp 3.x) at `http://<service>/mcp`, accepting `Authorization: Bearer <app token>`
(the exchanged one; audience the app) and answering 401 otherwise. Plain tool names (`search`, not
`files_search`); resources `ownwing://<app>/<kind>/<id>`; prompts plain. For the gateway tools:

| Gateway tool | App | Tool it calls, with these arguments |
|---|---|---|
| `ownwing_search` | every granted app that has it | `search {query, limit}` |
| `ownwing_today` | `calendar` | `list_events {from, to}` (RFC 3339, now to end of the day) |
| | `reminders` | `list_reminders {due_before, completed:false}` |
| | `files`, `notes` | `search {query:"", modified_after, sort:"modified", limit:10}` |

`ownwing_validate_screen {document, accessory?, live?}` (`live`: a live document, README § 2.2) calls no app: it validates an adaptive UI screen document with `ownwing::ui`
(`packages/sdk/rust`) and answers `{ok, errors, warnings}`; a screen with errors is an answer, not a tool error.

Results: `structuredContent` when there is one (it is what the gateway tools group), else text.
Subscriptions use the legacy `resources/subscribe` over a session (the 2026-07-28 `subscriptions/listen` is a gap).

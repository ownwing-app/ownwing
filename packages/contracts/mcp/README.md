# MCP contracts

Each OwnWing app serves its own MCP server on `/mcp` (internal network only, behind the gateway at
`mcp.<domain>`; design `tools/agent/design/mcp.md` § 7, the gateway's contract with the apps
`apps/mcp/AGENTS.md`). `packages/contracts/mcp/<app>.json` snapshots what the app's server offers: tool
names, descriptions, input and output JSON Schemas, annotations, and (where the server has them)
resource templates and prompts. The server's own test fails when its live list differs from its
file, so a tool change is deliberate and reviewed like an API change: rewrite the file after a
reviewed change, then read the diff.

| File | Server | Test | Rewrite after a reviewed change |
|---|---|---|---|
| `id.json` | OwnWing ID (`apps/auth/server/src/mcp.rs`) | `mcp_test::mcp_contract` | `tools/scripts/agent/cargo.sh apps/auth/server test dump_mcp_contract -- --ignored` |
| `notes.json` | Notes (`apps/notes/server/src/mcp.rs`), 16 tools; served at the internal `/mcp` with `Authorization: Bearer <app token>` (`aud` notes, `act`, `access` read or write; `packages/contracts/auth`) | `the_snapshot` | `UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshot` in `apps/notes/server` |
| `photos.json` | Photos (`apps/photos/server/src/mcp.rs`, tools in `mcp/tools.rs`), 18 tools | `mcp::tests::the_tool_list_is_the_contract` | in `apps/photos`: `scripts/dev.sh` with `MCP_SNAPSHOT_OUT=<path> cargo test the_tool_list_is_the_contract` (packages/contracts/ is mounted read-only there), then copy that file here |
| `gateway.json` | the gateway's own tools (`apps/mcp/server/src/tools.rs`), 4 tools | `the_gateway_tool_list_is_the_contract` | `UPDATE_MCP_SNAPSHOT=1 tools/scripts/agent/cargo.sh apps/mcp/server test the_gateway_tool_list` |
| `files.json` | Files (`apps/files/server/src/mcp/`), 26 tools | `the_tool_list` | `apps/files/scripts/dev.sh sh -c 'MCP_SNAPSHOT_OUT=/src/mcp-files.json cargo test the_tool_list'`, then move `apps/files/mcp-files.json` here |
| `calendar.json`, `reminders.json` | Calendar and Reminders (`apps/calendar/server/src/mcp.rs`, tools in `mcp_tools.rs`), 16 and 12 tools; one `/mcp` serves both, the token's audience (`calendar` or `reminders`) picks the tool set | `the_snapshots_equal_the_live_catalogues` | `UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshots` in `apps/calendar/server` (or `tools/scripts/agent/cargo.sh` with the variable passed to the container) |
| `contacts.json` | Contacts (`apps/contacts/server/src/mcp.rs`, tools in `mcp_tools.rs`), 12 tools, 2 resource templates, 1 prompt; the token's audience is `contacts` | `the_snapshot_equals_the_live_catalogue` | `UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshot` in `apps/contacts/server` (or `tools/scripts/agent/cargo.sh` with the variable passed to the container) |

Files' tool errors are MCP tool errors (`isError`) with `structuredContent.error.code` one of
`read_only`, `not_found`, `invalid_arguments`, `forbidden`, `conflict`, `too_large`,
`storage_full`, `app_error`. Calendar, Reminders and Contacts use `forbidden` (also for a read-only agent), `not_found`,
`invalid_arguments`, `conflict` (a stale `etag`), `too_large` and `app_error`.

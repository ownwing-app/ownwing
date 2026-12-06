# OwnWing MCP: every app answers coding agents, through one door

Status: **accepted** (owner, 2026-12-03, every choice in § 11). Part of the launch
(`tools/agent/design/workspace.md`, workstream K). Builds on OwnWing ID (`tools/agent/design/sso.md`) and the
extension contract (`tools/agent/design/extensions.md`).

The owner's brief (2026-12-03): every app comes with its own MCP server; they all connect to a
single OwnWing MCP server that a coding agent connects to, so people ask questions and perform
actions on their OwnWing directly from the agent, **without the agent touching the data on disk or
moving anything outside the apps**: it goes through the same apps, rules and audit as the web and
the phones.

## 1. The shape

```
Claude Code ──https (streamable HTTP, OAuth)──▶ mcp.<domain>  (the gateway, Rust)
   (or any MCP client; stdio clients            │  one MCP server for the agent: tools, resources,
    through `npx ownwing mcp`)                   │  prompts, subscriptions from every app, namespaced
                                                 │  + ownwing_search, ownwing_today, ownwing_whoami
                    ┌────────────────────────────┼─────────────────────────────┐
                    ▼ internal network, per-app token (token exchange), never through Caddy
   id:3000/mcp  photos/mcp  files/mcp  calendar/mcp  contacts/mcp  notes/mcp  <extension>/mcp
   (each app's own MCP server, next to its API, on the same service layer)
```

- **The gateway**, `apps/mcp` (planned), in Rust on the official Rust MCP SDK `rmcp`, is its own small
  service at `mcp.<domain>`, a stack profile on by default. It holds no data: it signs the agent in,
  finds the apps the person may use, and forwards each call to the app that owns it.
- **Each app serves its own MCP server** on `/mcp`, reachable only on the stack's internal network
  (Caddy refuses `/mcp` on every app host). It is written next to the app's API and calls the same
  service functions, so validation, permissions, events, activity and versions are the web's.
- **The local bridge** `npx ownwing mcp` (in the `ownwing` npm package, `clients/installer/`) speaks stdio
  to clients that can't do remote MCP and forwards to the gateway; it signs in through the same
  OAuth flow.
- **Transport:** MCP's streamable HTTP (one `/mcp` endpoint, JSON and server-sent events), the
  current MCP revision supported by `rmcp` at build time; sessions resumable.

## 2. Signing in: OAuth through OwnWing ID

- The gateway is an OAuth **protected resource**: it publishes its metadata
  (`/.well-known/oauth-protected-resource`) naming OwnWing ID as the authorization server, and
  answers an unauthenticated call with `401` + `WWW-Authenticate` pointing there, as the MCP
  authorization spec asks.
- OwnWing ID adds what MCP clients need: **dynamic client registration** (an agent registers itself
  the first time; registered agents start "pending" until the person consents), authorization code
  + PKCE, **resource indicators** (the token is bound to `https://mcp.<domain>`), refresh tokens
  rotating like the phone's.
- **The consent screen** (OwnWing ID's design): the agent's name and where it runs, then each app
  the person can use with **read** or **read and write**, and for admins an "Administer OwnWing ID"
  switch (off by default). Face ID or passkey to approve.
- **Connected agents** in OwnWing ID (web and iPhone, Sign-in & security › Connected agents): each
  agent, its apps and scopes, when it last acted and on what; edit its scopes or revoke it in one
  tap (its tokens die at once). Pausing or removing a person revokes their agents.
- **To the apps:** the gateway trades the agent's token for a per-app token with OwnWing ID's token
  exchange (the one the phone uses), scoped `<app>:read` or `<app>:write` and carrying an `act`
  claim that names the agent. Apps check it like any OwnWing token and record the actor.

## 3. What an agent may do

**Everything its grant allows, with no extra approval** (owner's choice): read and write in the apps
the person granted, deletes included, as that person. What is **never** reachable, whatever the grant:
- **The Vault and locked notes:** anything behind a step-up is left out of tools, resources, search
  and subscriptions; asking for it by id answers "not found".
- **Other people's data:** an agent acts as one person and sees only what that person sees (their
  own, and what's shared with them, with the share's role).
- **Raw disk paths:** no tool takes or returns a server path; files come and go only through Files'
  tools by id, and nothing reads outside an app's API.

Admin actions (people, roles, invites, app passwords) are available only to admins, only through
OwnWing ID's own MCP server, and only when the consent screen's admin switch was turned on.

## 4. What each app's MCP server offers

All four MCP features, in every app:
- **Tools:** one per real action of the app's service layer (search, get, list, create, update,
  move, share, delete…), plus **a few higher-level tasks** per app. JSON Schema for every input and
  output (`outputSchema` + structured content), human-readable descriptions written for an agent,
  annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`).
- **Resources:** what an agent can read by address, `ownwing://<app>/<kind>/<id>` (a file's text, a
  note, an event, a contact, a folder listing, an album); large ones paginated or ranged.
- **Prompts:** ready-made tasks the person picks in the agent ("plan my week", "tidy my Downloads").
- **Subscriptions:** an agent watching a resource is told when it changes; each app feeds the
  gateway from its existing event stream.

Names: an app's tools are plain (`search`, `create_event`); the gateway exposes them as
`<app>_<tool>` (`files_search`, `calendar_create_event`), which every client accepts.

### The first catalogue (each app may add; changes go through its contract, § 7)

| App | Tools (actions) | Tasks | Resources | Prompts |
|---|---|---|---|---|
| **OwnWing ID** | whoami, list_apps, list_people¹, invite_person¹, set_roles¹, pause_person¹, list_app_passwords¹, revoke_app_password¹, audit_log¹ | — | `ownwing://id/person/<sub>`¹ | — |
| **Photos** | search (words, people, places, dates), get_photo, list_albums, create_album, add_to_album, remove_from_album, share_album, set_caption, set_favourite, trash, restore, list_people, name_person, list_places, list_memories, move_to_family | make_album_from_search, find_duplicates | `ownwing://photos/photo/<id>` (metadata + thumbnail link), album, person | "make an album of last summer", "who's in these photos" |
| **Files** | search (names, words inside, tags), list_folder, get_info, read_text, write_text, upload (text or base64, capped), create_folder, rename, move, copy, trash, restore, star, tag, list_versions, restore_version, comment, share, create_link, list_shared | organize_folder (suggest, then apply), summarize_folder, find_large_files | `ownwing://files/node/<id>` (text, Office preview JSON, metadata), folder listing | "tidy my Downloads", "what changed this week" |
| **Calendar** | list_calendars, list_events (range), get_event, create_event, update_event, delete_event, respond_invitation, free_busy, share_calendar, subscribe_ics, import_ics | find_free_time (people, length, range), plan_week | `ownwing://calendar/event/<id>`, calendar | "plan my week", "find time for dinner with the family" |
| **Reminders** | list_lists, list_reminders (filters), create_reminder, update_reminder, complete, delete, assign, share_list | triage (overdue → suggest dates) | `ownwing://reminders/reminder/<id>`, list | "what's overdue", "turn this note into reminders" |
| **Contacts** | search, get_contact, create_contact, update_contact, delete_contact, list_groups, add_to_group, merge_duplicates, import_vcard, export_vcard | find_duplicates, birthdays_coming | `ownwing://contacts/contact/<id>`, group | "who has a birthday this month" |
| **Notes** | search, list_folder, get_note (Markdown out), create_note (Markdown in), append, update, move, pin, tag, trash, restore, list_versions, restore_version, share | summarize_notes, extract_tasks (→ Reminders through the gateway) | `ownwing://notes/note/<id>`, folder | "summarize my meeting notes" |
| **Pomodoro** (the example extension) | status, start, pause, resume, skip, reset, extend, list_tasks, add_task, complete_task | — | `ownwing://pomodoro/task/<id>` | "start a focus round on the report" |

¹ Admin tools: admins only, with the consent screen's admin switch.

### The gateway's own tools

Built only from the apps' tools, never from their data directly:
- `ownwing_search` — one query to every granted app's `search`, results grouped by app.
- `ownwing_today` — the next events, reminders due, recently changed files and notes.
- `ownwing_whoami` — the person, the apps installed, what this agent is granted.
- `ownwing_validate_screen` — checks an adaptive UI screen document (`packages/contracts/ui`) and returns its errors and warnings, so a coding agent can verify the screens it writes for an extension. Calls no app; read-only.

## 5. Extensions

An extension adds its MCP server by declaring it in its manifest: `"mcp": {"path": "/mcp"}` (path
optional, default `/mcp`; `extensions/schema/ownwing-extension.schema.json`, validated by OwnWing ID and
`./ownwing ext check`). OwnWing ID's registry (`GET /internal/mcp/apps`) then lists its internal address
(`http://<service><path>`), read from the manifests OwnWing ID has loaded: it appears when the extension is
added and leaves when it is removed. Its scopes appear on the consent screen like a core app's (an
extension without `mcp` is not offered). The SDKs (`packages/sdk/`, TypeScript `@ownwing/sdk/mcp` on
`@modelcontextprotocol/sdk`, Rust `ownwing::agent` and `ownwing::mcp` on `rmcp`) verify the gateway's
exchanged token (audience, `act`, `access`; reusable within its 120 s), register tools with OwnWing's
naming and annotations (a write tool for a read-only agent is `forbidden`), and keep subscriptions per
person, fed from the extension's own events. Pomodoro ships an MCP server as the example; `./ownwing ext
new` copies it. User docs: `docs/extensions.md` § 11.

## 6. Audit and limits

- **Every call is audited** in OwnWing ID's audit log: the person, the agent, the app, the tool or
  resource, the ids it touched, the result, the time. Apps forward their entry to OwnWing ID (the
  audit API the apps already use); the gateway logs the routing. Reads included.
- **"By <agent>":** Files' activity and versions, Notes' versions, Calendar's and Photos' change
  history show "Alice, through Claude Code".
- **Limits:** text returned up to 256 KB per call, more by ranged resource reads; binaries as a
  short-lived download link from the app (never a path); uploads capped at 25 MB per call; lists
  paginated with cursors; per-agent rate limits at the gateway (configurable); a call times out
  after 60 s with a clear error.
- **Errors** come back as MCP tool errors with the app's message in English (agents read English
  best), plus a stable code.

## 7. Contracts and tests

- Each app's tool list (names, descriptions, input and output schemas, annotations) is snapshotted
  in planned `packages/contracts/mcp/<app>.json`; the app's tests fail when it changes without the snapshot,
  so a tool change is deliberate and reviewed like an API change.
- Each app tests its tools in process (an MCP client over its router): permissions (read scope
  can't write, another person's id answers not found, Vault and locked items invisible), the
  service layer's validation, the audit entry.
- The gateway's tests: OAuth discovery and the 401 challenge, routing, namespacing, token exchange,
  an app that's down (its tools disappear with a notice), subscriptions.
- End to end: a scratch install with Claude Code connected (`claude mcp add --transport http
  ownwing https://mcp.<domain>/mcp`), a scripted session of questions and actions on every app,
  and the MCP Inspector against the gateway; both in the runbook.

## 8. The stack and docs

- A compose profile `mcp` (on by default), a Caddy site `mcp.<domain>`, `/mcp` refused on every
  other host, OwnWing ID's new endpoints (registration, protected-resource audience), variables in
  `.env.example` and `docs/configuration.md`.
- `docs/mcp.md` (planned): what it is, connecting **Claude Code** in one line, the local CA for
  Node-based clients (`NODE_EXTRA_CA_CERTS`), the bridge, what agents can and can't reach,
  connected agents and revoking, examples of questions and actions per app.
- The landing page and README gain an "Ask your agent" line.

## 9. Order of work (workstream K)

| # | Piece | Needs |
|---|---|---|
| K1 | OwnWing ID: dynamic registration, protected-resource audience, the consent screen with app scopes and the admin switch, Connected agents (web, iPhone), `act` in exchanged tokens, the audit entries | — |
| K2 | The gateway (`rmcp`, streamable HTTP, discovery from the registry, routing, namespacing, the three cross-app tools, limits) and `npx ownwing mcp` | K1's token shapes (stub them first) |
| K3 | Each app's MCP server: OwnWing ID, Photos, Files, Calendar and Reminders, Contacts, Notes, the example extension | each app merged; K1's `act` |
| K4 | The SDK helpers, the manifest field, the generator | K3's example extension |
| K5 | Docs, the Claude Code end-to-end run, the landing page line | K1–K4 |

K1 and K2 start together; K3 runs one agent per app once its app is merged.

## 10. Not in this design

Agents acting on someone else's behalf (an agent is always one person); remote access from the
internet (the gateway is local like everything else; a tailnet reaches it); MCP servers outside
OwnWing joined to the gateway; sampling and elicitation from apps to the agent (later, if a task
needs to ask the person a question mid-way).

## 11. The owner's choices (2026-12-03)

| Question | Choice |
|---|---|
| Where the single MCP server lives | its own service at `mcp.<domain>`, plus `npx ownwing mcp` for stdio clients |
| How apps provide tools | each app serves its own `/mcp`, discovered and namespaced by the gateway |
| Sign-in | OAuth through OwnWing ID, consent per app (read or write) |
| What agents may do | everything the grant allows, no extra approval |
| MCP features | tools, resources, prompts, subscriptions |
| Extensions | yes, through their manifest, with SDK helpers |
| Never reachable | the Vault and locked notes, other people's data, raw disk paths |
| Audit | every call, per agent, in OwnWing ID; "by <agent>" in the apps' histories |
| Agents set up and tested | Claude Code |
| Tool style | one tool per action, plus a few tasks per app |
| Cross-app tools | `ownwing_search`, `ownwing_today`, `ownwing_whoami` |
| When | before the launch (workstream K) |

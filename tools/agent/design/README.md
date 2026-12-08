# Design docs

Long specs written before a piece of work. Check the state column before trusting one: a plan
that has been carried out is history, and its living facts are elsewhere.

| Doc | What | State | Living facts now |
|---|---|---|---|
| `sso.md` | OwnWing: flows, policies, OIDC provider, step-up, outpost, admin | **Current reference** (ADR 0008); § Not yet lists what is open | `trees/auth.md`, `packages/contracts/auth/README.md`, memory `ownwing-id` |
| `drive.md` | Files: features, architecture, AI, phases | **Current reference** for phases P2–P5; phase 1 (web) and the iPhone module are done (§ Progress) | `trees/files.md`, memory `files`, `parity.md` § Files |
| `photos-ios.md` | Photos on iOS: the shape (tabs, More, account menu) and the web → iOS screen map | **Current reference** for the module's shape; the rebuild is done (2026-11-29) | `trees/ios.md` § Photos, `parity.md` § Photos |
| `multi-user.md` | Family accounts: identity model, storage layout, per-app design, deploy runbook | **Carried out** (phases 1–6 deployed 2026-11-30); § Not built yet is still open | ADR 0006, memory `multi-user`, `trees/auth.md` |
| `ownwing.md` | OwnWing, the product: names, one stack, the configuration contract, the owner's `local/` repo, order of work | **Current** (2026-12-01) | this file |
| `extensions.md` | OwnWing extensions: the manifest, the contract (sign-in, roles, events, launcher, storage), the iPhone, an extension's own agent material, Pomodoro as the example | **Current** (2026-12-02) | this file |
| `workspace.md` | The launch's scope: Calendar, Reminders, Contacts and Notes as core apps, every Files phase, Photos' family features, app passwords, one search, native Android, Mac and Windows apps, distribution, the launch kit | **Built** (2026-12-03): workstreams A–K merged; its Mac and Windows apps superseded by ADR 0021 (2026-12-08) | `parity.md`, each app's tree, ADR 0011, ADR 0021 |
| `mcp.md` | OwnWing MCP: each app's own MCP server, one gateway at `mcp.<domain>`, OAuth through OwnWing, what agents can and can't reach, the first tool catalogue | **Accepted** (2026-12-03), workstream K | this file |
| `adaptive-ui.md` | Adaptive UI: an extension's server describes native screens (ready-made blocks and primitives, safe expressions, actions), drawn by SwiftUI, Compose and React; no app release to update an extension | **Accepted** (2026-12-03), workstream L | this file |

An extension's own design notes and decisions live in its `extensions/<id>/.agents/` (`design/`,
`decisions/`, `memory/`); `tools/agent/extensions.md` lists the extensions in this checkout.

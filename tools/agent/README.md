# The agent folder

Everything an agent needs to work on OwnWing without loading the whole repo. It is committed so
every machine (a Linux box, a Mac, a cloud session) starts with the same context. It describes
the product, for any contributor; an install's own notes live in `local/` (git-ignored), see
`local/AGENTS.md` if present.

| File | What it is | When to read it |
|---|---|---|
| `MAP.md` | The whole system on one page: apps, stack services, hosts, data, sign-in, dev servers, checks | When you need the big picture (the start is the root `AGENTS.md`) |
| `INDEX.md` | A pointer: its task table and rules moved to the root `AGENTS.md` | — |
| `runbooks/*.md` | Step by step: checks, the iPhone (Mac builds, installs), the release pipeline | When you do that thing |
| `trees/*.md` | Access trees: one per area, what lives where and which files a task touches | The one `AGENTS.md` or a skill points to |
| `memory/` | Durable facts and the project's decisions, one fact per file | The entries a tree links to |
| `decisions/` | Architecture decisions (ADRs) with their reasons (`decisions/README.md` lists them) | Before changing structure, stack or auth |
| `design/` | Longer designs and specs (`design/README.md` says which are current) | When a tree or skill points there |
| `parity.md` | Web ↔ iOS ↔ Android feature matrix | Any feature work |
| `status.md` | Where things stand and what's next | Starting a session; update when you finish one |
| `extensions.md` | Generated, git-ignored: the extensions in this checkout, each with its guide, skills and `.agents/` | When work touches an extension |

An extension's own guide, skills, parity rows, designs, decisions and memory live in its folder
(`extensions/<id>/AGENTS.md`, `extensions/<id>/.agents/`), never here: nothing in `tools/agent/` names an
extension but Pomodoro (`extensions/pomodoro`), the example and the generator's template.

## Keeping it useful

- A tree stays under ~100 lines. Name files and folders, say what they're for, link memory.
  Don't paste code into it.
- Memory files hold one fact each, with frontmatter (`name`, `description`, `type`) and, for
  decisions or feedback, **Why** and **How to apply**. Add a one-line pointer to `memory/MEMORY.md`.
  Update or delete a memory that turns out wrong; don't add a second one.
- Don't record what git or the code already says (history, function signatures). Record what is
  non-obvious: the maintainers' choices, operational facts, traps. Facts true of one install (its
  hosts, paths, machines) go in that install's `local/`, never here.
- Don't copy lists the code owns (check areas, skills, variables): point at the source
  (`tools/scripts/agent/checks.sh --list`, `.claude/skills/`, `.env.example`). `tools/scripts/agent/docs-paths.py`
  fails on a named path, skill or check area that doesn't exist.
- When you finish a session, update `status.md` (Now / Open items, and one History line) and any
  parity rows you changed. When a fact in `MAP.md` or a runbook changes, fix it in the same commit.
- Helpers every session shares are in `tools/scripts/agent/` (checks, cargo, swift, the Mac); their caches
  and the Mac lock live in `~/.cache/ownwing-agent/`, never in a session's scratchpad.
- Session-local Claude memory (`~/.claude/projects/...`) should point here rather than duplicate.

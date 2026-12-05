# 0009 · Extensions own their agent material

Date: 2026-12-02 · Status: accepted (owner's decision, 2026-12-02) · Builds on: `tools/agent/design/extensions.md`

The owner wants each extension to grow on its own, carrying everything an agent needs to work on it,
attached automatically, with the core repo naming no extension in code, docs, skills or config.
Until now an extension's guide lived in its folder, but its parity rows, translation catalogs,
kept name, check area, tree and skill routing were edits to core files (`tools/agent/parity.md`,
`tools/i18n/apps.json`, `tools/i18n/glossary.tsv`, `tools/scripts/agent/checks.sh`, the router skill).

## Decision

An extension keeps its agent material in its own folder, in one layout:

```
extensions/<folder>/
  AGENTS.md            its guide, starting with "## Common changes" and "See it"
  CLAUDE.md            "@AGENTS.md"
  .agents/
    skills/<id>-<topic>/SKILL.md (+ references/)   its skills; the folder starts with "<id>-"
    parity.md          its web ↔ iPhone table (the columns of tools/agent/parity.md)
    i18n.json          {"apps": [{id, name, catalog, code, runtime?}]}, paths relative to its folder
    glossary.tsv       optional: extra kept terms (tools/i18n/glossary.tsv's format); its name is kept anyway
    checks.sh,         optional, executable: `--list` prints "area what" lines (areas "<id>" or
                       "<id>-<x>"); `checks.sh <area>` runs one from any folder, exit 0 = ok
    design/ decisions/ memory/   optional, its own
```

The core finds it, never names it:

- `tools/scripts/agent/sync-agents.sh` links each `.agents/skills/<name>` into `.claude/skills/<name>`
  (a relative symlink), removes links whose skill is gone, refuses a name that doesn't start with
  the extension's id or clashes with another skill, and writes the index `tools/agent/extensions.md`.
  The links (listed in a generated `.claude/skills/.gitignore`) and the index are git-ignored, so
  no committed core file names an extension. `--check` reports anything stale.
- It runs at every Claude Code session start (a `SessionStart` hook in `.claude/settings.json`),
  from `tools/scripts/agent/setup-hooks.sh`, after `./ownwing ext new|add|remove`, in the `stack` check
  and in the pre-commit hook. It takes about 20 ms and writes only inside the checkout.
- `tools/scripts/i18n/i18n` reads every `extensions/*/.agents/i18n.json` (and keeps each manifest's name
  as written), `tools/scripts/agent/checks.sh` adds every `.agents/checks.sh --list` area.
- `./ownwing ext new` writes the layout (guide, parity, catalogs, a starter skill `<id>-dev`) and
  edits no core file for it. `tools/scripts/agent/docs-paths.py` checks the skills' names and
  frontmatter, an iPhone module's `parity.md`, the paths in `.agents/`, and that core docs name no
  extension (Links, the generator's template, excepted; a block between `<!-- example -->` and
  `<!-- /example -->` is an example).

## Why

- **Modular**: an extension added from another repo (`ext add <git url>`) brings its guide and
  skills with it, and removing it leaves no dangling rows in core files.
- **Grows independently**: its docs change in its own commits and folder; the core's docs don't
  drift with every extension's feature.
- **The core stays generic**: what an agent reads for the core is true for any install, whatever
  extensions it has.

## Evidence it works with agents

- Nested guides are how coding agents already read monorepos: the AGENTS.md convention puts one
  per package and agents read the nearest; Claude Code loads a subfolder's `CLAUDE.md` when it
  reads files there, so `@AGENTS.md` brings the extension's guide in on its own.
- Claude Code loads a skill whose folder under `.claude/skills/` is a symlink (it reads the
  target's `SKILL.md`) and watches that folder, so a link made during a session is picked up.
  A `.claude/skills/` nested in a subfolder would load only after a file there is touched, which is
  why the skills are linked at the top instead.
- `.agents/skills/` is the tool-neutral place other agents (Codex among them) read skills from, so
  the extension's material isn't tied to one tool.

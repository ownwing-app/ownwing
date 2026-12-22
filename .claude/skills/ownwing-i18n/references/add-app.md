# Putting an app into the pipeline

Read when an app, extension or Swift package gets its first `t()` strings.

1. An entry with `id`, `name`, `catalog` (the folder for `en.json` and `<code>.json`), `code` (the
   folders `extract` scans), and `runtime` when its Docker build can't reach `packages/sdk/` (a `.ts` path
   gets a copy of the TypeScript runtime, a `.rs` path one of `packages/sdk/rust/src/i18n.rs`; `build` keeps
   the copy current). Where it goes:
   - a core app (`apps/`, `clients/ios/`): `tools/i18n/apps.json`, paths from the repo root;
   - an extension: its own `extensions/<folder>/.agents/i18n.json`, `{"apps": [ … ]}` with paths
     from the extension's folder (`"catalog": "web/src/locales"`), never in `tools/i18n/apps.json`. The
     pipeline finds every one; an app id is unique across all of them. Its iPhone package is one
     more entry there (Pomodoro's is `extensions/pomodoro/.agents/i18n.json`; `./ownwing ext new <id> --ios`
     writes both).
   An extension's name (its `ownwing-extension.json` `name`) is kept as written in every language
   without a glossary line; other terms it keeps go in `extensions/<folder>/.agents/glossary.tsv`
   (same columns as `tools/i18n/glossary.tsv`, no `@style`).
2. Wire the runtime for its platform: [platforms.md](platforms.md) (React + Vite, Node, Next.js,
   Rust pages, the iPhone). An extension's iPhone package: the ownwing-extension-ios skill,
   `references/languages.md` (an extension's entry is `<id>-ios`).
3. `tools/scripts/i18n/i18n extract` (writes `en.json`), then `tools/scripts/i18n/i18n check`. English is enough.
   A core web app also gives `notice` (its copy of the language notice) and `speaksFor` (its launcher id).
4. Its check area runs too (`tools/scripts/agent/checks.sh i18n <area>`).

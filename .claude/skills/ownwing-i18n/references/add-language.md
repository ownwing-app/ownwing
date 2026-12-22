# Languages: codes, fallbacks, one OwnWing doesn't know yet

Read when a language's code, fallback or plural forms matter, or when someone asks for a language that
isn't in `tools/i18n/locales.json`. One that is there: SKILL.md § Someone asks for a language.

## Codes and fallbacks

`tools/i18n/locales.json` holds per language: `code` (Nextcloud's), `bcp47`, native name, English name,
`dir`, `fallback`, aliases, an optional `derive` rule, CLDR plural forms (`node
tools/scripts/i18n/locales.mjs` writes the plural data).

- `code` is Nextcloud's: `pt_BR`, `zh_CN`, `de_DE` = formal German, `de` = informal.
- `bcp47` goes on the wire and into `<html lang>`: `pt-BR`, `zh-Hans-CN`, `de-DE`.
- Fallbacks: `en_GB` → en, `de_DE` → de, `es_MX` → es, `pt_PT` → pt_BR, `zh_HK` → zh_TW, the rest
  → en. `build` resolves them into each catalog, so a runtime loads one file.
- `derive` (en_GB, de_DE, es_MX): `tools/scripts/i18n/i18n derive` fills them from the parent at zero
  tokens; never translate those by batch.

## One OwnWing had before

Until 2026-12-21 OwnWing spoke 53 languages (decision 0024); their memory is in git. Bring one back before
translating anything, here Italian:

```sh
c=$(git log --diff-filter=D --format=%h -1 -- tools/i18n/tm/it.tsv)     # the commit that removed it
git restore --source "$c^" -- tools/i18n/tm/it.tsv extensions/pomodoro/.agents/tm/it.tsv
tools/scripts/i18n/i18n build && tools/scripts/i18n/i18n status       # what each app has again
```

Then only what changed since is left to translate (SKILL.md § Someone asks for a language). `de_DE`, `es_MX`,
`en_GB`, `pt_PT` and `zh_HK` fall back to another one (`de`, `es`, …): bring that one back too.

## Make a language known

1. An entry in `tools/i18n/locales.json` (code, bcp47, native name, english, dir, fallback, aliases; a
   `derive` rule only when a parent's text is right for it most of the time), then
   `node tools/scripts/i18n/locales.mjs` (CLDR plural forms) and `tools/scripts/i18n/i18n build` (the runtime
   tables and `users.rs` `LOCALES`, so OwnWing accepts it; the iPhone's
   `CFBundleLocalizations` lists the ones the app speaks).
2. If its script isn't Latin, add it to `SCRIPT_OF` in `tools/scripts/i18n/i18n.py`; a `@style` line in
   `tools/i18n/glossary.tsv`; fixed words only where a platform has an established term.
3. Translate it (the loop in SKILL.md), `tools/scripts/i18n/i18n check`, and the Rust plural test
   (`tools/scripts/agent/cargo.sh packages/sdk/rust test`), which tells you if `ownwing::i18n::plural` needs a
   rule for it.

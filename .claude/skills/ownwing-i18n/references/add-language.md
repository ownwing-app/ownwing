# Languages: codes, fallbacks, adding one

Read when a language's code, fallback or plural forms matter, or when adding a language.

## Codes and fallbacks

`tools/i18n/locales.json` holds per language: `code` (Nextcloud's), `bcp47`, native name, English name,
`dir`, `fallback`, aliases, an optional `derive` rule, CLDR plural forms (`node
tools/scripts/i18n/locales.mjs` writes the plural data).

- `code` is Nextcloud's: `pt_BR`, `zh_CN`, `de_DE` = formal German, `de` = informal.
- `bcp47` goes on the wire and into `<html lang>`: `pt-BR`, `zh-Hans-CN`, `de-DE`.
- Fallbacks: `en_GB` → en, `de_DE` → de, `es_MX` → es, `pt_PT` → pt_BR, `zh_HK` → zh_TW, the rest
  → en. `build` resolves them into each catalog, so a runtime loads one file.
- `derive` (en_GB, de_DE, es_MX): `tools/scripts/i18n/i18n derive` fills them from the parent at zero
  tokens; `batch.py` skips them.

## Add a language

1. An entry in `tools/i18n/locales.json` (code, bcp47, native name, english, dir, fallback, aliases; a
   `derive` rule only when a parent's text is right for it most of the time), then
   `node tools/scripts/i18n/locales.mjs` (CLDR plural forms) and `tools/scripts/i18n/i18n build` (the runtime
   tables and `users.rs` `LOCALES`, so OwnWing ID accepts it; the iPhone's `CFBundleLocalizations`).
2. If its script isn't Latin, add it to `SCRIPT_OF` in `tools/scripts/i18n/i18n.py`; a `@style` line in
   `tools/i18n/glossary.tsv`; fixed words only where a platform has an established term.
3. Translate it (the loop in SKILL.md), `tools/scripts/i18n/i18n check`, and the Rust plural test
   (`tools/scripts/agent/cargo.sh packages/sdk/rust test`), which tells you if `ownwing::i18n::plural` needs a
   rule for it.

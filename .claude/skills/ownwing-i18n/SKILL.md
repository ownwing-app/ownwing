---
name: ownwing-i18n
description: "Writes OwnWing's user-visible strings as t(\"area.what\", \"English\") with ICU placeholders and translates them cheaply into 53 languages with tools/scripts/i18n/i18n and haiku subagents. Use when adding or changing any string, translating, the i18n check fails, formatting dates or numbers, fixing a right-to-left layout, or adding a language, an app or a platform runtime to the pipeline; also for the person's language (locale claim, prefs event)."
---

# OwnWing in every language

Nextcloud's 53 languages plus English (`tools/i18n/locales.json`; right to left: ar, fa, ug). English is
written once in the code; each English string is translated once for every app; a model only ever
sees the strings a language still lacks.

## Add or change a string

1. Write it where it shows, a stable id then the English literal:
   `t("files.empty", "No files yet")`,
   `t("pomodoro.count", "{count, plural, one {# round} other {# rounds}}", { count })`.
   - Id: lowercase words joined by dots, area first (iPhone: `ios.<area>.<what>`; an extension's
     iPhone module: `<id>.ios.<area>.<what>`).
   - Placeholders are ICU: `{name}`, `{n, plural, …}`, `{x, select, …}`, `{n, number}`,
     `{d, date, short}`; `''` is an apostrophe inside quotes, `'{x}'` literal braces.
   - An ambiguous word gets a note, `t("files.open", "Open" /* verb */)`: its own translation unit.
2. Never put a date, number, currency, list or "3 days ago" in a message as text: format it with
   `tr.date()`, `tr.number()`, `tr.list()`, `tr.relative()` (Intl) or Foundation and pass the
   result. One message per sentence with placeholders; never glue sentences from pieces (iPhone,
   a styled value: OwnWingUI's `styledT`, see [platforms](references/platforms.md)).
3. Right to left: CSS logical properties (`margin-inline-start`, `inset-inline-end`,
   `text-align: start`), never left/right for layout; `dir="ltr"` on URL, code and number inputs;
   people's text in `<bdi>` (the runtime already isolates string placeholders in ar, fa, ug);
   directional icons flip (SwiftUI: `.leading`/`.trailing`, `chevron.forward`).
4. `tools/scripts/i18n/i18n extract`: the app's `en.json` follows the code and the catalogs are rebuilt.
   An edited English string is untranslated again everywhere (its hash changed); the page shows the
   English until the next translate run.
5. `tools/scripts/agent/checks.sh i18n` (and the app's own area).

## Translate, cheaply (the 5-command loop)

```bash
tools/scripts/i18n/i18n derive                                       # en_GB, de_DE, es_MX from their parent: zero tokens
python3 tools/scripts/i18n/batch.py <dir> --lines 600 --group 3      # every language (or name some): what each lacks
#   one haiku subagent per <dir>/bNNN.tsv (below); each writes <dir>/out/done-<code>-bNNN.tsv
tools/scripts/i18n/i18n apply fr < <dir>/out/done-fr-b001.tsv        # validated, merged into every app; one file at a time (~7 s)
tools/scripts/i18n/i18n status                                       # coverage per language and app
tools/scripts/i18n/i18n check                                        # code ↔ en.json, every translation valid, files current
```

Each subagent: Agent tool, `model: haiku`, `subagent_type: general-purpose`, given one line so the
batch never passes through your context:
"Read `tools/i18n/translator-prompt.md` and follow it exactly. Batch file: <dir>/bNNN.tsv. Out dir:
<dir>/out. Batch name: bNNN." It replies `code:lines`. Up to ~20 at once.

- `apply` rejects a bad line with its reason; rejected lines stay in the next `todo`, so a small
  top-up (`batch.py` again, `--group 5`) retries just those.
- Serbian that comes back in Latin letters: `tools/scripts/i18n/sr_cyrillic.py` first.
- Before a batch, reuse what the memory knows: it is keyed by the English, so a sentence any app (or
  `git show <rev>:tools/i18n/tm/<code>.tsv`) already has costs nothing.
- Never translate by hand in this conversation, never feed a translator whole catalogs, never a
  bigger model for the first pass.

## Read when

- [references/platforms.md](references/platforms.md): the runtime on React + Vite, Node, Next.js,
  Rust pages and the iPhone; wiring `t()` into a new app or screen.
- [references/add-language.md](references/add-language.md): locale codes, fallbacks, adding a language.
- [references/add-app.md](references/add-app.md): putting a new app or package into the pipeline.
- [references/person-language.md](references/person-language.md): the person's language in
  OwnWing ID, the OIDC `locale` claim, `prefs` events, the SDKs' fields.
- [references/translation-costs.md](references/translation-costs.md): measured costs, what `todo`
  and `apply` check, reviewers, lessons; read before a large translate run.

## Where things are

| What | Where |
|---|---|
| Languages (code, BCP 47, name, direction, fallback, derive rule, plural forms) | `tools/i18n/locales.json` |
| Kept terms, fixed words per language, `@style` (how to address the reader) | `tools/i18n/glossary.tsv` |
| Apps in the pipeline (catalog, code folders, runtime copy) | `tools/i18n/apps.json` |
| Translation memory, hash of the English → translation | `tools/i18n/tm/<code>.tsv` |
| The pipeline (Python, no network, no keys; `--help`) | `tools/scripts/i18n/i18n` (`i18n.py`, tests `tools/scripts/i18n/tests/`) |
| Runtimes | `packages/sdk/typescript/src/i18n.ts`, `packages/sdk/rust/src/i18n.rs`, `clients/ios/Packages/OwnWingCore/Sources/OwnWingCore/I18n.swift` |
| Cases every runtime agrees on | `tools/i18n/tests/icu.json`, `tools/i18n/plurals.test.json` |

Checks: `tools/scripts/agent/checks.sh i18n` (check + the pipeline's tests);
`tools/scripts/agent/checks.sh sdk pomodoro` (the runtimes, Pomodoro's screens in en/fr/ar/zh_CN).

## Don'ts

- Don't edit an app's `<code>.json`, `en.json`, the runtime copies or the `// <locales>` blocks by
  hand: `extract` and `build` write them and `check` fails when they drift.
- Don't edit `tools/i18n/tm/` except to fix a translation (then `build`); `prune` drops unused lines.
- Don't build a message from pieces, put a formatted date or number in a catalog, hard-code
  left/right, or translate the glossary's `*` names.
- Don't give a translator more than `todo`'s output or a `batch.py` file.
- Don't make the `locale` claim required, or send a tag that isn't in `LOCALES`.

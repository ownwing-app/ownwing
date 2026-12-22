---
name: ownwing-i18n
description: Writes OwnWing's user-visible strings as t("area.what", "English") with ICU placeholders, in English only, and adds a language to one app or all when a person asks for it, cheaply, with tools/scripts/i18n/i18n and haiku subagents. Use when adding or changing any string, when the i18n check fails, formatting dates or numbers, fixing a right-to-left layout, when someone asks for a language or a translation, or adding an app or a platform runtime to the pipeline; also for the person's language (locale claim, prefs event) and the notice an app shows when it lacks it.
---

# Strings, and languages on request

**English is the only language a build needs** (decision 0024). Write every string through `t()`, in
English, and stop there: no translating, no translate run, unless a person asked for a language. A
missing translation never fails a check. Someone whose language an app lacks sees it in English with a
quiet notice.

OwnWing *knows* 54 languages (`tools/i18n/locales.json`: names, directions, plural forms; right to left:
ar, fa, ug); an app *speaks* those with a catalog, which `build` writes once 80 % of the app is
translated.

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
   An edited English string is untranslated again everywhere (its hash changed) and shows in English.
5. `tools/scripts/agent/checks.sh i18n` (and the app's own area).

## Someone asks for a language

"Add Italian to Sample Notes", "OwnWing in Portuguese": settle which language (`i18n todo xx` names near ones)
and which apps (one, or all), then:

```bash
tools/scripts/i18n/i18n status [--app <id>]                          # what each app has; * = speaks it
python3 tools/scripts/i18n/batch.py <dir> it [--app <id>]            # what it lacks, as batch files (--group 3: several languages at once)
#   one haiku subagent per <dir>/bNNN.tsv (below); each writes <dir>/out/done-<code>-bNNN.tsv
tools/scripts/i18n/i18n apply it [--app <id>] < <dir>/out/done-it-b001.tsv   # validated, then every catalog rebuilt; one file at a time (~7 s)
tools/scripts/i18n/i18n check
```

- `--app` keeps a language asked for in one app out of the others. An extension's web, server and
  iPhone package are separate ids: give each; the extension speaks the language when 80 % of all of
  them together is done. Its manifest's `languages` is written for you.
- `de_DE`, `es_MX`, `en_GB` come from their parent at no cost: `i18n derive <code>` once it is there.
- Each subagent: Agent tool, `model: haiku`, `subagent_type: general-purpose`, given one line so the
  batch never passes through your context:
  "Read `tools/i18n/translator-prompt.md` and follow it exactly. Batch file: <dir>/bNNN.tsv. Out dir:
  <dir>/out. Batch name: bNNN." It replies `code:lines`. Up to ~20 at once.
- `apply` rejects a bad line with its reason; rejected lines stay in the next `todo`, so a small
  top-up (`batch.py` again) retries just those.
- Serbian that comes back in Latin letters: `tools/scripts/i18n/sr_cyrillic.py` first.
- Before a batch, reuse what the memory knows: it is keyed by the English, so a sentence any app (or
  `git show <rev>:tools/i18n/tm/<code>.tsv`) already has costs nothing.
- Never translate by hand in this conversation, never feed a translator whole catalogs, never a
  bigger model for the first pass.
- Keeping a language up after later features is asked for too: the same commands, only for the new
  strings. Taking one out: `i18n drop <code>` (the core and Pomodoro; an extension's memory is its own).
- One it had before 2026-12-21 (Nextcloud's 53): start from git, most of it is there for nothing. One it
  doesn't know yet. Both: [references/add-language.md](references/add-language.md).

## Read when

- [references/platforms.md](references/platforms.md): the runtime on React + Vite, Node, Next.js,
  Rust pages and the iPhone; wiring `t()` into a new app or screen.
- [references/add-language.md](references/add-language.md): locale codes, fallbacks, a language OwnWing doesn't know yet.
- [references/add-app.md](references/add-app.md): putting a new app or package into the pipeline.
- [references/person-language.md](references/person-language.md): the person's language in
  OwnWing, the OIDC `locale` claim, `prefs` events, the SDKs' fields; what shows when an app lacks it, the notice, the language list.
- [references/translation-costs.md](references/translation-costs.md): measured costs, what `todo`
  and `apply` check, reviewers, lessons; read before a large translate run.

## Where things are

| What | Where |
|---|---|
| Languages (code, BCP 47, name, direction, fallback, derive rule, plural forms) | `tools/i18n/locales.json` |
| Kept terms, fixed words per language, `@style` (how to address the reader) | `tools/i18n/glossary.tsv` |
| Apps in the pipeline (catalog, code folders, runtime copy) | `tools/i18n/apps.json` |
| Translation memory, hash of the English → translation | `tools/i18n/tm/<code>.tsv`; an extension's in its `.agents/tm/` |
| What each core app speaks (generated) | `apps/auth/server/src/languages.json`; an extension: `languages` in its manifest |
| The notice | `packages/sdk/react/src/i18n/LanguageNotice.tsx` (canonical; `build` copies it), OwnWingUI `LanguageNotice.swift`, Android `ui/LanguageNotice.kt` |
| The pipeline (Python, no network, no keys; `--help`) | `tools/scripts/i18n/i18n` (`i18n.py`, tests `tools/scripts/i18n/tests/`) |
| Runtimes | `packages/sdk/typescript/src/i18n.ts`, `packages/sdk/rust/src/i18n.rs`, `clients/ios/Packages/OwnWingCore/Sources/OwnWingCore/I18n.swift` |
| Cases every runtime agrees on | `tools/i18n/tests/icu.json`, `tools/i18n/plurals.test.json` |

Checks: `tools/scripts/agent/checks.sh i18n` (check + the pipeline's tests);
`tools/scripts/agent/checks.sh sdk pomodoro` (the runtimes, Pomodoro's screens in English and three fixture languages).

## Don'ts

- Don't write a test that needs a shipped language: give it a fixture catalog (none ships today).
- Don't translate because a string is new: only because somebody asked for the language.
- Don't edit an app's `<code>.json`, `en.json`, the runtime copies or the `// <locales>` blocks by
  hand: `extract` and `build` write them and `check` fails when they drift.
- Don't edit `tools/i18n/tm/<code>.tsv` except to fix a translation (then `build`); `prune` drops unused lines.
- Don't build a message from pieces, put a formatted date or number in a catalog, hard-code
  left/right, or translate the glossary's `*` names.
- Don't give a translator more than `todo`'s output or a `batch.py` file.
- Don't make the `locale` claim required, or send a tag that isn't in `LOCALES`.

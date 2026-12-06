# Translating: what the tools check, what it costs, lessons

Read before a large translate run, or when `apply` rejects many lines.

The owner's brief: "the same as Nextcloud, and the translation done in an optimized way so we use
fewer tokens".

## What the tools do

- `todo <code>` (what `batch.py` calls) prints only what a language lacks, `id<TAB>English` (a
  third column is a note), after `#` lines: the language's style, the terms to keep, its fixed
  words, the plural forms it needs.
- `tools/scripts/i18n/batch.py` puts 3 languages' guidance in one file over the union of the lines they
  lack, so one subagent translates the same lines three times and its fixed cost is paid once
  (`<dir>/jobs.json` lists batch → languages).
- `apply` rejects a line with a reason: a placeholder lost or invented, invalid ICU, a plural form
  the language lacks or misses, a kept name changed, far too long, left in English or the wrong
  script, a word mixing Latin with Arabic/Cyrillic/Greek/Georgian letters, stray bidi marks. What
  passes: a kept name with a case ending (Czech "na iPhonu"); "Photos"/"Files" opening a sentence
  as the plain word; a short label kept as written (CPU, `{fps} fps`).
- Serbian is written in Cyrillic here; Latin answers go through `tools/scripts/i18n/sr_cyrillic.py`.
- Each `apply` rebuilds every catalog (~7 s): apply one file at a time.

## Measured cost (2026-12-02: all 50 languages × 6,129 strings)

- ~4 hours wall clock at 20 subagents at once; about 200 subagents, ~33M tokens in all.
- A haiku subagent costs ~52k tokens before it reads a word; a 3-language × 500–600-line batch ran
  125–230k tokens in all (~100 tokens per translated string, more for non-Latin scripts).
- 98–99% of lines pass `apply` first time; the rest come back in a small top-up (`batch.py` again,
  5 languages per file).
- The headless `claude -p` would be cheaper still (no agent overhead), when it is signed in.

## Lessons

- Reuse first: the memory is keyed by the English, so a sentence another app or an older commit
  (`git show <rev>:tools/i18n/tm/<code>.tsv`) has applies at zero tokens.
- Never a bigger model for the first pass. A reviewer (a stronger model reading
  `English → translation` pairs and returning only lines to change) is worth it for the languages
  the household reads: fr, ar, de, es.
- Never translate in the conversation by hand, and never feed a translator whole catalogs.
- The translator's rules and the usual rejection reasons are in `tools/i18n/translator-prompt.md`; add a
  line there when a new kind of rejection keeps coming back.

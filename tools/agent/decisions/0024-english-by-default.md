# 0024 · English by default, another language when someone asks for it

Date: 2026-12-21 · Status: accepted (owner's decision, 2026-12-21) · Replaces: the rule of
2026-12-01 that every string ships in Nextcloud's 53 languages (`tools/agent/memory/i18n.md`)

The owner, in their words: "let's support only English with the possibility for others to add other
languages; let's change the rules and keep only English by default when building, and if someone
wanted a language he would ask for it; we probably need to adjust all apps to have the possibility to
change the language globally, and for the apps that don't support the selected language, show English
by default with a notice about that." (Written "for the apps that does support"; read as "don't",
the only reading a notice makes sense with.)

Until now every string was translated into 53 languages before a change was done: a translate run
per feature, 13 MB of memory and 30 MB of catalogs in the repository, for languages nobody here reads.

## Decision

- **Building writes English.** Every visible string still goes through `t("area.what", "English")`,
  so it can be translated later. Nobody translates it unless a person asks for a language. A missing
  translation is never a failure: `i18n check` fails for a broken placeholder, an invalid
  translation, an `en.json` behind the code or a generated file out of date, and for nothing else.
- **A language is added on request**, to one app or to all: `docs/languages.md` for a person,
  the `ownwing-i18n` skill for an agent. `i18n drop <code>` takes one out again.
- **An app speaks a language when at least 80 % of its strings are translated** (`SPEAKS` in
  `tools/scripts/i18n/i18n.py`). Then `build` writes the catalog, and a string still missing shows in
  English. Below that, `build` writes none and the app stays in English, whole. A page half in one
  language reads worse than an English one, and 80 % leaves room for the strings new features bring
  between two translate runs. "An app" is what a person sees as one: its web and its server's pages
  together, or all of an extension's catalogs.
- **What an app speaks is its catalogs, said once.** `build` writes it where each reader looks:
  `apps/auth/server/src/languages.json` for the core apps, `languages` in an extension's manifest
  (BCP 47 tags; absent: English only). `/api/apps`, `/api/me` and `/api/account` carry it per app.
- **One language per person, everywhere** (the account's, as before). The phones lose their own
  switch between "Same as iPhone" and "Same as my OwnWing account": they follow the account, and
  Automatic is the device's own language, as in every browser.
- **What shows:** the language the person chose when the app speaks it (or the one it falls back to,
  `de-DE` → `de`), else English, never a third language. On Automatic, the first of the device's
  languages the app speaks, else English. An extension's screens, dates and direction follow the
  language it speaks, so a page is never half and half.
- **The notice:** in an app that lacks the chosen language, "Finance isn't in French yet. Showing
  English.", one quiet line at the foot, closed once per app and device until another language is
  chosen. It lives in the shared shell: `packages/sdk/react/src/i18n/LanguageNotice.tsx` (the core web
  apps get a copy from `build`), OwnWingUI `LanguageNotice`, Android `ui/LanguageNotice.kt`. On
  Automatic nobody asked for anything, so nothing is said; British English is served by English
  without a word.
- **The language list** offers the languages at least one app has, each with a line saying where:
  "In every app", "In every app but Finance", "Only in Photos".

## Left out

- **A percentage in the list** ("French, 92 %"): a number to interpret where a sentence says it.
- **Loading languages from outside the image** (a language pack): the pipeline already takes one
  file per language, and an install builds from its own checkout.
- **OwnWing Drive** keeps following the computer's language: it is a menu and one settings window,
  and reads no account setting.

## What happened to the 53 translations

The owner's answer, the same day: English only. Their catalogs and memory (the core's and Pomodoro's) are
gone, about 44 MB; French left last, in a commit of its own, so one revert brings it back. Every one
stays in git history, and a language somebody asks for starts from there: the memory is keyed by the
English, so each sentence that didn't change comes back at no cost
(`.claude/skills/ownwing-i18n/references/add-language.md` § One OwnWing had before).

No language ships, so the tests bring their own: the pipeline's add one to a repository made for the test
(`tools/scripts/i18n/tests/test_i18n.py` `Languages`), Pomodoro's put every English string between quotes, the
servers' write a catalog of a line or two, Android's right-to-left pictures read `hub-arabic.json`.

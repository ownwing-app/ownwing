# Languages

OwnWing comes in English, and speaks other languages where someone added them. Each person
chooses theirs once, for every app on the web, the iPhone and Android.

## Choose your language

Open OwnWing › **Settings › General › Language** (on a phone: your picture on Home, then Language).

- **Automatic** (the default) follows each browser and phone.
- Or pick a language. The list has every language at least one of your apps speaks, and says which:
  "In every app", "In every app but Sample Notes", "Only in Photos".

Dates, numbers and the start of the week follow the language too, and Arabic, Persian and Uyghur lay out
right to left.

An app that doesn't have your language shows English, and says so once at the foot of its page:
"Sample Notes isn't in French yet. Showing English." Close it and it stays closed until you choose
another language.

## See what an app speaks

The list in Settings says it. On the machine that runs OwnWing, in its folder:

```sh
tools/scripts/i18n/i18n status
```

prints, for each app, the share of its words translated into each language. A `*` marks the languages the
app speaks: an app speaks a language once 80 % of it is translated. Words still missing show in English.

## Add a language

The simplest way is to ask a coding agent (Claude Code, Codex) in OwnWing's folder: "add Italian
to OwnWing", or "add Italian to Pomodoro". It follows the same steps as below, with a small model
for the words.

By hand, for one app (leave `--app pomodoro` out for all of them), here Italian (`it`):

1. List what is missing: one line per sentence, an id then the English.

   ```sh
   tools/scripts/i18n/i18n todo it --app pomodoro > todo-it.tsv
   ```

2. Replace the English of each line with your translation, keeping the id, the tab and anything in
   `{braces}`. The lines starting with `#` say what to keep as it is.
3. Put it in. A line with a mistake (a lost `{name}`, a missing plural) is refused with the reason; the
   rest is kept.

   ```sh
   tools/scripts/i18n/i18n apply it --app pomodoro < todo-it.tsv
   ```

4. Check, then build the apps with it: `tools/scripts/i18n/i18n check`, then `./ownwing up --build`. For an
   extension, run `./ownwing ext remove <id>` and `./ownwing ext add <id>` too (its data stays), so OwnWing reads the
   languages its manifest now lists. The phones get their own words with the next build of the app.

Until December 2026 OwnWing came in 53 languages. Their translations are still in its git history, so an agent
asked for one of them starts from there and has little left to translate.

The languages OwnWing knows are in `tools/i18n/locales.json`. To take one out again:
`tools/scripts/i18n/i18n drop it`.

A new language or a better word is welcome as a pull request on
[GitHub](https://github.com/ownwing-app/ownwing), and so is an issue about a wrong one.

## In your own extension

Write every string as `t("notes.empty", "No notes yet")`; that is all English needs. When you add a
language, the same commands write its catalogs and the `languages` line of your
`ownwing-extension.json`. An extension that keeps its words some other way lists them there itself:

```json
"languages": ["fr", "pt-BR"]
```

Without that line OwnWing takes the app as English only.

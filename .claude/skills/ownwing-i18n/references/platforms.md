# The i18n runtime on each platform

Read when wiring `t()` into an app, a page or an iPhone screen, or when a runtime misbehaves.
Every runtime speaks the same ICU messages and CLDR plurals and passes `tools/i18n/tests/icu.json` and
`tools/i18n/plurals.test.json`. Putting an app into the pipeline first: [add-app.md](add-app.md).

## React + Vite (OwnWing ID's web now; Photos, Files and extensions' web apps in phase 2)

`@ownwing/sdk/i18n` (`packages/sdk/typescript/src/i18n.ts`: ICU messages, `negotiate`, `LOCALES`, Intl
helpers). Give the app `runtime` → `src/i18n/runtime.ts` in `tools/i18n/apps.json` when its Docker build
can't reach `packages/sdk/`. A small `src/i18n/index.ts` like `apps/auth/web/src/i18n/index.ts`:
`import.meta.glob` lazy catalogs, `<html lang dir>`, `initI18n()` before the first render,
`followAccount()` from `/api/me`'s `locale`.

## Node, server-rendered (Pomodoro, extensions)

`@ownwing/sdk/i18n`; catalogs bundled by esbuild through `` import(`./locales/${code}.json`) ``
(`extensions/pomodoro/src/i18n.ts`). The session keeps the claim's `locale`, a `prefs` event updates
it, else `Accept-Language`.

## Next.js (an extension's)

The same runtime, not next-intl: one message format and one API across every app, no routing
middleware or locale segments (the app's URLs stay). Give the app `runtime` → `src/i18n/runtime.ts`
in `tools/i18n/apps.json`. A server component gets a synchronous `t` from the session's language
(`cookies()`/`headers()`) plus its catalog; client components get the catalog through a provider.
next-intl would add its own message loader, request config and plugin for what is ~200 lines here.

## Rust pages (OwnWing ID's own, Photos, Files)

`ownwing::i18n` (`packages/sdk/rust/src/i18n.rs`): `Messages::load(dir)`,
`negotiate(&[claim], &accept_language(h))`,
`translator(code).t("id", "English", &[("n", 3.into())])`. The core apps don't use the SDK yet, so
give the app `"runtime": "<crate>/src/i18n.rs"` in `tools/i18n/apps.json` (a `.rs` path gets a copy of
`packages/sdk/rust/src/i18n.rs`, kept by `build`; declare it `#[allow(dead_code)] mod i18n;`). OwnWing ID's
server is the worked example: `apps/auth/server/src/lang.rs` keeps the request's language in a
task-local, so a plain `t("err.x", "English", &[])` works in any handler (catalogs in
`apps/auth/server/locales/`). Plain digits (format numbers before), whole-number plurals.

## iPhone (core modules, app id `ios`)

- OwnWingCore's own runtime, `clients/ios/Packages/OwnWingCore/Sources/OwnWingCore/I18n.swift`: a Foundation-only
  port of the TypeScript and Rust ones (ICU placeholders, plural, selectordinal, select, `#`,
  number/date, CLDR plurals), tested on Linux against the shared cases in
  `clients/ios/Packages/OwnWingCore/Tests/CoreTests/I18nTests.swift`. Not String Catalogs: Xcode's extraction
  can't run on Linux and the pipeline already speaks `t("id", "English")`.
- A global `t("ios.hub.title", "Apps", ["n": 3])`: any module imports OwnWingCore (an extension's
  package too, so core never depends on an extension and `packages/sdk/swift` stays token-only).
  `Text(t(...))`, `Button(t(...))`, `.navigationTitle(t(...))`: a `String` is shown verbatim.
- A sentence with a styled value (a bold amount): never `Text + Text` pieces, which split the
  message. OwnWingUI's
  `styledT("id", "Deduct the {fee} fee.", ["fee": x], ["fee": { $0.fontWeight(.semibold) }])`:
  one message, the placeholder's run styled (the extractor reads `styledT(` like `t(`).
- Ids `ios.<area>.<what>` (`ios.app`, `ios.settings`, `ios.ui`, `ios.core`, `ios.photos`,
  `ios.files`); an extension's module uses its own prefix in its own catalog.
- Catalogs: `clients/ios/OwnWing/Resources/Locales/<code>.json` (written by `build`, bundled as a folder
  reference by `clients/ios/project.yml`, loaded from `Bundle.main` by `I18n.catalogLoader`).
- The language is the phone's by default: `Bundle.main.preferredLocalizations` then
  `Locale.preferredLanguages`, negotiated against the 54 (`I18n.negotiate`), so iOS's per-app
  Language setting works: `CFBundleLocalizations` in `clients/ios/project.yml` lists every `bcp47` (`build`
  writes that block).
- Right to left follows SwiftUI's layout direction; use `.leading`/`.trailing` and
  `chevron.forward`/`.backward`. Dates, sizes and numbers: Foundation with `I18n.locale` (a
  `Locale`), never inside a message.
- `t` caches the language: `I18n.use(code)` pins one and clears the cache. Settings › General ›
  Language (`OwnWingLanguage`, `clients/ios/OwnWing/App/Language.swift`) opts in to the account's `locale`
  ("Same as my OwnWing account", UserDefaults `ownwing.language.source`; automatic on the account =
  the phone's): it calls `I18n.use` and `RootView` rebuilds itself once Settings closes (no
  relaunch), with `\.locale` and `\.layoutDirection` set at the root so right to left mirrors even
  on an English phone. A screen that must change at once reads `app.language.revision`.
  Extensions' `t()` follows for free.
- An extension's module has its own catalog (`I18n.register(bundle:)`): the ownwing-extension-ios
  skill, `references/languages.md`.
- Try a language in the simulator: `OWNWING_DEV_LANG=fr tools/scripts/agent/mac.sh sim --route signin`.
- Extensions' iOS packages wrap their strings the same way.

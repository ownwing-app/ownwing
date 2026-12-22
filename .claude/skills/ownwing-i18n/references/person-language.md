# The person's language

Read when an app must follow the language the person picked, or when changing how OwnWing
stores or sends it.

- OwnWing keeps one per person (`users.rs` `locale`, a BCP 47 tag from `LOCALES`; none =
  Automatic). Set at Settings › General › Language (`PUT /api/prefs {locale}`, `""` = automatic).
- Tokens carry the OIDC `locale` claim only when one is picked; every change sends a `prefs` event
  with `theme` and `locale` (`""` = automatic).
- An app shows, among the languages it speaks: the session's locale or its fallback, else English, never a
  third; without one, the first of `Accept-Language` it speaks, else English. `negotiate` in every
  runtime (`Messages::negotiate` in Rust, `I18n.negotiate` in Swift, `LanguageRules.negotiate` in Kotlin).
- Chosen but not spoken: English and the notice "Sample Notes isn't in French yet. Showing English."
  (`unspoken` says when; Automatic never does). It sits in the shared shell: a core web app's
  `App.tsx` renders `<LanguageNotice app chosen speaks />`, the extensions' web renderer does it from
  `app.languages`, the phones from `/api/apps`' `languages`. A new core web app: `notice` and
  `speaksFor` in `tools/i18n/apps.json`.
- The language list offers what at least one app speaks and says where: `offered` in
  `apps/auth/web/src/i18n/LanguageSetting.tsx`, `LanguageCoverage` (Swift), `LanguageRules.coverage` (Kotlin):
  one rule, change the three together.
- Contract for every app: `packages/contracts/auth/README.md` § Languages.
- SDKs: `ownwingLocale` and `eventAction(...).locale` (TypeScript), `Claims.locale` and
  `OwnWingEvent::Prefs { locale }` (Rust), `OwnWingToken.Claims.locale` and
  `.prefs(sub:theme:locale:)` (Swift).
- The iPhone and Android follow the account; Automatic is the phone's own language:
  [platforms.md](platforms.md) § iPhone, § Android.
- Never make the claim required, and never send a tag that isn't in `LOCALES`.

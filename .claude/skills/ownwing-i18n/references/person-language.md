# The person's language

Read when an app must follow the language the person picked, or when changing how OwnWing ID
stores or sends it.

- OwnWing ID keeps one per person (`users.rs` `locale`, a BCP 47 tag from `LOCALES`; none =
  Automatic). Set at Settings › General › Language (`PUT /api/prefs {locale}`, `""` = automatic).
- Tokens carry the OIDC `locale` claim only when one is picked; every change sends a `prefs` event
  with `theme` and `locale` (`""` = automatic).
- An app uses the session's locale, else `Accept-Language`, else English.
- Contract for every app: `packages/contracts/auth/README.md` § Languages.
- SDKs: `ownwingLocale` and `eventAction(...).locale` (TypeScript), `Claims.locale` and
  `OwnWingEvent::Prefs { locale }` (Rust), `OwnWingToken.Claims.locale` and
  `.prefs(sub:theme:locale:)` (Swift).
- The iPhone follows the phone, or the account when Settings › General › Language says so:
  [platforms.md](platforms.md) § iPhone.
- Never make the claim required, and never send a tag that isn't in `LOCALES`.

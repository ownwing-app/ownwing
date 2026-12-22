import SwiftUI
import Observation
import OwnWingCore

/// The language of the app: the one the person chose for their OwnWing account, one choice for every app on
/// the phones and the web (`OwnWingID.Account.locale`, `PUT /api/prefs {locale}`; decision 0024). Automatic
/// (none chosen) is the iPhone's own, or iOS's per-app Language setting. The app keeps it per account
/// (`AppModel.setLanguage`), so a launch starts in it before the network answers.
///
/// `t()` reads a global, so a change is applied by `use` (OwnWingCore's `I18n.use`) and the root view
/// is rebuilt from `appliedRevision`: no relaunch. The Settings screen follows `revision` at once and
/// the rest of the app when Settings closes (`flush()`), so Settings isn't torn down under the person.
@MainActor @Observable
final class OwnWingLanguage {
    static let key = "ownwing.language"

    /// The account's language as a BCP 47 tag; nil: Automatic, or nobody signed in yet.
    private(set) var chosen: String?
    /// Bumped when the choice changes (Settings follows it).
    private(set) var revision = 0
    /// What the root view is built for: catches up with `revision` when Settings closes.
    private(set) var appliedRevision = 0

    /// The language in force, among those this app has.
    var current: I18nLocale { _ = revision; return I18n.info(I18n.current.code) }
    var layoutDirection: LayoutDirection { current.rightToLeft ? .rightToLeft : .leftToRight }

    /// The account's language, as OwnWing answers it ("" or nil: Automatic).
    func use(_ tag: String?) {
        let own = I18n.match(tag).map { I18n.info($0).bcp47 }
        guard own != chosen else { return }
        chosen = own
        I18n.use(own)
        revision += 1
    }

    /// Settings closed: the rest of the app takes the new language.
    func flush() { appliedRevision = revision }

    /// What the Language row shows: the choice, not what this app makes of it.
    var summary: String {
        chosen.flatMap { I18n.match($0) }.map { I18n.info($0).name } ?? t("ios.settings.language.automatic", "Automatic")
    }
}

/// The language and its writing direction for everything below: dates and numbers follow the locale,
/// and a right-to-left language mirrors SwiftUI's layout even when the phone itself reads left to right.
struct LanguageEnvironment: ViewModifier {
    let language: OwnWingLanguage
    func body(content: Content) -> some View {
        content
            .environment(\.locale, I18n.locale)
            .environment(\.layoutDirection, language.layoutDirection)
    }
}

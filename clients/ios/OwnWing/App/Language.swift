import SwiftUI
import Observation
import OwnWingCore

/// Which language the app speaks: the iPhone's (the default, and what iOS's per-app Language setting
/// changes) or the one on the person's OwnWing account, so the web and the phone agree. The choice is
/// on this iPhone (UserDefaults); the account's language is OwnWing's (`OwnWingID.Account.locale`,
/// `PUT /api/prefs {locale}`), kept here too so the next launch starts in it before the network answers.
///
/// `t()` reads a global, so a change is applied by `apply()` (OwnWingCore's `I18n.use`) and the root view
/// is rebuilt from `appliedRevision`: no relaunch. The Settings screen follows `revision` at once and
/// the rest of the app when Settings closes (`flush()`), so Settings isn't torn down under the person.
@MainActor @Observable
final class OwnWingLanguage {
    enum Source: String { case phone, account }

    static let sourceKey = "ownwing.language.source"
    static let accountKey = "ownwing.language.account"

    private(set) var source: Source
    /// The account's language as a BCP 47 tag; nil = automatic (the phone's), or not known yet.
    private(set) var accountLocale: String?
    /// Bumped when the language in force changes (Settings follows it).
    private(set) var revision = 0
    /// What the root view is built for: catches up with `revision` when Settings closes.
    private(set) var appliedRevision = 0

    init() {
        let d = UserDefaults.standard
        source = Source(rawValue: d.string(forKey: Self.sourceKey) ?? "") ?? .phone
        accountLocale = d.string(forKey: Self.accountKey).flatMap { $0.isEmpty ? nil : $0 }
        I18n.use(code)
    }

    /// The language pinned by the account choice, else nil: the phone's own.
    var code: String? { source == .account ? I18n.match(accountLocale) : nil }
    /// The language in force (its Nextcloud code, `pt_BR`).
    var current: I18nLocale { _ = revision; return I18n.info(I18n.current.code) }
    var layoutDirection: LayoutDirection { current.rightToLeft ? .rightToLeft : .leftToRight }

    func choose(_ s: Source) {
        guard s != source else { return }
        source = s
        UserDefaults.standard.set(s.rawValue, forKey: Self.sourceKey)
        apply()
    }

    /// The account's language, as OwnWing answers it ("" or nil = automatic). Called with every
    /// account view, and after the person changes it here.
    func accountChanged(_ tag: String?) {
        let t = (tag?.isEmpty ?? true) ? nil : tag
        guard t != accountLocale else { return }
        accountLocale = t
        UserDefaults.standard.set(t ?? "", forKey: Self.accountKey)
        if source == .account { apply() }
    }

    private func apply() {
        let before = I18n.current.code
        I18n.use(code)
        if I18n.current.code != before { revision += 1 }
    }

    /// Settings closed: the rest of the app takes the new language.
    func flush() { appliedRevision = revision }

    /// What the Language row shows.
    var summary: String {
        source == .phone ? (AppleDevice.isMac ? t("ios.settings.language.same_iphone_mac", "Same as Mac") : t("ios.settings.language.same_iphone", "Same as iPhone")) : t("ios.settings.language.same_account", "Same as my OwnWing account")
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

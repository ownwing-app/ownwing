import Foundation

/// Which apps have each language (decision 0024): the picker's list and the "isn't in French yet" notice.
/// The web's `offered` (apps/auth/web/src/i18n/LanguageSetting.tsx) and Android's `LanguageRules.coverage` follow the same rule.
public enum LanguageCoverage {
    /// An app and what it speaks: this app's own catalogs, or what OwnWing says of an extension.
    public struct App: Sendable {
        public let name: String
        let speaks: @Sendable (String) -> Bool
        public init(name: String, speaks: @escaping @Sendable (String) -> Bool) { self.name = name; self.speaks = speaks }
        /// `tags`: `languages` in `/api/apps`.
        public init(name: String, tags: [String]) { self.init(name: name, speaks: I18n.speaksTags(tags)) }
    }

    public struct Offer: Sendable, Equatable, Identifiable {
        public let language: I18nLocale
        public let has: [String]
        public let lacks: [String]
        public var id: String { language.bcp47 }

        /// The line under a language: which apps have it, or the few that don't.
        public var summary: String {
            if lacks.isEmpty { return t("ios.settings.language.every", "In every app") }
            if has.isEmpty { return t("ios.settings.language.none", "In no app yet: they show English") }
            func list(_ names: [String]) -> String { names.formatted(.list(type: .and).locale(I18n.locale)) }
            return lacks.count <= has.count
                ? t("ios.settings.language.but", "In every app but {apps}", ["apps": list(lacks)])
                : t("ios.settings.language.only", "Only in {apps}", ["apps": list(has)])
        }
    }

    /// The languages to offer: English, those at least one app has, and the one already chosen.
    public static func offered(_ apps: [App], chosen: String?) -> [Offer] {
        I18n.locales.compactMap { l in
            let lacks = apps.filter { I18n.unspoken(l.bcp47, speaks: $0.speaks) != nil }.map(\.name)
            let offer = Offer(language: l, has: apps.map(\.name).filter { !lacks.contains($0) }, lacks: lacks)
            let someApp = apps.contains { $0.speaks(l.code) }
            return l.code == I18n.sourceLocale || l.bcp47 == chosen || someApp ? offer : nil
        }
    }

    /// The notice for an app that lacks the chosen language; nil when it has it, or none was chosen.
    public static func notice(app: String, chosen: String?, speaks: (String) -> Bool = I18n.speaks) -> (tag: String, text: String)? {
        guard let l = I18n.unspoken(chosen, speaks: speaks) else { return nil }
        // named in the language the sentence is in: English while nobody has translated it
        let sentence = I18n.current.catalog["language.notice"] == nil ? Locale(identifier: "en") : I18n.locale
        let name = sentence.localizedString(forIdentifier: l.bcp47) ?? l.name
        return (l.bcp47, t("language.notice", "{app} isn’t in {language} yet. Showing English.", ["app": app, "language": name]))
    }
}

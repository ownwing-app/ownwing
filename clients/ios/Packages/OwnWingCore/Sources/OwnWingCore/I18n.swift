// OwnWing's translation runtime for the iPhone: ICU MessageFormat (the part OwnWing uses) over the
// flat JSON catalogs `tools/scripts/i18n/i18n build` writes (tools/i18n/apps.json, app "ios"). A Swift port of
// packages/sdk/typescript/src/i18n.ts and packages/sdk/rust/src/i18n.rs, Foundation only, so it builds and is tested
// on Linux against the shared cases (tools/i18n/tests/icu.json, tools/i18n/plurals.test.json).
//
//   Text(t("ios.hub.title", "Apps"))
//   Text(t("ios.files.count", "{count, plural, one {# file} other {# files}}", ["count": 3]))
//
// The English sits in the code: `tools/scripts/i18n/i18n extract` copies it into the catalog's en.json, and
// it is what shows when a language has no translation for that id yet. Never put a date, size or
// number in a message as text: format it with `I18n.locale` (a Foundation Locale) and pass the result.
// The language is the one chosen for the person's OwnWing account, else the phone's (the per-app
// Language setting in iOS Settings, else the system list), among those this app has a catalog for. The ownwing-i18n skill explains the whole system.
import Foundation

public struct I18nLocale: Sendable, Equatable {
    public let code: String      // Nextcloud's code, the catalog's file name: "pt_BR"
    public let bcp47: String     // "pt-BR": Foundation's Locale, <html lang>, the OIDC `locale` claim
    public let name: String      // the language's own name
    public let rightToLeft: Bool
    public let fallback: String?
    public let aliases: [String]
}

public enum I18n {
    // <locales> written by tools/scripts/i18n/i18n build from tools/i18n/locales.json: code, BCP 47, native name, direction, fallback, aliases
    private static let TABLE: [(String, String, String, String, String, String)] = [
        ("en", "en", "English", "ltr", "", "en-us"),
        ("ar", "ar", "العربية", "rtl", "en", ""),
        ("ast", "ast", "Asturianu", "ltr", "en", ""),
        ("be", "be", "Беларуская", "ltr", "en", ""),
        ("bg", "bg", "Български", "ltr", "en", ""),
        ("ca", "ca", "Català", "ltr", "en", ""),
        ("cs", "cs", "Čeština", "ltr", "en", ""),
        ("da", "da", "Dansk", "ltr", "en", ""),
        ("de", "de", "Deutsch (Du)", "ltr", "en", ""),
        ("de_DE", "de-DE", "Deutsch (Sie)", "ltr", "de", ""),
        ("el", "el", "Ελληνικά", "ltr", "en", ""),
        ("en_GB", "en-GB", "English (UK)", "ltr", "en", "en-au en-nz en-ie en-za en-in"),
        ("es", "es", "Español", "ltr", "en", ""),
        ("es_MX", "es-MX", "Español (México)", "ltr", "es", "es-419 es-us es-ar es-co es-cl es-pe es-ve"),
        ("et_EE", "et-EE", "Eesti", "ltr", "en", "et"),
        ("eu", "eu", "Euskara", "ltr", "en", ""),
        ("fa", "fa", "فارسی", "rtl", "en", ""),
        ("fi", "fi", "Suomi", "ltr", "en", ""),
        ("fr", "fr", "Français", "ltr", "en", ""),
        ("ga", "ga", "Gaeilge", "ltr", "en", ""),
        ("gl", "gl", "Galego", "ltr", "en", ""),
        ("hr", "hr", "Hrvatski", "ltr", "en", ""),
        ("hu", "hu", "Magyar", "ltr", "en", ""),
        ("id", "id", "Bahasa Indonesia", "ltr", "en", "in"),
        ("is", "is", "Íslenska", "ltr", "en", ""),
        ("it", "it", "Italiano", "ltr", "en", ""),
        ("ja", "ja", "日本語", "ltr", "en", ""),
        ("ka", "ka", "ქართული", "ltr", "en", ""),
        ("ko", "ko", "한국어", "ltr", "en", ""),
        ("lo", "lo", "ລາວ", "ltr", "en", ""),
        ("lt_LT", "lt-LT", "Lietuvių", "ltr", "en", "lt"),
        ("mk", "mk", "Македонски", "ltr", "en", ""),
        ("mn", "mn", "Монгол", "ltr", "en", ""),
        ("nb", "nb", "Norsk bokmål", "ltr", "en", "no nn"),
        ("nl", "nl", "Nederlands", "ltr", "en", ""),
        ("pl", "pl", "Polski", "ltr", "en", ""),
        ("pt_BR", "pt-BR", "Português (Brasil)", "ltr", "en", "pt"),
        ("pt_PT", "pt-PT", "Português (Portugal)", "ltr", "pt_BR", "pt-ao pt-mz"),
        ("ro", "ro", "Română", "ltr", "en", ""),
        ("ru", "ru", "Русский", "ltr", "en", ""),
        ("sk", "sk", "Slovenčina", "ltr", "en", ""),
        ("sl", "sl", "Slovenščina", "ltr", "en", ""),
        ("sr", "sr", "Српски", "ltr", "en", ""),
        ("sv", "sv", "Svenska", "ltr", "en", ""),
        ("sw", "sw", "Kiswahili", "ltr", "en", ""),
        ("th", "th", "ไทย", "ltr", "en", ""),
        ("tr", "tr", "Türkçe", "ltr", "en", ""),
        ("ug", "ug", "ئۇيغۇرچە", "rtl", "en", ""),
        ("uk", "uk", "Українська", "ltr", "en", ""),
        ("uz", "uz", "Oʻzbekcha", "ltr", "en", ""),
        ("vi", "vi", "Tiếng Việt", "ltr", "en", ""),
        ("zh_CN", "zh-Hans-CN", "简体中文", "ltr", "en", "zh-cn zh-sg zh-hans zh"),
        ("zh_HK", "zh-Hant-HK", "繁體中文（香港）", "ltr", "zh_TW", "zh-hk zh-mo"),
        ("zh_TW", "zh-Hant-TW", "繁體中文（台灣）", "ltr", "en", "zh-tw zh-hant"),
    ]
    // </locales>

    /// Every language OwnWing knows, English first (the source); `spoken` are the ones this app has.
    public static let locales: [I18nLocale] = TABLE.map { c in
        I18nLocale(code: c.0, bcp47: c.1, name: c.2, rightToLeft: c.3 == "rtl" || mirrored,
                   fallback: c.4.isEmpty ? nil : c.4, aliases: c.5.isEmpty ? [] : c.5.split(separator: " ").map(String.init))
    }
    public static let sourceLocale = "en"
    /// `OWNWING_DEV_RTL=1` in a Debug build: every language reads right to left, to see the screens mirrored in English.
    private static let mirrored: Bool = {
        #if DEBUG
        ProcessInfo.processInfo.environment["OWNWING_DEV_RTL"] == "1"
        #else
        false
        #endif
    }()

    private static let byTag: [String: String] = {
        var m: [String: String] = [:]
        for l in locales { for k in [l.code, l.bcp47] + l.aliases { m[k.replacingOccurrences(of: "_", with: "-").lowercased()] = l.code } }
        return m
    }()

    /// A language by its code (`pt_BR`); English for anything unknown.
    public static func info(_ code: String?) -> I18nLocale {
        locales.first { $0.code == code } ?? locales[0]
    }

    /// The supported language a BCP 47 tag (or a code) picks, or nil: `de-AT` → `de`, `zh-Hant` →
    /// `zh_TW`, `pt` → `pt_BR`, `de-DE` → `de_DE`.
    public static func match(_ tag: String?) -> String? {
        guard let tag else { return nil }
        var t = Substring(tag.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: "_", with: "-").lowercased())
        // drop -u- / -t- / -x- extensions ("ar-u-nu-latn")
        for ext in ["-u-", "-t-", "-x-"] { if let r = t.range(of: ext) { t = t[..<r.lowerBound] } }
        while !t.isEmpty {
            if let hit = byTag[String(t)] { return hit }
            guard let cut = t.lastIndex(of: "-") else { break }
            t = t[..<cut]
        }
        return nil
    }

    /// Which languages this app speaks besides English, by code: the catalogs in its bundle (the
    /// pipeline writes one only once enough of the app is translated). Tests may replace it.
    nonisolated(unsafe) public static var speaks: @Sendable (String) -> Bool = { code in
        Bundle.main.url(forResource: code, withExtension: "json", subdirectory: "Locales") != nil
    }
    /// Those languages, English first.
    public static var spoken: [I18nLocale] { locales.filter { $0.code == sourceLocale || speaks($0.code) } }

    /// A language, else the one it falls back to (`de_DE` → `de`), else English: the first the app speaks.
    private static func nearest(_ code: String, _ speaks: (String) -> Bool) -> String {
        var c: String? = code
        while let now = c, now != sourceLocale {
            if speaks(now) { return now }
            c = info(now).fallback
        }
        return sourceLocale
    }

    /// The language to show. `chosen`: the person's own (the account's `locale`, a BCP 47 tag): that one, or
    /// English when the app doesn't speak it, never a third. None chosen (Automatic): the first of
    /// `asked` (the phone's languages) the app speaks, else English.
    public static func negotiate(chosen: String?, asked: [String], speaks: (String) -> Bool = I18n.speaks) -> String {
        if let own = match(chosen) { return nearest(own, speaks) }
        for code in asked.compactMap({ match($0) }) {
            let near = nearest(code, speaks)
            if near != sourceLocale || code.hasPrefix("en") { return near }
        }
        return sourceLocale
    }

    /// The language the person chose that isn't spoken here (English shows, with a notice), or nil.
    /// Automatic is no choice, and a kind of English is served by English.
    public static func unspoken(_ chosen: String?, speaks: (String) -> Bool = I18n.speaks) -> I18nLocale? {
        guard let own = match(chosen), !own.hasPrefix("en"), nearest(own, speaks) == sourceLocale else { return nil }
        return info(own)
    }

    /// The same from a list of BCP 47 tags: what OwnWing says an extension speaks (`languages` in `/api/apps`).
    public static func speaksTags(_ tags: [String]) -> @Sendable (String) -> Bool { { tags.contains(info($0).bcp47) } }

    /// The language an app that speaks `tags` (besides English) shows this person: an extension's screens.
    public static func language(among tags: [String]) -> I18nLocale {
        info(negotiate(chosen: chosen, asked: phoneLanguages, speaks: speaksTags(tags)))
    }

    /// The phone's languages, most wanted first: the app's own (iOS Settings › OwnWing › Language),
    /// then the system list.
    public static var phoneLanguages: [String] { Bundle.main.preferredLocalizations + Locale.preferredLanguages }

    // MARK: the current language

    /// Where a language's catalog comes from: the app bundle's `Locales/<code>.json` (the pipeline's
    /// output, bundled by clients/ios/project.yml). Tests and previews may replace it.
    nonisolated(unsafe) public static var catalogLoader: @Sendable (String) -> [String: String]? = { code in
        guard let url = Bundle.main.url(forResource: code, withExtension: "json", subdirectory: "Locales"),
              let data = try? Data(contentsOf: url) else { return nil }
        return try? JSONDecoder().decode([String: String].self, from: data)
    }

    nonisolated(unsafe) private static var extraBundles: [(bundle: Bundle, folder: String)] = []

    /// Let a package bring its own catalogs (an extension's module: core never depends on it). The
    /// bundle holds `<folder>/<code>.json` like the app's; its ids must not collide with another's
    /// (`<id>.ios.…`). Call it from the module's `register()`, before the first `t()`; the
    /// language is read again afterwards.
    public static func register(bundle: Bundle, folder: String = "Locales") {
        lock.lock(); defer { lock.unlock() }
        if !extraBundles.contains(where: { $0.bundle == bundle && $0.folder == folder }) { extraBundles.append((bundle, folder)) }
        cached = nil
    }

    /// The app's catalog for a language, plus every registered package's.
    static func loadCatalog(_ code: String) -> [String: String] {
        lock.lock(); let extras = extraBundles; lock.unlock()
        var out = catalogLoader(code) ?? [:]
        for e in extras {
            guard let url = e.bundle.url(forResource: code, withExtension: "json", subdirectory: e.folder),
                  let data = try? Data(contentsOf: url),
                  let more = try? JSONDecoder().decode([String: String].self, from: data) else { continue }
            out.merge(more) { mine, _ in mine }
        }
        return out
    }

    private static let lock = NSLock()
    nonisolated(unsafe) private static var picked: String?
    nonisolated(unsafe) private static var cached: Translator?

    /// The language the person chose (`use`), whether this app speaks it or not; nil: Automatic.
    public static var chosen: String? { lock.lock(); defer { lock.unlock() }; return picked }

    /// The translator for the language in force (negotiated once, then kept).
    public static var current: Translator {
        lock.lock()
        if let cached { lock.unlock(); return cached }
        let own = picked
        lock.unlock()
        let code = negotiate(chosen: own, asked: phoneLanguages)
        // built outside the lock: loading the catalogs takes it again (NSLock is not recursive, so
        // building under it deadlocked the app's launch in every language but English)
        let tr = Translator(code: code)
        lock.lock(); defer { lock.unlock() }
        if let cached { return cached }
        cached = tr
        return tr
    }

    /// The language the person chose (their OwnWing account's; tests, a dev route); nil: Automatic, the phone's.
    public static func use(_ code: String?) {
        lock.lock(); defer { lock.unlock() }
        picked = match(code).map { info($0).bcp47 }
        cached = nil
    }

    /// The Foundation locale of the current language, for dates, sizes and numbers.
    public static var locale: Locale { current.foundationLocale }
}

/// The message for `id` in the current language, else the English given here; ICU placeholders
/// filled from `vars` (Int, Double, String, Date).
public func t(_ id: String, _ english: String, _ vars: [String: Any] = [:]) -> String {
    I18n.current.t(id, english, vars)
}

/// One message cut into runs, for a sentence whose placeholder values are styled apart (a bold
/// amount in a sentence). The whole sentence stays one translatable message: the values named in
/// `styled` (strings) are marked while it is formatted, and each comes back as its own run with its
/// placeholder name, so the order of the words is the translator's. OwnWingUI's `styledT` turns the runs
/// into one SwiftUI `Text`.
public func tSegments(_ id: String, _ english: String, _ vars: [String: Any] = [:], styled: Set<String>) -> [(text: String, key: String?)] {
    let open: Character = "\u{E000}", close: Character = "\u{E001}", sep: Character = "\u{E002}"
    var marked = vars
    for k in styled { marked[k] = "\(open)\(k)\(sep)\(vars[k] ?? "")\(close)" }
    var out: [(text: String, key: String?)] = []
    var buf = "", key: String? = nil
    let chars = Array(t(id, english, marked))
    var i = 0
    while i < chars.count {
        let c = chars[i]
        if c == open, key == nil {
            if !buf.isEmpty { out.append((buf, nil)); buf = "" }
            var j = i + 1, name = ""
            while j < chars.count, chars[j] != sep { name.append(chars[j]); j += 1 }
            key = name; i = j + 1
        } else if c == close, key != nil {
            out.append((buf, key)); buf = ""; key = nil; i += 1
        } else { buf.append(c); i += 1 }
    }
    if !buf.isEmpty { out.append((buf, nil)) }
    return out
}

public final class Translator: @unchecked Sendable {
    public let code: String
    public let bcp47: String
    public let rightToLeft: Bool
    public let foundationLocale: Locale
    let catalog: [String: String]
    private let lock = NSLock()
    private var parsedCache: [String: [Node]] = [:]
    private let numberFormatter: NumberFormatter

    public init(code: String, catalog: [String: String]? = nil) {
        let info = I18n.info(code)
        self.code = info.code
        self.bcp47 = info.bcp47
        self.rightToLeft = info.rightToLeft
        self.foundationLocale = Locale(identifier: info.bcp47)
        self.catalog = catalog ?? (info.code == I18n.sourceLocale ? [:] : I18n.loadCatalog(info.code))
        numberFormatter = NumberFormatter()
        numberFormatter.locale = foundationLocale
        numberFormatter.numberStyle = .decimal
    }

    public func t(_ id: String, _ english: String, _ vars: [String: Any] = [:]) -> String {
        if let own = catalog[id], let out = try? format(own, vars) { return out }
        return (try? format(english, vars)) ?? english
    }

    /// Formats one message; throws when the message itself is malformed.
    public func format(_ message: String, _ vars: [String: Any] = [:]) throws -> String {
        lock.lock()
        let cachedNodes = parsedCache[message]
        lock.unlock()
        let nodes: [Node]
        if let cachedNodes { nodes = cachedNodes } else {
            var parser = Parser(message)
            nodes = try parser.parse()
            lock.lock(); parsedCache[message] = nodes; lock.unlock()
        }
        return render(nodes, vars, nil)
    }

    // MARK: ICU

    indirect enum Node {
        case text(String)
        case arg(name: String, kind: String?, style: String?)
        case plural(name: String, ordinal: Bool, offset: Double, opts: [(String, [Node])])
        case select(name: String, opts: [(String, [Node])])
        case hash
    }

    public struct MessageError: Error, CustomStringConvertible {
        public let description: String
    }

    private static func number(_ v: Any?) -> Double? {
        switch v {
        case let n as Int: return Double(n)
        case let n as Double: return n
        case let n as Float: return Double(n)
        case let n as Int64: return Double(n)
        case let n as UInt64: return Double(n)
        case let n as UInt: return Double(n)
        case let n as NSNumber: return n.doubleValue
        default: return nil
        }
    }

    private static func numText(_ n: Double) -> String {
        n.rounded() == n && abs(n) < 1e15 ? String(Int64(n)) : String(n)
    }

    private func formatted(_ n: Double, style: String? = nil) -> String {
        switch style {
        case "percent":
            let f = NumberFormatter(); f.locale = foundationLocale; f.numberStyle = .percent
            return f.string(from: NSNumber(value: n)) ?? String(n)
        case "integer":
            let f = NumberFormatter(); f.locale = foundationLocale; f.numberStyle = .decimal; f.maximumFractionDigits = 0
            return f.string(from: NSNumber(value: n)) ?? String(n)
        default:
            return numberFormatter.string(from: NSNumber(value: n)) ?? String(n)
        }
    }

    private func render(_ nodes: [Node], _ vars: [String: Any], _ hash: Double?) -> String {
        var out = ""
        for n in nodes {
            switch n {
            case .text(let s): out += s
            case .hash: out += hash.map { formatted($0) } ?? "#"
            case .arg(let name, let kind, let style):
                guard let v = vars[name] else { out += "{\(name)}"; continue }
                if kind == "number" {
                    out += formatted(Self.number(v) ?? Double("\(v)") ?? 0, style: style)
                } else if kind == "date" || kind == "time" {
                    let f = DateFormatter()
                    f.locale = foundationLocale
                    let s: DateFormatter.Style
                    switch style ?? "medium" {
                    case "short": s = .short
                    case "long": s = .long
                    case "full": s = .full
                    default: s = .medium
                    }
                    f.dateStyle = kind == "date" ? s : .none
                    f.timeStyle = kind == "time" ? s : .none
                    if let d = v as? Date { out += f.string(from: d) }
                    else if let ms = Self.number(v) { out += f.string(from: Date(timeIntervalSince1970: ms / 1000)) }
                } else if let num = Self.number(v) {
                    out += formatted(num)
                } else {
                    let s = "\(v)"
                    out += rightToLeft ? "\u{2068}\(s)\u{2069}" : s
                }
            case .select(let name, let opts):
                let key: String
                if let v = vars[name] { key = Self.number(v).map { Self.numText($0) } ?? "\(v)" } else { key = "undefined" }
                let branch = opts.first { $0.0 == key } ?? opts.first { $0.0 == "other" }
                out += render(branch?.1 ?? [], vars, hash)
            case .plural(let name, let ordinal, let offset, let opts):
                let v = Self.number(vars[name]) ?? Double("\(vars[name] ?? "")") ?? .nan
                let k = v - offset
                let cat = ordinal ? Plural.ordinal(code, k) : Plural.cardinal(code, k)
                let branch = opts.first { $0.0 == "=" + Self.numText(v) } ?? opts.first { $0.0 == cat } ?? opts.first { $0.0 == "other" }
                out += render(branch?.1 ?? [], vars, k)
            }
        }
        return out
    }

    struct Parser {
        let s: [Character]
        var i = 0
        init(_ src: String) { s = Array(src) }

        func fail(_ why: String) -> MessageError { MessageError(description: "\(why) at \(i) in \(String(s).debugDescription)") }
        mutating func ws() { while i < s.count, s[i].isWhitespace { i += 1 } }
        mutating func word() throws -> String {
            let start = i
            while i < s.count, s[i].isLetter || s[i].isNumber || s[i] == "_" || s[i] == "-" { i += 1 }
            if i == start { throw fail("a name expected") }
            return String(s[start..<i])
        }
        mutating func expect(_ c: Character) throws {
            if i >= s.count || s[i] != c { throw fail("\"\(c)\" expected") }
            i += 1
        }

        mutating func parse() throws -> [Node] {
            let out = try message(inPlural: false, nested: false)
            if i < s.count { throw fail("unmatched }") }
            return out
        }

        mutating func message(inPlural: Bool, nested: Bool) throws -> [Node] {
            var out: [Node] = []
            var text = ""
            while i < s.count {
                let c = s[i]
                if c == "'" {
                    let n: Character? = i + 1 < s.count ? s[i + 1] : nil
                    if n == "'" { text.append("'"); i += 2 }
                    else if n == "{" || n == "}" || n == "|" || (inPlural && n == "#") {
                        i += 1
                        while true {
                            if i >= s.count { throw fail("unclosed quote") }
                            if s[i] == "'" {
                                if i + 1 < s.count, s[i + 1] == "'" { text.append("'"); i += 2; continue }
                                i += 1
                                break
                            }
                            text.append(s[i]); i += 1
                        }
                    } else { text.append("'"); i += 1 }
                } else if c == "{" {
                    if !text.isEmpty { out.append(.text(text)); text = "" }
                    i += 1
                    out.append(try argument(inPlural: inPlural))
                } else if c == "}" {
                    if !nested { throw fail("unmatched }") }
                    break
                } else if c == "#" && inPlural {
                    if !text.isEmpty { out.append(.text(text)); text = "" }
                    out.append(.hash)
                    i += 1
                } else { text.append(c); i += 1 }
            }
            if !text.isEmpty { out.append(.text(text)) }
            return out
        }

        mutating func argument(inPlural: Bool) throws -> Node {
            ws()
            let name = try word()
            ws()
            if i < s.count, s[i] == "}" { i += 1; return .arg(name: name, kind: nil, style: nil) }
            try expect(",")
            ws()
            let type = try word()
            ws()
            if type == "number" || type == "date" || type == "time" {
                var style: String?
                if i < s.count, s[i] == "," {
                    i += 1
                    guard let end = s[i...].firstIndex(of: "}") else { throw fail("} expected") }
                    style = String(s[i..<end]).trimmingCharacters(in: .whitespaces)
                    i = end
                }
                try expect("}")
                return .arg(name: name, kind: type, style: style)
            }
            if type != "plural" && type != "selectordinal" && type != "select" { throw fail("unknown type \"\(type)\"") }
            try expect(",")
            ws()
            var offset = 0.0
            if type != "select", String(s[i...].prefix(7)) == "offset:" {
                i += 7
                ws()
                offset = Double(try word()) ?? 0
                ws()
            }
            var opts: [(String, [Node])] = []
            while i < s.count, s[i] != "}" {
                var key: String
                if s[i] == "=" { i += 1; key = "=" + (try word()) } else { key = try word() }
                ws()
                try expect("{")
                if opts.contains(where: { $0.0 == key }) { throw fail("\"\(key)\" twice") }
                opts.append((key, try message(inPlural: inPlural || type != "select", nested: true)))
                try expect("}")
                ws()
            }
            try expect("}")
            if !opts.contains(where: { $0.0 == "other" }) { throw fail("\(type) without \"other\"") }
            return type == "select" ? .select(name: name, opts: opts) : .plural(name: name, ordinal: type == "selectordinal", offset: offset, opts: opts)
        }
    }

    /// The placeholders a message uses (`#` excluded), for checks and tests.
    public static func args(of message: String) throws -> [String] {
        var out = Set<String>()
        func walk(_ ns: [Node]) {
            for n in ns {
                switch n {
                case .text, .hash: break
                case .arg(let name, _, _): out.insert(name)
                case .plural(let name, _, _, let opts): out.insert(name); opts.forEach { walk($0.1) }
                case .select(let name, let opts): out.insert(name); opts.forEach { walk($0.1) }
                }
            }
        }
        var p = Parser(message)
        walk(try p.parse())
        return out.sorted()
    }

    /// Whether a message is valid ICU.
    public static func isValid(_ message: String) -> Bool {
        var p = Parser(message)
        return (try? p.parse()) != nil
    }
}

/// CLDR plural categories (the rules of tools/i18n/locales.json's languages; checked against Node's Intl
/// in tools/i18n/plurals.test.json).
public enum Plural {
    /// The cardinal category of a number (whole numbers; a fraction is "other").
    public static func cardinal(_ code: String, _ x: Double) -> String {
        if x.isNaN || x.rounded() != x || x < 0 { return "other" }
        let n = UInt64(x)
        let (m10, m100) = (n % 10, n % 100)
        let million = n != 0 && n % 1_000_000 == 0
        let lang = code.split(separator: "_").first.map(String.init) ?? code
        if code == "pt_PT" { return n == 1 ? "one" : million ? "many" : "other" }
        switch lang {
        case "ja", "ko", "zh", "th", "vi", "id", "lo": return "other"
        case "fr", "pt": return n <= 1 ? "one" : million ? "many" : "other"
        case "es", "it", "ca": return n == 1 ? "one" : million ? "many" : "other"
        case "ar":
            if n == 0 { return "zero" }
            if n == 1 { return "one" }
            if n == 2 { return "two" }
            if (3...10).contains(m100) { return "few" }
            if (11...99).contains(m100) { return "many" }
            return "other"
        case "ga":
            switch n {
            case 1: return "one"
            case 2: return "two"
            case 3...6: return "few"
            case 7...10: return "many"
            default: return "other"
            }
        case "ru", "uk", "be":
            if m10 == 1 && m100 != 11 { return "one" }
            if (2...4).contains(m10) && !(12...14).contains(m100) { return "few" }
            return "many"
        case "pl":
            if n == 1 { return "one" }
            if (2...4).contains(m10) && !(12...14).contains(m100) { return "few" }
            return "many"
        case "cs", "sk": return n == 1 ? "one" : (2...4).contains(n) ? "few" : "other"
        case "hr", "sr":
            if m10 == 1 && m100 != 11 { return "one" }
            if (2...4).contains(m10) && !(12...14).contains(m100) { return "few" }
            return "other"
        case "sl": return m100 == 1 ? "one" : m100 == 2 ? "two" : (m100 == 3 || m100 == 4) ? "few" : "other"
        case "lt":
            if (11...19).contains(m100) { return "other" }
            if m10 == 1 { return "one" }
            if (2...9).contains(m10) { return "few" }
            return "other"
        case "ro":
            if n == 1 { return "one" }
            if n == 0 || (1...19).contains(m100) { return "few" }
            return "other"
        case "is", "mk": return m10 == 1 && m100 != 11 ? "one" : "other"
        case "fa": return n <= 1 ? "one" : "other"
        default: return n == 1 ? "one" : "other"
        }
    }

    /// The ordinal category: English's one/two/few, every other language "other".
    public static func ordinal(_ code: String, _ x: Double) -> String {
        guard code == "en" || code == "en_GB", x >= 0, x.rounded() == x else { return "other" }
        let n = UInt64(x)
        let (m10, m100) = (n % 10, n % 100)
        if m10 == 1 && m100 != 11 { return "one" }
        if m10 == 2 && m100 != 12 { return "two" }
        if m10 == 3 && m100 != 13 { return "few" }
        return "other"
    }
}

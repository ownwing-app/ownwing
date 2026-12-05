import Foundation

/// Display formatting shared by every module, so numbers read the same everywhere. Everything
/// follows the person's language (`I18n.locale`); English keeps its Canadian money style.
public enum Format {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var numberFormatters: [String: NumberFormatter] = [:]

    private static func formatter(_ key: String, _ make: () -> NumberFormatter) -> NumberFormatter {
        lock.lock(); defer { lock.unlock() }
        let k = "\(I18n.current.code)|\(key)"
        if let f = numberFormatters[k] { return f }
        let f = make()
        numberFormatters[k] = f
        return f
    }

    /// Money's locale: the person's, but English stays en_CA ("$1,234.56", not "CA$1,234.56").
    static var moneyLocale: Locale { I18n.current.code == "en" ? Locale(identifier: "en_CA") : I18n.locale }

    /// A plain number in the person's digits and separators: `digits` decimals at most, `minDigits` at least.
    public static func number(_ v: Double, digits: Int = 0, minDigits: Int = 0, integerDigits: Int = 1) -> String {
        formatter("n\(digits)-\(minDigits)-\(integerDigits)") {
            let f = NumberFormatter()
            f.locale = I18n.locale
            f.numberStyle = .decimal
            f.maximumFractionDigits = digits
            f.minimumFractionDigits = minDigits
            f.minimumIntegerDigits = integerDigits
            return f
        }.string(from: NSNumber(value: v)) ?? String(v)
    }

    /// Integer cents → "$1,234.56" (CAD) or "US$1,234.56". `whole` drops the cents.
    public static func money(_ cents: Int, currency: String = "CAD", whole: Bool = false) -> String {
        moneyAmount(Double(cents) / 100, currency: currency, minFraction: whole ? 0 : 2, maxFraction: whole ? 0 : 2)
    }

    private static func moneyAmount(_ v: Double, currency: String, minFraction: Int, maxFraction: Int) -> String {
        formatter("m\(currency)-\(minFraction)-\(maxFraction)") {
            let f = NumberFormatter()
            f.numberStyle = .currency
            f.locale = moneyLocale
            f.currencyCode = currency
            f.maximumFractionDigits = maxFraction
            f.minimumFractionDigits = minFraction
            return f
        }.string(from: NSNumber(value: v)) ?? "\(v) \(currency)"
    }

    /// Compact money for tiles: $12.3k, $1.2M (the unit's place is the language's).
    public static func moneyShort(_ cents: Int, currency: String = "CAD") -> String {
        let v = Double(cents) / 100
        let a = abs(v)
        if a >= 1_000_000 { return t("ios.core.money_millions", "{amount}M", ["amount": moneyAmount(v / 1_000_000, currency: currency, minFraction: 0, maxFraction: 1)]) }
        if a >= 10_000 { return t("ios.core.money_thousands", "{amount}k", ["amount": moneyAmount(v / 1_000, currency: currency, minFraction: 0, maxFraction: 1)]) }
        return money(cents, currency: currency, whole: a >= 1000)
    }

    /// Bytes → "1.5 GB" (decimal units, like the web apps), in the person's language; nothing is
    /// "0 bytes", never Foundation's spelled-out "Zero kB".
    public static func bytes(_ b: Double) -> String {
        Int64(b.rounded()).formatted(.byteCount(style: .decimal, spellsOutZero: false).locale(I18n.locale))
    }

    /// MB/s → "12.3 MB/s", "800 KB/s".
    public static func rate(_ mbPerSec: Double) -> String {
        if mbPerSec >= 100 { return t("ios.core.rate_mb", "{n} MB/s", ["n": number(mbPerSec)]) }
        if mbPerSec >= 1 { return t("ios.core.rate_mb", "{n} MB/s", ["n": number(mbPerSec, digits: 1, minDigits: 1)]) }
        return t("ios.core.rate_kb", "{n} KB/s", ["n": number(mbPerSec * 1000)])
    }

    public static func percent(_ fraction: Double, digits: Int = 0) -> String {
        formatter("p\(digits)") {
            let f = NumberFormatter()
            f.locale = I18n.locale
            f.numberStyle = .percent
            f.maximumFractionDigits = digits
            f.minimumFractionDigits = digits
            return f
        }.string(from: NSNumber(value: fraction)) ?? "\(fraction * 100)%"
    }

    /// Seconds → "2h 05m", "45m", "30s".
    public static func duration(_ seconds: Int) -> String {
        let h = seconds / 3600, m = (seconds % 3600) / 60
        if h > 0 { return t("ios.core.duration_hm", "{h}h {m}m", ["h": number(Double(h)), "m": number(Double(m), integerDigits: 2)]) }
        if m > 0 { return t("ios.core.duration_m", "{m}m", ["m": number(Double(m))]) }
        return t("ios.core.duration_s", "{s}s", ["s": number(Double(seconds))])
    }

    /// Uptime → "12d 4h".
    public static func uptime(_ seconds: Double) -> String {
        let s = Int(seconds)
        let d = s / 86400, h = (s % 86400) / 3600, m = (s % 3600) / 60
        if d > 0 { return t("ios.core.uptime_dh", "{d}d {h}h", ["d": number(Double(d)), "h": number(Double(h))]) }
        if h > 0 { return t("ios.core.uptime_hm", "{h}h {m}m", ["h": number(Double(h)), "m": number(Double(m))]) }
        return t("ios.core.duration_m", "{m}m", ["m": number(Double(m))])
    }

    // MARK: dates

    public static func day(_ iso: String) -> Date? {
        let f = DateFormatter()
        f.calendar = Calendar(identifier: .gregorian)
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = .current  // the phone's own zone (the server follows OWNWING_TZ)
        f.dateFormat = "yyyy-MM-dd"
        return f.date(from: String(iso.prefix(10)))
    }

    public static func timestamp(_ iso: String) -> Date? {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let d = f.date(from: iso) { return d }
        f.formatOptions = [.withInternetDateTime]
        return f.date(from: iso)
    }

    /// "Nov 29" this year, "Nov 29, 2025" otherwise.
    public static func shortDay(_ date: Date, now: Date = Date()) -> String {
        let f = DateFormatter()
        f.locale = I18n.locale
        let cal = Calendar(identifier: .gregorian)
        f.setLocalizedDateFormatFromTemplate(cal.component(.year, from: date) == cal.component(.year, from: now) ? "MMMd" : "yMMMd")
        return f.string(from: date)
    }

    public static func shortDay(iso: String) -> String {
        day(iso).map { shortDay($0) } ?? iso
    }

    public static func relative(_ date: Date, now: Date = Date()) -> String {
        let s = Int(now.timeIntervalSince(date))
        if s < 60 { return t("ios.core.just_now", "just now") }
        if s < 3600 { return t("ios.core.min_ago", "{n} min ago", ["n": s / 60]) }
        if s < 86400 { return t("ios.core.hours_ago", "{n} h ago", ["n": s / 3600]) }
        return t("ios.core.days_ago", "{n} d ago", ["n": s / 86400])
    }
}

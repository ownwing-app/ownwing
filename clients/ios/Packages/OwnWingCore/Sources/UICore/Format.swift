import Foundation

/// Dates and numbers in the person's language (packages/contracts/ui/README.md § 8.4 Formatting): the
/// platform's CLDR data through Foundation's formatters, driven by the spec's ICU skeletons and
/// options. The words can differ slightly between CLDR versions: the vectors for them are `loose`.
enum UIFormat {
    /// Each style's ICU skeleton, passed to `DateFormatter.setLocalizedDateFormatFromTemplate`.
    static let dateStyles: [String: String] = [
        "date": "yMMMd", "dateLong": "yMMMMEEEEd", "dateShort": "yMd", "dayMonth": "MMMd",
        "weekdayDay": "EEEd", "monthYear": "yMMMM", "month": "LLLL", "monthShort": "LLL",
        "weekday": "EEEE", "weekdayShort": "EEE", "weekdayNarrow": "EEEEE",
        "time": "jmm", "hour": "j", "datetime": "yMMMdjmm",
    ]

    private static let lock = NSLock()
    nonisolated(unsafe) private static var dateFormatters: [String: DateFormatter] = [:]

    /// A wall clock in a style; nil for an unknown style.
    static func date(_ f: UIDate.Fields, style: String, locale: String, hour12: Bool?) -> String? {
        guard var skeleton = dateStyles[style] else { return nil }
        if let h = hour12, skeleton.contains("j") { skeleton = skeleton.replacingOccurrences(of: "j", with: h ? "h" : "H") }
        let key = "\(locale)|\(skeleton)"
        lock.lock(); defer { lock.unlock() }
        let df: DateFormatter
        if let c = dateFormatters[key] { df = c } else {
            df = DateFormatter()
            df.locale = Locale(identifier: locale)
            df.timeZone = TimeZone(secondsFromGMT: 0)
            df.setLocalizedDateFormatFromTemplate(skeleton)
            dateFormatters[key] = df
        }
        return df.string(from: Date(timeIntervalSince1970: Double(UIDate.fieldsToUtc(f)) / 1000))
    }

    static let numberOptions: Set<String> = ["style", "decimals", "minDecimals", "maxDecimals", "grouping", "currency", "sign"]

    enum NumberResult { case text(String), failure(String) }

    static func roundHalfAway(_ x: Double, _ d: Int) -> Double {
        let p = pow(10.0, Double(d))
        let r = (x < 0 ? -1.0 : (x > 0 ? 1.0 : 0)) * ((abs(x) * p + 0.5).rounded(.down)) / p
        return r == 0 ? 0 : r
    }

    /// A number with formatNumber's options, or why the options are wrong.
    static func number(_ x: Double, _ o: JSONMap, locale: String) -> NumberResult {
        for k in o.keys where !numberOptions.contains(k) { return .failure("formatNumber has no option \(k)") }
        let style = o["style"]?.string ?? (o["style"] == nil ? "decimal" : "?")
        guard ["decimal", "percent", "currency", "compact"].contains(style) else { return .failure("no number style") }
        func int(_ k: String) -> Int?? {
            guard let v = o[k], !v.isNull else { return .some(nil) }
            guard let i = v.int, i >= 0, i <= 10 else { return nil }
            return .some(i)
        }
        guard let minO = int("minDecimals"), let maxO = int("maxDecimals"), let decO = int("decimals") else { return .failure("decimals are whole numbers from 0 to 10") }
        var minD = minO, maxD = maxO
        if let d = decO { minD = d; maxD = d }
        if let a = minD, let b = maxD, a > b { return .failure("minDecimals is above maxDecimals") }
        var currency: String?
        if style == "currency" {
            guard let c = o["currency"]?.string, c.utf8.count == 3, c.utf8.allSatisfy({ $0 >= 0x41 && $0 <= 0x5A }) else { return .failure("a currency is its ISO 4217 code, like EUR") }
            currency = c
        } else if o["currency"] != nil { return .failure("currency goes with style currency") }
        var grouping = true
        if let g = o["grouping"] {
            guard let b = g.bool else { return .failure("grouping is true or false") }
            grouping = b
        }
        var always = false
        if let s = o["sign"] {
            guard let t = s.string, t == "auto" || t == "always" else { return .failure("sign is \"auto\" or \"always\"") }
            always = t == "always"
        }
        let loc = Locale(identifier: locale)
        lock.lock(); defer { lock.unlock() }
        // the style's own digits (a percent 0, a currency its minor unit, a decimal 0…3), raised or
        // lowered by what is given: "a given min above the default max raises the max, a given max
        // below the default min lowers the min"
        var defMin = 0, defMax = 3
        if style == "percent" { defMax = 0 }
        if style == "currency" {
            let q = NumberFormatter()
            q.locale = loc; q.numberStyle = .currency; q.currencyCode = currency
            defMin = q.minimumFractionDigits; defMax = q.maximumFractionDigits
        }
        if style == "compact" { defMin = 0; defMax = 0 }
        var lo = defMin, hi = defMax
        if style == "decimal" {
            lo = minD ?? 0
            hi = maxD ?? max(3, lo)
        } else {
            if let a = minD { lo = a; hi = max(hi, a) }
            if let b = maxD { hi = b; lo = min(lo, b) }
            if let a = minD, let b = maxD { lo = a; hi = b }
        }
        let givenDigits = style == "decimal" || style == "percent" || minD != nil || maxD != nil
        let out: String
        switch style {
        case "percent":
            var fs = FloatingPointFormatStyle<Double>.Percent(locale: loc).rounded(rule: .toNearestOrAwayFromZero).sign(strategy: always ? .always(includingZero: false) : .automatic).grouping(grouping ? .automatic : .never)
            if givenDigits { fs = fs.precision(.fractionLength(lo...hi)) }
            out = fs.format(x)
        case "currency":
            var fs = FloatingPointFormatStyle<Double>.Currency(code: currency ?? "USD", locale: loc).rounded(rule: .toNearestOrAwayFromZero).sign(strategy: always ? .always(showZero: false) : .automatic).grouping(grouping ? .automatic : .never)
            if givenDigits { fs = fs.precision(.fractionLength(lo...hi)) }
            out = fs.format(x)
        case "compact":
            var fs = FloatingPointFormatStyle<Double>(locale: loc).notation(.compactName).rounded(rule: .toNearestOrAwayFromZero).sign(strategy: always ? .always(includingZero: false) : .automatic).grouping(grouping ? .automatic : .never)
            if minD != nil || maxD != nil { fs = fs.precision(.fractionLength(lo...max(hi, lo))) }
            out = fs.format(x)
        default:
            out = FloatingPointFormatStyle<Double>(locale: loc).rounded(rule: .toNearestOrAwayFromZero).precision(.fractionLength(lo...hi)).sign(strategy: always ? .always(includingZero: false) : .automatic).grouping(grouping ? .automatic : .never).format(x)
        }
        return .text(out)
    }

    /// "in 3 days", "yesterday", "now": `seconds` from now and the calendar `days` between today and
    /// the date (the unit rules are the spec's).
    static func relative(seconds: Double, days: Int, locale: String) -> String {
        func round(_ v: Double) -> Int { Int((v < 0 ? -1.0 : 1.0) * (abs(v) + 0.5).rounded(.down)) }
        let a = abs(seconds)
        var c = DateComponents()
        if a < 45 { c.second = 0 }
        else if a < 45 * 60 { c.minute = round(seconds / 60) }
        else if a < 22 * 3600 { c.hour = round(seconds / 3600) }
        else {
            let d = abs(days)
            if d < 7 { c.day = days }
            // weekOfMonth: Apple's RelativeDateTimeFormatter formats year, month, weekOfMonth, day, hour,
            // minute, second, and answers "" for weekOfYear
            else if d < 31 { c.weekOfMonth = days / 7 }
            else if d < 365 { c.month = days / 30 }
            else { c.year = days / 365 }
        }
        lock.lock(); defer { lock.unlock() }
        #if canImport(Darwin)
        let f = RelativeDateTimeFormatter()
        f.locale = Locale(identifier: locale)
        f.dateTimeStyle = .named
        f.unitsStyle = .full
        return f.localizedString(from: c)
        #else
        // swift-corelibs-foundation has no RelativeDateTimeFormatter: the format style, relative to now
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(secondsFromGMT: 0)!
        let now = Date()
        let target = cal.date(byAdding: c, to: now) ?? now
        return Date.RelativeFormatStyle(presentation: .named, unitsStyle: .wide, locale: Locale(identifier: locale), calendar: cal).format(target)
        #endif
    }
}

/// What a renderer needs of the formatters outside the expression language (chart axes, field values).
public enum UIFormatting {
    /// `formatNumber(x, options)`'s text, or nil for bad options.
    public static func number(_ x: Double, options: JSONMap, locale: String) -> String? {
        if case .text(let s) = UIFormat.number(x, options, locale: locale) { return s }
        return nil
    }
}

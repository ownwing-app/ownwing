import Foundation

/// Durations as text and a `timer`'s arithmetic (packages/contracts/ui/README.md § 4.7 and § 8.4 Durations).
/// A duration is a number of milliseconds; the digits are the language's own, the separator of
/// `hms`/`hm`/`ms` is its time separator, `compact` writes narrow CLDR units. The arithmetic is pure
/// and clock-free (the caller gives the device's clock), so `timers` in vectors.json holds it.
public enum UIDuration {
    public static let formats = ["auto", "hms", "hm", "ms", "compact"]
    /// the span of a JavaScript `Date`
    public static let maxMillis = 8.64e15

    private static let lock = NSLock()
    nonisolated(unsafe) private static var separators: [String: String] = [:]
    nonisolated(unsafe) private static var digitFormatters: [String: NumberFormatter] = [:]

    /// The text between the hour and the minute of a 24-hour time in `locale` (`:` for most, `.` in Danish).
    public static func timeSeparator(_ locale: String) -> String {
        lock.lock(); defer { lock.unlock() }
        if let s = separators[locale] { return s }
        let df = DateFormatter()
        df.locale = Locale(identifier: locale)
        df.timeZone = TimeZone(secondsFromGMT: 0)
        df.setLocalizedDateFormatFromTemplate("Hm")
        var sep = ":"
        let pattern = df.dateFormat ?? ""
        // the literal text between the hour field(s) and the minute field(s): `H:mm`, `HH.mm`, `H 'h' mm`
        let chars = Array(pattern)
        if let h = chars.lastIndex(where: { $0 == "H" || $0 == "h" || $0 == "k" || $0 == "K" }), let m = chars.firstIndex(of: "m"), m > h + 1 {
            let mid = String(chars[(h + 1)..<m]).replacingOccurrences(of: "'", with: "")
            if !mid.isEmpty { sep = mid }
        }
        separators[locale] = sep
        return sep
    }

    private static func digits(_ n: Int, min: Int, locale: String) -> String {
        lock.lock(); defer { lock.unlock() }
        let key = "\(locale)|\(min)"
        let f: NumberFormatter
        if let c = digitFormatters[key] { f = c } else {
            f = NumberFormatter()
            f.locale = Locale(identifier: locale)
            f.numberStyle = .decimal
            f.usesGroupingSeparator = false
            f.minimumIntegerDigits = min
            f.maximumFractionDigits = 0
            digitFormatters[key] = f
        }
        return f.string(from: NSNumber(value: n)) ?? String(n)
    }

    /// A count with its narrow CLDR unit ("1h", "5 Min."): `Measurement.FormatStyle` (`.narrow`) where the platform has it; swift-corelibs-foundation
    /// (the Linux tests) has no unit formatting, so there the English narrow letters stand in.
    private static func narrow(_ n: Int, _ unit: UnitDuration, locale: String) -> String {
        #if canImport(Darwin)
        let style = Measurement<UnitDuration>.FormatStyle(width: .narrow, locale: Locale(identifier: locale), usage: .asProvided, numberFormatStyle: .number.grouping(.never).precision(.fractionLength(0)))
        return Measurement(value: Double(n), unit: unit).formatted(style)
        #else
        return digits(n, min: 1, locale: locale) + (unit == .hours ? "h" : (unit == .minutes ? "m" : "s"))
        #endif
    }

    /// A duration's text; nil for an unknown format or a duration beyond `maxMillis`. Negative is 0; the rest rounds down.
    public static func format(_ ms: Double, _ format: String, locale: String) -> String? {
        guard formats.contains(format), ms <= maxMillis else { return nil }
        let total = ms > 0 ? ms : 0
        let secs = Int((total / 1000).rounded(.down))
        if format == "compact" {
            let h = secs / 3600, m = (secs / 60) % 60, s = secs % 60
            if secs < 60 { return narrow(s, .seconds, locale: locale) }
            if secs < 3600 { return m > 0 && s > 0 ? narrow(m, .minutes, locale: locale) + " " + narrow(s, .seconds, locale: locale) : narrow(m, .minutes, locale: locale) }
            return m > 0 ? narrow(h, .hours, locale: locale) + " " + narrow(m, .minutes, locale: locale) : narrow(h, .hours, locale: locale)
        }
        let sep = timeSeparator(locale)
        if format == "hm" {
            let mins = Int((total / 60000).rounded(.down))
            return digits(mins / 60, min: 1, locale: locale) + sep + digits(mins % 60, min: 2, locale: locale)
        }
        if format == "ms" || (format == "auto" && secs < 3600) {
            return digits(secs / 60, min: 1, locale: locale) + sep + digits(secs % 60, min: 2, locale: locale)
        }
        return digits(secs / 3600, min: 1, locale: locale) + sep + digits((secs / 60) % 60, min: 2, locale: locale) + sep + digits(secs % 60, min: 2, locale: locale)
    }

    #if canImport(Darwin)
    /// A duration spelled out in words for a screen reader ("1 hour, 5 minutes, 9 seconds"): `DateComponentsFormatter` `.full`.
    public static func spoken(_ ms: Double, locale: String) -> String {
        let secs = Int(((ms > 0 ? ms : 0) / 1000).rounded(.down))
        var c = DateComponents()
        c.hour = secs / 3600; c.minute = (secs / 60) % 60; c.second = secs % 60
        let f = DateComponentsFormatter()
        var cal = Calendar(identifier: .gregorian)
        cal.locale = Locale(identifier: locale)
        f.calendar = cal
        f.unitsStyle = .full
        f.allowedUnits = secs >= 3600 ? [.hour, .minute, .second] : (secs >= 60 ? [.minute, .second] : [.second])
        f.zeroFormattingBehavior = .dropAll
        return f.string(from: c) ?? ""
    }
    #endif
}

/// A timer's inputs after its expressions are evaluated (README § 4.7).
public struct UITimerSpec: Equatable, Sendable {
    /// the block has `until` (a countdown), not `since`
    public var countdown: Bool
    /// the value of `since` or `until` in epoch milliseconds; nil when it gave nothing
    public var at: Double?
    public var running: Bool
    /// count up: milliseconds already counted; countdown: milliseconds left while not running
    public var base: Double

    public init(countdown: Bool, at: Double?, running: Bool = true, base: Double = 0) {
        self.countdown = countdown; self.at = at; self.running = running; self.base = base
    }

    private static func finite(_ x: Double?) -> Bool { x.map { $0.isFinite } ?? false }
    /// the unit the text changes in: a minute for `hm`, and for `compact` from an hour; else a second
    private static func unit(_ format: String, _ v: Double) -> Double { format == "hm" || (format == "compact" && v >= 3_600_000) ? 60_000 : 1000 }

    /// The exact value in milliseconds (never negative), before it is rounded for display.
    public func millis(now: Double) -> Double {
        let b = Self.finite(base) ? max(0, base) : 0
        guard running, Self.finite(at), let at else { return b }
        return countdown ? max(0, at - now) : b + max(0, now - at)
    }

    /// As shown: a count up rounds down to the format's unit, a countdown up, so it reads 0 only once finished.
    public func shownMillis(now: Double, format: String) -> Double {
        let v = millis(now: now)
        let u = Self.unit(format, v)
        return countdown ? (v / u).rounded(.up) * u : (v / u).rounded(.down) * u
    }

    public func text(now: Double, format: String, locale: String) -> String? {
        UIDuration.format(shownMillis(now: now, format: format), format, locale: locale)
    }

    /// The next wall-clock second strictly after `now`.
    public static func nextSecond(after now: Double) -> Double { ((now / 1000).rounded(.down) + 1) * 1000 }

    /// The first whole second after `now` at which the text differs from the text at `now`, or nil when it never will.
    public func nextChange(now: Double, format: String) -> Double? {
        guard running, Self.finite(at), let at else { return nil }
        let v = millis(now: now)
        let u = Self.unit(format, v)
        let wait: Double
        if countdown {
            if v <= 0 { return nil }
            wait = v - ((v / u).rounded(.up) * u - u)
        } else {
            let ahead = max(0, at - now)
            wait = ahead + u - v.truncatingRemainder(dividingBy: u)
        }
        return max(Self.nextSecond(after: now), ((now + wait) / 1000).rounded(.up) * 1000)
    }

    /// `since` / `until` as epoch milliseconds: a number, or an ISO instant string in any form of § 8.4
    /// (a local date-time in the person's zone, as `instant()` resolves it).
    public static func epoch(_ j: JSON, timeZone: String) -> Double? {
        switch j {
        case .number(let n): return n.isFinite ? n : nil
        case .string:
            guard let p = UIDate.parse(j) else { return nil }
            switch p {
            case .instant(let ms): return Double(ms)
            case .date(let f), .local(let f): return UIDate.zone(timeZone).map { Double(UIDate.fromZone(f, $0)) }
            }
        default: return nil
        }
    }
}

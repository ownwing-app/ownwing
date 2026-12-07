import Foundation

/// The two ways the server writes a time (packages/contracts/calendar § Times): a moment, RFC 3339 in UTC
/// (`2026-12-04T15:00:00Z`), and an all-day date (`2026-12-04`), read as that day in the phone's
/// own zone. `created`, `updated`, `completedAt` are milliseconds since 1970.
public enum CalDates {
    /// A date only (`YYYY-MM-DD`)?
    public static func isDay(_ s: String) -> Bool { s.count == 10 && !s.contains("T") }

    /// Either form: a moment as it is, a date as its midnight in `calendar`'s zone.
    public static func date(_ s: String, calendar: Calendar = .current) -> Date? {
        isDay(s) ? day(s, calendar: calendar) : moment(s)
    }

    /// `YYYY-MM-DD` → midnight of that day in `calendar`'s zone.
    public static func day(_ s: String, calendar: Calendar = .current) -> Date? {
        guard let (y, m, d) = ymd(s) else { return nil }
        return calendar.date(from: DateComponents(year: y, month: m, day: d))
    }

    static func ymd(_ s: String) -> (Int, Int, Int)? {
        let p = s.prefix(10).split(separator: "-")
        guard p.count == 3, let y = Int(p[0]), let m = Int(p[1]), let d = Int(p[2]), (1...12).contains(m), (1...31).contains(d) else { return nil }
        return (y, m, d)
    }

    /// RFC 3339 (`Z` or an offset, fractions of a second allowed).
    public static func moment(_ s: String) -> Date? {
        let b = Array(s.utf8)
        guard b.count >= 19, b[10] == UInt8(ascii: "T") || b[10] == UInt8(ascii: "t") || b[10] == UInt8(ascii: " ") else { return nil }
        func num(_ from: Int, _ len: Int) -> Int? {
            var v = 0
            for i in from..<(from + len) {
                guard i < b.count, b[i] >= 48, b[i] <= 57 else { return nil }
                v = v * 10 + Int(b[i] - 48)
            }
            return v
        }
        guard let y = num(0, 4), let mo = num(5, 2), let d = num(8, 2), let h = num(11, 2), let mi = num(14, 2), let sec = num(17, 2) else { return nil }
        var i = 19
        var frac = 0.0
        if i < b.count, b[i] == UInt8(ascii: ".") {
            i += 1
            var scale = 0.1
            while i < b.count, b[i] >= 48, b[i] <= 57 { frac += Double(b[i] - 48) * scale; scale /= 10; i += 1 }
        }
        var offset = 0
        if i < b.count {
            switch b[i] {
            case UInt8(ascii: "Z"), UInt8(ascii: "z"): break
            case UInt8(ascii: "+"), UInt8(ascii: "-"):
                guard let oh = num(i + 1, 2), let om = num(i + 4, 2) else { return nil }
                offset = (oh * 60 + om) * 60 * (b[i] == UInt8(ascii: "-") ? -1 : 1)
            default: return nil
            }
        }
        let days = daysFromCivil(y, mo, d)
        let secs = Double(days * 86400 + h * 3600 + mi * 60 + sec - offset) + frac
        return Date(timeIntervalSince1970: secs)
    }

    /// A moment as the server takes it: UTC, whole seconds (`2026-12-04T15:00:00Z`).
    public static func moment(_ date: Date) -> String {
        let t = Int(floor(date.timeIntervalSince1970))
        let days = Int(floor(Double(t) / 86400))
        let rest = t - days * 86400
        let (y, m, d) = civilFromDays(days)
        return String(format: "%04d-%02d-%02dT%02d:%02d:%02dZ", y, m, d, rest / 3600, (rest % 3600) / 60, rest % 60)
    }

    /// The day a date falls on in `calendar`'s zone, as `YYYY-MM-DD`.
    public static func day(_ date: Date, calendar: Calendar = .current) -> String {
        let c = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", c.year ?? 1970, c.month ?? 1, c.day ?? 1)
    }

    /// `ms` since 1970 → a date.
    public static func millis(_ ms: Int64) -> Date { Date(timeIntervalSince1970: Double(ms) / 1000) }

    // Howard Hinnant's days-from-civil (proleptic Gregorian), in days since 1970-01-01.
    static func daysFromCivil(_ y0: Int, _ m: Int, _ d: Int) -> Int {
        let y = m <= 2 ? y0 - 1 : y0
        let era = (y >= 0 ? y : y - 399) / 400
        let yoe = y - era * 400
        let doy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + d - 1
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
        return era * 146097 + doe - 719468
    }

    static func civilFromDays(_ z0: Int) -> (Int, Int, Int) {
        let z = z0 + 719468
        let era = (z >= 0 ? z : z - 146096) / 146097
        let doe = z - era * 146097
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365
        let y = yoe + era * 400
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
        let mp = (5 * doy + 2) / 153
        let d = doy - (153 * mp + 2) / 5 + 1
        let m = mp < 10 ? mp + 3 : mp - 9
        return (m <= 2 ? y + 1 : y, m, d)
    }

    /// The range of days to ask the server for around a date (`from`, `to`, as moments).
    public static func query(_ range: Range<Date>) -> (from: String, to: String) {
        (moment(range.lowerBound), moment(range.upperBound))
    }
}

import Foundation

/// Dates for the expressions (packages/contracts/ui/README.md § 8.4 Dates): ISO 8601 strings in three forms,
/// never a date type. The calendar maths is done by hand (days from civil), never through
/// `Calendar` or the platform's ISO parser, whose leniency and DST choices differ from the spec's.
public enum UIDate {
    public struct Fields: Equatable, Sendable {
        public var y: Int, mo: Int, d: Int, h: Int, mi: Int, s: Int, ms: Int
        public init(y: Int, mo: Int, d: Int, h: Int = 0, mi: Int = 0, s: Int = 0, ms: Int = 0) {
            self.y = y; self.mo = mo; self.d = d; self.h = h; self.mi = mi; self.s = s; self.ms = ms
        }
    }

    public enum Parsed: Equatable, Sendable {
        case date(Fields)
        case local(Fields)
        /// milliseconds since the epoch
        case instant(Int)
    }

    public static let minYear = 1
    public static let maxYear = 9999

    static func floorDiv(_ a: Int, _ b: Int) -> Int {
        let q = a / b
        return (a % b != 0 && (a < 0) != (b < 0)) ? q - 1 : q
    }

    public static func isLeap(_ y: Int) -> Bool { (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 }

    public static func monthLength(_ y: Int, _ mo: Int) -> Int {
        [31, isLeap(y) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][mo - 1]
    }

    /// Days since 1970-01-01 (Howard Hinnant's days_from_civil).
    public static func daysFromCivil(_ y0: Int, _ m: Int, _ d: Int) -> Int {
        let y = y0 - (m <= 2 ? 1 : 0)
        let era = floorDiv(y, 400)
        let yoe = y - era * 400
        let doy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + d - 1
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
        return era * 146097 + doe - 719468
    }

    public static func civilFromDays(_ z0: Int) -> (y: Int, mo: Int, d: Int) {
        let z = z0 + 719468
        let era = floorDiv(z, 146097)
        let doe = z - era * 146097
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
        let mp = (5 * doy + 2) / 153
        let d = doy - (153 * mp + 2) / 5 + 1
        let mo = mp + (mp < 10 ? 3 : -9)
        return (yoe + era * 400 + (mo <= 2 ? 1 : 0), mo, d)
    }

    /// The fields as if they were UTC, in milliseconds.
    public static func fieldsToUtc(_ f: Fields) -> Int {
        daysFromCivil(f.y, f.mo, f.d) * 86_400_000 + f.h * 3_600_000 + f.mi * 60_000 + f.s * 1000 + f.ms
    }

    public static func utcToFields(_ ms: Int) -> Fields {
        let days = floorDiv(ms, 86_400_000)
        var rest = ms - days * 86_400_000
        let c = civilFromDays(days)
        let h = rest / 3_600_000; rest -= h * 3_600_000
        let mi = rest / 60_000; rest -= mi * 60_000
        let s = rest / 1000
        return Fields(y: c.y, mo: c.mo, d: c.d, h: h, mi: mi, s: s, ms: rest - s * 1000)
    }

    private static func digits(_ b: [UInt8], _ from: Int, _ n: Int) -> Int? {
        guard from + n <= b.count else { return nil }
        var v = 0
        for i in from..<from + n {
            guard b[i] >= 0x30, b[i] <= 0x39 else { return nil }
            v = v * 10 + Int(b[i] - 0x30)
        }
        return v
    }

    private static func valid(_ f: Fields) -> Bool {
        f.y >= minYear && f.y <= maxYear && f.mo >= 1 && f.mo <= 12 && f.d >= 1 && f.d <= monthLength(f.y, f.mo) && f.h <= 23 && f.mi <= 59 && f.s <= 59
    }

    /// One of the three forms (`2026-03-09`, `2026-03-09T10:30[:00[.sss]]`, with `Z` or `±HH:MM`), or nil.
    public static func parse(_ v: JSON) -> Parsed? {
        guard case .string(let s) = v else { return nil }
        return parse(s)
    }

    public static func parse(_ s: String) -> Parsed? {
        let b = Array(s.utf8)
        guard b.count >= 10, let y = digits(b, 0, 4), b[4] == 0x2D, let mo = digits(b, 5, 2), b[7] == 0x2D, let d = digits(b, 8, 2) else { return nil }
        var f = Fields(y: y, mo: mo, d: d)
        if b.count == 10 { return valid(f) ? .date(f) : nil }
        guard b[10] == 0x54, let h = digits(b, 11, 2), b.count >= 16, b[13] == 0x3A, let mi = digits(b, 14, 2) else { return nil }
        f.h = h; f.mi = mi
        var i = 16
        if i < b.count, b[i] == 0x3A {
            guard let sec = digits(b, i + 1, 2) else { return nil }
            f.s = sec
            i += 3
            if i < b.count, b[i] == 0x2E {
                var j = i + 1
                var frac = ""
                while j < b.count, b[j] >= 0x30, b[j] <= 0x39 { frac.append(Character(Unicode.Scalar(b[j]))); j += 1 }
                guard (1...9).contains(frac.count) else { return nil }
                f.ms = Int((frac + "00").prefix(3))!
                i = j
            }
        }
        guard valid(f) else { return nil }
        if i == b.count { return .local(f) }
        var ms = fieldsToUtc(f)
        if b[i] == 0x5A, i + 1 == b.count { return .instant(ms) }
        guard b[i] == 0x2B || b[i] == 0x2D, i + 6 == b.count, let oh = digits(b, i + 1, 2), b[i + 3] == 0x3A, let om = digits(b, i + 4, 2), oh <= 23, om <= 59 else { return nil }
        ms -= (b[i] == 0x2D ? -1 : 1) * (oh * 3_600_000 + om * 60_000)
        return .instant(ms)
    }

    private static func pad(_ n: Int, _ w: Int = 2) -> String {
        let s = String(n)
        return s.count >= w ? s : String(repeating: "0", count: w - s.count) + s
    }

    public static func formatDate(y: Int, mo: Int, d: Int) -> String { "\(pad(y, 4))-\(pad(mo))-\(pad(d))" }

    public static func formatLocal(_ f: Fields) -> String {
        "\(formatDate(y: f.y, mo: f.mo, d: f.d))T\(pad(f.h)):\(pad(f.mi)):\(pad(f.s))\(f.ms != 0 ? "." + pad(f.ms, 3) : "")"
    }

    public static func formatInstant(_ ms: Int) -> String? {
        let f = utcToFields(ms)
        if f.y < minYear || f.y > maxYear { return nil }
        return formatLocal(f) + "Z"
    }

    // MARK: time zones

    private static let zoneLock = NSLock()
    nonisolated(unsafe) private static var zones: [String: TimeZone] = [:]

    public static func zone(_ id: String) -> TimeZone? {
        zoneLock.lock(); defer { zoneLock.unlock() }
        if let z = zones[id] { return z }
        guard let z = TimeZone(identifier: id) else { return nil }
        zones[id] = z
        return z
    }

    public static func validZone(_ id: String) -> Bool { zone(id) != nil }

    /// The zone's offset from UTC at this instant, in milliseconds.
    public static func offsetAt(_ ms: Int, _ tz: TimeZone) -> Int {
        Int(tz.secondsFromGMT(for: Date(timeIntervalSince1970: Double(floorDiv(ms, 1000))))) * 1000
    }

    /// The wall clock of an instant in a zone.
    public static func toZone(_ ms: Int, _ tz: TimeZone) -> Fields { utcToFields(ms + offsetAt(ms, tz)) }

    /// The instant of a wall clock: a skipped time moves later by the gap, a repeated one takes the
    /// earlier instant (java.time's `ZonedDateTime.ofLocal`).
    public static func fromZone(_ f: Fields, _ tz: TimeZone) -> Int {
        let t = fieldsToUtc(f)
        let before = offsetAt(t - 86_400_000, tz)
        let after = offsetAt(t + 86_400_000, tz)
        var seen: [Int] = []
        for o in [before, offsetAt(t, tz), after] where !seen.contains(o) { seen.append(o) }
        let candidates = seen.map { t - $0 }.filter { t - offsetAt($0, tz) == $0 }
        if let m = candidates.min() { return m }
        return t - before  // in a gap: the offset before it, which lands after the gap
    }
}

import Foundation
import OwnWingCore

/// Dates and numbers written the way a caption would (port of apps/photos/web/src/format.ts).
/// Taken times are local wall-clock seconds, so they are formatted in UTC: no second shift.
enum PhotosFormat {
    private static func f(_ template: String) -> DateFormatter {
        let d = DateFormatter()
        d.timeZone = TimeZone(identifier: "UTC")
        d.locale = I18n.locale
        d.setLocalizedDateFormatFromTemplate(template)
        return d
    }
    private static let day = f("EEEEdMMMM")
    private static let dayYear = f("EEEEdMMMMyyyy")
    private static let dayShort = f("EEEdMMM")
    private static let dayShortYear = f("dMMMyyyy")
    private static let monthYear = f("MMMMyyyy")
    private static let time = f("jjmm")
    private static let short = f("dMMMyyyy")
    static let num: NumberFormatter = { let n = NumberFormatter(); n.numberStyle = .decimal; n.locale = I18n.locale; return n }()

    static var thisYear: Int {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC")!
        return cal.component(.year, from: Date())
    }

    static func year(_ t: Int64) -> Int {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC")!
        return cal.component(.year, from: date(t))
    }

    static func date(_ t: Int64) -> Date { Date(timeIntervalSince1970: TimeInterval(t)) }

    static func dateline(_ t: Int64) -> String { (year(t) == thisYear ? day : dayYear).string(from: date(t)) }
    static func datelineShort(_ t: Int64) -> String { (year(t) == thisYear ? dayShort : dayShortYear).string(from: date(t)) }
    static func monthLine(_ t: Int64) -> String { monthYear.string(from: date(t)) }
    static func clock(_ t: Int64) -> String { time.string(from: date(t)) }
    static func shortDate(_ t: Int64) -> String { short.string(from: date(t)) }

    /// How long ago a moment was (a real Unix time, not a taken time), as the web's pages/ago.ts:
    /// "just now", "5 minutes ago", "3 hours ago" in the person's language, then its day.
    static func ago(_ ts: Int64, now: Date = Date()) -> String {
        let s = now.timeIntervalSince1970 - Double(ts)
        if s < 90 { return t("ios.photos.ago.now", "just now") }
        let f = RelativeDateTimeFormatter()
        f.locale = I18n.locale
        f.unitsStyle = .full
        if s < 3600 { return f.localizedString(from: DateComponents(minute: -Int((s / 60).rounded()))) }
        if s < 86400 { return f.localizedString(from: DateComponents(hour: -Int((s / 3600).rounded()))) }
        return Format.shortDay(Date(timeIntervalSince1970: TimeInterval(ts)), now: now)
    }

    /// An hour of the day in the person's own clock ("03:00" or "3:00 AM").
    static func hour(_ h: Int) -> String { time.string(from: date(Int64(h) * 3600)) }

    /// "Wednesday, 18 November 2026, 18:48 (UTC−05:00)"
    static func fullCaptionDate(_ t: Int64, tz: Int?) -> String {
        var off = ""
        if let tz {
            let a = abs(tz)
            off = String(format: " (UTC%@%02d:%02d)", tz >= 0 ? "+" : "−", a / 60, a % 60)
        }
        return "\(dayYear.string(from: date(t))), \(time.string(from: date(t)))\(off)"
    }

    /// "1 photo", "1,198 photos": `noun` is one of the English keys below (a count in the person's language).
    static func count(_ n: Int, _ noun: String, _ many: String? = nil) -> String {
        let v: [String: Any] = ["n": n]
        switch noun {
        case "photo": return t("ios.photos.count.photos", "{n, plural, one {# photo} other {# photos}}", v)
        case "video": return t("ios.photos.count.videos", "{n, plural, one {# video} other {# videos}}", v)
        case "item": return t("ios.photos.count.items", "{n, plural, one {# item} other {# items}}", v)
        case "folder": return t("ios.photos.count.folders", "{n, plural, one {# folder} other {# folders}}", v)
        case "place": return t("ios.photos.count.places", "{n, plural, one {# place} other {# places}}", v)
        case "day": return t("ios.photos.count.days", "{n, plural, one {# day} other {# days}}", v)
        case "label": return t("ios.photos.count.labels", "{n, plural, one {# label} other {# labels}}", v)
        default: return "\(num.string(from: NSNumber(value: n)) ?? String(n)) \(n == 1 ? noun : (many ?? noun + "s"))"
        }
    }

    static func number(_ n: Int) -> String { num.string(from: NSNumber(value: n)) ?? String(n) }

    static func bytes(_ n: Int64) -> String {
        if n < 1024 { return "\(n) B" }
        let u = ["KB", "MB", "GB", "TB"]
        var v = Double(n) / 1024, i = 0
        while v >= 1024 && i < u.count - 1 { v /= 1024; i += 1 }
        return String(format: v < 10 ? "%.1f %@" : "%.0f %@", locale: I18n.locale, v, u[i])
    }

    static func duration(_ s: Int) -> String { String(format: "%d:%02d", s / 60, s % 60) }

    static func exposure(_ e: Double?) -> String? {
        guard let e, e > 0 else { return nil }
        return e >= 1 ? String(format: "%.1f s", e) : "1/\(Int((1 / e).rounded())) s"
    }

    /// Good morning / afternoon / evening in the app's language: evening before 5h or from 18h.
    static func greeting(now: Date = Date()) -> String {
        let h = Calendar.current.component(.hour, from: now)
        let evening = h < 5 || h >= 18
        return evening ? t("ios.photos.greeting.evening", "Good evening") : h < 12 ? t("ios.photos.greeting.morning", "Good morning") : t("ios.photos.greeting.afternoon", "Good afternoon")
    }
}

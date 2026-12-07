import Foundation
import OwnWingCore

/// The repeat editor shared by events and reminders, the web's (apps/calendar/web/src/repeat.tsx):
/// never, every day, every weekday, every week (on chosen days), every month, every year, or a
/// custom interval; ending never, on a date or after a number of times. It reads the server's
/// `repeat` and writes an RRULE; a rule it can't show is kept as it is unless someone changes it.
public struct CalRepeatState: Equatable, Sendable {
    public enum Kind: String, CaseIterable, Sendable {
        case none, daily, weekdays, weekly, monthly, yearly, custom
    }
    public enum End: String, CaseIterable, Sendable { case never, on, after }

    public var kind: Kind
    public var freq: CalFreq
    public var interval: Int
    public var byDay: [String]
    public var end: End
    /// `YYYY-MM-DD`
    public var until: String
    public var count: Int

    /// The days of the week, as RRULE writes them, from Sunday (`Calendar`'s weekday 1).
    public static let days = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"]
    static let weekdays = ["MO", "TU", "WE", "TH", "FR"]

    public init(kind: Kind = .none, freq: CalFreq = .weekly, interval: Int = 1, byDay: [String] = [], end: End = .never, until: String = "", count: Int = 10) {
        self.kind = kind; self.freq = freq; self.interval = interval; self.byDay = byDay
        self.end = end; self.until = until; self.count = count
    }

    /// The editor's state for a `repeat` (nil: never), its days defaulting to `start`'s weekday.
    public init(_ r: CalRepeat?, start: Date, calendar: Calendar = .current) {
        let weekday = CalRepeatState.days[(calendar.component(.weekday, from: start) - 1 + 7) % 7]
        self.init(byDay: [weekday])
        guard let r else { return }
        freq = r.freq == .other ? .daily : r.freq
        interval = max(1, r.interval)
        byDay = r.byDay.isEmpty ? [weekday] : r.byDay
        end = r.until != nil ? .on : (r.count ?? 0) > 0 ? .after : .never
        until = r.until.map { String($0.prefix(10)) } ?? ""
        count = r.count ?? 10
        let plainDays = r.byDay.allSatisfy(CalRepeatState.days.contains)
        if r.freq == .other || r.interval > 1 || !plainDays || (r.freq != .weekly && !r.byDay.isEmpty) || !r.byMonthDay.isEmpty || !r.byMonth.isEmpty {
            kind = .custom
        } else if r.freq == .weekly && r.byDay.count == 5 && CalRepeatState.weekdays.allSatisfy(r.byDay.contains) {
            kind = .weekdays
        } else {
            switch r.freq {
            case .daily: kind = .daily
            case .weekly: kind = .weekly
            case .monthly: kind = .monthly
            case .yearly: kind = .yearly
            case .other: kind = .custom
            }
        }
    }

    /// The rule to send (nil: it doesn't repeat).
    public var rrule: String? {
        var parts: [String] = []
        switch kind {
        case .none: return nil
        case .daily: parts.append("FREQ=DAILY")
        case .weekdays: parts += ["FREQ=WEEKLY", "BYDAY=\(CalRepeatState.weekdays.joined(separator: ","))"]
        case .weekly:
            parts.append("FREQ=WEEKLY")
            if !byDay.isEmpty { parts.append("BYDAY=\(sortedDays.joined(separator: ","))") }
        case .monthly: parts.append("FREQ=MONTHLY")
        case .yearly: parts.append("FREQ=YEARLY")
        case .custom:
            let f = freq == .other ? CalFreq.daily : freq
            parts.append("FREQ=\(f.rawValue.uppercased())")
            if interval > 1 { parts.append("INTERVAL=\(interval)") }
            if f == .weekly && !byDay.isEmpty { parts.append("BYDAY=\(sortedDays.joined(separator: ","))") }
        }
        if end == .on, !until.isEmpty { parts.append("UNTIL=\(until.replacingOccurrences(of: "-", with: ""))T235959Z") }
        if end == .after, count > 0 { parts.append("COUNT=\(count)") }
        return parts.joined(separator: ";")
    }

    /// The chosen days in the week's order (Monday first, as the web writes them; others as they were).
    var sortedDays: [String] {
        let order = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
        return byDay.sorted { (order.firstIndex(of: $0) ?? 9) < (order.firstIndex(of: $1) ?? 9) }
    }

    /// Shows the day chips (a weekly rule).
    public var showsDays: Bool { kind == .weekly || (kind == .custom && freq == .weekly) }

    public mutating func toggle(day: String) {
        if let i = byDay.firstIndex(of: day) {
            if byDay.count > 1 { byDay.remove(at: i) }
        } else {
            byDay.append(day)
        }
    }

    public static func label(_ k: Kind) -> String {
        switch k {
        case .none: t("ios.calendar.repeat.none", "Never")
        case .daily: t("ios.calendar.repeat.daily", "Every day")
        case .weekdays: t("ios.calendar.repeat.weekdays", "Every weekday")
        case .weekly: t("ios.calendar.repeat.weekly", "Every week")
        case .monthly: t("ios.calendar.repeat.monthly", "Every month")
        case .yearly: t("ios.calendar.repeat.yearly", "Every year")
        case .custom: t("ios.calendar.repeat.custom", "Custom")
        }
    }

    public static func unit(_ f: CalFreq, _ n: Int) -> String {
        switch f {
        case .daily, .other: t("ios.calendar.repeat.unit_days", "{n, plural, one {day} other {days}}", ["n": n])
        case .weekly: t("ios.calendar.repeat.unit_weeks", "{n, plural, one {week} other {weeks}}", ["n": n])
        case .monthly: t("ios.calendar.repeat.unit_months", "{n, plural, one {month} other {months}}", ["n": n])
        case .yearly: t("ios.calendar.repeat.unit_years", "{n, plural, one {year} other {years}}", ["n": n])
        }
    }

    /// One line for a row: "Every week", "Every 2 weeks".
    public var summary: String {
        if kind == .custom {
            return interval > 1
                ? t("ios.calendar.repeat.every_n", "Every {n} {unit}", ["n": interval, "unit": CalRepeatState.unit(freq, interval)])
                : t("ios.calendar.repeat.every_unit", "Every {unit}", ["unit": CalRepeatState.unit(freq, 1)])
        }
        return CalRepeatState.label(kind)
    }
}

public extension CalRepeat {
    /// Reads an RRULE (`FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;UNTIL=20270101T235959Z`) the way the
    /// server's `repeat` shows it; nil without a FREQ.
    init?(rrule: String) {
        var fields: [String: String] = [:]
        for part in rrule.replacingOccurrences(of: "RRULE:", with: "").split(separator: ";") {
            let kv = part.split(separator: "=", maxSplits: 1)
            if kv.count == 2 { fields[kv[0].uppercased()] = String(kv[1]) }
        }
        guard let f = fields["FREQ"] else { return nil }
        let ints = { (k: String) -> [Int] in (fields[k] ?? "").split(separator: ",").compactMap { Int($0) } }
        var until: String?
        if let u = fields["UNTIL"], u.count >= 8 {
            let d = Array(u)
            until = "\(String(d[0..<4]))-\(String(d[4..<6]))-\(String(d[6..<8]))"
        }
        self.init(freq: CalFreq(rawValue: f.lowercased()) ?? .other,
                  interval: Int(fields["INTERVAL"] ?? "") ?? 1,
                  byDay: (fields["BYDAY"] ?? "").split(separator: ",").map(String.init),
                  byMonthDay: ints("BYMONTHDAY"),
                  byMonth: ints("BYMONTH"),
                  count: Int(fields["COUNT"] ?? ""),
                  until: until)
    }
}

/// The alert choices (seconds before; 0 = at the time), the web's list.
public enum CalAlerts {
    public static let choices: [Int] = [0, 300, 600, 900, 1800, 3600, 7200, 86400, 172800, 604800]
    /// For an all-day event: at 9:00 the day before and a week before read as days.
    public static let allDayChoices: [Int] = [0, 86400, 172800, 604800]

    public static func label(_ before: Int) -> String {
        switch before {
        case 0: return t("ios.calendar.alert.at_time", "At time of event")
        case let s where s % 86400 == 0:
            if s == 604800 { return t("ios.calendar.alert.week", "1 week before") }
            return t("ios.calendar.alert.days", "{n, plural, one {# day} other {# days}} before", ["n": s / 86400])
        case let s where s % 3600 == 0: return t("ios.calendar.alert.hours", "{n, plural, one {# hour} other {# hours}} before", ["n": s / 3600])
        default: return t("ios.calendar.alert.minutes", "{n, plural, one {# minute} other {# minutes}} before", ["n": max(1, before / 60)])
        }
    }
}

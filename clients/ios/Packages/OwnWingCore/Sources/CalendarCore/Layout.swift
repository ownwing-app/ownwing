import Foundation

/// Where events go on screen, the web's way (apps/calendar/web/src/calendar/events.ts): which
/// events touch a day, the month's weeks, a week's days, and side-by-side lanes for overlapping
/// events in a day's timeline. Foundation only, tested on Linux.
public enum CalLayout {
    /// The week's first day as `Calendar.firstWeekday` (1 = Sunday) from the setting (0 = Sunday … 6,
    /// nil = the language's).
    public static func calendar(weekStart: Int?, base: Calendar = .current) -> Calendar {
        var c = base
        if let w = weekStart, (0...6).contains(w) { c.firstWeekday = w + 1 }
        return c
    }

    /// Does the event touch this local day? An all-day event covers its days (`end` exclusive);
    /// a timed one any part of the day (a zero-length one, the day it starts).
    public static func touches(_ e: CalEvent, day: Date, calendar: Calendar = .current) -> Bool {
        let d0 = calendar.startOfDay(for: day)
        guard let d1 = calendar.date(byAdding: .day, value: 1, to: d0) else { return false }
        let s = e.startDate(calendar)
        let end = e.endDate(calendar)
        if e.allDay { return s < d1 && max(end, s.addingTimeInterval(1)) > d0 }
        return s < d1 && (end > d0 || (end == s && s >= d0))
    }

    /// The events on a day: all-day ones first, then by start, longer first on a tie.
    public static func events(on day: Date, in all: [CalEvent], calendar: Calendar = .current) -> [CalEvent] {
        sorted(all.filter { touches($0, day: day, calendar: calendar) }, calendar: calendar)
    }

    public static func sorted(_ events: [CalEvent], calendar: Calendar = .current) -> [CalEvent] {
        events.sorted { a, b in
            if a.allDay != b.allDay { return a.allDay }
            let (sa, sb) = (a.startDate(calendar), b.startDate(calendar))
            if sa != sb { return sa < sb }
            let (ea, eb) = (a.endDate(calendar), b.endDate(calendar))
            if ea != eb { return ea > eb }
            return a.title.localizedCaseInsensitiveCompare(b.title) == .orderedAscending
        }
    }

    /// The first day of the week holding `date`.
    public static func startOfWeek(_ date: Date, calendar: Calendar = .current) -> Date {
        let d = calendar.startOfDay(for: date)
        let wd = calendar.component(.weekday, from: d)
        let back = (wd - calendar.firstWeekday + 7) % 7
        return calendar.date(byAdding: .day, value: -back, to: d) ?? d
    }

    /// The seven days of the week holding `date`.
    public static func week(_ date: Date, calendar: Calendar = .current) -> [Date] {
        let first = startOfWeek(date, calendar: calendar)
        return (0..<7).compactMap { calendar.date(byAdding: .day, value: $0, to: first) }
    }

    public static func startOfMonth(_ date: Date, calendar: Calendar = .current) -> Date {
        calendar.date(from: calendar.dateComponents([.year, .month], from: date)) ?? calendar.startOfDay(for: date)
    }

    /// The month's grid: whole weeks from the week of its first day to the week of its last
    /// (4 to 6 rows), each seven days.
    public static func month(_ date: Date, calendar: Calendar = .current) -> [[Date]] {
        let first = startOfMonth(date, calendar: calendar)
        guard let next = calendar.date(byAdding: .month, value: 1, to: first),
              let last = calendar.date(byAdding: .day, value: -1, to: next) else { return [] }
        var weeks: [[Date]] = []
        var cursor = startOfWeek(first, calendar: calendar)
        while cursor <= last {
            weeks.append(week(cursor, calendar: calendar))
            guard let n = calendar.date(byAdding: .day, value: 7, to: cursor) else { break }
            cursor = n
        }
        return weeks
    }

    /// The span the month grid shows, to ask the server for (`from` inclusive, `to` exclusive).
    public static func range(ofMonth date: Date, calendar: Calendar = .current) -> Range<Date> {
        let weeks = month(date, calendar: calendar)
        let from = weeks.first?.first ?? calendar.startOfDay(for: date)
        let lastDay = weeks.last?.last ?? from
        let to = calendar.date(byAdding: .day, value: 1, to: lastDay) ?? lastDay
        return from..<to
    }

    /// `days` whole days from the start of `date`.
    public static func range(from date: Date, days: Int, calendar: Calendar = .current) -> Range<Date> {
        let from = calendar.startOfDay(for: date)
        let to = calendar.date(byAdding: .day, value: max(1, days), to: from) ?? from.addingTimeInterval(86400)
        return from..<to
    }

    /// Where a timed event sits in a day's timeline, in minutes from that day's midnight, clamped
    /// to the day; at least 15 minutes tall.
    public static func minutes(_ e: CalEvent, on day: Date, calendar: Calendar = .current) -> (start: Double, end: Double) {
        let d0 = calendar.startOfDay(for: day)
        let d1 = calendar.date(byAdding: .day, value: 1, to: d0) ?? d0.addingTimeInterval(86400)
        let dayLength = d1.timeIntervalSince(d0) / 60
        let s = max(0, e.startDate(calendar).timeIntervalSince(d0) / 60)
        let end = min(dayLength, e.endDate(calendar).timeIntervalSince(d0) / 60)
        let start = min(s, dayLength - 15)
        return (start, max(end, start + 15))
    }

    /// One event in a day's timeline: its lane and how many lanes its cluster shares.
    public struct Placed: Sendable, Hashable {
        public let event: CalEvent
        public let lane: Int
        public let lanes: Int
    }

    /// Side by side when they overlap, Apple Calendar's way: each cluster of overlapping events
    /// shares the width; an event takes the first lane free at its start. (All-day events don't
    /// go in the timeline.)
    public static func lanes(_ events: [CalEvent], calendar: Calendar = .current) -> [Placed] {
        let sorted = events.filter { !$0.allDay }.sorted { a, b in
            let (sa, sb) = (a.startDate(calendar), b.startDate(calendar))
            return sa != sb ? sa < sb : a.endDate(calendar) > b.endDate(calendar)
        }
        var out: [Placed] = []
        var cluster: [(CalEvent, Int)] = []
        var lanesEnd: [Date] = []
        var clusterEnd = Date.distantPast
        func flush() {
            let n = lanesEnd.count
            out += cluster.map { Placed(event: $0.0, lane: $0.1, lanes: n) }
            cluster = []
            lanesEnd = []
        }
        for e in sorted {
            let s = e.startDate(calendar)
            let end = max(e.endDate(calendar), s.addingTimeInterval(15 * 60))
            if s >= clusterEnd {
                flush()
                clusterEnd = .distantPast
            }
            let lane: Int
            if let free = lanesEnd.firstIndex(where: { $0 <= s }) {
                lane = free
                lanesEnd[free] = end
            } else {
                lane = lanesEnd.count
                lanesEnd.append(end)
            }
            cluster.append((e, lane))
            clusterEnd = max(clusterEnd, end)
        }
        flush()
        return out
    }

    /// The list view's days: each day from `from` holding events, with them, in order.
    public static func agenda(_ events: [CalEvent], from: Date, days: Int, calendar: Calendar = .current) -> [(day: Date, events: [CalEvent])] {
        var out: [(Date, [CalEvent])] = []
        let start = calendar.startOfDay(for: from)
        for i in 0..<max(0, days) {
            guard let d = calendar.date(byAdding: .day, value: i, to: start) else { continue }
            let list = self.events(on: d, in: events, calendar: calendar)
            if !list.isEmpty { out.append((d, list)) }
        }
        return out
    }
}

/// Calendars and lists in the sidebar's groups, the web's (Sidebar.tsx `groupsOf`).
public enum CalGroups {
    public enum Group: String, CaseIterable, Sendable { case mine, family, shared, subscriptions, other }

    public static func of(_ cals: [CalCalendar], kind: CalKind) -> [(group: Group, calendars: [CalCalendar])] {
        let mine = cals.filter { $0.kind == kind }
        var g: [(Group, [CalCalendar])] = [
            (.mine, mine.filter { $0.source == .local && $0.role == .owner && !$0.family }),
            (.family, mine.filter { $0.family || $0.source == .family }),
            (.shared, mine.filter { $0.source == .local && $0.role != .owner && !$0.family }),
        ]
        if kind == .events {
            g.append((.subscriptions, mine.filter { $0.source == .subscription }))
            g.append((.other, mine.filter { $0.source == .holidays || $0.source == .birthdays }))
        }
        return g.map { (group: $0.0, calendars: $0.1) }
    }

    /// Where a new event or reminder goes by default: the first one of yours that can take it.
    public static func defaultTarget(_ cals: [CalCalendar], kind: CalKind) -> CalCalendar? {
        let writable = cals.filter { $0.kind == kind && $0.writable }
        return writable.first { $0.role == .owner && !$0.family } ?? writable.first
    }
}

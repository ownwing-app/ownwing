import Foundation

/// Dragging in the day and week views, the web's `calendar/views.tsx` (SNAP = 15): the pure
/// arithmetic, so the Linux tests cover it. All amounts are minutes from a day's midnight.
public enum CalDrag {
    public static let step = 15.0

    /// To the nearest quarter of an hour.
    public static func snap(_ minutes: Double) -> Double { (minutes / step).rounded() * step }

    /// Down to the quarter that holds it (where a long press on an empty slot starts an event).
    public static func floorSnap(_ minutes: Double) -> Double { (minutes / step).rounded(.down) * step }

    /// A timed event moved by `minutes` (snapped) and `days`, the length kept.
    public static func moved(start: Date, end: Date, byMinutes minutes: Double, days: Int = 0, calendar: Calendar = .current) -> (start: Date, end: Date) {
        let s = (calendar.date(byAdding: .day, value: days, to: start) ?? start).addingTimeInterval(snap(minutes) * 60)
        return (s, s.addingTimeInterval(end.timeIntervalSince(start)))
    }

    /// Its end moved by `minutes` (snapped), never earlier than a quarter after the start.
    public static func resized(start: Date, end: Date, byMinutes minutes: Double) -> (start: Date, end: Date) {
        (start, max(start.addingTimeInterval(step * 60), end.addingTimeInterval(snap(minutes) * 60)))
    }

    /// A new event from a long press at `anchor` dragged to `to` (minutes from midnight of `day`):
    /// it starts at the quarter holding the press and ends where the finger is (a quarter at least).
    /// A press with no drag is an hour long, as the web's click.
    public static func created(day: Date, anchor: Double, to: Double?, calendar: Calendar = .current) -> (start: Date, end: Date) {
        let a = max(0, min(24 * 60 - step, floorSnap(anchor)))
        let b: Double
        if let to, abs(to - anchor) >= 4 { b = max(a + step, snap(min(24 * 60, to))) } else { b = min(24 * 60, a + 60) }
        let d0 = calendar.startOfDay(for: day)
        return (d0.addingTimeInterval(a * 60), d0.addingTimeInterval(b * 60))
    }

    /// Where a block sits and how tall it is, for a drag in progress: minutes from midnight.
    public static func frame(start: Date, end: Date, day: Date, calendar: Calendar = .current) -> (start: Double, end: Double) {
        let d0 = calendar.startOfDay(for: day)
        let s = start.timeIntervalSince(d0) / 60
        return (s, max(s + step, end.timeIntervalSince(d0) / 60))
    }
}

/// One person's row over the day in the event editor (the web's `calendar/FreeBusy.tsx`): the
/// span shown is 07:00 to 22:00, busy stretches and the event's own time as fractions of it.
public enum CalFreeBusyRow {
    public static let from = 7
    public static let to = 22

    /// 0...1 along the row for a moment on `day`.
    public static func position(_ moment: Date, day: Date, calendar: Calendar = .current) -> Double {
        let start = calendar.startOfDay(for: day).addingTimeInterval(Double(from) * 3600)
        let span = Double(to - from) * 3600
        return min(1, max(0, moment.timeIntervalSince(start) / span))
    }

    /// The fractions a stretch fills: at least 1.5% wide, as the web.
    public static func bar(start: Date, end: Date, day: Date, calendar: Calendar = .current) -> (offset: Double, width: Double) {
        let l = position(start, day: day, calendar: calendar)
        return (l, max(0.015, position(end, day: day, calendar: calendar) - l))
    }

    /// Does any busy stretch overlap the event? ("Busy then" or "Free")
    public static func clashes(_ busy: [CalFreeBusy.Span], start: Date, end: Date) -> Bool {
        busy.contains { b in
            guard let bs = CalDates.moment(b.start), let be = CalDates.moment(b.end) else { return false }
            return bs < end && be > start
        }
    }
}

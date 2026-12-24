import Foundation
import OwnWingCore
@_exported import CalendarCore

/// A reminder (`reminders.json` items, packages/contracts/calendar/README.md § Reminder). Reminders lists
/// are `CalCalendar`s of kind `reminders`; the server and its API are Calendar's (`CalendarAPI`
/// pointed at `reminders.<domain>`, with the endpoints below).
public struct Reminder: Codable, Sendable, Hashable, Identifiable {
    public let id: String
    public let uid: String
    public var list: String
    public var title: String
    public var notes: String
    /// nil, a date (`YYYY-MM-DD`) or a moment
    public var due: String?
    public var allDay: Bool
    /// 0 none, 1 high, 5 medium, 9 low
    public var priority: Int
    public var flagged: Bool
    /// its place in its list once it was dragged there (1, 2, 3…); nil: never placed
    public var order: Int?
    public var completed: Bool
    public var completedAt: Int64?
    /// the `uid` of the reminder it is a subtask of (same list)
    public var parent: String?
    public var assignee: CalPerson?
    public var `repeat`: CalRepeat?
    public var rrule: String?
    public var url: String
    public let etag: String
    public let created: Int64
    public let updated: Int64

    enum CodingKeys: String, CodingKey {
        case id, uid, list, title, notes, due, allDay, priority, flagged, order, completed, completedAt, parent, assignee, `repeat`, rrule, url, etag, created, updated
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        func get<T: Decodable>(_ k: CodingKeys, _ fallback: T) -> T { ((try? c.decodeIfPresent(T.self, forKey: k)) ?? nil) ?? fallback }
        func opt<T: Decodable>(_ k: CodingKeys, _: T.Type) -> T? { (try? c.decodeIfPresent(T.self, forKey: k)) ?? nil }
        id = try c.decode(String.self, forKey: .id)
        uid = get(.uid, "")
        list = get(.list, CalIDs.parent(of: id))
        title = get(.title, "")
        notes = get(.notes, "")
        due = opt(.due, String.self)
        allDay = get(.allDay, due.map(CalDates.isDay) ?? false)
        priority = get(.priority, 0)
        flagged = get(.flagged, false)
        order = opt(.order, Int.self)
        completed = get(.completed, false)
        completedAt = opt(.completedAt, Int64.self)
        parent = opt(.parent, String.self)
        assignee = opt(.assignee, CalPerson.self)
        `repeat` = opt(.repeat, CalRepeat.self)
        rrule = opt(.rrule, String.self)
        url = get(.url, "")
        etag = get(.etag, "")
        created = get(.created, 0)
        updated = get(.updated, 0)
    }

    /// Due on a day without a time (an all-day date).
    public var dueIsDay: Bool { due.map { allDay || CalDates.isDay($0) } ?? false }
    public func dueDate(_ calendar: Calendar = .current) -> Date? { due.flatMap { CalDates.date($0, calendar: calendar) } }
    public var repeats: Bool { rrule != nil || `repeat` != nil }
}

/// `POST /api/reminders/reorder`'s answer.
public struct ReminderReordered: Codable, Sendable {
    public let ok: Bool
    public let changed: Int
}

public struct RemindersAnswer: Codable, Sendable {
    public let reminders: [Reminder]
}

/// The smart lists (README § Smart lists).
public enum SmartList: String, CaseIterable, Sendable, Identifiable {
    case today, scheduled, flagged, completed, all
    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .today: t("ios.reminders.smart.today", "Today")
        case .scheduled: t("ios.reminders.smart.scheduled", "Scheduled")
        case .flagged: t("ios.reminders.smart.flagged", "Flagged")
        case .completed: t("ios.reminders.smart.completed", "Completed")
        case .all: t("ios.reminders.smart.all", "All")
        }
    }

    /// SF Symbol, the web's icons.
    public var symbol: String {
        switch self {
        case .today: "checkmark.circle"
        case .scheduled: "calendar"
        case .flagged: "flag"
        case .completed: "checkmark.seal"
        case .all: "tray"
        }
    }

    /// Does a reminder belong here? Today: open and due today or before; Scheduled: open with a
    /// due date; Flagged: open and flagged; Completed; All: every open one.
    public func contains(_ r: Reminder, now: Date = Date(), calendar: Calendar = .current) -> Bool {
        switch self {
        case .today:
            guard !r.completed, let d = r.dueDate(calendar) else { return false }
            let tomorrow = calendar.date(byAdding: .day, value: 1, to: calendar.startOfDay(for: now)) ?? now
            return d < tomorrow
        case .scheduled: return !r.completed && r.due != nil
        case .flagged: return !r.completed && r.flagged
        case .completed: return r.completed
        case .all: return !r.completed
        }
    }

    public func count(in counts: CalCounts) -> Int {
        switch self {
        case .today: counts.today
        case .scheduled: counts.scheduled
        case .flagged: counts.flagged
        case .completed: counts.completed
        case .all: counts.all
        }
    }
}

/// What the phone decides the way the web does (apps/calendar/web/src/reminders/data.ts).
public enum ReminderRules {
    /// What was completed since midnight, without what `today` already holds: Today's progress counts it.
    public static func doneToday(completed: [Reminder], today: [Reminder], now: Date = Date(), calendar: Calendar = .current) -> [Reminder] {
        let midnight = Int64(calendar.startOfDay(for: now).timeIntervalSince1970 * 1000), have = Set(today.map(\.id))
        return completed.filter { ($0.completedAt ?? 0) >= midnight && !have.contains($0.id) }
    }

    /// The top-level reminders of `list`, each with its subtasks after it (`ordered`'s rows grouped).
    public static func blocks(_ list: [Reminder]) -> [[Reminder]] {
        var out: [[Reminder]] = []
        for row in ordered(list) {
            if row.depth == 0 || out.isEmpty { out.append([row.reminder]) } else { out[out.count - 1].append(row.reminder) }
        }
        return out
    }

    /// The ids in the order a drag leaves them: the reminder at row `from` moved to sit before row
    /// `to` (`rows.count`: the end), with its subtasks; nil when it doesn't move or isn't a
    /// top-level one. Rows are `ordered`'s.
    public static func moved(_ list: [Reminder], from: Int, to: Int) -> [String]? {
        let rows = ordered(list)
        guard rows.indices.contains(from), rows[from].depth == 0 else { return nil }
        var blocks = blocks(list)
        guard let b = blocks.firstIndex(where: { $0[0].id == rows[from].reminder.id }) else { return nil }
        // the block that row `to` is in: dropped between a parent and its subtasks, it goes after them
        var at = blocks.count
        if to < rows.count, let t = blocks.firstIndex(where: { $0.contains { $0.id == rows[to].reminder.id } }) {
            at = rows[to].depth == 0 ? t : t + 1
        }
        let block = blocks.remove(at: b)
        if at > b { at -= 1 }
        guard at != b else { return nil }
        blocks.insert(block, at: at)
        return blocks.flatMap { $0 }.map(\.id)
    }

    /// Subtasks right under their parent (depth 1); the rest in the server's order. A subtask
    /// whose parent isn't in the list stands on its own.
    public static func ordered(_ list: [Reminder]) -> [(reminder: Reminder, depth: Int)] {
        let uids = Set(list.map(\.uid))
        var kids: [String: [Reminder]] = [:]
        for r in list { if let p = r.parent, uids.contains(p) { kids[p, default: []].append(r) } }
        var out: [(Reminder, Int)] = []
        for r in list {
            if let p = r.parent, uids.contains(p) { continue }
            out.append((r, 0))
            for k in kids[r.uid] ?? [] { out.append((k, 1)) }
        }
        return out.map { (reminder: $0.0, depth: $0.1) }
    }

    /// The subtasks of a reminder, in order.
    public static func subtasks(of r: Reminder, in list: [Reminder]) -> [Reminder] {
        list.filter { $0.parent == r.uid && $0.list == r.list }
    }

    /// Past its due day (a date) or moment (a time).
    public static func overdue(_ r: Reminder, now: Date = Date(), calendar: Calendar = .current) -> Bool {
        guard !r.completed, let d = r.dueDate(calendar) else { return false }
        return r.dueIsDay ? calendar.startOfDay(for: d) < calendar.startOfDay(for: now) : d < now
    }

    /// "!!!" high, "!!" medium, "!" low.
    public static func priorityMarks(_ p: Int) -> String {
        switch p {
        case 1: "!!!"
        case 5: "!!"
        case 9: "!"
        default: ""
        }
    }

    public static let priorities: [Int] = [0, 9, 5, 1]

    public static func priorityLabel(_ p: Int) -> String {
        switch p {
        case 1: t("ios.reminders.priority.high", "High")
        case 5: t("ios.reminders.priority.medium", "Medium")
        case 9: t("ios.reminders.priority.low", "Low")
        default: t("ios.reminders.priority.none", "None")
        }
    }

    /// A due as the server takes it: a date, or a moment when it has a time.
    public static func dueValue(_ date: Date, withTime: Bool, calendar: Calendar = .current) -> String {
        withTime ? CalDates.moment(date) : CalDates.day(date, calendar: calendar)
    }

    /// The reminders of a list or smart list, completed ones last (the list screen shows them
    /// only when asked), each group in the server's order.
    public static func visible(_ list: [Reminder], showCompleted: Bool) -> [Reminder] {
        let open = list.filter { !$0.completed }
        return showCompleted ? open + list.filter(\.completed) : open
    }
}

/// A new reminder or a change: only the fields given are sent (`.some(nil)` clears one).
public struct ReminderPatch: Sendable {
    public var list: String?
    public var title: String?
    public var notes: String?
    public var due: String??
    public var allDay: Bool?
    public var priority: Int?
    public var flagged: Bool?
    public var completed: Bool?
    public var parent: String??
    public var assignee: String??
    public var rrule: String??
    public var url: String?

    public init(list: String? = nil, title: String? = nil, notes: String? = nil, due: String?? = nil, allDay: Bool? = nil, priority: Int? = nil,
                flagged: Bool? = nil, completed: Bool? = nil, parent: String?? = nil, assignee: String?? = nil, rrule: String?? = nil, url: String? = nil) {
        self.list = list; self.title = title; self.notes = notes; self.due = due; self.allDay = allDay; self.priority = priority
        self.flagged = flagged; self.completed = completed; self.parent = parent; self.assignee = assignee; self.rrule = rrule; self.url = url
    }

    public var body: [String: Any] {
        var b: [String: Any] = [:]
        if let list { b["list"] = list }
        if let title { b["title"] = title }
        if let notes { b["notes"] = notes }
        if let due { b["due"] = due ?? NSNull() as Any }
        if let allDay { b["allDay"] = allDay }
        if let priority { b["priority"] = priority }
        if let flagged { b["flagged"] = flagged }
        if let completed { b["completed"] = completed }
        if let parent { b["parent"] = parent ?? NSNull() as Any }
        if let assignee { b["assignee"] = assignee ?? NSNull() as Any }
        if let rrule { b["rrule"] = rrule ?? NSNull() as Any }
        if let url { b["url"] = url }
        return b
    }
}

/// Reminders' endpoints (the same server as Calendar's).
public extension CalendarAPI {
    func reminders(list: String) async throws -> [Reminder] {
        try await (client.get("/api/reminders", query: [.init(name: "list", value: list)]) as RemindersAnswer).reminders
    }

    /// A smart list; "today" in this phone's zone.
    func reminders(smart: SmartList, timeZone: TimeZone = .current) async throws -> [Reminder] {
        try await (client.get("/api/reminders", query: [.init(name: "smart", value: smart.rawValue), .init(name: "tz", value: timeZone.identifier)]) as RemindersAnswer).reminders
    }

    func reminderCounts(timeZone: TimeZone = .current) async throws -> CalCounts {
        try await client.get("/api/reminders/counts", query: [.init(name: "tz", value: timeZone.identifier)])
    }

    func createReminder(list: String, title: String, _ more: ReminderPatch = ReminderPatch()) async throws -> Reminder {
        var b = more.body
        b["list"] = list
        b["title"] = title
        return try await send("POST", "/api/reminders", b)
    }

    /// Completing a repeating one moves its due on. (Like the web, no etag: the last change wins.)
    func updateReminder(_ r: Reminder, _ p: ReminderPatch) async throws -> Reminder {
        let b = p.body
        return try await send("PATCH", "/api/reminders/\(CalIDs.path(r.id))", b)
    }

    /// A list's reminders in the order of `ids` (all of one list; the server gives each its place).
    func reorderReminders(ids: [String]) async throws {
        let _: ReminderReordered = try await send("POST", "/api/reminders/reorder", ["ids": ids])
    }

    /// Its subtasks too.
    func deleteReminder(_ r: Reminder) async throws {
        _ = try await client.raw("DELETE", "/api/reminders/\(CalIDs.path(r.id))", headers: Self.guardHeader)
    }
}

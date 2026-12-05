import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

/// Calendar's and Reminders' API, the same one the web uses (packages/contracts/calendar/README.md). One
/// server on two hosts: Calendar's module points this at `calendar.<domain>`, Reminders' at
/// `reminders.<domain>` (its endpoints: RemindersCore's extension of this type). Sign-in is
/// OwnWing ID: the app's token (aud "calendar" or "reminders") becomes a session, sent as
/// `Authorization: Bearer`. Every change sends `X-Calendar: 1` (the server's CSRF guard).
public struct CalendarAPI: Sendable {
    public let client: APIClient
    public init(client: APIClient) { self.client = client }

    public static let guardHeader = ["X-Calendar": "1"]

    // MARK: sign-in

    /// A five-minute OwnWing token → the server's own session.
    @discardableResult
    public func signIn(ownwingToken: String) async throws -> CalSession {
        let s: CalSession = try await write("POST", "/api/auth/phone", ["token": ownwingToken])
        await client.setCredential(.bearer(s.token))
        return s
    }

    public func signOut() async {
        _ = try? await client.raw("POST", "/api/logout", body: Data("{}".utf8), headers: Self.guardHeader)
        await client.setCredential(nil)
    }

    // MARK: who, settings

    public func me() async throws -> CalMe { try await client.get("/api/me") }
    public func people() async throws -> [CalPerson] { try await (client.get("/api/people") as CalPeople).people }
    public func settings() async throws -> CalSettings { try await client.get("/api/settings") }

    /// Changes only what is given (`holidays: .some(nil)` turns the holidays off).
    public func saveSettings(holidays: String?? = nil, birthdays: Bool? = nil, weekStart: Int?? = nil) async throws -> CalSettings {
        var body: [String: Any] = [:]
        if let holidays { body["holidays"] = holidays ?? NSNull() }
        if let birthdays { body["birthdays"] = birthdays }
        if let weekStart { body["weekStart"] = weekStart ?? NSNull() }
        return try await send("PUT", "/api/settings", body)
    }

    public func countries() async throws -> [CalCountries.Country] { try await (client.get("/api/countries") as CalCountries).countries }

    public func holidays(country: String, year: Int) async throws -> CalHolidays {
        try await client.get("/api/holidays", query: [.init(name: "country", value: country), .init(name: "year", value: String(year))])
    }

    // MARK: calendars and lists

    /// Yours, the family's, those shared with you, holidays and birthdays; reminders lists too.
    public func calendars() async throws -> [CalCalendar] { try await (client.get("/api/calendars") as CalCalendars).calendars }

    public func createCalendar(name: String, color: String, kind: CalKind, icon: String? = nil, family: Bool = false) async throws -> CalCalendar {
        var body: [String: Any] = ["name": name, "color": color, "kind": kind.rawValue, "family": family]
        if let icon { body["icon"] = icon }
        return try await send("POST", "/api/calendars", body)
    }

    /// Rename, recolour, change a list's symbol, show or hide (hidden is per person, any role).
    public func updateCalendar(_ id: String, name: String? = nil, color: String? = nil, icon: String?? = nil, hidden: Bool? = nil) async throws -> CalCalendar {
        var body: [String: Any] = [:]
        if let name { body["name"] = name }
        if let color { body["color"] = color }
        if let icon { body["icon"] = icon ?? NSNull() }
        if let hidden { body["hidden"] = hidden }
        return try await send("PATCH", "/api/calendars/\(CalIDs.path(id))", body)
    }

    /// Deletes it (the owner), or leaves one shared with you.
    public func deleteCalendar(_ id: String) async throws {
        _ = try await client.raw("DELETE", "/api/calendars/\(CalIDs.path(id))", headers: Self.guardHeader)
    }

    /// Who it is shared with (the owner only): the whole list.
    public func setGrants(_ id: String, _ grants: [CalGrant]) async throws -> CalCalendar {
        struct Body: Encodable { let grants: [CalGrant] }
        return try await write("PUT", "/api/calendars/\(CalIDs.path(id))/grants", Body(grants: grants))
    }

    /// One VCALENDAR (`text/calendar`).
    public func export(_ id: String) async throws -> Data {
        let (data, _) = try await client.raw("GET", "/api/calendars/\(CalIDs.path(id))/export", headers: ["Accept": "text/calendar"])
        return data
    }

    public func importICS(_ ics: Data, into id: String) async throws -> CalImported {
        var h = Self.guardHeader
        h["Content-Type"] = "text/calendar"
        let (data, _) = try await client.raw("POST", "/api/calendars/\(CalIDs.path(id))/import", body: ics, headers: h)
        return try client.decode(CalImported.self, from: data)
    }

    /// Subscribes to a calendar on the web (`webcal://` is read as `https://`).
    public func subscribe(url: String, name: String? = nil, color: String? = nil) async throws -> CalCalendar {
        var body: [String: Any] = ["url": url]
        if let name, !name.isEmpty { body["name"] = name }
        if let color { body["color"] = color }
        return try await send("POST", "/api/subscriptions", body)
    }

    /// A subscription, fetched now.
    public func refresh(_ id: String) async throws -> CalCalendar {
        try await send("POST", "/api/calendars/\(CalIDs.path(id))/refresh", [:])
    }

    // MARK: events

    /// The occurrences overlapping [from, to); `calendars`: only these.
    public func events(_ range: Range<Date>, calendars: [String]? = nil) async throws -> [CalEvent] {
        var q: [URLQueryItem] = [.init(name: "from", value: CalDates.moment(range.lowerBound)), .init(name: "to", value: CalDates.moment(range.upperBound))]
        if let calendars, !calendars.isEmpty { q.append(.init(name: "calendars", value: calendars.joined(separator: ","))) }
        return try await (client.get("/api/events", query: q) as CalEvents).events
    }

    /// The series itself (occurrence nil).
    public func event(_ id: String) async throws -> CalEvent { try await client.get("/api/events/\(CalIDs.path(id))") }

    public func createEvent(_ d: CalEventDraft) async throws -> CalEvent {
        var body = d.body(series: true)
        body["calendar"] = d.calendar
        return try await send("POST", "/api/events", body)
    }

    /// Saves a change. `scope` `.this` with an `occurrence`: only that occurrence (an exception);
    /// a new `calendar` moves it.
    public func updateEvent(_ e: CalEvent, _ d: CalEventDraft, scope: CalScope? = nil) async throws -> CalEvent {
        var body = d.body(series: scope != .this)
        if !e.etag.isEmpty { body["etag"] = e.etag }
        if let scope { body["scope"] = scope.rawValue }
        if scope == .this, let o = e.occurrence { body["occurrence"] = o }
        // all of a series, from one occurrence: the series' own times move by as much as this one
        if scope == .all, e.occurrence != nil {
            let series = try await event(e.id)
            let w = d.wire
            let shifted = CalShift.series(series, occurrence: e, newStart: w.start, newEnd: w.end, calendar: d.calendarSystem)
            body["start"] = shifted.start
            body["end"] = shifted.end
            body["etag"] = series.etag
        }
        if d.calendar != e.calendar { body["calendar"] = d.calendar }
        return try await send("PATCH", "/api/events/\(CalIDs.path(e.id))", body)
    }

    /// Deletes an event; `.this` of a repeating one: only that occurrence (an EXDATE).
    public func deleteEvent(_ e: CalEvent, scope: CalScope? = nil) async throws {
        var q: [URLQueryItem] = []
        if let scope {
            q.append(.init(name: "scope", value: scope.rawValue))
            if let o = e.occurrence { q.append(.init(name: "occurrence", value: o)) }
        }
        _ = try await client.raw("DELETE", "/api/events/\(CalIDs.path(e.id))", query: q, headers: Self.guardHeader)
    }

    /// Events you're invited to and haven't answered.
    public func invitations() async throws -> [CalEvent] { try await (client.get("/api/invitations") as CalInvitations).invitations }

    public func answer(_ e: CalEvent, _ status: CalStatus) async throws -> CalEvent {
        try await send("POST", "/api/invitations/\(CalIDs.path(e.id))", ["status": status.rawValue])
    }

    public func freeBusy(_ range: Range<Date>, people: [String]) async throws -> [CalFreeBusy.Person] {
        let q: [URLQueryItem] = [.init(name: "from", value: CalDates.moment(range.lowerBound)), .init(name: "to", value: CalDates.moment(range.upperBound)), .init(name: "people", value: people.joined(separator: ","))]
        return try await (client.get("/api/freebusy", query: q) as CalFreeBusy).people
    }

    /// Events on Calendar's host, reminders on Reminders'.
    public func search(_ q: String, limit: Int = 30) async throws -> CalSearch {
        try await client.get("/api/search", query: [.init(name: "q", value: q), .init(name: "limit", value: String(limit))])
    }

    // MARK: helpers

    public func write<T: Decodable>(_ method: String, _ path: String, _ body: some Encodable) async throws -> T {
        let (data, _) = try await client.raw(method, path, body: try JSONEncoder().encode(body), headers: Self.guardHeader)
        return try client.decode(T.self, from: data)
    }

    /// A body with nulls in it (`NSNull()` clears a field).
    public func send<T: Decodable>(_ method: String, _ path: String, _ body: [String: Any], query: [URLQueryItem] = []) async throws -> T {
        let (data, _) = try await client.raw(method, path, query: query, body: try JSONSerialization.data(withJSONObject: body), headers: Self.guardHeader)
        return try client.decode(T.self, from: data)
    }
}

/// Moving a whole series from one of its occurrences (the web's `shiftSeries`).
public enum CalShift {
    /// The series' own start and end, shifted as the occurrence was (wire formats in and out).
    public static func series(_ series: CalEvent, occurrence e: CalEvent, newStart: String, newEnd: String, calendar: Calendar = .current) -> (start: String, end: String) {
        if e.allDay {
            func days(_ a: Date, _ b: Date) -> Int { calendar.dateComponents([.day], from: calendar.startOfDay(for: a), to: calendar.startOfDay(for: b)).day ?? 0 }
            let ds = days(e.startDate(calendar), CalDates.date(newStart, calendar: calendar) ?? e.startDate(calendar))
            let de = days(e.endDate(calendar), CalDates.date(newEnd, calendar: calendar) ?? e.endDate(calendar))
            let s = calendar.date(byAdding: .day, value: ds, to: series.startDate(calendar)) ?? series.startDate(calendar)
            let en = calendar.date(byAdding: .day, value: de, to: series.endDate(calendar)) ?? series.endDate(calendar)
            return (CalDates.day(s, calendar: calendar), CalDates.day(en, calendar: calendar))
        }
        let ds = (CalDates.date(newStart, calendar: calendar) ?? e.startDate(calendar)).timeIntervalSince(e.startDate(calendar))
        let de = (CalDates.date(newEnd, calendar: calendar) ?? e.endDate(calendar)).timeIntervalSince(e.endDate(calendar))
        return (CalDates.moment(series.startDate(calendar).addingTimeInterval(ds)), CalDates.moment(series.endDate(calendar).addingTimeInterval(de)))
    }
}

/// A change to a repeating event: only this occurrence, or the whole series.
public enum CalScope: String, Sendable { case this, all }

/// What the editor holds for an event: new, or a copy of one being changed.
public struct CalEventDraft: Equatable, Sendable {
    public var calendar: String
    public var title: String
    public var allDay: Bool
    /// for an all-day event, midnight of its first day; its last day is `end` (inclusive in the editor)
    public var start: Date
    public var end: Date
    public var timeZone: String?
    public var location: String
    public var notes: String
    public var url: String
    public var repeatState: CalRepeatState
    /// a rule the editor can't show, kept unless the repeat is changed here
    public var keptRule: String?
    public var alerts: [Int]
    public var attendees: [String]
    public var busy: Bool
    public var calendarSystem: Calendar

    public init(calendar: String, title: String = "", allDay: Bool = false, start: Date, end: Date, timeZone: String? = TimeZone.current.identifier,
                location: String = "", notes: String = "", url: String = "", repeatState: CalRepeatState = CalRepeatState(),
                keptRule: String? = nil, alerts: [Int] = [], attendees: [String] = [], busy: Bool = true, calendarSystem: Calendar = .current) {
        self.calendar = calendar; self.title = title; self.allDay = allDay; self.start = start; self.end = end
        self.timeZone = timeZone; self.location = location; self.notes = notes; self.url = url
        self.repeatState = repeatState; self.keptRule = keptRule; self.alerts = alerts; self.attendees = attendees
        self.busy = busy; self.calendarSystem = calendarSystem
    }

    /// A new event at `start`: an hour long, or the day when `allDay`.
    public static func new(calendar: String, start: Date, allDay: Bool = false, cal: Calendar = .current) -> CalEventDraft {
        let s = allDay ? cal.startOfDay(for: start) : start
        let e = allDay ? s : s.addingTimeInterval(3600)
        return CalEventDraft(calendar: calendar, allDay: allDay, start: s, end: e, repeatState: CalRepeatState(nil, start: s, calendar: cal), calendarSystem: cal)
    }

    /// The editor's copy of an event (an all-day one shows its last day, not the day after).
    public init(_ e: CalEvent, cal: Calendar = .current) {
        let s = e.startDate(cal)
        var end = e.endDate(cal)
        if e.allDay { end = max(s, cal.date(byAdding: .day, value: -1, to: end) ?? s) }
        let state = CalRepeatState(e.repeat ?? e.rrule.flatMap(CalRepeat.init(rrule:)), start: s, calendar: cal)
        self.init(calendar: e.calendar, title: e.title, allDay: e.allDay, start: s, end: end, timeZone: e.timeZone ?? (e.allDay ? nil : TimeZone.current.identifier),
                  location: e.location, notes: e.notes, url: e.url, repeatState: state, keptRule: e.rrule,
                  alerts: e.alerts.map(\.before), attendees: e.attendees.map(\.sub), busy: e.busy, calendarSystem: cal)
        original = state
    }

    /// The repeat as it was read: unchanged, the kept rule is sent as it was.
    public var original: CalRepeatState?

    /// The rule to send.
    public var rrule: String? {
        if let original, original == repeatState, let keptRule { return keptRule }
        return repeatState.rrule
    }

    /// `start` and `end` as the server takes them: dates (end the day after the last) or moments.
    public var wire: (start: String, end: String) {
        if allDay {
            let s = calendarSystem.startOfDay(for: start)
            let last = max(s, calendarSystem.startOfDay(for: end))
            let after = calendarSystem.date(byAdding: .day, value: 1, to: last) ?? last
            return (CalDates.day(s, calendar: calendarSystem), CalDates.day(after, calendar: calendarSystem))
        }
        return (CalDates.moment(start), CalDates.moment(max(end, start)))
    }

    /// The JSON the server takes; `series: false` (this occurrence only) leaves the rule out.
    public func body(series: Bool) -> [String: Any] {
        let w = wire
        var b: [String: Any] = [
            "title": title, "start": w.start, "end": w.end, "allDay": allDay,
            "location": location, "notes": notes, "url": url,
            "alerts": alerts.map { ["before": $0] }, "attendees": attendees, "busy": busy,
        ]
        b["timeZone"] = allDay ? NSNull() as Any : (timeZone ?? TimeZone.current.identifier) as Any
        if series { b["rrule"] = rrule ?? NSNull() }
        return b
    }

    public var valid: Bool { !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && end >= start }
}

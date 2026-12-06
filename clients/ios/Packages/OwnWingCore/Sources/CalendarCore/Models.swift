import Foundation
import OwnWingCore

/// What Calendar's and Reminders' server answers (packages/contracts/calendar/README.md,
/// apps/calendar/server/src/api.rs). One server, two hosts: `calendar.<domain>` and
/// `reminders.<domain>`; the shapes are the same on both. Decoding is lenient: a field a server
/// leaves out takes its empty value, a value a newer server adds to an enum reads as `.other`.

extension KeyedDecodingContainer {
    func lenient<T: Decodable>(_ key: Key, _ fallback: T) -> T {
        ((try? decodeIfPresent(T.self, forKey: key)) ?? nil) ?? fallback
    }
    func lenient<T: Decodable>(_ key: Key) -> T? {
        (try? decodeIfPresent(T.self, forKey: key)) ?? nil
    }
}

/// Someone in the household: an owner, an organizer, an assignee, a person to invite.
public struct CalPerson: Codable, Sendable, Hashable, Identifiable {
    public let sub: String
    public let username: String
    public let name: String
    public var id: String { sub }

    public init(sub: String, username: String = "", name: String) {
        self.sub = sub; self.username = username; self.name = name
    }

    enum CodingKeys: String, CodingKey { case sub, username, name }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        sub = c.lenient(.sub, "")
        username = c.lenient(.username, "")
        name = c.lenient(.name, "")
    }

    /// A name to show: the name, else the username.
    public var display: String { name.isEmpty ? username : name }
}

public enum CalKind: String, Codable, Sendable, Hashable {
    case events
    case reminders
    /// a value a newer server adds
    case other

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = CalKind(rawValue: raw) ?? .other
    }
}

public enum CalSource: String, Codable, Sendable, Hashable {
    case local
    case family
    case subscription
    case holidays
    case birthdays
    /// a value a newer server adds
    case other

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = CalSource(rawValue: raw) ?? .other
    }
}

/// Yours, on a calendar or list (`role`), or what a grant gives (`viewer`, `editor`).
public enum CalRole: String, Codable, Sendable, Hashable {
    case owner
    case editor
    case viewer
    /// a value a newer server adds
    case other

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = CalRole(rawValue: raw) ?? .other
    }
}

/// A share: a person or the whole family, as a viewer or an editor.
public struct CalGrant: Codable, Sendable, Hashable {
    public struct Grantee: Codable, Sendable, Hashable {
        /// "person" or "family"
        public let kind: String
        public let sub: String
        public init(kind: String, sub: String) { self.kind = kind; self.sub = sub }
        public static let family = Grantee(kind: "family", sub: "")
        public var isFamily: Bool { kind == "family" }
    }
    public var grantee: Grantee
    public var role: CalRole
    public init(grantee: Grantee, role: CalRole) { self.grantee = grantee; self.role = role }
}

/// A calendar, or a reminders list (`kind`).
public struct CalCalendar: Codable, Sendable, Hashable, Identifiable {
    public let id: String
    public let owner: CalPerson
    public let slug: String
    public var name: String
    public var color: String
    public let kind: CalKind
    public var icon: String?
    public let source: CalSource
    public let role: CalRole
    public let readonly: Bool
    public var hidden: Bool
    public let family: Bool
    public let url: String?
    public var grants: [CalGrant]
    public let ctag: String
    public let count: Int

    enum CodingKeys: String, CodingKey {
        case id, owner, slug, name, color, kind, icon, source, role, readonly, hidden, family, url, grants, ctag, count
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        owner = c.lenient(.owner, CalPerson(sub: "", name: ""))
        slug = c.lenient(.slug, String(id.split(separator: "/").last ?? ""))
        name = c.lenient(.name, "")
        color = c.lenient(.color, "#8e8e93")
        kind = c.lenient(.kind, .events)
        icon = c.lenient(.icon)
        source = c.lenient(.source, .local)
        role = c.lenient(.role, .viewer)
        readonly = c.lenient(.readonly, false)
        hidden = c.lenient(.hidden, false)
        family = c.lenient(.family, false)
        url = c.lenient(.url)
        grants = c.lenient(.grants, [])
        ctag = c.lenient(.ctag, "")
        count = c.lenient(.count, 0)
    }

    /// Events (or reminders) can be added and changed in it.
    public var writable: Bool { !readonly && (role == .owner || role == .editor) }
    /// Its owner can share it (local calendars and lists of yours only).
    public var shareable: Bool { role == .owner && source == .local }
    public var isSubscription: Bool { source == .subscription }
}

/// How an event or a reminder repeats, as the editors show it (`rrule` is the source of truth).
public struct CalRepeat: Codable, Sendable, Hashable {
    public var freq: CalFreq
    public var interval: Int
    public var byDay: [String]
    public var byMonthDay: [Int]
    public var byMonth: [Int]
    public var count: Int?
    public var until: String?

    public init(freq: CalFreq, interval: Int = 1, byDay: [String] = [], byMonthDay: [Int] = [], byMonth: [Int] = [], count: Int? = nil, until: String? = nil) {
        self.freq = freq; self.interval = interval; self.byDay = byDay; self.byMonthDay = byMonthDay
        self.byMonth = byMonth; self.count = count; self.until = until
    }

    enum CodingKeys: String, CodingKey { case freq, interval, byDay, byMonthDay, byMonth, count, until }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        freq = c.lenient(.freq, .daily)
        interval = max(1, c.lenient(.interval, 1))
        byDay = c.lenient(.byDay, [])
        byMonthDay = c.lenient(.byMonthDay, [])
        byMonth = c.lenient(.byMonth, [])
        count = c.lenient(.count)
        until = c.lenient(.until)
    }
}

public enum CalFreq: String, Codable, Sendable, Hashable {
    case daily
    case weekly
    case monthly
    case yearly
    /// a value a newer server adds (hourly, …): the editors show it as Custom
    case other
    public static let editable: [CalFreq] = [.daily, .weekly, .monthly, .yearly]

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = CalFreq(rawValue: raw) ?? .other
    }
}

/// An alert: `before` seconds before the start (0 = at the time).
public struct CalAlert: Codable, Sendable, Hashable {
    public var before: Int
    public init(before: Int) { self.before = before }
    enum CodingKeys: String, CodingKey { case before }
    public init(from d: Decoder) throws {
        before = try d.container(keyedBy: CodingKeys.self).lenient(.before, 0)
    }
}

/// An answer to an invitation.
public enum CalStatus: String, Codable, Sendable, Hashable {
    case needsAction = "needs-action"
    case accepted
    case declined
    case tentative
    /// a value a newer server adds
    case other

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = CalStatus(rawValue: raw) ?? .other
    }
}

public struct CalAttendee: Codable, Sendable, Hashable, Identifiable {
    public let sub: String
    public let name: String
    public let status: CalStatus
    public var id: String { sub }
    public init(sub: String, name: String, status: CalStatus) { self.sub = sub; self.name = name; self.status = status }
    enum CodingKeys: String, CodingKey { case sub, name, status }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        sub = c.lenient(.sub, "")
        name = c.lenient(.name, "")
        status = c.lenient(.status, .needsAction)
    }
}

/// One occurrence of an event in the range asked (a repeating event answers one per occurrence,
/// sharing its `id`; `occurrence` tells them apart).
public struct CalEvent: Codable, Sendable, Hashable, Identifiable {
    public let id: String
    public let uid: String
    public var calendar: String
    public var title: String
    /// RFC 3339 UTC, or `YYYY-MM-DD` for an all-day event
    public var start: String
    /// exclusive: an all-day event on the 4th ends on the 5th
    public var end: String
    public var allDay: Bool
    public var timeZone: String?
    public var location: String
    public var notes: String
    public var url: String
    public var `repeat`: CalRepeat?
    public var rrule: String?
    /// this occurrence's original start, for a repeating event
    public let occurrence: String?
    public var alerts: [CalAlert]
    public let organizer: CalPerson?
    public var attendees: [CalAttendee]
    public var myStatus: CalStatus?
    public var busy: Bool
    public let readonly: Bool
    public let etag: String
    public let created: Int64
    public let updated: Int64

    enum CodingKeys: String, CodingKey {
        case id, uid, calendar, title, start, end, allDay, timeZone, location, notes, url, `repeat`, rrule, occurrence
        case alerts, organizer, attendees, myStatus, busy, readonly, etag, created, updated
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        uid = c.lenient(.uid, "")
        calendar = c.lenient(.calendar, CalIDs.parent(of: id))
        title = c.lenient(.title, "")
        start = try c.decode(String.self, forKey: .start)
        end = c.lenient(.end, start)
        allDay = c.lenient(.allDay, start.count <= 10)
        timeZone = c.lenient(.timeZone)
        location = c.lenient(.location, "")
        notes = c.lenient(.notes, "")
        url = c.lenient(.url, "")
        `repeat` = c.lenient(.repeat)
        rrule = c.lenient(.rrule)
        occurrence = c.lenient(.occurrence)
        alerts = c.lenient(.alerts, [])
        organizer = c.lenient(.organizer)
        attendees = c.lenient(.attendees, [])
        myStatus = c.lenient(.myStatus)
        busy = c.lenient(.busy, true)
        readonly = c.lenient(.readonly, false)
        etag = c.lenient(.etag, "")
        created = c.lenient(.created, 0)
        updated = c.lenient(.updated, 0)
    }

    /// Repeats (a change asks "This event / All events").
    public var repeats: Bool { rrule != nil || `repeat` != nil || occurrence != nil }
    /// One occurrence, across the occurrences of a series that share an id.
    public var key: String { "\(id)|\(occurrence ?? "")" }

    /// When it starts and ends here: an all-day date is midnight in `calendar`'s zone.
    public func startDate(_ calendar: Calendar = .current) -> Date { CalDates.date(start, calendar: calendar) ?? Date(timeIntervalSince1970: 0) }
    public func endDate(_ calendar: Calendar = .current) -> Date {
        let s = startDate(calendar)
        return max(s, CalDates.date(end, calendar: calendar) ?? s)
    }
}

/// `GET /api/events`.
public struct CalEvents: Codable, Sendable {
    public let from: String
    public let to: String
    public let events: [CalEvent]
    enum CodingKeys: String, CodingKey { case from, to, events }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        from = c.lenient(.from, "")
        to = c.lenient(.to, "")
        events = try c.decodeIfPresent([CalEvent].self, forKey: .events) ?? []
    }
}

public struct CalCalendars: Codable, Sendable {
    public let calendars: [CalCalendar]
}

public struct CalInvitations: Codable, Sendable {
    public let invitations: [CalEvent]
}

/// The person's settings: the holidays shown (a country code), birthdays, the week's first day
/// (0 = Sunday … 6; null = the language's).
public struct CalSettings: Codable, Sendable, Hashable {
    public var holidays: String?
    public var birthdays: Bool
    public var weekStart: Int?
    public init(holidays: String? = nil, birthdays: Bool = false, weekStart: Int? = nil) {
        self.holidays = holidays; self.birthdays = birthdays; self.weekStart = weekStart
    }
    enum CodingKeys: String, CodingKey { case holidays, birthdays, weekStart }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        holidays = c.lenient(.holidays)
        birthdays = c.lenient(.birthdays, false)
        weekStart = c.lenient(.weekStart)
    }
}

/// `GET /api/me`.
public struct CalMe: Codable, Sendable {
    public struct Person: Codable, Sendable, Hashable {
        public let sub: String
        public let username: String
        public let name: String
        public let scopes: [String]
        enum CodingKeys: String, CodingKey { case sub, username, name, scopes }
        public init(from d: Decoder) throws {
            let c = try d.container(keyedBy: CodingKeys.self)
            sub = c.lenient(.sub, "")
            username = c.lenient(.username, "")
            name = c.lenient(.name, "")
            scopes = c.lenient(.scopes, [])
        }
    }
    public struct Dav: Codable, Sendable, Hashable {
        public let url: String
        public let username: String
    }
    public let person: Person
    public let scopes: [String]
    /// "calendar" or "reminders": which host answered
    public let app: String
    public let theme: String
    public let locale: String?
    public let dav: Dav?
    public let settings: CalSettings

    enum CodingKeys: String, CodingKey { case person, scopes, app, theme, locale, dav, settings }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        person = try c.decode(Person.self, forKey: .person)
        scopes = c.lenient(.scopes, person.scopes)
        app = c.lenient(.app, "calendar")
        theme = c.lenient(.theme, "system")
        locale = c.lenient(.locale)
        dav = c.lenient(.dav)
        settings = c.lenient(.settings, CalSettings())
    }
}

/// `GET /api/people`: everyone in the household who has used it.
public struct CalPeople: Codable, Sendable {
    public let people: [CalPerson]
}

/// `GET /api/freebusy`.
public struct CalFreeBusy: Codable, Sendable {
    public struct Span: Codable, Sendable, Hashable {
        public let start: String
        public let end: String
    }
    public struct Person: Codable, Sendable, Hashable, Identifiable {
        public let sub: String
        public let name: String
        public let busy: [Span]
        public var id: String { sub }
        enum CodingKeys: String, CodingKey { case sub, name, busy }
        public init(from d: Decoder) throws {
            let c = try d.container(keyedBy: CodingKeys.self)
            sub = c.lenient(.sub, "")
            name = c.lenient(.name, "")
            busy = c.lenient(.busy, [])
        }
    }
    public let people: [Person]
}

/// `GET /api/holidays`.
public struct CalHolidays: Codable, Sendable {
    public struct Holiday: Codable, Sendable, Hashable {
        public let date: String
        public let name: String
    }
    public let country: String
    public let year: Int
    public let holidays: [Holiday]
}

/// `GET /api/countries`: the holiday calendars the server knows.
public struct CalCountries: Codable, Sendable {
    public struct Country: Codable, Sendable, Hashable, Identifiable {
        public let code: String
        public let name: String
        public var id: String { code }
    }
    public let countries: [Country]
}

/// `GET /api/search`: the shape every OwnWing app answers.
public struct CalSearch: Codable, Sendable {
    public struct Item: Codable, Sendable, Hashable, Identifiable {
        public let id: String
        public let title: String
        public let subtitle: String
        /// "event" or "reminder"
        public let kind: String
        public let url: String
        public let date: String?
        enum CodingKeys: String, CodingKey { case id, title, subtitle, kind, url, date }
        public init(from d: Decoder) throws {
            let c = try d.container(keyedBy: CodingKeys.self)
            id = try c.decode(String.self, forKey: .id)
            title = c.lenient(.title, "")
            subtitle = c.lenient(.subtitle, "")
            kind = c.lenient(.kind, "event")
            url = c.lenient(.url, "")
            date = c.lenient(.date)
        }
    }
    public let app: String
    public let items: [Item]
}

/// `GET /api/reminders/counts`: each smart list's, and each list's open reminders.
public struct CalCounts: Codable, Sendable, Hashable {
    public let today: Int
    public let scheduled: Int
    public let flagged: Int
    public let completed: Int
    public let all: Int
    public let lists: [String: Int]
    public init(today: Int = 0, scheduled: Int = 0, flagged: Int = 0, completed: Int = 0, all: Int = 0, lists: [String: Int] = [:]) {
        self.today = today; self.scheduled = scheduled; self.flagged = flagged; self.completed = completed; self.all = all; self.lists = lists
    }
    enum CodingKeys: String, CodingKey { case today, scheduled, flagged, completed, all, lists }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        today = c.lenient(.today, 0)
        scheduled = c.lenient(.scheduled, 0)
        flagged = c.lenient(.flagged, 0)
        completed = c.lenient(.completed, 0)
        all = c.lenient(.all, 0)
        lists = c.lenient(.lists, [:])
    }
}

/// The phone's session: `POST /api/auth/phone` answers it.
public struct CalSession: Codable, Sendable {
    public let token: String
    public let person: CalPerson?
}

/// `{ok}`, `{imported, skipped}`.
public struct CalOK: Codable, Sendable { public let ok: Bool? }
public struct CalImported: Codable, Sendable { public let imported: Int; public let skipped: Int }

/// Ids: a calendar or list is `<owner>/<slug>`, an event or reminder `<owner>/<slug>/<name>`.
public enum CalIDs {
    /// Each part URL-encoded, joined by `/`: what goes after `/api/events/`.
    public static func path(_ id: String) -> String {
        var allowed = CharacterSet.urlPathAllowed
        allowed.remove(charactersIn: "/?#%")
        return id.split(separator: "/", omittingEmptySubsequences: false)
            .map { String($0).addingPercentEncoding(withAllowedCharacters: allowed) ?? String($0) }
            .joined(separator: "/")
    }

    /// The calendar or list an event's or reminder's id is in.
    public static func parent(of id: String) -> String {
        let parts = id.split(separator: "/", omittingEmptySubsequences: false)
        return parts.count > 2 ? parts.dropLast().joined(separator: "/") : (parts.first.map(String.init) ?? "")
    }
}

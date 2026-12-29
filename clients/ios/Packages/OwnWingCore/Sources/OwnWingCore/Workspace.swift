import Foundation

// What every OwnWing app answers so OwnWing can work across them (packages/contracts/workspace/README.md):
// search hits, the Today feed, storage, and removing a person for good; and OwnWing's answers
// that gather them for Home (search, Today). Decoders are lenient: a new field is ignored, a
// missing optional one is nil, and one item the phone can't read is left out instead of failing
// the whole answer. Times are ms since 1970.

/// A string the server may send as a JSON string or a number (ids).
struct LenientString: Decodable {
    let value: String
    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if let s = try? c.decode(String.self) { value = s; return }
        if let i = try? c.decode(Int64.self) { value = String(i); return }
        if let d = try? c.decode(Double.self) { value = String(d); return }
        throw DecodingError.typeMismatch(String.self, .init(codingPath: decoder.codingPath, debugDescription: "not a string"))
    }
}

/// Decodes each element on its own; one it can't read is skipped.
struct LossyList<T: Decodable>: Decodable {
    let items: [T]
    init(from decoder: Decoder) throws {
        var c = try decoder.unkeyedContainer()
        var out: [T] = []
        while !c.isAtEnd {
            if let v = try? c.decode(T.self) { out.append(v) } else { _ = try? c.decode(JSONValue.self) }
        }
        items = out
    }
}

extension KeyedDecodingContainer {
    func lossy<T: Decodable>(_ type: T.Type, _ key: Key) -> [T] {
        (try? decodeIfPresent(LossyList<T>.self, forKey: key))?.items ?? []
    }
}

// MARK: - Search

/// One hit of an app's `GET /api/search?q=&limit=` (the per-app contract OwnWing gathers), and
/// of OwnWing's own answer, where `url` is absolute on the app's address and `thumb` a path on
/// OwnWing.
public struct SearchHit: Decodable, Sendable, Hashable, Identifiable {
    public let id: String
    public let title: String
    public let subtitle: String?
    /// One short word the app chooses: folder, pdf, image, photo, video, event, reminder, note…
    public let kind: String
    public let url: String
    public let date: Double?
    public let thumb: String?

    public init(id: String, title: String, subtitle: String? = nil, kind: String, url: String, date: Double? = nil, thumb: String? = nil) {
        self.id = id; self.title = title; self.subtitle = subtitle; self.kind = kind; self.url = url; self.date = date; self.thumb = thumb
    }

    enum CodingKeys: String, CodingKey { case id, title, subtitle, kind, url, date, thumb }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(LenientString.self, forKey: .id).value
        title = try c.decode(String.self, forKey: .title)
        subtitle = try? c.decodeIfPresent(String.self, forKey: .subtitle)
        kind = (try? c.decodeIfPresent(String.self, forKey: .kind)) ?? "other"
        url = (try? c.decodeIfPresent(String.self, forKey: .url)) ?? "/"
        date = try? c.decodeIfPresent(Double.self, forKey: .date)
        thumb = try? c.decodeIfPresent(String.self, forKey: .thumb)
    }

    /// When it is from (nil: the app gave no date).
    public var when: Date? { date.map { Date(timeIntervalSince1970: $0 / 1000) } }
}

/// One app's search answer (`GET /api/search` on the app itself).
public struct SearchHits: Decodable, Sendable, Equatable {
    public let app: String
    public let items: [SearchHit]

    public init(app: String, items: [SearchHit]) { self.app = app; self.items = items }

    enum CodingKeys: String, CodingKey { case app, items }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        app = (try? c.decodeIfPresent(String.self, forKey: .app)) ?? ""
        items = c.lossy(SearchHit.self, .items)
    }
}

/// The search across the apps on Home (`.claude/skills/ownwing-design/references/home.md`): asked of
/// OwnWing, which asks each of the person's apps.
public enum WorkspaceSearch {
    /// Results per app on Home.
    public static let limit = 5
    /// How long after the typing stops the search goes out.
    public static let debounceMilliseconds = 250

    /// The text to send, or nil when there is nothing to search for (under 2 characters, trimmed).
    public static func query(_ text: String) -> String? {
        let q = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return q.count < 2 ? nil : q
    }

    /// A path made absolute on `base` (`/api/hub/thumb?…` on OwnWing's address); an absolute
    /// http(s) address stays as it is.
    public static func resolve(_ path: String?, against base: URL) -> URL? {
        guard let path, !path.isEmpty else { return nil }
        if let u = URL(string: path), let scheme = u.scheme?.lowercased(), scheme == "http" || scheme == "https" { return u }
        var s = base.absoluteString
        while s.hasSuffix("/") { s.removeLast() }
        return URL(string: s + (path.hasPrefix("/") ? path : "/" + path))
    }

    /// The path a module reads from an absolute address on its app (`https://files.example.com/drive/3?open=42`
    /// → `/drive/3?open=42`): the app's own address (`origin`, which may hold a path) taken off
    /// first; a path stays as it is.
    public static func path(_ url: String, origin: String? = nil) -> String {
        if var o = origin, !o.isEmpty {
            while o.hasSuffix("/") { o.removeLast() }
            if url.hasPrefix(o) {
                let rest = String(url.dropFirst(o.count))
                if rest.isEmpty { return "/" }
                if rest.hasPrefix("/") { return rest }
                if rest.hasPrefix("?") || rest.hasPrefix("#") { return "/" + rest }
            }
        }
        guard let c = URLComponents(string: url), c.scheme != nil else { return url }
        var p = c.percentEncodedPath.isEmpty ? "/" : c.percentEncodedPath
        if let q = c.percentEncodedQuery { p += "?" + q }
        if let f = c.percentEncodedFragment { p += "#" + f }
        return p
    }

    /// The parts of a hit's path a module reads to open it: `/drive/3?open=14` → (["drive", "3"],
    /// ["open": "14"]).
    public static func route(_ path: String) -> (segments: [String], query: [String: String]) {
        let comps = URLComponents(string: path.hasPrefix("/") || path.contains("://") ? path : "/" + path)
        let segments = (comps?.path ?? path).split(separator: "/").map(String.init)
        var query: [String: String] = [:]
        for item in comps?.queryItems ?? [] { query[item.name] = item.value ?? "" }
        return (segments, query)
    }

    /// Where module `module` opens for a hit or a Today line, from the path of its `url` on the app
    /// (`path(_:origin:)`); nil when the module has nothing to open there (it opens at its start).
    /// `kind`, `title` and `subtitle` are the hit's: Files titles the folder with them until its
    /// listing names it (a folder's own title, else a file's subtitle, its folder's name). The same
    /// rules as Android's `WorkspaceSearch.target` and each web app's own route.
    public static func target(_ module: ModuleID, path: String, kind: String = "", title: String = "", subtitle: String? = nil) -> FoundTarget? {
        let r = route(path)
        guard let first = r.segments.first else { return nil }
        // an event's, reminder's or contact's id is `<owner>/<collection>/<name>`: the rest of the path
        let rest = r.segments.dropFirst().joined(separator: "/")
        switch (module, first) {
        case (.photos, "search"):
            let q = r.query["q"] ?? ""
            let photo = r.query["photo"].flatMap { UInt32($0) }
            return q.isEmpty && photo == nil ? nil : .photo(query: q, photo: photo)
        case (.files, "drive"):
            guard r.segments.count == 2, let folder = Int(r.segments[1]) else { return nil }
            return .drive(folder: folder, file: r.query["open"].flatMap { Int($0) }, folderName: kind == "folder" ? title : (subtitle ?? ""))
        case (.notes, "note"): return rest.isEmpty ? nil : .note(rest)
        case (.calendar, "event"): return rest.isEmpty ? nil : .event(rest)
        case (.reminders, "reminder"): return rest.isEmpty ? nil : .reminder(rest)
        case (.contacts, "contact"): return rest.isEmpty ? nil : .contact(rest)
        default: return nil
        }
    }
}

/// The item a hit or a Today line names, for its module to open (`WorkspaceSearch.target`).
public enum FoundTarget: Equatable, Sendable {
    /// Photos: the search for `query`, with photo `photo` in the viewer when the search shows it.
    case photo(query: String, photo: UInt32?)
    /// Files: folder `folder` in My Drive, with file `file` in the viewer over it.
    case drive(folder: Int, file: Int?, folderName: String)
    /// Notes: the note, open.
    case note(String)
    /// Calendar: the event's day, with the event open.
    case event(String)
    /// Reminders: the reminder's list, with its details open.
    case reminder(String)
    /// Contacts: the contact's card.
    case contact(String)
}

extension OwnWingID {
    /// OwnWing's search across the person's apps (`GET /api/search?q=&limit=`): one group per
    /// app that found something, in the apps' order, and the apps that didn't answer.
    public struct SearchAnswer: Decodable, Sendable, Equatable {
        public struct Group: Decodable, Sendable, Equatable, Identifiable {
            /// The app's id (OwnWing's application id, the module's).
            public let app: String
            public let name: String
            /// The app's public address; every hit's `url` is on it.
            public let url: String
            public let items: [SearchHit]
            public var id: String { app }

            public init(app: String, name: String, url: String, items: [SearchHit]) {
                self.app = app; self.name = name; self.url = url; self.items = items
            }

            enum CodingKeys: String, CodingKey { case app, name, url, items }
            public init(from decoder: Decoder) throws {
                let c = try decoder.container(keyedBy: CodingKeys.self)
                app = try c.decode(String.self, forKey: .app)
                name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? app
                url = (try? c.decodeIfPresent(String.self, forKey: .url)) ?? ""
                var seen = Set<String>()
                items = c.lossy(SearchHit.self, .items).filter { seen.insert($0.id).inserted }
            }
        }
        public let groups: [Group]
        /// The ids of the apps that couldn't be searched just now.
        public let unavailable: [String]

        public init(groups: [Group], unavailable: [String] = []) { self.groups = groups; self.unavailable = unavailable }

        enum CodingKeys: String, CodingKey { case groups, unavailable }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            groups = c.lossy(Group.self, .groups).filter { !$0.items.isEmpty }
            unavailable = (try? c.decodeIfPresent([String].self, forKey: .unavailable)) ?? []
        }
    }

    /// What Home shows under the apps' search: `GET /api/hub`.
    public struct HubAnswer: Decodable, Sendable, Equatable {
        /// Today's events and the reminders due, from every app that has them, by time.
        public let today: [TodayItem]

        public init(today: [TodayItem]) { self.today = today }

        enum CodingKeys: String, CodingKey { case today }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            today = c.lossy(TodayItem.self, .today)
        }
    }

    /// Searches every app this person has (`q` as typed: `WorkspaceSearch.query` trims it).
    public func search(_ q: String, limit: Int = WorkspaceSearch.limit) async throws -> SearchAnswer {
        var c = URLComponents()
        c.path = "/api/search"
        c.queryItems = [URLQueryItem(name: "q", value: q), URLQueryItem(name: "limit", value: String(limit))]
        // `+` would read as a space on the server
        let query = c.percentEncodedQuery?.replacingOccurrences(of: "+", with: "%2B") ?? ""
        return try await call("GET", "/api/search?\(query)", as: SearchAnswer.self)
    }

    /// Home's Today, from OwnWing.
    public func hub() async throws -> HubAnswer {
        try await call("GET", "/api/hub?tz=\(TimeZone.current.identifier)", as: HubAnswer.self)
    }

    /// The headers that let a request read OwnWing as this phone (a search hit's thumbnail,
    /// `/api/hub/thumb`); empty when signed out.
    public func authHeaders() async -> [String: String] {
        guard let b = try? await bearer() else { return [:] }
        return ["Authorization": "Bearer \(b)"]
    }
}

// MARK: - Today

/// One line of Today: an event (`start`/`end`) or a reminder (`due`). Each app's `GET /api/today?days=`
/// answers these (`TodayFeed`); OwnWing's `/api/hub` gathers them, each with its `app`.
public struct TodayItem: Decodable, Sendable, Hashable, Identifiable {
    /// The app it is from (OwnWing's `/api/hub`; empty in an app's own feed).
    public let app: String
    public let id: String
    public let title: String
    public let kind: String
    public let url: String
    public let subtitle: String?
    public let start: Double?
    public let end: Double?
    public let allDay: Bool?
    public let due: Double?
    /// Its calendar's or list's `#RRGGBB`.
    public let color: String?

    public init(app: String = "", id: String, title: String, kind: String, url: String = "/", subtitle: String? = nil, start: Double? = nil, end: Double? = nil, allDay: Bool? = nil, due: Double? = nil, color: String? = nil) {
        self.app = app; self.id = id; self.title = title; self.kind = kind; self.url = url; self.subtitle = subtitle
        self.start = start; self.end = end; self.allDay = allDay; self.due = due; self.color = color
    }

    enum CodingKeys: String, CodingKey { case app, id, title, kind, url, subtitle, start, end, allDay, due, color }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        app = (try? c.decodeIfPresent(String.self, forKey: .app)) ?? ""
        id = try c.decode(LenientString.self, forKey: .id).value
        title = try c.decode(String.self, forKey: .title)
        kind = (try? c.decodeIfPresent(String.self, forKey: .kind)) ?? "event"
        url = (try? c.decodeIfPresent(String.self, forKey: .url)) ?? "/"
        subtitle = try? c.decodeIfPresent(String.self, forKey: .subtitle)
        start = try? c.decodeIfPresent(Double.self, forKey: .start)
        end = try? c.decodeIfPresent(Double.self, forKey: .end)
        allDay = try? c.decodeIfPresent(Bool.self, forKey: .allDay)
        due = try? c.decodeIfPresent(Double.self, forKey: .due)
        color = try? c.decodeIfPresent(String.self, forKey: .color)
    }

    public var isReminder: Bool { kind == "reminder" }
    public var isAllDay: Bool { allDay ?? false }
    /// When it starts (an event) or is due (a reminder).
    public var time: Double? { isReminder ? due : start }

    /// What the end of its Today row says.
    public enum When: Equatable, Sendable {
        /// A reminder past its due time.
        case overdue
        case allDay
        /// Today, no time given.
        case today
        case at(Date)
    }

    public func when(now: Date = Date()) -> When {
        // a day without a time is late only once it is over
        if isReminder, let d = due, d < (allDay == true ? Calendar.current.startOfDay(for: now) : now).timeIntervalSince1970 * 1000 { return .overdue }
        if isAllDay { return isReminder ? .today : .allDay }
        guard let ms = time else { return .today }
        return .at(Date(timeIntervalSince1970: ms / 1000))
    }
}

/// An app's own Today feed (`GET /api/today?days=` on Calendar or Reminders), which OwnWing reads.
public struct TodayFeed: Decodable, Sendable, Equatable {
    public let app: String
    public let items: [TodayItem]

    public init(app: String, items: [TodayItem]) { self.app = app; self.items = items }

    enum CodingKeys: String, CodingKey { case app, items }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        app = (try? c.decodeIfPresent(String.self, forKey: .app)) ?? ""
        items = c.lossy(TodayItem.self, .items)
    }
}

// MARK: - Storage

/// What one person's data takes in one app (`GET <eventsUrl>/api/usage`, asked by OwnWing).
public struct AppUsage: Decodable, Sendable, Equatable {
    public let app: String
    public let bytes: Int64
    public let items: Int?

    enum CodingKeys: String, CodingKey { case app, bytes, items }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        app = (try? c.decodeIfPresent(String.self, forKey: .app)) ?? ""
        bytes = (try? c.decodeIfPresent(Int64.self, forKey: .bytes)) ?? 0
        items = try? c.decodeIfPresent(Int.self, forKey: .items)
    }
}

extension OwnWingID {
    /// A person's storage across the apps (`/api/account/storage`, `/api/admin/people/<sub>/storage`):
    /// the total, the soft quota, and each app's part.
    public struct StorageReport: Decodable, Sendable, Equatable {
        public struct App: Decodable, Sendable, Equatable, Identifiable {
            public let app: String
            public let name: String
            public let bytes: Int64
            public let items: Int?
            public var id: String { app }

            enum CodingKeys: String, CodingKey { case app, name, bytes, items }
            public init(from decoder: Decoder) throws {
                let c = try decoder.container(keyedBy: CodingKeys.self)
                app = try c.decode(String.self, forKey: .app)
                name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? app
                bytes = (try? c.decodeIfPresent(Int64.self, forKey: .bytes)) ?? 0
                items = try? c.decodeIfPresent(Int.self, forKey: .items)
            }
        }
        public let sub: String
        public let total: Int64
        /// The soft quota, nil for none: over it the person and the admins see it, nothing is refused.
        public let quotaBytes: Int64?
        public let over: Bool
        public let apps: [App]
        /// Apps that didn't answer just now (their part is missing from `total`).
        public let unavailable: [String]

        enum CodingKeys: String, CodingKey { case sub, total, quotaBytes, over, apps, unavailable }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            sub = (try? c.decodeIfPresent(String.self, forKey: .sub)) ?? ""
            let apps = c.lossy(App.self, .apps)
            self.apps = apps.sorted { $0.bytes > $1.bytes }
            let total = (try? c.decodeIfPresent(Int64.self, forKey: .total)) ?? apps.reduce(0) { $0 + $1.bytes }
            let quota = try? c.decodeIfPresent(Int64.self, forKey: .quotaBytes)
            self.total = total
            quotaBytes = quota
            over = (try? c.decodeIfPresent(Bool.self, forKey: .over)) ?? quota.map { total > $0 } ?? false
            unavailable = (try? c.decodeIfPresent([String].self, forKey: .unavailable)) ?? []
        }

        /// How full the quota is, 0…1 (nil: no quota).
        public var used: Double? {
            guard let q = quotaBytes, q > 0 else { return nil }
            return min(1, Double(total) / Double(q))
        }
    }

    /// Removing a person for good (`/api/admin/people/<sub>/erase`): every app exports, then erases,
    /// then OwnWing removes them.
    public struct EraseJob: Decodable, Sendable, Equatable {
        public struct App: Decodable, Sendable, Equatable, Identifiable {
            public let app: String
            public let name: String
            public let exported: Bool
            public let erased: Bool
            public let error: String?
            public var id: String { app }

            enum CodingKeys: String, CodingKey { case app, name, exported, erased, error }
            public init(from decoder: Decoder) throws {
                let c = try decoder.container(keyedBy: CodingKeys.self)
                app = try c.decode(String.self, forKey: .app)
                name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? app
                exported = (try? c.decodeIfPresent(Bool.self, forKey: .exported)) ?? false
                erased = (try? c.decodeIfPresent(Bool.self, forKey: .erased)) ?? false
                error = try? c.decodeIfPresent(String.self, forKey: .error)
            }
        }
        public let sub: String
        public let username: String
        /// exporting, erasing, done or failed
        public let state: String
        /// The folder under OwnWing's archive holding each app's export.
        public let archive: String
        public let apps: [App]
        public let error: String?
        public let startedAt: Double?
        public let finishedAt: Double?

        enum CodingKeys: String, CodingKey { case sub, username, state, archive, apps, error, startedAt, finishedAt }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            sub = (try? c.decodeIfPresent(String.self, forKey: .sub)) ?? ""
            username = (try? c.decodeIfPresent(String.self, forKey: .username)) ?? ""
            state = (try? c.decodeIfPresent(String.self, forKey: .state)) ?? "exporting"
            archive = (try? c.decodeIfPresent(String.self, forKey: .archive)) ?? ""
            apps = c.lossy(App.self, .apps)
            error = try? c.decodeIfPresent(String.self, forKey: .error)
            startedAt = try? c.decodeIfPresent(Double.self, forKey: .startedAt)
            finishedAt = try? c.decodeIfPresent(Double.self, forKey: .finishedAt)
        }

        public var done: Bool { state == "done" }
        public var failed: Bool { state == "failed" }
        /// Nothing more will change: stop asking.
        public var finished: Bool { done || failed }
    }

    /// The person's own storage across the apps.
    public func accountStorage() async throws -> StorageReport {
        try await call("GET", "/api/account/storage", as: StorageReport.self)
    }

    /// Everyone's storage (admins), one report per person.
    public func storage() async throws -> [StorageReport] {
        struct R: Decodable { let people: LossyList<StorageReport> }
        return try await call("GET", "/api/admin/storage", as: R.self).people.items
    }

    /// One person's storage (admins).
    public func storage(of sub: String) async throws -> StorageReport {
        try await call("GET", "/api/admin/people/\(sub)/storage", as: StorageReport.self)
    }

    /// Sets their soft storage quota in bytes, or clears it (nil). An admin change: Face ID first.
    public func setQuota(_ sub: String, bytes: Int64?, confirmed: Bool) async throws {
        struct Ok: Decodable {}
        let value: Any = bytes.map { NSNumber(value: $0) } ?? NSNull()
        _ = try await call("PATCH", "/api/admin/people/\(sub)", body: ["quotaBytes": value], confirmed: confirmed, as: Ok.self)
    }

    /// Starts removing them for good; `confirm` is their username, typed by the admin. Needs a
    /// step-up (`X-OwnWing-Step-Up`).
    public func erase(_ sub: String, confirm: String, confirmed: Bool) async throws -> EraseJob {
        try await call("POST", "/api/admin/people/\(sub)/erase", body: ["confirm": confirm], confirmed: confirmed, as: EraseJob.self)
    }

    /// Where removing them stands (404: no job).
    public func eraseJob(_ sub: String) async throws -> EraseJob {
        try await call("GET", "/api/admin/people/\(sub)/erase", as: EraseJob.self)
    }
}

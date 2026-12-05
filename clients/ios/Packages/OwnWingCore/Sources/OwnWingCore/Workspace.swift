import Foundation

// What every OwnWing app answers so the hub and OwnWing ID can work across them
// (packages/contracts/workspace/README.md): search hits, the Today feed, storage, and removing a person for
// good. Decoders are lenient: a new field is ignored, a missing optional one is nil, and one item
// the phone can't read is left out instead of failing the whole answer. Times are ms since 1970.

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

/// One hit of an app's `GET /api/search?q=&limit=`. `url` and `thumb` are paths on the app's own
/// address (`WorkspaceSearch.resolve`).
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

/// An app's search answer.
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

/// One app's hits, ready to show: their addresses made absolute on the app's own origin.
public struct SearchGroup: Sendable, Identifiable, Equatable {
    public struct Hit: Sendable, Identifiable, Equatable {
        public let hit: SearchHit
        /// Where it is in the app (the module opens it, when it knows the path).
        public let url: URL?
        public let thumb: URL?
        public var id: String { hit.id }
    }
    /// The app's id (OwnWing ID's application id, the module's).
    public let app: String
    public let items: [Hit]
    public var id: String { app }
}

/// The hub's search across the apps (packages/contracts/workspace/README.md § Search): each signed-in module
/// is asked with its own session; this merges the answers.
public enum WorkspaceSearch {
    /// Results per app on the hub.
    public static let limit = 8

    /// The text to send, or nil when there is nothing to search for.
    public static func query(_ text: String) -> String? {
        let q = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return q.isEmpty ? nil : q
    }

    /// A path on the app's address made absolute (`/drive/3?open=14` on `https://files.example.com`);
    /// an absolute http(s) address stays as it is.
    public static func resolve(_ path: String?, against base: URL) -> URL? {
        guard let path, !path.isEmpty else { return nil }
        if let u = URL(string: path), let scheme = u.scheme?.lowercased(), scheme == "http" || scheme == "https" { return u }
        var s = base.absoluteString
        while s.hasSuffix("/") { s.removeLast() }
        return URL(string: s + (path.hasPrefix("/") ? path : "/" + path))
    }

    /// The answers in the order of `order` (the hub's app order; apps not in it follow, by id),
    /// each made absolute on its app's address. Apps with no hits are left out; a hit repeated in
    /// one app shows once.
    public static func groups(_ answers: [(app: String, base: URL, hits: SearchHits)], order: [String]) -> [SearchGroup] {
        func rank(_ app: String) -> (Int, String) { (order.firstIndex(of: app) ?? order.count, app) }
        return answers
            .sorted { rank($0.app) < rank($1.app) }
            .compactMap { a in
                var seen = Set<String>()
                let items = a.hits.items.filter { seen.insert($0.id).inserted }.map {
                    SearchGroup.Hit(hit: $0, url: resolve($0.url, against: a.base), thumb: resolve($0.thumb, against: a.base))
                }
                return items.isEmpty ? nil : SearchGroup(app: a.app, items: items)
            }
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
}

// MARK: - Today

/// One line of an app's `GET /api/today?days=`: an event (`start`/`end`) or a reminder (`due`).
public struct TodayItem: Decodable, Sendable, Hashable, Identifiable {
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

    public init(id: String, title: String, kind: String, url: String = "/", subtitle: String? = nil, start: Double? = nil, end: Double? = nil, allDay: Bool? = nil, due: Double? = nil, color: String? = nil) {
        self.id = id; self.title = title; self.kind = kind; self.url = url; self.subtitle = subtitle
        self.start = start; self.end = end; self.allDay = allDay; self.due = due; self.color = color
    }

    enum CodingKeys: String, CodingKey { case id, title, kind, url, subtitle, start, end, allDay, due, color }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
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
}

/// Calendar's or Reminders' answer for the hub's Today card.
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

/// A line of the hub's Today card, and the app it came from (a tap opens it).
public struct TodayLine: Sendable, Identifiable, Equatable {
    public let app: String
    public let item: TodayItem
    /// A reminder past its due time.
    public let overdue: Bool
    public var id: String { "\(app)/\(item.id)" }
}

/// The hub's Today card (named for the hub: an extension may well have a `Today` of its own).
public enum HubToday {
    /// The apps whose `/api/today` the hub reads, by application id.
    public static let apps = ["calendar", "reminders"]

    /// The hub's Today lines from every app's feed: events not over yet, reminders due (overdue
    /// first, those with no time after the timed ones), by time, at most `limit`.
    public static func lines(_ feeds: [TodayFeed], now: Date = Date(), limit: Int = 5) -> [TodayLine] {
        let nowMs = now.timeIntervalSince1970 * 1000
        var seen = Set<String>()
        var out: [TodayLine] = []
        for f in feeds {
            for i in f.items where seen.insert("\(f.app)/\(i.id)").inserted {
                if i.isReminder {
                    out.append(TodayLine(app: f.app, item: i, overdue: (i.due ?? .infinity) < nowMs))
                } else {
                    // an event that has ended is gone; one without an end lasts until its start
                    if (i.end ?? i.start ?? .infinity) > nowMs { out.append(TodayLine(app: f.app, item: i, overdue: false)) }
                }
            }
        }
        return Array(out.enumerated().sorted { a, b in
            let (x, y) = (a.element.item, b.element.item)
            // all-day events first, then by time, untimed reminders last; ties keep the feeds' order
            let kx = (x.isAllDay ? 0 : 1, x.time ?? .infinity), ky = (y.isAllDay ? 0 : 1, y.time ?? .infinity)
            return kx != ky ? kx < ky : a.offset < b.offset
        }.map(\.element).prefix(limit))
    }
}

// MARK: - Storage

/// What one person's data takes in one app (`GET <eventsUrl>/api/usage`, asked by OwnWing ID).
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
    /// then OwnWing ID removes them.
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
        /// The folder under OwnWing ID's archive holding each app's export.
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

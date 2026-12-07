import Foundation

// One feed in OwnWing, every app posts, every system shows it (tools/agent/decisions/0019-notifications.md,
// packages/contracts/notifications/README.md): the inbox is the whole list, an app's own Notifications place the
// same list for that app. The phones and the Mac ask OwnWing directly with the access token, as Home's search does.
// Decoders are lenient: a new field is ignored, a missing optional one is nil, and one item the phone can't read
// is left out instead of failing the whole answer. Times are ms since 1970.

/// The notifications' shapes, rules and limits, the same as the web's and Android's.
public enum Notifications {
    /// One page of the list (the server's default; the next one loads as the end comes into view).
    public static let pageSize = 50
    /// Local notifications shown for one look at most; then one "{count} more notifications".
    public static let maxAlerts = 5
    /// How often the app asks while it is open.
    public static let pollSeconds: Double = 60

    /// One notification: its app, a kind, a title and body (in the person's language), where a tap goes.
    public struct Item: Decodable, Sendable, Hashable, Identifiable {
        /// A link under the body (`Try again`), opened the same way as the notification.
        public struct Action: Decodable, Sendable, Hashable, Identifiable {
            public let id: String
            public let title: String
            public let url: String

            public init(id: String, title: String, url: String) { self.id = id; self.title = title; self.url = url }
        }
        public let id: String
        /// The client id of the app that posted it (`photos`, an extension's id), `ownwing` for OwnWing's own.
        public let app: String
        public let kind: String
        public let title: String
        public let body: String?
        /// Absolute on the app's address; nil: a tap only marks it read.
        public let url: String?
        public let time: Double
        public var read: Bool
        public let actions: [Action]

        public init(id: String, app: String, kind: String = "", title: String, body: String? = nil, url: String? = nil, time: Double, read: Bool = false, actions: [Action] = []) {
            self.id = id; self.app = app; self.kind = kind; self.title = title; self.body = body; self.url = url
            self.time = time; self.read = read; self.actions = actions
        }

        enum CodingKeys: String, CodingKey { case id, app, kind, title, body, url, time, read, actions }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            id = try c.decode(LenientString.self, forKey: .id).value
            app = try c.decode(String.self, forKey: .app)
            title = try c.decode(String.self, forKey: .title)
            kind = (try? c.decodeIfPresent(String.self, forKey: .kind)) ?? ""
            body = (try? c.decodeIfPresent(String.self, forKey: .body)).flatMap { $0.isEmpty ? nil : $0 }
            url = (try? c.decodeIfPresent(String.self, forKey: .url)).flatMap { $0.isEmpty ? nil : $0 }
            time = (try? c.decodeIfPresent(Double.self, forKey: .time)) ?? 0
            read = (try? c.decodeIfPresent(Bool.self, forKey: .read)) ?? false
            actions = Array(c.lossy(Action.self, .actions).prefix(3))
        }

        public var date: Date { Date(timeIntervalSince1970: time / 1000) }
    }

    /// An app present in the person's notifications: its launcher name, address, colour and unread count, in the
    /// launcher's order (OwnWing's own first). Badges and the group headings come from it.
    public struct AppCount: Decodable, Sendable, Hashable, Identifiable {
        public let app: String
        public let name: String
        public let url: String
        /// `#RRGGBB`
        public let color: String?
        public let unread: Int
        public var id: String { app }

        public init(app: String, name: String, url: String = "", color: String? = nil, unread: Int = 0) {
            self.app = app; self.name = name; self.url = url; self.color = color; self.unread = unread
        }

        enum CodingKeys: String, CodingKey { case app, name, url, color, unread }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            app = try c.decode(String.self, forKey: .app)
            name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? app
            url = (try? c.decodeIfPresent(String.self, forKey: .url)) ?? ""
            color = try? c.decodeIfPresent(String.self, forKey: .color)
            unread = (try? c.decodeIfPresent(Int.self, forKey: .unread)) ?? 0
        }
    }

    /// `GET /api/notifications`: one page, newest first; `unread` counts what the view holds (every app, or one).
    public struct Page: Decodable, Sendable, Equatable {
        public var items: [Item]
        public var unread: Int
        public var apps: [AppCount]
        /// The `before` of the next page (older ones); nil: this was the last.
        public var next: Double?

        public init(items: [Item] = [], unread: Int = 0, apps: [AppCount] = [], next: Double? = nil) {
            self.items = items; self.unread = unread; self.apps = apps; self.next = next
        }

        enum CodingKeys: String, CodingKey { case items, unread, apps, next }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            var seen = Set<String>()
            items = c.lossy(Item.self, .items).filter { seen.insert($0.id).inserted }
            unread = (try? c.decodeIfPresent(Int.self, forKey: .unread)) ?? items.filter { !$0.read }.count
            apps = c.lossy(AppCount.self, .apps)
            next = (try? c.decodeIfPresent(Double.self, forKey: .next)) ?? nil
        }
    }

    /// Settings › Notifications: every app the person may use (OwnWing's own first), each on or off.
    public struct Settings: Decodable, Sendable, Equatable {
        public struct App: Decodable, Sendable, Hashable, Identifiable {
            public let app: String
            public let name: String
            public let url: String
            public let color: String?
            public var on: Bool
            public var id: String { app }

            public init(app: String, name: String, url: String = "", color: String? = nil, on: Bool = true) {
                self.app = app; self.name = name; self.url = url; self.color = color; self.on = on
            }

            enum CodingKeys: String, CodingKey { case app, name, url, color, on }
            public init(from decoder: Decoder) throws {
                let c = try decoder.container(keyedBy: CodingKeys.self)
                app = try c.decode(String.self, forKey: .app)
                name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? app
                url = (try? c.decodeIfPresent(String.self, forKey: .url)) ?? ""
                color = try? c.decodeIfPresent(String.self, forKey: .color)
                on = (try? c.decodeIfPresent(Bool.self, forKey: .on)) ?? true
            }
        }
        public var apps: [App]

        public init(apps: [App]) { self.apps = apps }

        enum CodingKeys: String, CodingKey { case apps }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            apps = c.lossy(App.self, .apps)
        }
    }

    // MARK: rules

    /// The bell's badge: nil at 0, the count, `99+` above 99.
    public static func badge(_ count: Int) -> String? {
        count <= 0 ? nil : count > 99 ? "99+" : String(count)
    }

    /// One day of the list, newest first.
    public struct Day: Sendable, Equatable, Identifiable {
        /// The day's start, in the calendar the rows were grouped with.
        public let start: Date
        public let items: [Item]
        public var id: Double { start.timeIntervalSince1970 }
    }

    /// The rows by day (Today, Yesterday, then the date), keeping their order (newest first).
    public static func days(_ items: [Item], calendar: Calendar = .current) -> [Day] {
        var out: [Day] = []
        for item in items {
            let start = calendar.startOfDay(for: item.date)
            if let last = out.last, last.start == start {
                out[out.count - 1] = Day(start: start, items: last.items + [item])
            } else if let i = out.firstIndex(where: { $0.start == start }) {
                out[i] = Day(start: start, items: out[i].items + [item])
            } else {
                out.append(Day(start: start, items: [item]))
            }
        }
        return out
    }

    /// One app's rows within a day (the inbox's small heading, then its notifications).
    public struct AppGroup: Sendable, Equatable, Identifiable {
        public let app: String
        public let items: [Item]
        public var id: String { app }
    }

    /// A day's rows grouped by app, the groups ordered by their newest one.
    public static func byApp(_ items: [Item]) -> [AppGroup] {
        var order: [String] = []
        var groups: [String: [Item]] = [:]
        for item in items.sorted(by: { $0.time > $1.time }) {
            if groups[item.app] == nil { order.append(item.app) }
            groups[item.app, default: []].append(item)
        }
        return order.map { AppGroup(app: $0, items: groups[$0] ?? []) }
    }

    /// What a day's heading says: `Today`, `Yesterday`, else the weekday, day and month in the person's language
    /// (the year only when it isn't this year).
    public static func dayTitle(_ day: Date, now: Date = Date(), calendar: Calendar = .current, locale: Locale = I18n.locale) -> String {
        if calendar.isDate(day, inSameDayAs: now) { return t("ios.notifications.today", "Today") }
        if let y = calendar.date(byAdding: .day, value: -1, to: now), calendar.isDate(day, inSameDayAs: y) {
            return t("ios.notifications.yesterday", "Yesterday")
        }
        var style = Date.FormatStyle(locale: locale, calendar: calendar, timeZone: calendar.timeZone).weekday(.wide).day().month(.wide)
        if calendar.component(.year, from: day) != calendar.component(.year, from: now) { style = style.year() }
        return day.formatted(style)
    }

    /// What one look shows as local notifications: the unread ones newer than the last look, newest first, at most
    /// `maxAlerts`; `more` the rest, told as one summary.
    public struct AlertPlan: Sendable, Equatable {
        public let shown: [Item]
        public let more: Int
        public var isEmpty: Bool { shown.isEmpty && more == 0 }
    }

    public static func alerts(_ items: [Item], after seen: Double) -> AlertPlan {
        let fresh = items.filter { !$0.read && $0.time > seen }.sorted { $0.time > $1.time }
        return AlertPlan(shown: Array(fresh.prefix(maxAlerts)), more: max(0, fresh.count - maxAlerts))
    }

    /// The list's query: `app` one app's only, `since` newer than that, `before` older than that, `limit` 0…100.
    public static func query(app: String?, since: Double?, before: Double?, limit: Int?) -> String {
        var items: [URLQueryItem] = []
        if let app, !app.isEmpty { items.append(URLQueryItem(name: "app", value: app)) }
        if let since { items.append(URLQueryItem(name: "since", value: String(Int64(since)))) }
        if let before { items.append(URLQueryItem(name: "before", value: String(Int64(before)))) }
        if let limit { items.append(URLQueryItem(name: "limit", value: String(max(0, min(100, limit))))) }
        var c = URLComponents()
        c.queryItems = items
        return items.isEmpty ? "" : "?" + (c.percentEncodedQuery ?? "")
    }
}

extension OwnWingID {
    /// The person's notifications (`GET /api/notifications`): every app's, or `app`'s only.
    public func notifications(app: String? = nil, since: Double? = nil, before: Double? = nil, limit: Int? = nil) async throws -> Notifications.Page {
        try await call("GET", "/api/notifications" + Notifications.query(app: app, since: since, before: before, limit: limit), as: Notifications.Page.self)
    }

    private struct Unread: Decodable { let unread: Int }

    private func body(ids: [String]?, app: String?) -> [String: Any] {
        var b: [String: Any] = [:]
        if let ids { b["ids"] = ids }
        if let app, !app.isEmpty { b["app"] = app }
        return b
    }

    /// Marks `ids` read (nil: all of `app`, or of every app); what stays unread in that view.
    @discardableResult
    public func readNotifications(ids: [String]? = nil, app: String? = nil) async throws -> Int {
        try await call("POST", "/api/notifications/read", body: body(ids: ids, app: app), as: Unread.self).unread
    }

    /// Removes `ids` for good (nil: all of `app`, or of every app); what stays unread in that view.
    @discardableResult
    public func clearNotifications(ids: [String]? = nil, app: String? = nil) async throws -> Int {
        try await call("POST", "/api/notifications/clear", body: body(ids: ids, app: app), as: Unread.self).unread
    }

    /// Settings › Notifications: every app the person may use, each on or off.
    public func notificationSettings() async throws -> Notifications.Settings {
        try await call("GET", "/api/notifications/settings", as: Notifications.Settings.self)
    }

    /// Turns one app's notifications on or off for this person, everywhere.
    public func setNotifications(app: String, on: Bool) async throws -> Notifications.Settings {
        try await call("PUT", "/api/notifications/settings", body: ["app": app, "on": on], as: Notifications.Settings.self)
    }
}

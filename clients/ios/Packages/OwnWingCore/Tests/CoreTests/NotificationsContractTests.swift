import XCTest
@testable import OwnWingCore

/// OwnWing's notifications (packages/contracts/notifications/README.md): the list and Settings › Notifications,
/// decoded from the contract's fixtures, and the rules every system shares (days, groups by app, the badge, alerts).
final class NotificationsContractTests: XCTestCase {
    struct Envelope<T: Decodable>: Decodable { let ok: Bool; let data: T }

    func testListDecodes() throws {
        let env = try JSONDecoder().decode(Envelope<Notifications.Page>.self, from: Fixtures.data("notifications", "list.json"))
        XCTAssertTrue(env.ok)
        let page = env.data
        XCTAssertEqual(page.items.map(\.app), ["reminders", "files", "photos", "ownwing"])
        XCTAssertEqual(page.unread, 3)
        XCTAssertNil(page.next)

        let reminder = page.items[0]
        XCTAssertEqual(reminder.id, "n_wYYhxRePLRC7IiOZ")
        XCTAssertEqual(reminder.kind, "reminder.due")
        XCTAssertEqual(reminder.title, "Water the plants")
        XCTAssertEqual(reminder.body, "Due now · Home")
        XCTAssertEqual(reminder.url, "https://reminders.example.com/r/9")
        XCTAssertEqual(reminder.time, 1796592192682)
        XCTAssertFalse(reminder.read)
        XCTAssertTrue(reminder.actions.isEmpty)

        let backup = page.items[2]
        XCTAssertEqual(backup.kind, "backup.failed")
        XCTAssertEqual(backup.actions, [.init(id: "retry", title: "Try again", url: "https://photos.example.com/backup?retry=1")])

        let device = page.items[3]
        XCTAssertTrue(device.read)
        XCTAssertEqual(device.app, "ownwing")

        XCTAssertEqual(page.apps.map(\.app), ["ownwing", "photos", "files", "reminders"])
        XCTAssertEqual(page.apps[0].name, "OwnWing")
        XCTAssertNil(page.apps[0].color)
        XCTAssertEqual(page.apps[0].unread, 0)
        XCTAssertEqual(page.apps[1].color, "#F4CE23")
        XCTAssertEqual(page.apps[1].url, "https://photos.example.com")
        XCTAssertEqual(page.apps[3].unread, 1)
    }

    func testSettingsDecode() throws {
        let env = try JSONDecoder().decode(Envelope<Notifications.Settings>.self, from: Fixtures.data("notifications", "settings.json"))
        let apps = env.data.apps
        XCTAssertEqual(apps.first?.app, "ownwing")
        XCTAssertEqual(apps.map(\.app), ["ownwing", "photos", "files", "notes", "calendar", "reminders", "contacts", "sample-notes"])
        XCTAssertEqual(apps.first { $0.app == "notes" }?.on, false)
        XCTAssertEqual(apps.filter(\.on).count, 7)
        XCTAssertEqual(apps.last?.name, "Sample Notes")
        XCTAssertEqual(apps.last?.color, "#FFD60A")
    }

    func testListIsLenient() throws {
        // a numeric id, an unknown field, an item with no title (left out), a duplicate, an empty body, no counts
        let json = #"{"items":[{"id":7,"app":"notes","title":"Shared","time":5,"extra":1,"body":""},{"id":"x","app":"notes","time":4},{"id":"7","app":"notes","title":"Again","time":3}],"next":4}"#
        let page = try JSONDecoder().decode(Notifications.Page.self, from: Data(json.utf8))
        XCTAssertEqual(page.items.map(\.id), ["7"])
        XCTAssertNil(page.items[0].body)
        XCTAssertNil(page.items[0].url)
        XCTAssertEqual(page.unread, 1)
        XCTAssertEqual(page.next, 4)
        XCTAssertTrue(page.apps.isEmpty)
    }

    func testBadge() {
        XCTAssertNil(Notifications.badge(0))
        XCTAssertEqual(Notifications.badge(7), "7")
        XCTAssertEqual(Notifications.badge(99), "99")
        XCTAssertEqual(Notifications.badge(100), "99+")
    }

    func item(_ id: String, _ app: String, _ time: Double, read: Bool = false) -> Notifications.Item {
        .init(id: id, app: app, title: id, time: time, read: read)
    }

    func testDaysAndGroups() {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC")!
        let now = Date(timeIntervalSince1970: 1_796_634_000) // 2026-12-07 09:00 UTC
        let ms = now.timeIntervalSince1970 * 1000
        let hour = 3_600_000.0
        let items = [item("a", "photos", ms - hour), item("b", "files", ms - 2 * hour), item("c", "photos", ms - 3 * hour),
                     item("d", "ownwing", ms - 26 * hour), item("e", "files", ms - 80 * hour)]
        let days = Notifications.days(items, calendar: cal)
        XCTAssertEqual(days.map { $0.items.map(\.id) }, [["a", "b", "c"], ["d"], ["e"]])
        XCTAssertEqual(Notifications.dayTitle(days[0].start, now: now, calendar: cal), "Today")
        XCTAssertEqual(Notifications.dayTitle(days[1].start, now: now, calendar: cal), "Yesterday")
        XCTAssertFalse(Notifications.dayTitle(days[2].start, now: now, calendar: cal).isEmpty)
        // within a day, by app, ordered by each one's newest
        let groups = Notifications.byApp(days[0].items)
        XCTAssertEqual(groups.map(\.app), ["photos", "files"])
        XCTAssertEqual(groups[0].items.map(\.id), ["a", "c"])
    }

    func testAlertsShowFiveThenASummary() {
        let items = (1...8).map { item("n\($0)", "files", Double($0) * 10) } + [item("old", "files", 5), item("seen", "files", 50, read: true)]
        let plan = Notifications.alerts(items, after: 10)
        XCTAssertEqual(plan.shown.map(\.id), ["n8", "n7", "n6", "n5", "n4"])
        XCTAssertEqual(plan.more, 2)
        XCTAssertTrue(Notifications.alerts(items, after: 100).isEmpty)
    }

    func testQuery() {
        XCTAssertEqual(Notifications.query(app: nil, since: nil, before: nil, limit: nil), "")
        XCTAssertEqual(Notifications.query(app: "photos", since: 1796592192682, before: nil, limit: 500), "?app=photos&since=1796592192682&limit=100")
        XCTAssertEqual(Notifications.query(app: nil, since: nil, before: 12, limit: 0), "?before=12&limit=0")
    }
}

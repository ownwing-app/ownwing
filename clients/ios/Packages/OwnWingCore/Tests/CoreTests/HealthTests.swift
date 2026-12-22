import XCTest
@testable import OwnWingCore

/// What the phone sends an extension that reads health data (packages/contracts/health/README.md).
final class HealthTests: XCTestCase {
    var paris: Calendar { var c = Calendar(identifier: .gregorian); c.timeZone = TimeZone(identifier: "Europe/Paris")!; return c }
    func at(_ s: String) -> Date { ISO8601DateFormatter().date(from: s)! }

    func testTheContractsPost() throws {
        let raw = try Fixtures.data("health", "day.json")
        let post = try JSONDecoder().decode(Health.Post.self, from: raw)
        XCTAssertEqual(post.days.map(\.day), ["2026-12-20", "2026-12-21"])
        XCTAssertEqual(post.days[0].workouts?.map(\.type), ["strength", "walking"])
        XCTAssertNil(post.days[1].weightKg)
        // what this app writes is what the contract shows, field for field
        let ours = try JSONSerialization.jsonObject(with: JSONEncoder().encode(post)) as? NSDictionary
        XCTAssertEqual(ours, try JSONSerialization.jsonObject(with: raw) as? NSDictionary)
    }

    func testARequestKeepsTheKindsThisBuildKnows() throws {
        let r = try JSONDecoder().decode(Health.Request.self, from: Data(#"{"path":"/api/health","read":["steps","telepathy","weight"]}"#.utf8))
        XCTAssertEqual(r, Health.Request(path: "/api/health", read: [.steps, .weight]))
    }

    func testNinetyDaysThenTwoBeforeTheLast() {
        let now = at("2026-12-21T09:00:00Z")
        XCTAssertEqual(Health.key(Health.start(lastSent: nil, now: now, calendar: paris), paris), "2026-09-23")
        XCTAssertEqual(Health.key(Health.start(lastSent: at("2026-12-20T20:00:00Z"), now: now, calendar: paris), paris), "2026-12-18")
        XCTAssertEqual(Health.key(Health.start(lastSent: at("2026-01-02T20:00:00Z"), now: now, calendar: paris), paris), "2026-09-23", "a long absence: 90 days, no more")
        XCTAssertEqual(Health.key(Health.start(lastSent: at("2027-01-02T20:00:00Z"), now: now, calendar: paris), paris), "2026-09-23", "a clock set back")
        XCTAssertEqual(Health.days(from: Health.start(lastSent: nil, now: now, calendar: paris), to: now, calendar: paris).count, Health.firstDays)
    }

    func testDaysAreThePhonesOwn() {
        // 23:30 UTC is tomorrow in Paris; the clocks go forward on 28 March 2027 (23 hours)
        XCTAssertEqual(Health.key(at("2026-12-20T23:30:00Z"), paris), "2026-12-21")
        let days = Health.days(from: at("2027-03-27T12:00:00Z"), to: at("2027-03-29T12:00:00Z"), calendar: paris)
        XCTAssertEqual(days.map(\.key), ["2027-03-27", "2027-03-28", "2027-03-29"])
        XCTAssertEqual(days[1].to.timeIntervalSince(days[1].from), 23 * 3600)
        // another calendar on the phone, the same day on the wire
        var buddhist = Calendar(identifier: .buddhist)
        buddhist.timeZone = TimeZone(identifier: "Europe/Paris")!
        XCTAssertEqual(Health.key(at("2026-12-21T09:00:00Z"), buddhist), "2026-12-21")
    }

    func testEmptyDaysBeforeTheFirstOneStayHome() {
        let days = [Health.Day(day: "2026-12-18", workouts: []), Health.Day(day: "2026-12-19", steps: 10), Health.Day(day: "2026-12-20")]
        XCTAssertEqual(Health.post(days, timeZone: paris.timeZone)?.days.map(\.day), ["2026-12-19", "2026-12-20"])
        XCTAssertNil(Health.post([Health.Day(day: "2026-12-18")], timeZone: paris.timeZone), "refused, or nothing there: no post")
    }
}

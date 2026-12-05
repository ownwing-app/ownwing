import XCTest
@testable import OwnWingCore

/// What every app answers across the workspace (packages/contracts/workspace/README.md): search hits, the
/// Today feed, storage, and removing a person for good, decoded from the contract's fixtures; and
/// the hub's helpers that merge them.
final class WorkspaceContractTests: XCTestCase {
    struct Envelope<T: Decodable>: Decodable { let ok: Bool; let data: T }

    func testFilesSearchHitsDecode() throws {
        let hits = try JSONDecoder().decode(SearchHits.self, from: Fixtures.data("files", "search-hits.json"))
        XCTAssertEqual(hits.app, "files")
        XCTAssertEqual(hits.items.map(\.id), ["14", "3"])
        let pdf = hits.items[0]
        XCTAssertEqual(pdf.title, "Lease 2026.pdf")
        XCTAssertEqual(pdf.subtitle, "Taxes 2026")
        XCTAssertEqual(pdf.kind, "pdf")
        XCTAssertEqual(pdf.url, "/drive/3?open=14")
        XCTAssertEqual(pdf.thumb, "/t/14/s?v=61f12d387723d")
        XCTAssertEqual(pdf.date, 1792940246941)
        XCTAssertNotNil(pdf.when)
        XCTAssertEqual(hits.items[1].kind, "folder")
        XCTAssertNil(hits.items[1].thumb)
    }

    func testPhotosSearchHitsDecode() throws {
        let hits = try JSONDecoder().decode(SearchHits.self, from: Fixtures.data("photos", "search-hits.json"))
        XCTAssertEqual(hits.app, "photos")
        XCTAssertEqual(hits.items.map(\.kind), ["photo", "video"])
        XCTAssertEqual(hits.items[0].url, "/search?q=beach&photo=412")
        XCTAssertEqual(hits.items[0].thumb, "/t/0000000000a1b2c3/s")
        XCTAssertEqual(hits.items[1].subtitle, "2025-08-15")
    }

    func testSearchIsLenient() throws {
        // a numeric id, an unknown field, a hit with no title (left out), no subtitle
        let json = #"{"app":"notes","more":1,"items":[{"id":7,"title":"Groceries","kind":"note","url":"/n/7","extra":true},{"id":"8","kind":"note"}]}"#
        let hits = try JSONDecoder().decode(SearchHits.self, from: Data(json.utf8))
        XCTAssertEqual(hits.items.count, 1)
        XCTAssertEqual(hits.items[0].id, "7")
        XCTAssertNil(hits.items[0].subtitle)
    }

    func testOwnWingIDSearchDecodes() throws {
        // OwnWing ID's gathered answer for its web top bar: the same items, absolute
        struct Group: Decodable { let app: String; let name: String; let url: String; let items: [SearchHit] }
        struct R: Decodable { let groups: [Group]; let unavailable: [String] }
        let r = try JSONDecoder().decode(Envelope<R>.self, from: Fixtures.data("auth", "search.json")).data
        XCTAssertEqual(r.groups.map(\.app), ["photos"])
        XCTAssertEqual(r.groups[0].name, "Photos")
        XCTAssertEqual(r.groups[0].items[0].url, "https://photos.example.com/search?q=lease&photo=7")
        XCTAssertEqual(r.groups[0].items[0].thumb, "https://photos.example.com/t/00000000000000a7/s")
        XCTAssertEqual(r.unavailable, [])
    }

    func testSearchGroupsMergeInOrderAndResolve() throws {
        let files = try JSONDecoder().decode(SearchHits.self, from: Fixtures.data("files", "search-hits.json"))
        let photos = try JSONDecoder().decode(SearchHits.self, from: Fixtures.data("photos", "search-hits.json"))
        let empty = SearchHits(app: "notes", items: [])
        let dup = SearchHits(app: "zeta", items: [SearchHit(id: "1", title: "a", kind: "x", url: "https://other.example.com/x"), SearchHit(id: "1", title: "a", kind: "x", url: "/x")])
        let groups = WorkspaceSearch.groups([
            (app: "zeta", base: URL(string: "https://zeta.example.com")!, hits: dup),
            (app: "files", base: URL(string: "https://files.example.com/")!, hits: files),
            (app: "notes", base: URL(string: "https://notes.example.com")!, hits: empty),
            (app: "photos", base: URL(string: "https://photos.example.com")!, hits: photos),
        ], order: ["photos", "files", "notes"])
        XCTAssertEqual(groups.map(\.app), ["photos", "files", "zeta"])
        XCTAssertEqual(groups[1].items[0].url?.absoluteString, "https://files.example.com/drive/3?open=14")
        XCTAssertEqual(groups[1].items[0].thumb?.absoluteString, "https://files.example.com/t/14/s?v=61f12d387723d")
        XCTAssertNil(groups[1].items[1].thumb)
        XCTAssertEqual(groups[0].items[0].thumb?.absoluteString, "https://photos.example.com/t/0000000000a1b2c3/s")
        // a repeated hit shows once; an absolute address stays as it is
        XCTAssertEqual(groups[2].items.count, 1)
        XCTAssertEqual(groups[2].items[0].url?.absoluteString, "https://other.example.com/x")
    }

    func testSearchHelpers() {
        XCTAssertNil(WorkspaceSearch.query("   \n"))
        XCTAssertEqual(WorkspaceSearch.query("  lease "), "lease")
        XCTAssertEqual(WorkspaceSearch.resolve("t/1/s", against: URL(string: "https://a.example.com")!)?.absoluteString, "https://a.example.com/t/1/s")
        XCTAssertNil(WorkspaceSearch.resolve(nil, against: URL(string: "https://a.example.com")!))
        let r = WorkspaceSearch.route("/drive/3?open=14")
        XCTAssertEqual(r.segments, ["drive", "3"])
        XCTAssertEqual(r.query["open"], "14")
        let p = WorkspaceSearch.route("/search?q=beach&photo=412")
        XCTAssertEqual(p.segments, ["search"])
        XCTAssertEqual(p.query, ["q": "beach", "photo": "412"])
    }

    func testTodayDecodes() throws {
        let feed = try JSONDecoder().decode(TodayFeed.self, from: Fixtures.data("workspace", "today.json"))
        XCTAssertEqual(feed.app, "calendar")
        XCTAssertEqual(feed.items.map(\.id), ["ev_91c0", "ev_7f3a", "rm_22d1"])
        let birthday = feed.items[0]
        XCTAssertTrue(birthday.isAllDay)
        XCTAssertEqual(birthday.start, 1796083200000)
        XCTAssertEqual(birthday.color, "#34C759")
        let dentist = feed.items[1]
        XCTAssertEqual(dentist.subtitle, "Dr. Martin · 12 Main Street")
        XCTAssertEqual(dentist.end, 1796119200000)
        XCTAssertFalse(dentist.isAllDay)
        let bill = feed.items[2]
        XCTAssertTrue(bill.isReminder)
        XCTAssertEqual(bill.due, 1796126400000)
        XCTAssertEqual(bill.time, 1796126400000)
        XCTAssertEqual(bill.url, "/reminder/rm_22d1")
    }

    func testTodayLines() throws {
        let calendar = try JSONDecoder().decode(TodayFeed.self, from: Fixtures.data("workspace", "today.json"))
        let reminders = TodayFeed(app: "reminders", items: [
            TodayItem(id: "a", title: "Call the plumber", kind: "reminder"),
            TodayItem(id: "b", title: "Return the book", kind: "reminder", due: 1796100000000),
        ])
        // an hour before the dentist
        let before = Date(timeIntervalSince1970: 1796112000)
        let lines = HubToday.lines([calendar, reminders], now: before, limit: 10)
        XCTAssertEqual(lines.map(\.item.id), ["ev_91c0", "b", "ev_7f3a", "rm_22d1", "a"])
        XCTAssertEqual(lines.first { $0.item.id == "b" }?.overdue, true)
        XCTAssertEqual(lines.first { $0.item.id == "rm_22d1" }?.overdue, false)
        XCTAssertEqual(lines.last?.app, "reminders")
        // after the dentist: that event is gone; the limit holds
        let after = Date(timeIntervalSince1970: 1796119201)
        XCTAssertFalse(HubToday.lines([calendar], now: after).contains { $0.item.id == "ev_7f3a" })
        XCTAssertEqual(HubToday.lines([calendar, reminders], now: before, limit: 2).count, 2)
        XCTAssertTrue(HubToday.lines([TodayFeed(app: "calendar", items: [])]).isEmpty)
        // the same feed twice shows each line once
        XCTAssertEqual(HubToday.lines([calendar, calendar], now: before).count, 3)
    }

    func testUsageDecodes() throws {
        let files = try JSONDecoder().decode(AppUsage.self, from: Fixtures.data("files", "usage.json"))
        XCTAssertEqual(files.app, "files")
        XCTAssertEqual(files.bytes, 1_073_741_824)
        XCTAssertEqual(files.items, 212)
        let photos = try JSONDecoder().decode(AppUsage.self, from: Fixtures.data("photos", "usage.json"))
        XCTAssertEqual(photos.bytes, 48_318_382_080)
        XCTAssertEqual(photos.items, 12480)
    }

    func testStorageDecodes() throws {
        let s = try JSONDecoder().decode(Envelope<OwnWingID.StorageReport>.self, from: Fixtures.data("auth", "storage.json")).data
        XCTAssertTrue(s.sub.hasPrefix("u_"))
        XCTAssertEqual(s.total, 1000)
        XCTAssertEqual(s.quotaBytes, 10_737_418_240)
        XCTAssertFalse(s.over)
        XCTAssertEqual(s.apps.map(\.app), ["photos"])
        XCTAssertEqual(s.apps[0].name, "Photos")
        XCTAssertEqual(s.apps[0].items, 3)
        XCTAssertEqual(s.apps[0].bytes, 1000)
        XCTAssertEqual(s.unavailable, [])
        XCTAssertEqual(try XCTUnwrap(s.used), 1000.0 / 10_737_418_240, accuracy: 1e-9)
    }

    func testStorageWithoutQuota() throws {
        let json = #"{"sub":"u1","total":10,"quotaBytes":null,"apps":[{"app":"files","bytes":3},{"app":"photos","name":"Photos","bytes":7}],"unavailable":["notes"]}"#
        let s = try JSONDecoder().decode(OwnWingID.StorageReport.self, from: Data(json.utf8))
        XCTAssertNil(s.quotaBytes)
        XCTAssertNil(s.used)
        XCTAssertFalse(s.over)
        // largest first; a missing name is the app's id
        XCTAssertEqual(s.apps.map(\.app), ["photos", "files"])
        XCTAssertEqual(s.apps[1].name, "files")
        XCTAssertEqual(s.unavailable, ["notes"])
    }

    func testEraseJobDecodes() throws {
        let job = try JSONDecoder().decode(Envelope<OwnWingID.EraseJob>.self, from: Fixtures.data("auth", "erase.json")).data
        XCTAssertEqual(job.username, "sam")
        XCTAssertEqual(job.state, "done")
        XCTAssertTrue(job.done)
        XCTAssertTrue(job.finished)
        XCTAssertTrue(job.archive.hasPrefix("sam-"))
        XCTAssertEqual(job.apps.map(\.app), ["photos", "files"])
        XCTAssertTrue(job.apps.allSatisfy { $0.exported && $0.erased })
        let started = try XCTUnwrap(job.startedAt)
        XCTAssertGreaterThan(started, 0)
        XCTAssertGreaterThanOrEqual(try XCTUnwrap(job.finishedAt), started)
    }

    func testEraseJobInProgress() throws {
        let json = #"{"sub":"u1","username":"sam","state":"exporting","archive":"sam-2026-12-03","apps":[{"app":"photos","name":"Photos","exported":true,"erased":false},{"app":"files","name":"Files","exported":false,"erased":false,"error":"timed out"}],"startedAt":1}"#
        let job = try JSONDecoder().decode(OwnWingID.EraseJob.self, from: Data(json.utf8))
        XCTAssertFalse(job.finished)
        XCTAssertNil(job.finishedAt)
        XCTAssertEqual(job.apps[1].error, "timed out")
    }
}

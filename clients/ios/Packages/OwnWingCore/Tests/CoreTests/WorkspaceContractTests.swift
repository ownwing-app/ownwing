import XCTest
@testable import OwnWingCore

/// What every app answers across the workspace (packages/contracts/workspace/README.md): search hits, the
/// Today feed, storage, and removing a person for good; and OwnWing's answers that gather them
/// for Home (search, Today), decoded from the contract's fixtures.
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

    func testEveryAppsSearchDecodes() throws {
        // the per-app contract OwnWing gathers: each app's `/api/search` decodes as SearchHits
        let calendar = try JSONDecoder().decode(SearchHits.self, from: Fixtures.data("calendar", "search.json"))
        XCTAssertEqual(calendar.app, "calendar")
        XCTAssertEqual(calendar.items.first?.kind, "event")
        XCTAssertEqual(calendar.items.first?.subtitle, "12 Main Street")
        // a date the phone can't read as milliseconds is no date, not a failed answer
        if let d = calendar.items.first?.date { XCTAssertGreaterThan(d, 1_000_000_000_000) }
        let contacts = try JSONDecoder().decode(SearchHits.self, from: Fixtures.data("contacts", "search.json"))
        XCTAssertEqual(contacts.app, "contacts")
        XCTAssertEqual(contacts.items.map(\.kind), ["contact"])
        XCTAssertEqual(contacts.items.first?.title, "Sam Rivera")
        let notes = try JSONDecoder().decode(SearchHits.self, from: Fixtures.data("notes", "search.json"))
        XCTAssertEqual(notes.app, "notes")
        XCTAssertEqual(notes.items.count, 2)
        XCTAssertTrue(notes.items.allSatisfy { $0.kind == "note" && $0.date != nil })
    }

    func testOwnWingIDSearchDecodes() throws {
        // OwnWing's gathered answer (Home's search): one group per app, absolute addresses on
        // the app, thumbnails on OwnWing
        let r = try JSONDecoder().decode(Envelope<OwnWingID.SearchAnswer>.self, from: Fixtures.data("auth", "search.json")).data
        XCTAssertFalse(r.groups.isEmpty)
        for g in r.groups {
            XCTAssertFalse(g.name.isEmpty)
            XCTAssertTrue(g.url.hasPrefix("https://"), g.url)
            XCTAssertFalse(g.items.isEmpty)
            for hit in g.items {
                XCTAssertTrue(hit.url.hasPrefix(g.url), hit.url)
                XCTAssertTrue(WorkspaceSearch.path(hit.url, origin: g.url).hasPrefix("/"))
                if let thumb = hit.thumb { XCTAssertTrue(thumb.hasPrefix("/api/hub/thumb?"), thumb) }
            }
        }
        let photos = try XCTUnwrap(r.groups.first { $0.app == "photos" })
        XCTAssertEqual(photos.name, "Photos")
        XCTAssertEqual(photos.url, "https://photos.example.com")
        XCTAssertEqual(WorkspaceSearch.path(photos.items[0].url, origin: photos.url), "/search?q=lease&photo=7")
        let thumb = WorkspaceSearch.resolve(photos.items[0].thumb, against: URL(string: "https://ownwing.example.com/")!)
        XCTAssertEqual(thumb?.host, "ownwing.example.com")
        XCTAssertEqual(thumb?.path, "/api/hub/thumb")
    }

    func testOwnWingIDSearchIsLenient() throws {
        // a group with nothing is left out, a repeated hit shows once, a hit with no title is skipped,
        // a missing name is the app's id
        let json = #"{"groups":[{"app":"files","name":"Files","url":"https://files.example.com","items":[{"id":42,"title":"Lease.pdf","kind":"pdf","url":"https://files.example.com/drive/3?open=42","thumb":"/api/hub/thumb?app=files&path=%2Ft%2F42%2Fs"},{"id":"42","title":"Lease.pdf"},{"id":"9"}]},{"app":"notes","url":"https://notes.example.com","items":[]},{"app":"zeta","url":"https://zeta.example.com","items":[{"id":"1","title":"a","url":"https://zeta.example.com/x"}]}],"unavailable":["photos"],"more":1}"#
        let r = try JSONDecoder().decode(OwnWingID.SearchAnswer.self, from: Data(json.utf8))
        XCTAssertEqual(r.groups.map(\.app), ["files", "zeta"])
        XCTAssertEqual(r.groups[0].items.map(\.id), ["42"])
        XCTAssertEqual(r.groups[1].name, "zeta")
        XCTAssertEqual(r.unavailable, ["photos"])
        XCTAssertEqual(WorkspaceSearch.path(r.groups[0].items[0].url, origin: r.groups[0].url), "/drive/3?open=42")
        let empty = try JSONDecoder().decode(OwnWingID.SearchAnswer.self, from: Data("{}".utf8))
        XCTAssertTrue(empty.groups.isEmpty)
        XCTAssertTrue(empty.unavailable.isEmpty)
    }

    func testSearchHelpers() {
        XCTAssertNil(WorkspaceSearch.query("   \n"))
        XCTAssertNil(WorkspaceSearch.query(" a "), "one character is not a search")
        XCTAssertEqual(WorkspaceSearch.query("  lease "), "lease")
        XCTAssertEqual(WorkspaceSearch.query("ab"), "ab")
        XCTAssertEqual(WorkspaceSearch.limit, 5)
        XCTAssertEqual(WorkspaceSearch.resolve("t/1/s", against: URL(string: "https://a.example.com")!)?.absoluteString, "https://a.example.com/t/1/s")
        XCTAssertNil(WorkspaceSearch.resolve(nil, against: URL(string: "https://a.example.com")!))
        // the path a module reads: the app's address off (it may hold a path), else the URL's path
        XCTAssertEqual(WorkspaceSearch.path("https://files.example.com/drive/3?open=42", origin: "https://files.example.com/"), "/drive/3?open=42")
        XCTAssertEqual(WorkspaceSearch.path("https://example.com/files/drive/3", origin: "https://example.com/files"), "/drive/3")
        XCTAssertEqual(WorkspaceSearch.path("https://example.com/files", origin: "https://example.com/files"), "/")
        XCTAssertEqual(WorkspaceSearch.path("https://calendar.example.com/event/a%2Fb#x"), "/event/a%2Fb#x")
        XCTAssertEqual(WorkspaceSearch.path("https://calendar.example.com"), "/")
        XCTAssertEqual(WorkspaceSearch.path("/drive/3"), "/drive/3")
        let r = WorkspaceSearch.route("/drive/3?open=14")
        XCTAssertEqual(r.segments, ["drive", "3"])
        XCTAssertEqual(r.query["open"], "14")
        let p = WorkspaceSearch.route("/search?q=beach&photo=412")
        XCTAssertEqual(p.segments, ["search"])
        XCTAssertEqual(p.query, ["q": "beach", "photo": "412"])
    }

    /// Where each core module opens a hit: the same answers as Android's `WorkspaceSearch.target`.
    func testFoundTargets() throws {
        XCTAssertEqual(WorkspaceSearch.target(.photos, path: "/search?q=beach&photo=412"), .photo(query: "beach", photo: 412))
        XCTAssertEqual(WorkspaceSearch.target(.photos, path: "/search?q=beach"), .photo(query: "beach", photo: nil))
        XCTAssertNil(WorkspaceSearch.target(.photos, path: "/search"))
        XCTAssertEqual(WorkspaceSearch.target(.files, path: "/drive/3?open=14", kind: "pdf", title: "Lease.pdf", subtitle: "Taxes"), .drive(folder: 3, file: 14, folderName: "Taxes"))
        XCTAssertEqual(WorkspaceSearch.target(.files, path: "/drive/3", kind: "folder", title: "Taxes", subtitle: "Documents"), .drive(folder: 3, file: nil, folderName: "Taxes"))
        XCTAssertNil(WorkspaceSearch.target(.files, path: "/trash"))
        XCTAssertNil(WorkspaceSearch.target(.files, path: "/drive/x"))
        XCTAssertEqual(WorkspaceSearch.target(.notes, path: "/note/n_q7s2u5w8y3"), .note("n_q7s2u5w8y3"))
        XCTAssertEqual(WorkspaceSearch.target(.calendar, path: "/event/alex/calendar/70B5A0A5.ics"), .event("alex/calendar/70B5A0A5.ics"))
        XCTAssertEqual(WorkspaceSearch.target(.calendar, path: "/event/alex/my%20cal/e1"), .event("alex/my cal/e1"), "the id as the server knows it, decoded")
        XCTAssertEqual(WorkspaceSearch.target(.reminders, path: "/reminder/alex/reminders/r1"), .reminder("alex/reminders/r1"))
        XCTAssertEqual(WorkspaceSearch.target(.contacts, path: "/contact/alex/contacts/6F1A"), .contact("alex/contacts/6F1A"))
        XCTAssertNil(WorkspaceSearch.target(.calendar, path: "/reminder/alex/reminders/r1"), "another app's link")
        XCTAssertNil(WorkspaceSearch.target(.notes, path: "/note/"))
        XCTAssertNil(WorkspaceSearch.target(.notes, path: "/"))

        // every app's own search answer, and OwnWing's (absolute on each app), names something to open
        let apps: [(ModuleID, String, String)] = [
            (.files, "files", "search-hits.json"), (.photos, "photos", "search-hits.json"), (.calendar, "calendar", "search.json"),
            (.contacts, "contacts", "search.json"), (.notes, "notes", "search.json"),
        ]
        for (m, dir, name) in apps {
            for hit in try JSONDecoder().decode(SearchHits.self, from: Fixtures.data(dir, name)).items {
                XCTAssertNotNil(WorkspaceSearch.target(m, path: WorkspaceSearch.path(hit.url), kind: hit.kind, title: hit.title, subtitle: hit.subtitle), "\(dir): \(hit.url)")
            }
        }
        let reminders = try JSONDecoder().decode(TodayFeed.self, from: Fixtures.data("calendar", "today-reminders.json"))
        XCTAssertEqual(WorkspaceSearch.target(.reminders, path: reminders.items[0].url), .reminder(reminders.items[0].id))
        let r = try JSONDecoder().decode(Envelope<OwnWingID.SearchAnswer>.self, from: Fixtures.data("auth", "search.json")).data
        for g in r.groups {
            let m = try XCTUnwrap(ModuleID(appID: g.app))
            for hit in g.items {
                XCTAssertNotNil(WorkspaceSearch.target(m, path: WorkspaceSearch.path(hit.url, origin: g.url), kind: hit.kind, title: hit.title, subtitle: hit.subtitle), hit.url)
            }
        }
        let hub = try JSONDecoder().decode(Envelope<OwnWingID.HubAnswer>.self, from: Fixtures.data("auth", "hub.json")).data
        for i in hub.today {
            XCTAssertNotNil(WorkspaceSearch.target(try XCTUnwrap(ModuleID(appID: i.app)), path: WorkspaceSearch.path(i.url)), i.url)
        }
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

    func testHubDecodes() throws {
        // OwnWing's Home answer: Today across Calendar and Reminders, each line with its app
        let hub = try JSONDecoder().decode(Envelope<OwnWingID.HubAnswer>.self, from: Fixtures.data("auth", "hub.json")).data
        XCTAssertFalse(hub.today.isEmpty)
        for i in hub.today {
            XCTAssertTrue(["calendar", "reminders"].contains(i.app), i.app)
            XCTAssertFalse(i.title.isEmpty)
            XCTAssertTrue(i.url.hasPrefix("https://"), i.url)
            XCTAssertTrue(WorkspaceSearch.path(i.url).hasPrefix("/"))
            if i.isReminder { XCTAssertNil(i.start) } else { XCTAssertNotNil(i.start) }
        }
        XCTAssertTrue(hub.today.contains { $0.kind == "event" })
        let empty = try JSONDecoder().decode(OwnWingID.HubAnswer.self, from: Data(#"{"today":[{"app":"calendar","title":"no id"}]}"#.utf8))
        XCTAssertTrue(empty.today.isEmpty)
    }

    func testTodayWhen() throws {
        let json = ##"[{"app":"calendar","id":"a","title":"Birthday","kind":"event","url":"https://calendar.example.com/event/a","start":1796515200000,"end":1796601600000,"allDay":true,"color":"#34C759"},{"app":"calendar","id":"b","title":"Dentist","kind":"event","url":"https://calendar.example.com/event/b","subtitle":"12 Main Street","start":1796547600000,"end":1796551200000,"allDay":false},{"app":"reminders","id":"c","title":"Return the book","kind":"reminder","url":"https://calendar.example.com/reminders/c","due":1796490000000},{"app":"reminders","id":"d","title":"Call the plumber","kind":"reminder","url":"https://calendar.example.com/reminders/d"}]"##
        let items = try JSONDecoder().decode([TodayItem].self, from: Data(json.utf8))
        XCTAssertEqual(items.map(\.app), ["calendar", "calendar", "reminders", "reminders"])
        let now = Date(timeIntervalSince1970: 1796544000)  // an hour before the dentist
        XCTAssertEqual(items[0].when(now: now), .allDay)
        XCTAssertEqual(items[1].when(now: now), .at(Date(timeIntervalSince1970: 1796547600)))
        XCTAssertEqual(items[1].subtitle, "12 Main Street")
        XCTAssertEqual(items[2].when(now: now), .overdue)
        XCTAssertEqual(items[2].when(now: Date(timeIntervalSince1970: 1796480000)), .at(Date(timeIntervalSince1970: 1796490000)))
        XCTAssertEqual(items[3].when(now: now), .today)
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

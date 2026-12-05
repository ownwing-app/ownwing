import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import OwnWingCore
@testable import PhotosCore

/// Answers requests from the packages/contracts/photos fixtures and records what was asked.
final class PhotosStub: URLProtocol, @unchecked Sendable {
    struct Seen { let method: String; let path: String; let query: String?; let body: [String: Any]?; let headers: [String: String] }
    nonisolated(unsafe) static var seen: [Seen] = []
    nonisolated(unsafe) static var answer: (Int, [String: String], Data) = (200, [:], Data("{}".utf8))
    static let lock = NSLock()

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        var body = request.httpBody
        if body == nil, let s = request.httpBodyStream {
            s.open()
            var d = Data()
            var buf = [UInt8](repeating: 0, count: 4096)
            while s.hasBytesAvailable { let n = s.read(&buf, maxLength: buf.count); if n <= 0 { break }; d.append(buf, count: n) }
            s.close()
            body = d
        }
        let url = request.url!
        let comps = URLComponents(url: url, resolvingAgainstBaseURL: false)
        let json = body.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
        let (status, headers, data) = PhotosStub.lock.withLock {
            PhotosStub.seen.append(Seen(method: request.httpMethod ?? "GET", path: comps?.percentEncodedPath ?? url.path, query: comps?.percentEncodedQuery, body: json, headers: request.allHTTPHeaderFields ?? [:]))
            return PhotosStub.answer
        }
        let res = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers)!
        client?.urlProtocol(self, didReceive: res, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: data)
        client?.urlProtocolDidFinishLoading(self)
    }

    override func stopLoading() {}
}

final class PhotosRouteTests: XCTestCase {
    var api: PhotosAPI!

    override func setUp() {
        let config = APIClient.configuration()
        config.protocolClasses = [PhotosStub.self]
        let client = APIClient(module: .photos, baseURL: URL(string: "https://photos.test")!, store: MemoryCredentialStore(["photos": .cookies([PhotosAPI.cookie: "s"])]), session: URLSession(configuration: config))
        api = PhotosAPI(client: client)
        PhotosStub.lock.withLock { PhotosStub.seen = [] }
    }

    func answer(_ fixture: String? = nil, status: Int = 200, headers: [String: String] = [:], data: Data? = nil) throws {
        let d = try data ?? fixture.map { try Fixtures.data("photos", $0) } ?? Data("{\"ok\":true}".utf8)
        PhotosStub.lock.withLock { PhotosStub.answer = (status, headers, d) }
    }

    var last: PhotosStub.Seen { PhotosStub.lock.withLock { PhotosStub.seen.last! } }

    func expect(_ method: String, _ path: String, query: String? = nil, body: NSDictionary? = nil, file: StaticString = #filePath, line: UInt = #line) {
        let s = last
        XCTAssertEqual(s.method, method, file: file, line: line)
        XCTAssertEqual(s.path, path, file: file, line: line)
        if let query { XCTAssertEqual(s.query, query, file: file, line: line) }
        if let body { XCTAssertEqual(s.body.map { $0 as NSDictionary }, body, file: file, line: line) }
        XCTAssertEqual(s.headers["Cookie"], "photos_session=s", file: file, line: line)
    }

    func testReads() async throws {
        try answer("status.json"); _ = try await api.status(); expect("GET", "/api/status")
        try answer("asset.json"); _ = try await api.asset(4242); expect("GET", "/api/asset/4242")
        try answer("asset_lines.json"); let lines = try await api.lines(4242); expect("GET", "/api/asset/4242/lines")
        XCTAssertEqual(lines.count, 3)
        try answer("similar.json"); _ = try await api.similarGroups(); expect("GET", "/api/similar")
        try answer("edit.json"); let e = try await api.edit(7); expect("GET", "/api/asset/7/edit")
        XCTAssertEqual(e?.turns, 1)
        try answer("ops.json"); _ = try await api.ops(); expect("GET", "/api/ops")
        try answer("folders.json"); _ = try await api.folders("Camera/2025"); expect("GET", "/api/folders", query: "path=Camera/2025")
        try answer("albums.json"); _ = try await api.albums(); expect("GET", "/api/albums")
        try answer("album.json"); _ = try await api.album(2); expect("GET", "/api/albums/2")
        try answer("people.json"); _ = try await api.people(); expect("GET", "/api/people")
        try answer("person.json"); _ = try await api.person(3); expect("GET", "/api/people/3")
        try answer("people_suggestions.json"); _ = try await api.peopleSuggestions(); expect("GET", "/api/people/suggestions")
        try answer("people_maybe.json"); _ = try await api.maybeFaces(3); expect("GET", "/api/people/3/maybe")
        try answer("map.json"); _ = try await api.mapPoints(); expect("GET", "/api/map")
        try answer("memories_feed.json"); _ = try await api.memories(); expect("GET", "/api/memories/feed")
        try answer("memories.json"); _ = try await api.onThisDay(); expect("GET", "/api/memories")
        try answer("home.json"); _ = try await api.home(); expect("GET", "/api/home")
        try answer("daylabels.json"); let labels = try await api.dayLabels(); expect("GET", "/api/daylabels")
        XCTAssertEqual(labels[20314], "Montréal")
        try answer("sorter.json"); _ = try await api.sorter(); expect("GET", "/api/sorter")
        try answer("sorter_review.json"); _ = try await api.sorterReview(); expect("GET", "/api/sorter/review")
        try answer("shares.json"); _ = try await api.shares(); expect("GET", "/api/shares")
        try answer("public_share.json"); _ = try await api.publicShare("tok"); expect("GET", "/api/public/tok")
        try answer("settings.json"); _ = try await api.settings(); expect("GET", "/api/settings")
        try answer("session.json"); _ = try await api.session(); expect("GET", "/api/session")
    }

    func testTimelines() async throws {
        let bin = TimelineParser.encode([TimelineItem(id: 1, key: 2, taken: 3, width: 4, height: 5, duration: 0, flags: 0, flags2: 0, color: 0)])
        try answer(headers: ["ETag": "W/\"x\""], data: bin)
        let r = try await api.timeline(.bbox(s: 1, n: 2, w: 3, e: 4))
        expect("GET", "/api/timeline", query: "view=bbox&s=1.0&n=2.0&w=3.0&e=4.0")
        XCTAssertEqual(r?.items.count, 1)
        XCTAssertEqual(r?.etag, "W/\"x\"")
        try answer(status: 304, data: Data())
        let none = try await api.timeline(.library, etag: "W/\"x\"")
        XCTAssertNil(none)
        XCTAssertEqual(last.headers["If-None-Match"], "W/\"x\"")
        try answer(headers: ["x-search-count": "1", "x-search-lang": "fr", "x-search-translated": "snow"], data: bin)
        let s = try await api.search("neige", sortByDate: true)
        expect("GET", "/api/search", query: "q=neige&sort=date")
        XCTAssertEqual(s.info.lang, "fr")
        try answer(data: bin); _ = try await api.publicTimeline("tok"); expect("GET", "/api/public/tok/timeline")
        try answer("thumbhashes.json")
        let th = try await api.thumbhashes([4242, 263])
        expect("POST", "/api/thumbhashes", body: ["ids": [4242, 263]])
        XCTAssertEqual(th[4242]?.count, 21)
        try answer("assets_brief.json")
        let briefs = try await api.briefs([4242, 263])
        expect("POST", "/api/assets/brief", body: ["ids": [4242, 263]])
        XCTAssertEqual(briefs[263]?.folder, "Screenshots")
    }

    func testChanges() async throws {
        try answer(data: Data(#"{"changed":2}"#.utf8))
        let f = try await api.setFavorite([1, 2], true); expect("POST", "/api/assets/flags", body: ["ids": [1, 2], "favorite": true])
        XCTAssertEqual(f.count, 2)
        try await api.setArchived([1], false); expect("POST", "/api/assets/flags", body: ["ids": [1], "archived": false])
        try await api.setPrivate([1], true); expect("POST", "/api/assets/flags", body: ["ids": [1], "private": true])
        try answer("batch_trash.json")
        try await api.trash([1, 2]); expect("POST", "/api/assets/trash", body: ["ids": [1, 2]])
        try await api.restore([1]); expect("POST", "/api/assets/restore", body: ["ids": [1]])
        try await api.emptyTrash(); expect("POST", "/api/trash/empty", body: [:])
        try await api.move([1], to: "Camera/2024"); expect("POST", "/api/assets/move", body: ["ids": [1], "folder": "Camera/2024"])
        try await api.changeMeta([1], .date("2024-01-02T10:00:00", tz: "+01:00")); expect("POST", "/api/assets/meta", body: ["ids": [1], "taken_local": "2024-01-02T10:00:00", "tz": "+01:00"])
        try await api.rotate(1, quarterTurns: -1); expect("POST", "/api/assets/meta", body: ["ids": [1], "rotate": -1])
        try answer("batch_rename.json")
        let r = try await api.rename(1, to: "IMG_0421.HEIC"); expect("POST", "/api/asset/1/rename", body: ["name": "IMG_0421.HEIC"])
        XCTAssertEqual(r.path, "Camera/2025/IMG_0421.HEIC")
        try answer("similar.json")
        let groups = try await api.similarGroups()
        try answer("batch_trash.json")
        let resolved = try await api.resolveSimilar(groups.groups[0], keep: [168])
        expect("POST", "/api/assets/trash", body: ["ids": [166, 170]])
        XCTAssertNotNil(resolved)
        let keepAll = try await api.resolveSimilar(groups.groups[0], keep: [168, 166, 170])
        XCTAssertNil(keepAll)
        try answer(data: Data(#"{"undone":1}"#.utf8))
        let undone = try await api.undo(batch: "b-1"); expect("POST", "/api/ops/undo", body: ["batch": "b-1"])
        XCTAssertEqual(undone, 1)
        try answer(data: Data(#"{"path":"Trips/2025"}"#.utf8))
        let made = try await api.createFolder("/Trips/2025/"); expect("POST", "/api/folders", body: ["path": "/Trips/2025/"])
        XCTAssertEqual(made, "Trips/2025")
    }

    func testEdits() async throws {
        var e = PhotoEdit(); e.warmth = 0.3
        try answer(data: Data(#"{"path":"Camera/2025/IMG_0420.HEIC"}"#.utf8))
        let p = try await api.saveEdit(5, e); expect("POST", "/api/asset/5/edit")
        XCTAssertEqual(last.body?["warmth"] as? Double, 0.3)
        XCTAssertEqual(p, "Camera/2025/IMG_0420.HEIC")
        try answer()
        try await api.revertEdit(5); expect("POST", "/api/asset/5/revert")
        try answer(headers: ["Content-Type": "image/jpeg"], data: Data([0xFF, 0xD8, 0xFF]))
        let jpeg = try await api.previewEdit(5, e, small: true); expect("POST", "/api/asset/5/edit/preview", query: "small=1")
        XCTAssertEqual(jpeg.first, 0xFF)
        XCTAssertEqual(last.headers["Accept"], "image/jpeg")
    }

    func testAlbumsPeopleShares() async throws {
        try answer(data: Data(#"{"id":9}"#.utf8))
        let id = try await api.createAlbum(name: "Trip", ids: [1]); expect("POST", "/api/albums", body: ["name": "Trip", "ids": [1]])
        XCTAssertEqual(id, 9)
        try answer()
        try await api.updateAlbum(9, AlbumEdit(cover_asset_id: 1)); expect("PATCH", "/api/albums/9", body: ["cover_asset_id": 1])
        try await api.deleteAlbum(9); expect("DELETE", "/api/albums/9")
        try answer(data: Data(#"{"added":1}"#.utf8))
        let added = try await api.addToAlbum(9, [1]); expect("POST", "/api/albums/9/assets", body: ["ids": [1]])
        XCTAssertEqual(added, 1)
        try answer(data: Data(#"{"removed":1}"#.utf8))
        let removed = try await api.removeFromAlbum(9, [1]); expect("DELETE", "/api/albums/9/assets", body: ["ids": [1]])
        XCTAssertEqual(removed, 1)

        try answer()
        try await api.renamePerson(3, name: "Sample Person"); expect("PATCH", "/api/people/3", body: ["name": "Sample Person"])
        try await api.setPersonHidden(3, true); expect("PATCH", "/api/people/3", body: ["hidden": true])
        try await api.setPersonCover(3, face: 9); expect("PATCH", "/api/people/3", body: ["cover_face_id": 9])
        try await api.mergePeople([7, 8], into: 3); expect("POST", "/api/people/merge", body: ["ids": [7, 8], "into": 3])
        try await api.notSamePerson(3, 7); expect("POST", "/api/people/not-same", body: ["a": 3, "b": 7])
        try await api.faceIsNot(10, person: 3); expect("POST", "/api/faces/10/not", body: ["person_id": 3])
        try answer(data: Data(#"{"person_id":3}"#.utf8))
        let who = try await api.assignFace(10, to: 3); expect("POST", "/api/faces/10/assign", body: ["person_id": 3])
        XCTAssertEqual(who, 3)
        try answer(data: Data(#"{"person_id":null}"#.utf8))
        let nobody = try await api.assignFace(10, to: nil); expect("POST", "/api/faces/10/assign", body: ["person_id": NSNull()])
        XCTAssertNil(nobody)
        try answer(data: Data(#"{"person_id":12}"#.utf8))
        _ = try await api.assignFace(10, newPersonNamed: "Sample Person"); expect("POST", "/api/faces/10/assign", body: ["name": "Sample Person"])

        try answer("share_created.json")
        let share = try await api.createShare(ShareRequest(album_id: 2, expires_days: 7)); expect("POST", "/api/shares", body: ["album_id": 2, "expires_days": 7])
        XCTAssertEqual(share.id, 3)
        try answer()
        try await api.deleteShare(3); expect("DELETE", "/api/shares/3")
    }

    func testDeskAndSettings() async throws {
        try answer()
        try await api.setSorterMode("active"); expect("POST", "/api/sorter", body: ["mode": "active"])
        try answer("sorter_plan.json")
        let plan = try await api.sorterPlan(SorterPlanRequest(folder: "To review")); expect("POST", "/api/sorter/plan", body: ["folder": "To review"])
        XCTAssertEqual(plan.count, 2)
        try answer(data: Data(#"{"moved":1,"batch":"b-2"}"#.utf8))
        let filed = try await api.fileSorted(SorterFileRequest(ids: [263], category: "screenshot")); expect("POST", "/api/sorter/file", body: ["ids": [263], "category": "screenshot"])
        XCTAssertEqual(filed.count, 1)
        try answer()
        try await api.updateSettings(SettingsChange(nightly_hour: 3)); expect("POST", "/api/settings", body: ["nightly_hour": 3])
        try answer(data: Data(#"{"started":true}"#.utf8))
        try await api.rescan(); expect("POST", "/api/settings/rescan")
    }

    func testMediaAndErrors() async throws {
        let v = await api.videoURL(7)
        XCTAssertEqual(v.absoluteString, "https://photos.test/api/video/7?hevc=1")
        let t = await api.publicThumbURL("tok", "00ab12cd34ef5678", .small)
        XCTAssertEqual(t.absoluteString, "https://photos.test/api/public/tok/t/00ab12cd34ef5678/s")
        let m = await api.mapFileURL("tiles/world.pmtiles")
        XCTAssertEqual(m.absoluteString, "https://photos.test/map/tiles/world.pmtiles")
        try answer(status: 202, headers: ["Retry-After": "3"], data: Data(#"{"preparing":true}"#.utf8))
        let ready = try await api.prepareVideo(7)
        XCTAssertFalse(ready)
        XCTAssertEqual(last.headers["Range"], "bytes=0-1")
        try answer(status: 400, data: Data(#"{"error":"date must be YYYY-MM-DDTHH:MM:SS"}"#.utf8))
        do {
            try await api.changeMeta([1], .date("nope"))
            XCTFail("expected an error")
        } catch let e as APIError {
            XCTAssertEqual(e, .server(status: 400, message: "date must be YYYY-MM-DDTHH:MM:SS"))
        }
    }
}

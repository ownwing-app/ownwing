import XCTest
import OwnWingCore
@testable import PhotosCore

/// Every packages/contracts/photos fixture decodes into its Swift model, and the tricky request bodies encode
/// the way apps/photos/server/src/api.rs reads them.
final class PhotosContractTests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("photos", name))
    }

    func json(_ value: some Encodable) throws -> [String: Any] {
        try XCTUnwrap(JSONSerialization.jsonObject(with: JSONEncoder().encode(value)) as? [String: Any])
    }

    // MARK: responses

    func testEveryFixtureDecodes() throws {
        let all: [(String, any Decodable.Type)] = [
            ("session.json", PhotosSession.self), ("status.json", PhotosStatus.self),
            ("asset.json", Asset.self), ("asset_trashed.json", Asset.self), ("asset_lines.json", AssetLines.self),
            ("assets_brief.json", [String: AssetBrief].self), ("thumbhashes.json", [String: String].self), ("daylabels.json", [String: String].self),
            ("similar.json", SimilarGroups.self), ("edit.json", EditState.self), ("edit_none.json", EditState.self),
            ("batch_trash.json", BatchResult.self), ("batch_rename.json", BatchResult.self), ("ops.json", [FileOp].self),
            ("folders.json", FolderList.self), ("albums.json", [Album].self), ("album.json", Album.self),
            ("people.json", [Person].self), ("person.json", Person.self), ("people_suggestions.json", PeopleSuggestions.self),
            ("people_maybe.json", MaybeFaces.self), ("memories_feed.json", MemoryFeed.self), ("memories.json", [OnThisDay].self),
            ("home.json", HomeFeed.self), ("map.json", [MapPoint].self), ("shares.json", [Share].self),
            ("share_created.json", Created.self), ("public_share.json", PublicShareInfo.self), ("public_share_locked.json", PublicShareInfo.self),
            ("settings.json", PhotosSettings.self), ("sorter.json", SorterStatus.self), ("sorter_plan.json", [SorterPlanItem].self),
            ("sorter_review.json", SorterReview.self),
            ("backup.json", BackupOverview.self), ("backup_device.json", BackupDevice.self), ("backup_check.json", BackupCheckAnswer.self),
            ("backup_asset.json", BackupAssetState.self), ("backup_asset_done.json", BackupAssetState.self), ("backup_asset_have.json", BackupAssetState.self),
            ("backup_chunk.json", BackupChunkResult.self), ("backup_report.json", BackupPaused.self), ("backup_verify.json", BackupVerifyAnswer.self), ("backup_gone.json", BackupGoneList.self),
            ("shared_albums.json", SharedAlbumList.self), ("shared_album.json", SharedAlbumDetail.self), ("sharing_people.json", SharingPeople.self),
            ("family.json", FamilyInfo.self), ("family_auto.json", FamilyRules.self), ("family_move.json", TogetherChange.self),
            // across the apps (packages/contracts/workspace/README.md; WorkspaceContractTests checks the values)
            ("usage.json", AppUsage.self), ("search-hits.json", SearchHits.self),
        ]
        for (name, type) in all {
            XCTAssertNoThrow(try JSONDecoder().decode(type, from: Fixtures.data("photos", name)), name)
        }
        // every JSON fixture in the folder is listed above (edit-golden.json is reference numbers for
        // the edit math, not an API answer: EditMathTests checks it)
        let files = try FileManager.default.contentsOfDirectory(atPath: Fixtures.root.appendingPathComponent("photos").path).filter { $0.hasSuffix(".json") && $0 != "edit-golden.json" }
        XCTAssertEqual(Set(files), Set(all.map(\.0)))
    }

    func testStatus() throws {
        let s: PhotosStatus = try fixture("status.json")
        XCTAssertEqual(s.generation, 7)
        XCTAssertEqual(s.jobs?.pending, 5)
        XCTAssertEqual(s.scan_guard?.would_miss, 900)
    }

    func testAsset() throws {
        let a: Asset = try fixture("asset.json")
        XCTAssertTrue(a.isLive)
        XCTAssertEqual(a.taken_at, 1_755_195_725)
        XCTAssertEqual(a.shutter, "1/125 s")
        XCTAssertEqual(a.exif, "4 mm · ƒ/1.6 · 1/125 s · ISO 64")
        XCTAssertEqual(a.folder, "Camera/2025")
        XCTAssertEqual(a.live_video_id, 4243)
        XCTAssertEqual(a.faces?.count, 2)
        XCTAssertNil(a.faces?[1].person_id)
        XCTAssertEqual(a.lines, true)
        let t: Asset = try fixture("asset_trashed.json")
        XCTAssertTrue(t.isTrashed && t.isPrivate)
        XCTAssertEqual(t.fileName, "IMG_0001.PNG")
        XCTAssertNil(t.trash_files?.first?.mtime)
        XCTAssertNil(t.exif)
    }

    func testLines() throws {
        let l: AssetLines = try fixture("asset_lines.json")
        XCTAssertEqual(l.lines.count, 3)
        XCTAssertEqual(l.lines[0].words.count, 3)
        XCTAssertEqual(l.lines[0].corners?.count, 4)
        XCTAssertTrue(l.lines[1].isRightToLeft)
        XCTAssertNil(l.lines[2].w)
    }

    func testSimilarAndEdit() throws {
        let s: SimilarGroups = try fixture("similar.json")
        XCTAssertEqual(s.groups.first?.best?.id, 168)
        XCTAssertEqual(s.groups.first?.id, 168)
        let e: EditState = try fixture("edit.json")
        XCTAssertEqual(e.edit?.turns, 1)
        XCTAssertEqual(e.edit?.filter, "vivid-warm")
        XCTAssertEqual(e.edit?.crop?.count, 4)
        XCTAssertNil(try fixture("edit_none.json", as: EditState.self).edit)
    }

    func testBatchesAndOps() throws {
        let t: BatchResult = try fixture("batch_trash.json")
        XCTAssertEqual(t.count, 2)
        XCTAssertNotNil(t.batch)
        XCTAssertEqual(try fixture("batch_rename.json", as: BatchResult.self).path, "Camera/2025/IMG_0421.HEIC")
        let ops: [FileOp] = try fixture("ops.json")
        XCTAssertTrue(ops[2].isUndone)
        XCTAssertNil(ops[2].dst)
    }

    func testCollections() throws {
        let albums: [Album] = try fixture("albums.json")
        XCTAssertEqual(albums[0].cover_key, albums[0].cover)
        XCTAssertNil(albums[1].from)
        XCTAssertEqual(try fixture("album.json", as: Album.self).cover_asset_id, 4242)
        let people: [Person] = try fixture("people.json")
        XCTAssertEqual(people.filter { $0.hidden != true }.count, 2)
        let pairs: PeopleSuggestions = try fixture("people_suggestions.json")
        XCTAssertEqual(pairs.pairs[0].b.displayName, "Unnamed")
        XCTAssertEqual(try fixture("people_maybe.json", as: MaybeFaces.self).faces[0].asset, 4242)
        let folders: FolderList = try fixture("folders.json")
        XCTAssertEqual(folders.folders[2].cover, nil)
        XCTAssertEqual(folders.folders[0].latest, 1_764_027_716)
    }

    func testMemoriesAndHome() throws {
        let feed: MemoryFeed = try fixture("memories_feed.json")
        XCTAssertEqual(feed.featured?.first?.season, "Winter")
        let all = feed.shelves.flatMap(\.memories)
        XCTAssertEqual(Set(all.map(\.kind)), ["on_this_day", "trip", "theme", "person", "season", "year"])
        XCTAssertEqual(all.first { $0.kind == "trip" }?.days, 4)
        XCTAssertEqual(all.first { $0.kind == "year" }?.places, 3)
        XCTAssertEqual(all.first { $0.kind == "theme" }?.query, "snow")
        XCTAssertEqual(all.first { $0.kind == "person" }?.timeline, .person(1))
        let otd: [OnThisDay] = try fixture("memories.json")
        XCTAssertEqual(otd[0].ids?.count, 3)
        let home: HomeFeed = try fixture("home.json")
        XCTAssertEqual(home.marquee.count, 2)
        XCTAssertEqual(home.categories.videos?.count, 24)
        XCTAssertEqual(home.places[0].timeline, .bbox(s: 45.41, n: 45.6, w: -73.75, e: -73.47))
        XCTAssertEqual(home.recent_days[1].place, "Québec")
        XCTAssertEqual(home.people[0].person, 1)
    }

    func testMap() throws {
        let points: [MapPoint] = try fixture("map.json")
        XCTAssertEqual(points[0], MapPoint(id: 4242, lat: 45.50171, lon: -73.56727, key: "00ab12cd34ef5678", taken: 1_755_195_725))
        let again = try JSONDecoder().decode([MapPoint].self, from: JSONEncoder().encode(points))
        XCTAssertEqual(again, points)
    }

    func testDeskSharesSettings() throws {
        let s: SorterStatus = try fixture("sorter.json")
        XCTAssertEqual(s.categories.count, 6)
        XCTAssertEqual(s.learned?.trusted_precision, 1)
        XCTAssertEqual(s.learned?.confusion?[2], [0, 0, 3, 1])
        XCTAssertEqual(s.agreement?.differences.count, 1)
        XCTAssertNil(s.recent[1].asset)
        let plan: [SorterPlanItem] = try fixture("sorter_plan.json")
        XCTAssertEqual(plan.filter(\.moves).map(\.id), [263])
        let review: SorterReview = try fixture("sorter_review.json")
        XCTAssertEqual(review.items[0].scores?.count, 4)
        XCTAssertNil(review.items[1].scores)
        let shares: [Share] = try fixture("shares.json")
        XCTAssertTrue(shares[0].password)
        XCTAssertEqual(shares[1].album_id, 2)
        XCTAssertEqual(try fixture("share_created.json", as: Created.self).token, "SAMPLEtokenSAMPLEtoken02")
        XCTAssertTrue(try fixture("public_share_locked.json", as: PublicShareInfo.self).locked)
        let settings: PhotosSettings = try fixture("settings.json")
        XCTAssertEqual(settings.storage.thumbnails, 154_406_186)
        XCTAssertEqual(settings.nightly_hour, PhotosSettings.defaultNightlyHour)
        XCTAssertTrue(PhotosSettings.trashDayChoices.contains(settings.trash_days))
        // the person's light or dark and who they are come with the session (packages/contracts/auth § Light or dark)
        let session: PhotosSession = try fixture("session.json")
        XCTAssertEqual(session.theme, "dark")
        XCTAssertFalse(session.user?.username?.isEmpty ?? true)
        let bare = try JSONDecoder().decode(PhotosSession.self, from: Data(#"{"signed_in":false}"#.utf8))
        XCTAssertNil(bare.theme)
    }

    // MARK: requests

    func testMetaBodyIsFlat() throws {
        let date = try json(MetaBody(ids: [1, 2], change: .date(year: 2024, month: 1, day: 2, hour: 10, minute: 5, offsetMinutes: -270)))
        XCTAssertEqual(date["ids"] as? [Int], [1, 2])
        XCTAssertEqual(date["taken_local"] as? String, "2024-01-02T10:05:00")
        XCTAssertEqual(date["tz"] as? String, "-04:30")
        XCTAssertEqual(date.count, 3)
        XCTAssertEqual(try json(MetaBody(ids: [3], change: .shift(seconds: -3600))) as NSDictionary, ["ids": [3], "shift_secs": -3600])
        XCTAssertEqual(try json(MetaBody(ids: [3], change: .location(lat: 45.5, lon: -73.57))) as NSDictionary, ["ids": [3], "gps": [45.5, -73.57]])
        XCTAssertEqual(try json(MetaBody(ids: [3], change: .clearLocation)) as NSDictionary, ["ids": [3], "clear_gps": true])
        XCTAssertEqual(try json(MetaBody(ids: [3], change: .caption(""))) as NSDictionary, ["ids": [3], "description": ""])
        XCTAssertEqual(try json(MetaBody(ids: [3], change: .rotate(quarterTurns: -1))) as NSDictionary, ["ids": [3], "rotate": -1])
        XCTAssertEqual(MetaChange.offset(120), "+02:00")
    }

    func testEditBody() throws {
        var e = PhotoEdit()
        XCTAssertTrue(e.isIdentity)
        e.exposure = 0.25
        e.crop = [0, 0, 1, 0.5]
        let body = try json(e)
        XCTAssertEqual(body.count, 18) // every field of the server's serde struct but the nil filter
        XCTAssertEqual(body["filter_amount"] as? Double, 1)
        XCTAssertEqual(body["exposure"] as? Double, 0.25)
        XCTAssertNil(body["filter"])
        // a partial edit (the web's Partial<Edit>) decodes to the server's defaults
        let partial = try JSONDecoder().decode(PhotoEdit.self, from: Data(#"{"exposure":0.2,"filter":"noir"}"#.utf8))
        XCTAssertEqual(partial.filter_amount, 1)
        XCTAssertEqual(partial.turns, 0)
        XCTAssertEqual(partial.filter, "noir")
        let full = try JSONDecoder().decode(EditState.self, from: Fixtures.data("photos", "edit.json")).edit!
        XCTAssertEqual(try JSONDecoder().decode(PhotoEdit.self, from: JSONEncoder().encode(full)), full)
    }

    func testShareAndSorterBodies() throws {
        let share = try json(ShareRequest(title: "Summer", ids: [1, 2], expires_days: 7))
        XCTAssertEqual(share as NSDictionary, ["title": "Summer", "ids": [1, 2], "expires_days": 7])
        XCTAssertEqual(try json(ShareRequest(album_id: 2, password: "pw", allow_download: false)) as NSDictionary, ["album_id": 2, "password": "pw", "allow_download": false])
        XCTAssertEqual(try json(SorterFileRequest(ids: [4])) as NSDictionary, ["ids": [4]])
        XCTAssertEqual(try json(SorterFileRequest(ids: [4], category: "screenshot")) as NSDictionary, ["ids": [4], "category": "screenshot"])
        XCTAssertEqual(try json(SorterPlanRequest(folder: "To review")) as NSDictionary, ["folder": "To review"])
        XCTAssertEqual(try json(FlagsChange(ids: [1], private: true)) as NSDictionary, ["ids": [1], "private": true])
        XCTAssertEqual(try json(PersonEdit(hidden: true)) as NSDictionary, ["hidden": true])
        XCTAssertEqual(try json(AlbumEdit(name: "A", ids: [1])) as NSDictionary, ["name": "A", "ids": [1]])
        XCTAssertEqual(try json(SettingsChange(trash_days: 14)) as NSDictionary, ["trash_days": 14])
        // "nobody" is an explicit null, not a missing key
        let nobody = String(decoding: try JSONEncoder().encode(FaceAssignBody(person_id: nil)), as: UTF8.self)
        XCTAssertEqual(nobody, #"{"person_id":null}"#)
    }

    // MARK: events, search headers, URLs

    func testSSEParser() throws {
        var p = SSEParser()
        let text = String(decoding: try Fixtures.data("photos", "events.txt"), as: UTF8.self)
        // fed a byte at a time, the events still come out whole
        var events: [SSEEvent] = []
        for b in text.utf8 { events += p.feed(Data([b])) }
        XCTAssertEqual(events.map(\.event), ["change", "change"])
        XCTAssertEqual(events.compactMap(SSEParser.generation), [7, 8])

        var q = SSEParser()
        XCTAssertEqual(q.feed("event: change\r\ndata: 4"), [])
        let e = q.feed("2\r\n\r\n:ping\r\ndata: a\ndata:b\n\n")
        XCTAssertEqual(e.map(\.data), ["42", "a\nb"])
        XCTAssertEqual(e.map(\.event), ["change", "message"])
        XCTAssertNil(SSEParser.generation(of: SSEEvent(event: "other", data: "3")))
        XCTAssertEqual(q.feed("retry: 1000\n\n"), [])
    }

    func testSearchHeaders() {
        let headers = [
            "x-search-count": "28", "x-search-lang": "en",
            "x-search-read": "%7B%22chips%22%3A%5B%7B%22kind%22%3A%22when%22%2C%22label%22%3A%222025%22%2C%22source%22%3A%222025%22%7D%5D%2C%22rest%22%3A%22snow%22%7D",
        ]
        let info = SearchInfo(header: { headers[$0] })
        XCTAssertEqual(info.count, 28)
        XCTAssertEqual(info.chips, [SearchChip(kind: "when", label: "2025", source: "2025")])
        XCTAssertEqual(info.rest, "snow")
        let fr = SearchInfo(header: { ["x-search-lang": "fr", "x-search-translated": "snow%20day"][$0] })
        XCTAssertEqual(fr.translated, "snow day")
        // structured chips (the web and the phone word them in the person's language); `label` stays
        let read = #"{"chips":[{"kind":"when","label":"July 2019","source":"july 2019","code":"month","month":7,"year":2019},{"kind":"when","label":"Summer 2024","source":"last summer","code":"season","season":"summer","year":2024},{"kind":"kind","label":"Videos","source":"videos","code":"video"}],"rest":""}"#
        let structured = SearchInfo(header: { $0 == "x-search-read" ? read.addingPercentEncoding(withAllowedCharacters: .alphanumerics) : nil })
        XCTAssertEqual(structured.chips.map(\.code), ["month", "season", "video"])
        XCTAssertEqual(structured.chips[0].month, 7)
        XCTAssertEqual(structured.chips[0].year, 2019)
        XCTAssertEqual(structured.chips[1].season, "summer")
        XCTAssertEqual(structured.chips.map(\.displayLabel), ["July 2019", "Summer 2024", "Videos"])
        XCTAssertEqual(structured.chips[0].label, "July 2019")
        XCTAssertTrue(fr.chips.isEmpty)
    }

    func testQueriesAndPaths() {
        XCTAssertEqual(TimelineQuery.private.query.map(\.value), ["private"])
        XCTAssertEqual(TimelineQuery.missing.query.map(\.value), ["missing"])
        XCTAssertEqual(TimelineQuery.bbox(s: 45.4, n: 45.6, w: -73.8, e: -73.4).query.map(\.name), ["view", "s", "n", "w", "e"])
        XCTAssertEqual(TimelineQuery.similar(9).query.map(\.value), ["similar", "9"])
        XCTAssertEqual(PhotosAPI.Paths.thumb("00ab12cd34ef5678", .preview), "/t/00ab12cd34ef5678/p")
        XCTAssertEqual(PhotosAPI.Paths.publicFull("a/b c", 5), "/api/public/a%2Fb%20c/full/5")
        XCTAssertEqual(PhotosAPI.Paths.mapFile("fonts/Noto Sans/0-255.pbf"), "/map/fonts/Noto%20Sans/0-255.pbf")
    }

    // MARK: living together (spaces.rs, family.rs)

    func testSharedAlbums() throws {
        let list: SharedAlbumList = try fixture("shared_albums.json")
        XCTAssertEqual(list.albums[0].role, .editor)
        XCTAssertEqual(list.albums[0].owner.name, "Sara")
        XCTAssertNil(list.albums[1].cover)
        let a: SharedAlbumDetail = try fixture("shared_album.json")
        XCTAssertEqual(a.grants[1], Grant(grantee: .family, role: .editor))
        XCTAssertEqual(a.name(of: "u_abcdefgh23"), "Sara")
        XCTAssertNil(a.name(of: "_family"))
        XCTAssertEqual(a.added, ["owner": 1, "u_abcdefgh23": 1])
        let s: PhotosSession = try fixture("session.json")
        XCTAssertEqual(s.family, true)
        XCTAssertEqual(s.sharing, true)
        XCTAssertEqual(s.user?.sub, "owner")
    }

    func testTheSharingShape() throws {
        // exactly OwnWing's shape: {"grantee":{"kind":…,"sub":…},"role":…}
        let g = try json(Grant(grantee: .person("u_abcdefgh23"), role: .viewer))
        XCTAssertEqual(g["role"] as? String, "viewer")
        XCTAssertEqual(g["grantee"] as? [String: String], ["kind": "person", "sub": "u_abcdefgh23"])
        XCTAssertEqual(try json(Grant(grantee: .family, role: .editor))["grantee"] as? [String: String], ["kind": "family", "sub": "_family"])
    }

    func testFamilyRulesAndSpaces() throws {
        let r: FamilyRules = try fixture("family_auto.json")
        XCTAssertEqual(r.home?.radius_m, 200)
        XCTAssertEqual(r.people, [4, 9])
        let off = try json(FamilyRules(on: false))
        XCTAssertEqual(off["on"] as? Bool, false)
        XCTAssertEqual(TimelineQuery.space(.both).query, [.init(name: "view", value: "library"), .init(name: "space", value: "both")])
        XCTAssertEqual(TimelineQuery.space(.personal).query, TimelineQuery.library.query)
        XCTAssertTrue(FamilyID.isFamily(0x8000_0005))
        XCTAssertFalse(FamilyID.isFamily(5))
        XCTAssertEqual(PhotosAPI.Paths.sharedThumb(3, "00ab12cd34ef5678", .large), "/api/shared-albums/3/t/00ab12cd34ef5678/l")
        XCTAssertEqual(PhotosAPI.Paths.sharedFull(3, 12), "/api/shared-albums/3/full/12")
    }
}

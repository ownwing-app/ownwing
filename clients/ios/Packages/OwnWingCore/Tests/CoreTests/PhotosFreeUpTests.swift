import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import OwnWingCore
@testable import PhotosCore

/// Free up space: which photos may leave the phone. The safety rules first.
final class PhotosFreeUpTests: XCTestCase {
    let now = Date(timeIntervalSince1970: 1_800_000_000)
    let mod = Date(timeIntervalSince1970: 1_790_000_100)
    let s = BackupSettings()

    func h(_ sha: Character, _ size: Int64 = 100, modified: Date? = nil) -> FileHash {
        FileHash(size: size, sha256: String(repeating: sha, count: 64), modified: modified ?? mod)
    }

    func photo(_ key: String = "P/L0/001", favorite: Bool = false, daysAgo: Double = 100) -> LocalAsset {
        var a = LocalAsset(key: key, kind: .photo, created: now.addingTimeInterval(-daysAgo * 86400), resources: [.photo: "IMG_1.HEIC"], favorite: favorite)
        a.modified = mod
        a.sizes = [.photo: 2_000_000]
        return a
    }

    func live(edited: Bool = false) -> LocalAsset {
        var r: [LocalAsset.Resource: String] = [.photo: "IMG_2.HEIC", .pairedVideo: "IMG_2.MOV"]
        if edited { r[.fullSizePhoto] = "FullSizeRender.jpg"; r[.fullSizePairedVideo] = "FullSizeRender.mov" }
        var a = LocalAsset(key: "L/L0/001", kind: .photo, created: now.addingTimeInterval(-100 * 86400), resources: r)
        a.modified = mod
        a.sizes = [.photo: 2_000_000, .pairedVideo: 3_000_000]
        return a
    }

    // MARK: the rules

    func testOnlyWhatTheNASConfirmsGoes() {
        let c = FreeUpCandidate(asset: photo(), state: .done, hashes: [.photo: h("a")])
        XCTAssertEqual(FreeUpRules.verdict(c, held: [true], s, FreeUpOptions(), now: now), .delete)
        XCTAssertEqual(FreeUpRules.verdict(c, held: [false], s, FreeUpOptions(), now: now), .keep(.notConfirmed))
        XCTAssertEqual(FreeUpRules.verdict(c, held: nil, s, FreeUpOptions(), now: now), .keep(.notConfirmed),
                       "the local record saying done is never enough: no answer from your server, it stays")
        XCTAssertEqual(FreeUpRules.verdict(c, held: [], s, FreeUpOptions(), now: now), .keep(.notConfirmed), "an answer of the wrong shape")
        XCTAssertEqual(FreeUpRules.verdict(c, held: [true, true], s, FreeUpOptions(), now: now), .keep(.notConfirmed))
    }

    func testNothingThatIsNotBackedUpGoes() {
        for state in [BackupItemState.queued, .uploading, .verifying, .failed, .skipped] {
            let c = FreeUpCandidate(asset: photo(), state: state, hashes: [.photo: h("a")])
            XCTAssertEqual(FreeUpRules.verdict(c, held: [true], s, FreeUpOptions(), now: now), .keep(.notBackedUp), "\(state) stays even if your server has it")
        }
        let never = FreeUpCandidate(asset: photo(), state: nil, hashes: [.photo: h("a")])
        XCTAssertEqual(FreeUpRules.verdict(never, held: [true], s, FreeUpOptions(), now: now), .keep(.notBackedUp))
        // left out by the settings now (videos off), even if it was done once
        var noVideos = s
        noVideos.videos = false
        var v = LocalAsset(key: "V", kind: .video, created: now, resources: [.video: "IMG_3.MOV"])
        v.modified = mod
        XCTAssertEqual(FreeUpRules.verdict(FreeUpCandidate(asset: v, state: .done, hashes: [.video: h("c")]), held: [true], noVideos, FreeUpOptions(), now: now), .keep(.notBackedUp))
    }

    func testEveryFileMustBeReadFromThePhoneAsItIsNow() {
        // only in iCloud: nothing hashed
        let cloud = FreeUpCandidate(asset: photo(), state: .done, hashes: [:])
        XCTAssertEqual(FreeUpRules.verdict(cloud, held: [true], s, FreeUpOptions(), now: now), .keep(.notOnPhone))
        XCTAssertNil(FreeUpRules.question(cloud, s))
        // hashed before an edit: the photo changed since, so the hash says nothing about it now
        let stale = FreeUpCandidate(asset: photo(), state: .done, hashes: [.photo: h("a", modified: mod.addingTimeInterval(-60))])
        XCTAssertEqual(FreeUpRules.verdict(stale, held: [true], s, FreeUpOptions(), now: now), .keep(.notOnPhone))
        let empty = FreeUpCandidate(asset: photo(), state: .done, hashes: [.photo: h("a", 0)])
        XCTAssertNil(FreeUpRules.question(empty, s), "an empty file is not a photo")
    }

    func testLivePhotosGoOnlyWithTheirVideo() {
        let c = FreeUpCandidate(asset: live(), state: .done, hashes: [.photo: h("a"), .pairedVideo: h("b")])
        let q = FreeUpRules.question(c, s)
        XCTAssertEqual(q?.files.map(\.role), [.photo, .live_video])
        XCTAssertEqual(q?.files.map(\.sha256.first), ["a", "b"])
        XCTAssertEqual(FreeUpRules.verdict(c, held: [true, true], s, FreeUpOptions(), now: now), .delete)
        XCTAssertEqual(FreeUpRules.verdict(c, held: [true, false], s, FreeUpOptions(), now: now), .keep(.livePartial))
        XCTAssertEqual(FreeUpRules.verdict(c, held: [false, true], s, FreeUpOptions(), now: now), .keep(.notConfirmed))
        // the video could not be read: nothing to ask
        let half = FreeUpCandidate(asset: live(), state: .done, hashes: [.photo: h("a")])
        XCTAssertEqual(FreeUpRules.verdict(half, held: [true], s, FreeUpOptions(), now: now), .keep(.notOnPhone))
    }

    func testTheVersionBackupSendsIsTheOneThatMustBeThere() {
        // edited (the default): the render and the edited motion; the untouched originals alone are not enough
        let hashes: [LocalAsset.Resource: FileHash] = [.photo: h("a"), .pairedVideo: h("b"), .fullSizePhoto: h("c"), .fullSizePairedVideo: h("d")]
        let c = FreeUpCandidate(asset: live(edited: true), state: .done, hashes: hashes)
        XCTAssertEqual(FreeUpRules.question(c, s)?.files.map(\.sha256.first), ["c", "d"])
        var original = s
        original.edits = .original
        XCTAssertEqual(FreeUpRules.question(c, original)?.files.map(\.sha256.first), ["a", "b"])
        // ProRAW: the DNG and its render
        var raw = LocalAsset(key: "R", kind: .photo, created: now.addingTimeInterval(-86400 * 50), resources: [.photo: "IMG_4.DNG", .fullSizePhoto: "FullSizeRender.heic"], photoIsRAW: true)
        raw.modified = mod
        let rc = FreeUpCandidate(asset: raw, state: .done, hashes: [.photo: h("e"), .fullSizePhoto: h("f")])
        XCTAssertEqual(FreeUpRules.question(rc, s)?.files.map(\.role), [.raw, .render])
        XCTAssertEqual(FreeUpRules.verdict(rc, held: [true, false], s, FreeUpOptions(), now: now), .keep(.notConfirmed), "the DNG alone is not the photo you see")
    }

    func testKeepRecentAndFavorites() {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "America/Toronto")!
        let recent = FreeUpCandidate(asset: photo(daysAgo: 3), state: .done, hashes: [.photo: h("a")])
        let fav = FreeUpCandidate(asset: photo(favorite: true), state: .done, hashes: [.photo: h("a")])
        XCTAssertEqual(FreeUpRules.verdict(recent, held: [true], s, FreeUpOptions(), now: now, calendar: cal), .delete)
        XCTAssertEqual(FreeUpRules.verdict(recent, held: [true], s, FreeUpOptions(keepDays: 7), now: now, calendar: cal), .keep(.recent))
        XCTAssertEqual(FreeUpRules.verdict(photo(daysAgo: 8).asCandidate(h("a")), held: [true], s, FreeUpOptions(keepDays: 7), now: now, calendar: cal), .delete)
        XCTAssertEqual(FreeUpRules.verdict(fav, held: [true], s, FreeUpOptions(), now: now), .delete)
        XCTAssertEqual(FreeUpRules.verdict(fav, held: [true], s, FreeUpOptions(keepFavorites: true), now: now), .keep(.favorite))
    }

    func testPlanAndWords() {
        var v = LocalAsset(key: "V", kind: .video, created: now.addingTimeInterval(-86400 * 40), resources: [.video: "IMG_5.MOV"])
        v.modified = mod
        v.sizes = [.video: 400_000_000]
        let cs = [
            FreeUpCandidate(asset: photo("A"), state: .done, hashes: [.photo: h("a")]),
            FreeUpCandidate(asset: photo("B"), state: .done, hashes: [.photo: h("b")]),
            FreeUpCandidate(asset: v, state: .done, hashes: [.video: h("v")]),
            FreeUpCandidate(asset: live(), state: .done, hashes: [.photo: h("l"), .pairedVideo: h("m")]),
            FreeUpCandidate(asset: photo("Q"), state: .queued),
            FreeUpCandidate(asset: photo("C"), state: .done),
        ]
        let held: [String: [Bool]] = ["A": [true], "B": [false], "V": [true], "L/L0/001": [true, false]]
        let p = FreeUpRules.plan(cs, held: held, s, FreeUpOptions(), now: now)
        XCTAssertEqual(p.keys, ["A", "V"])
        XCTAssertEqual(p.photos, 1)
        XCTAssertEqual(p.videos, 1)
        XCTAssertEqual(p.bytes, 402_000_000)
        XCTAssertEqual(p.kept, [.notConfirmed: 1, .livePartial: 1, .notBackedUp: 1, .notOnPhone: 1])
        XCTAssertEqual(FreeUpText.button(p.bytes), "Free up 402 MB")
        XCTAssertEqual(FreeUpText.button(2_412_000_000), "Free up 2.4 GB")
        XCTAssertEqual(FreeUpText.items(photos: 1198, videos: 86), "1,198 photos and 86 videos")
        XCTAssertEqual(FreeUpText.items(photos: 1, videos: 0), "1 photo")
        XCTAssertEqual(FreeUpText.confirm(p), "Delete 2 items from this iPhone")
        XCTAssertEqual(FreeUpText.reason(.notOnPhone, 12), "12 are only in iCloud")
        XCTAssertEqual(FreeUpText.reason(.livePartial, 1), "1 Live Photo's video isn't on your server")
        XCTAssertTrue(FreeUpRules.plan([], held: [:], s, FreeUpOptions()).isEmpty)
    }

    func testOptionsDecodeAndDefaults() throws {
        let o = try JSONDecoder().decode(FreeUpOptions.self, from: Data(#"{"keepDays":30,"keepFavorites":true}"#.utf8))
        XCTAssertEqual(o, FreeUpOptions(keepDays: 30, keepFavorites: true))
        XCTAssertEqual(FreeUpOptions(), FreeUpOptions(keepDays: 0, keepFavorites: false), "nothing kept back unless asked")
        XCTAssertEqual(FreeUpText.keepDays(0), "Off")
        XCTAssertEqual(FreeUpText.keepDays(30), "Last 30 days")
    }

    func testDeletedInPhotosNeverGoes() {
        // the phone's record says done and the NAS even answered held (a stale answer): deleted in Photos wins
        let c = FreeUpCandidate(asset: photo(), state: .done, hashes: [.photo: h("a")], deletedInPhotos: true)
        XCTAssertEqual(FreeUpRules.verdict(c, held: [true], s, FreeUpOptions(), now: now), .keep(.deletedInPhotos))
        XCTAssertEqual(FreeUpRules.prefilter(photo(), state: .done, deletedInPhotos: true, s, FreeUpOptions(), now: now), .deletedInPhotos)
        XCTAssertEqual(FreeUpRules.prefilter(photo(), state: .queued, deletedInPhotos: true, s, FreeUpOptions(), now: now), .notBackedUp, "a photo being sent again is just not backed up yet")
        let p = FreeUpRules.plan([c, FreeUpCandidate(asset: photo("B"), state: .done, hashes: [.photo: h("b")])], held: ["B": [true]], s, FreeUpOptions(), now: now)
        XCTAssertEqual(p.keys, ["B"])
        XCTAssertEqual(p.kept, [.deletedInPhotos: 1])
        XCTAssertEqual(FreeUpText.reason(.deletedInPhotos, 3), "3 were deleted in OwnWing Photos")
    }

    func testGoneFixtureRouteAndAgain() async throws {
        let g: BackupGoneList = try JSONDecoder().decode(BackupGoneList.self, from: Fixtures.data("photos", "backup_gone.json"))
        XCTAssertEqual(g.gone.map(\.why), ["trash", "deleted", "missing"])
        XCTAssertEqual(g.gone[0].asset, 4211)
        XCTAssertTrue(g.gone[0].inTrash)
        XCTAssertNil(g.gone[1].asset)

        let config = APIClient.configuration()
        config.protocolClasses = [PhotosStub.self]
        let client = APIClient(module: .photos, baseURL: URL(string: "https://photos.test")!, store: MemoryCredentialStore(["photos": .cookies([PhotosAPI.cookie: "s"])]), session: URLSession(configuration: config))
        let api = PhotosAPI(client: client)
        PhotosStub.lock.withLock { PhotosStub.seen = []; PhotosStub.answer = (200, [:], try! Fixtures.data("photos", "backup_gone.json")) }
        let items = try await api.backupGone(device: 3)
        XCTAssertEqual(PhotosStub.lock.withLock { PhotosStub.seen.last!.path }, "/api/backup/devices/3/gone")
        XCTAssertEqual(items.count, 3)
        // "Back up again" says so in the manifest; otherwise the key is left out
        let sha = String(repeating: "a", count: 64)
        let plain = try JSONSerialization.jsonObject(with: JSONEncoder().encode(BackupManifest(device: 1, key: "k", resources: [BackupResource(role: .photo, name: "A.JPG", size: 1, sha256: sha)]))) as! [String: Any]
        XCTAssertNil(plain["again"])
        let again = try JSONSerialization.jsonObject(with: JSONEncoder().encode(BackupManifest(device: 1, key: "k", resources: [], again: true))) as! [String: Any]
        XCTAssertEqual(again["again"] as? Bool, true)
    }

    // MARK: the contract

    func testVerifyFixtureAndRoute() async throws {
        let v: BackupVerifyAnswer = try JSONDecoder().decode(BackupVerifyAnswer.self, from: Fixtures.data("photos", "backup_verify.json"))
        XCTAssertEqual(v.results.map(\.held), [[true, true], [true, false], [false]])

        let config = APIClient.configuration()
        config.protocolClasses = [PhotosStub.self]
        let client = APIClient(module: .photos, baseURL: URL(string: "https://photos.test")!, store: MemoryCredentialStore(["photos": .cookies([PhotosAPI.cookie: "s"])]), session: URLSession(configuration: config))
        let api = PhotosAPI(client: client)
        PhotosStub.lock.withLock { PhotosStub.seen = []; PhotosStub.answer = (200, [:], try! Fixtures.data("photos", "backup_verify.json")) }
        let sha = String(repeating: "a", count: 64)
        let held = try await api.verifyBackup(device: 1, items: [BackupHeldItem(key: "k", files: [BackupHeldFile(role: .photo, size: 5, sha256: sha)])])
        let seen = PhotosStub.lock.withLock { PhotosStub.seen.last! }
        XCTAssertEqual(seen.method, "POST")
        XCTAssertEqual(seen.path, "/api/backup/verify")
        XCTAssertEqual(seen.body.map { $0 as NSDictionary }, ["device": 1, "items": [["key": "k", "files": [["role": "photo", "size": 5, "sha256": sha]]]]] as NSDictionary)
        XCTAssertEqual(held["A1B2C3D4-0002/L0/001"], [true, false])
    }
}

private extension LocalAsset {
    func asCandidate(_ h: FileHash) -> FreeUpCandidate { FreeUpCandidate(asset: self, state: .done, hashes: [.photo: h]) }
}

/// Needs a look: every message the NAS or the phone writes lands in a kind, and each kind offers fixes.
final class PhotosBackupIssueTests: XCTestCase {
    func testMessagesBecomeKinds() {
        let cases: [(String, BackupIssueKind)] = [
            ("This photo is no longer on the iPhone.", .gone),
            ("Only in iCloud; it downloads when mobile data or Wi-Fi allows.", .iCloud),
            ("The operation couldn't be completed. (PHPhotosErrorDomain error 3164.)", .iCloud),
            ("the file arrived damaged (checksum mismatch)", .damaged),
            ("the file arrived with the wrong size", .damaged),
            ("this upload failed; send the photo again", .damaged),
            ("not finished within a week", .damaged),
            ("IMG_1.HEIC is not the photo or video its name says", .unsupported),
            ("a raw cannot be a .jpg file", .unsupported),
            ("Nothing in this item can be backed up.", .unsupported),
            ("that file is too big to back up", .tooBig),
            ("your server is almost full; backup is paused until space is freed", .full),
            ("your backup space is full", .full),
            ("backup from this device is paused in Photos", .paused),
            ("busy; try again shortly", .busy),
            ("too many photos in flight; finish some first", .busy),
            ("The request timed out.", .busy),
            ("Your server was busy; it tries again by itself.", .busy),
            ("Something odd", .other),
        ]
        for (m, k) in cases { XCTAssertEqual(BackupIssueKind.of(m), k, m) }
    }

    func testFixes() {
        var s = BackupSettings()
        XCTAssertEqual(BackupIssueKind.unsupported.fixes(s), [.sendOriginal, .retry, .skip], "edited by default: the original is the way out")
        s.edits = .original
        XCTAssertEqual(BackupIssueKind.unsupported.fixes(s), [.retry, .skip])
        XCTAssertEqual(BackupIssueKind.gone.fixes(s), [.remove])
        XCTAssertEqual(BackupIssueKind.iCloud.fixes(s).first, .openPhotos)
        XCTAssertEqual(BackupIssueKind.paused.fixes(s).first, .resume)
        XCTAssertEqual(BackupIssueKind.tooBig.fixes(s), [.skip])
        for k in BackupIssueKind.allCases {
            XCTAssertFalse(k.fixes(s).isEmpty, "\(k) offers something")
            XCTAssertFalse(k.advice.isEmpty)
        }
        XCTAssertFalse(BackupFix.openPhotos.perPhoto)
        XCTAssertTrue(BackupFix.skip.perPhoto)
    }
}

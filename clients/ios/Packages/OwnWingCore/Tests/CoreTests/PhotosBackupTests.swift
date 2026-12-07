import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import OwnWingCore
@testable import PhotosCore

/// Phone backup: the contract fixtures, each route's request, and the rules (policy, planner,
/// chunks, retries, status words).
final class PhotosBackupTests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("photos", name))
    }

    // MARK: fixtures

    func testOverviewAndDevices() throws {
        let o: BackupOverview = try fixture("backup.json")
        XCTAssertEqual(o.destination, "Camera Uploads")
        XCTAssertEqual(o.chunk_size, 16 << 20)
        XCTAssertEqual(o.max_parallel, 3)
        XCTAssertNil(o.storage.quota)
        XCTAssertEqual(o.devices.count, 2)
        XCTAssertEqual(o.devices[0].report?.pending, 312)
        XCTAssertEqual(o.devices[0].report?.current, "IMG_9002.HEIC")
        XCTAssertTrue(o.devices[1].paused)
        let d: BackupDevice = try fixture("backup_device.json")
        XCTAssertEqual(d.folder, "Camera Uploads/Test iPhone")
        XCTAssertNil(d.report)
        XCTAssertNil(d.last_backup)
    }

    func testCheckAndAssets() throws {
        let c: BackupCheckAnswer = try fixture("backup_check.json")
        XCTAssertEqual(c.results.map(\.state), [.have, .likely, .missing])
        let a: BackupAssetState = try fixture("backup_asset.json")
        XCTAssertEqual(a.state, "receiving")
        XCTAssertFalse(a.isBackedUp)
        XCTAssertEqual(a.resources.map(\.role), [.photo, .live_video])
        XCTAssertEqual(a.resources[1].missing, [1])
        let done: BackupAssetState = try fixture("backup_asset_done.json")
        XCTAssertTrue(done.isBackedUp)
        XCTAssertEqual(done.asset_id, 4211)
        XCTAssertEqual(done.resources[0].path, "Camera/2026/2026-11/IMG_9002.HEIC")
        let have: BackupAssetState = try fixture("backup_asset_have.json")
        XCTAssertNil(have.id)
        XCTAssertTrue(have.isBackedUp)
        let chunk: BackupChunkResult = try fixture("backup_chunk.json")
        XCTAssertEqual(chunk.state, "verifying")
        let p: BackupPaused = try fixture("backup_report.json")
        XCTAssertFalse(p.paused)
        let asset: Asset = try fixture("asset.json")
        XCTAssertEqual(asset.backup?.device, "Test iPhone")
        let trashed: Asset = try fixture("asset_trashed.json")
        XCTAssertNil(trashed.backup)
    }

    // MARK: routes

    var api: PhotosAPI!

    override func setUp() {
        let config = APIClient.configuration()
        config.protocolClasses = [PhotosStub.self]
        let client = APIClient(module: .photos, baseURL: URL(string: "https://photos.test")!, store: MemoryCredentialStore(["photos": .cookies([PhotosAPI.cookie: "s"])]), session: URLSession(configuration: config))
        api = PhotosAPI(client: client)
        PhotosStub.lock.withLock { PhotosStub.seen = [] }
    }

    func answer(_ fixture: String? = nil, status: Int = 200, data: Data? = nil) throws {
        let d = try data ?? fixture.map { try Fixtures.data("photos", $0) } ?? Data("{\"ok\":true}".utf8)
        PhotosStub.lock.withLock { PhotosStub.answer = (status, [:], d) }
    }

    var last: PhotosStub.Seen { PhotosStub.lock.withLock { PhotosStub.seen.last! } }

    func expect(_ method: String, _ path: String, body: NSDictionary? = nil, file: StaticString = #filePath, line: UInt = #line) {
        let s = last
        XCTAssertEqual(s.method, method, file: file, line: line)
        XCTAssertEqual(s.path, path, file: file, line: line)
        if let body { XCTAssertEqual(s.body.map { $0 as NSDictionary }, body, file: file, line: line) }
        XCTAssertEqual(s.headers["Cookie"], "photos_session=s", file: file, line: line)
    }

    func testRoutes() async throws {
        try answer("backup.json"); _ = try await api.backupOverview(); expect("GET", "/api/backup")
        try answer("backup_device.json")
        let d = try await api.registerBackupDevice(installID: "install-0001", name: "Test iPhone", model: "iPhone18,1")
        expect("POST", "/api/backup/devices", body: ["install_id": "install-0001", "name": "Test iPhone", "model": "iPhone18,1"])
        XCTAssertEqual(d.id, 1)
        try answer("backup_device.json"); _ = try await api.updateBackupDevice(1, paused: true)
        expect("PATCH", "/api/backup/devices/1", body: ["paused": true])
        try answer(); try await api.forgetBackupDevice(1); expect("DELETE", "/api/backup/devices/1")
        try answer("backup_report.json")
        let paused = try await api.reportBackup(1, BackupReport(state: "uploading", pending: 3, pending_bytes: 9, issues: 0, current: "IMG_1.HEIC"))
        expect("POST", "/api/backup/devices/1/report", body: ["state": "uploading", "pending": 3, "pending_bytes": 9, "issues": 0, "current": "IMG_1.HEIC"])
        XCTAssertFalse(paused)
        try answer("backup_check.json")
        let states = try await api.checkBackup(device: 1, items: [BackupCheckItem(key: "k", taken: 10, w: 4, h: 3, kind: "photo")])
        expect("POST", "/api/backup/check", body: ["device": 1, "items": [["key": "k", "taken": 10, "w": 4, "h": 3, "kind": "photo"]]])
        XCTAssertEqual(states["A1B2C3D4-0002/L0/001"], .likely)
        try answer("backup_asset.json")
        let m = BackupManifest(device: 1, key: "k", taken: 100, tz: -300, favorite: true, resources: [BackupResource(role: .photo, name: "IMG_1.HEIC", size: 5, sha256: String(repeating: "a", count: 64))])
        let a = try await api.beginBackup(m)
        expect("POST", "/api/backup/assets", body: ["device": 1, "key": "k", "taken": 100, "tz": -300, "favorite": true,
                                                   "resources": [["role": "photo", "name": "IMG_1.HEIC", "size": 5, "sha256": String(repeating: "a", count: 64)]]])
        XCTAssertEqual(a.id, 7)
        try answer("backup_asset_done.json"); _ = try await api.backupAsset(7); expect("GET", "/api/backup/assets/7")
        try answer("backup_chunk.json")
        let r = try await api.uploadChunk(upload: "abc", index: 2, data: Data([1, 2, 3]), sha256: Array(repeating: 0, count: 32))
        expect("PUT", "/api/backup/uploads/abc/2")
        XCTAssertEqual(last.headers["Content-Digest"], "sha-256=:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=:")
        XCTAssertEqual(last.headers["Content-Type"], "application/octet-stream")
        XCTAssertEqual(r.received, 2)
        let req = await api.chunkRequest(upload: "abc", index: 0, sha256: Array(repeating: 0, count: 32))
        XCTAssertEqual(req.httpMethod, "PUT")
        XCTAssertEqual(req.url?.absoluteString, "https://photos.test/api/backup/uploads/abc/0")
        XCTAssertEqual(req.value(forHTTPHeaderField: "Cookie"), "photos_session=s")
        XCTAssertNotNil(req.value(forHTTPHeaderField: "Content-Digest"))
    }

    // MARK: policy

    func testPolicyOrder() {
        var s = BackupSettings()
        var c = BackupConditions()
        XCTAssertEqual(BackupPolicy.gate(s, c), .off)
        s.enabled = true
        XCTAssertEqual(BackupPolicy.gate(s, c), .go(cellular: false, videosToo: true))
        c.network = .cellular
        XCTAssertEqual(BackupPolicy.gate(s, c), .waitingForWiFi)
        s.cellular = true
        XCTAssertEqual(BackupPolicy.gate(s, c), .go(cellular: true, videosToo: false), "videos wait for Wi-Fi unless allowed")
        s.cellularVideos = true
        XCTAssertEqual(BackupPolicy.gate(s, c), .go(cellular: true, videosToo: true))
        c.constrained = true
        XCTAssertEqual(BackupPolicy.gate(s, c), .lowDataMode, "Low Data Mode always wins over cellular")
        c = BackupConditions()
        c.lowPower = true
        XCTAssertEqual(BackupPolicy.gate(s, c), .lowPowerMode)
        s.lowPower = true
        XCTAssertTrue(BackupPolicy.gate(s, c).canRun)
        s.chargingOnly = true
        c.charging = false
        XCTAssertEqual(BackupPolicy.gate(s, c), .waitingForPower)
        c.charging = true
        c.reachable = false
        XCTAssertEqual(BackupPolicy.gate(s, c), .unreachable)
        c.reachable = true
        c.serverPaused = true
        XCTAssertEqual(BackupPolicy.gate(s, c), .pausedInPhotos)
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        s.pausedUntil = now.addingTimeInterval(60)
        XCTAssertEqual(BackupPolicy.gate(s, c, now: now), .paused(until: now.addingTimeInterval(60)))
        XCTAssertTrue(BackupPolicy.gate(s, BackupConditions(), now: now.addingTimeInterval(120)).canRun, "a pause ends by itself")
        c = BackupConditions()
        c.photoAccess = false
        XCTAssertEqual(BackupPolicy.gate(s, c, now: now.addingTimeInterval(120)), .noAccess)
        c = BackupConditions()
        c.hasLibrary = false
        XCTAssertEqual(BackupPolicy.gate(s, c, now: now.addingTimeInterval(120)), .noLibrary, "a role without a library of one's own (403)")
        XCTAssertEqual(BackupGate.noLibrary.reason(), "Your OwnWing role has no library to back up to")
        c = BackupConditions()
        c.network = .none
        XCTAssertEqual(BackupPolicy.gate(s, c, now: now.addingTimeInterval(120)), .offline)
    }

    func testPauseLengths() {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "America/Toronto")!
        let now = ISO8601DateFormatter().date(from: "2026-11-30T20:15:00-05:00")!
        XCTAssertEqual(BackupPolicy.pauseEnd(.hour, now: now, calendar: cal), now.addingTimeInterval(3600))
        XCTAssertEqual(BackupPolicy.pauseEnd(.tomorrow, now: now, calendar: cal), ISO8601DateFormatter().date(from: "2026-12-01T06:00:00-05:00"))
        XCTAssertEqual(BackupPolicy.pauseEnd(.untilResumed, now: now, calendar: cal), .distantFuture)
        XCTAssertEqual(BackupGate.paused(until: now.addingTimeInterval(3600)).reason(now: now, calendar: cal), "Paused until 9:15 PM")
        XCTAssertEqual(BackupGate.paused(until: .distantFuture).reason(now: now), "Paused")
        XCTAssertEqual(BackupGate.unreachable.reason(), "Waiting for your server")
    }

    func testSettingsDecodeOldVersions() throws {
        let s = try JSONDecoder().decode(BackupSettings.self, from: Data(#"{"enabled":true}"#.utf8))
        XCTAssertTrue(s.enabled)
        XCTAssertEqual(s.edits, .edited, "the owner's default")
        XCTAssertTrue(s.photos && s.videos)
        XCTAssertFalse(s.cellular)
        let back = try JSONDecoder().decode(BackupSettings.self, from: JSONEncoder().encode(s))
        XCTAssertEqual(back, s)
    }

    // MARK: planner

    func live(edited: Bool) -> LocalAsset {
        var r: [LocalAsset.Resource: String] = [.photo: "IMG_1234.HEIC", .pairedVideo: "IMG_1234.MOV"]
        if edited { r[.fullSizePhoto] = "FullSizeRender.jpg"; r[.fullSizePairedVideo] = "FullSizeRender.mov"; r[.adjustmentData] = "Adjustments.plist" }
        return LocalAsset(key: "A/L0/001", kind: .photo, created: Date(timeIntervalSince1970: 1_790_000_000), resources: r)
    }

    func testPlannerPicksTheRightFiles() {
        var s = BackupSettings()
        XCTAssertEqual(BackupPlanner.picks(live(edited: false), s), [
            BackupPick(role: .photo, resource: .photo, name: "IMG_1234.HEIC"),
            BackupPick(role: .live_video, resource: .pairedVideo, name: "IMG_1234.MOV")])
        XCTAssertEqual(BackupPlanner.picks(live(edited: true), s), [
            BackupPick(role: .photo, resource: .fullSizePhoto, name: "IMG_1234.jpg"),
            BackupPick(role: .live_video, resource: .fullSizePairedVideo, name: "IMG_1234.mov")], "edited by default, under the photo's own name")
        s.edits = .original
        XCTAssertEqual(BackupPlanner.picks(live(edited: true), s).map(\.resource), [.photo, .pairedVideo])
        // ProRAW: the DNG always, the render beside it when edited
        let raw = LocalAsset(key: "r", kind: .photo, created: nil, resources: [.photo: "IMG_2000.DNG", .fullSizePhoto: "FullSizeRender.heic"], photoIsRAW: true)
        XCTAssertEqual(BackupPlanner.picks(raw, BackupSettings()), [
            BackupPick(role: .raw, resource: .photo, name: "IMG_2000.DNG"),
            BackupPick(role: .render, resource: .fullSizePhoto, name: "IMG_2000.heic")])
        XCTAssertEqual(BackupPlanner.picks(raw, s).map(\.role), [.raw])
        // RAW + JPEG from a camera app
        let pair = LocalAsset(key: "p", kind: .photo, created: nil, resources: [.photo: "DSC_1.JPG", .alternatePhoto: "DSC_1.DNG"])
        XCTAssertEqual(BackupPlanner.picks(pair, BackupSettings()).map(\.role), [.photo, .raw])
        // video, edited
        let v = LocalAsset(key: "v", kind: .video, created: nil, resources: [.video: "IMG_3000.MOV", .fullSizeVideo: "FullSizeRender.mov"])
        XCTAssertEqual(BackupPlanner.picks(v, BackupSettings()), [BackupPick(role: .video, resource: .fullSizeVideo, name: "IMG_3000.mov")])
        XCTAssertEqual(BackupPlanner.picks(v, s), [BackupPick(role: .video, resource: .video, name: "IMG_3000.MOV")])
        // a screenshot: one PNG
        let shot = LocalAsset(key: "s", kind: .photo, created: nil, resources: [.photo: "IMG_4000.PNG"])
        XCTAssertEqual(BackupPlanner.picks(shot, BackupSettings()).map(\.name), ["IMG_4000.PNG"])
    }

    func testPlannerFilters() {
        var s = BackupSettings()
        let photo = live(edited: false)
        XCTAssertTrue(BackupPlanner.wants(photo, s))
        s.photos = false
        XCTAssertFalse(BackupPlanner.wants(photo, s))
        s.photos = true
        s.startDate = Date(timeIntervalSince1970: 1_800_000_000)
        XCTAssertFalse(BackupPlanner.wants(photo, s), "older than the start date")
        s.startDate = Date(timeIntervalSince1970: 1_700_000_000)
        XCTAssertTrue(BackupPlanner.wants(photo, s))
        s.videos = false
        XCTAssertFalse(BackupPlanner.wants(LocalAsset(key: "v", kind: .video, created: nil, resources: [.video: "a.mov"]), s))
        let (secs, off) = BackupPlanner.localSeconds(Date(timeIntervalSince1970: 1_800_000_000), timeZone: TimeZone(identifier: "America/Toronto")!)
        XCTAssertEqual(off, -300)
        XCTAssertEqual(secs, 1_800_000_000 - 18000)
    }

    // MARK: chunks, retries, words

    func testChunksAndRetries() {
        XCTAssertEqual(ChunkPlan.count(size: 10, chunk: 4), 3)
        XCTAssertEqual(ChunkPlan.count(size: 8, chunk: 4), 2)
        XCTAssertEqual(ChunkPlan.count(size: 0, chunk: 4), 0)
        XCTAssertEqual(ChunkPlan.range(2, size: 10, chunk: 4), 8..<10)
        XCTAssertEqual(ChunkPlan.range(0, size: 10, chunk: 4), 0..<4)
        XCTAssertEqual(BackupRetry.delay(afterAttempt: 1), 30)
        XCTAssertEqual(BackupRetry.delay(afterAttempt: 9), 6 * 3600)
        XCTAssertTrue(BackupRetry.isTransient(status: 429))
        XCTAssertTrue(BackupRetry.isTransient(status: 503))
        XCTAssertFalse(BackupRetry.isTransient(status: 400))
        XCTAssertEqual(BackupDigest.hex([0, 15, 255]), "000fff")
    }

    func testStatusWords() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let go = BackupGate.go(cellular: false, videosToo: true)
        XCTAssertEqual(BackupText.status(BackupCounts(done: 10, pending: 312, pendingBytes: 1_200_000_000), gate: go, running: true, lastBackup: nil, now: now).title, "Backing up · 312 left")
        XCTAssertEqual(BackupText.status(BackupCounts(done: 10, pending: 312, pendingBytes: 1_200_000_000), gate: go, running: true, lastBackup: nil, now: now).detail, "1.2 GB to go")
        XCTAssertEqual(BackupText.status(BackupCounts(done: 10, pending: 1, pendingBytes: 3_000_000), gate: .waitingForWiFi, running: false, lastBackup: nil, now: now).title, "Waiting for Wi-Fi")
        let all = BackupText.status(BackupCounts(done: 12_402), gate: go, running: false, lastBackup: now.addingTimeInterval(-30), now: now)
        XCTAssertEqual(all.title, "All 12,402 photos and videos backed up")
        XCTAssertEqual(all.detail, "Backed up just now")
        XCTAssertEqual(BackupText.status(BackupCounts(done: 5, failed: 2), gate: go, running: false, lastBackup: now, now: now).detail, "2 need a look")
        XCTAssertEqual(BackupText.status(BackupCounts(), gate: .off, running: false, lastBackup: nil).title, "Backup is off")
        // nothing backed up yet: never "All 0 photos and videos backed up"
        let empty = BackupText.status(BackupCounts(), gate: go, running: false, lastBackup: nil, now: now)
        XCTAssertEqual(empty.title, "Nothing to back up yet")
        XCTAssertEqual(empty.detail, "New photos go up as you take them")
        XCTAssertEqual(BackupText.status(BackupCounts(), gate: go, running: true, lastBackup: nil, now: now).title, "Looking for photos")
        let failing = BackupText.status(BackupCounts(failed: 3), gate: go, running: false, lastBackup: nil, now: now)
        XCTAssertEqual(failing.title, "Nothing backed up yet")
        XCTAssertEqual(failing.detail, "3 need a look")
        XCTAssertEqual(BackupText.status(BackupCounts(gone: 2), gate: go, running: false, lastBackup: nil, now: now).detail, "2 were deleted in OwnWing Photos")
        let paused = BackupGate.paused(until: .distantFuture)
        XCTAssertEqual(BackupText.status(BackupCounts(), gate: paused, running: false, lastBackup: nil, now: now).detail, "Nothing waiting to go up")
        XCTAssertEqual(BackupText.status(BackupCounts(done: 4), gate: paused, running: false, lastBackup: nil, now: now).detail, "All 4 photos and videos backed up")
        XCTAssertEqual(BackupText.status(BackupCounts(done: 1), gate: go, running: false, lastBackup: now, now: now).title, "1 photo or video backed up")
        // Back up now only when something waits
        XCTAssertFalse(BackupCounts(done: 9, failed: 2).hasWork)
        XCTAssertTrue(BackupCounts(pending: 1).hasWork)
        XCTAssertEqual(BackupText.bytes(999), "999 bytes")
        XCTAssertEqual(BackupText.bytes(52_000_000), "52 MB")
        XCTAssertEqual(BackupText.ago(now.addingTimeInterval(-7200), now: now), "2 hours ago")
        XCTAssertEqual(BackupCounts(done: 3, pending: 1).fraction, 0.75)
    }

    // MARK: the red card and the sign-in question

    func testAlertWhenOff() {
        let s = BackupSettings()
        let a = BackupAlert.of(s, gate: .off, lastError: nil, lastBackup: nil)
        XCTAssertEqual(a?.fix, .turnOn)
        XCTAssertEqual(a?.title, "Backup is off")
    }

    func testAlertWhenPhotosRefusedTheSession() {
        var s = BackupSettings()
        s.enabled = true
        var c = BackupConditions()
        c.signedIn = false
        let gate = BackupPolicy.gate(s, c)
        XCTAssertEqual(gate, .signedOut)
        let a = BackupAlert.of(s, gate: gate, lastError: nil, lastBackup: Date())
        XCTAssertEqual(a?.fix, .signIn)
        XCTAssertEqual(a?.title, "Backup stopped")
        XCTAssertEqual(a?.detail, "Your session with Photos ended. Sign in again to keep backing up.")
        // what the pass ran into wins over the generic words
        XCTAssertEqual(BackupAlert.of(s, gate: gate, lastError: "Photos answered 401.", lastBackup: nil)?.detail, "Photos answered 401.")
    }

    func testAlertForAccessLibraryAndFullServer() {
        var s = BackupSettings()
        s.enabled = true
        XCTAssertEqual(BackupAlert.of(s, gate: .noAccess, lastError: nil, lastBackup: nil)?.fix, .allowAccess)
        XCTAssertEqual(BackupAlert.of(s, gate: .noLibrary, lastError: nil, lastBackup: nil)?.fix, .open)
        let full = BackupAlert.of(s, gate: .serverFull, lastError: nil, lastBackup: nil)
        XCTAssertEqual(full?.fix, .open)
        XCTAssertEqual(full?.detail, "Your server is full")
    }

    func testUnreachableIsQuietForADay() {
        var s = BackupSettings()
        s.enabled = true
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        XCTAssertNil(BackupAlert.of(s, gate: .unreachable, lastError: "Can't reach photos.example.com", lastBackup: now.addingTimeInterval(-3600), now: now), "away from home for an hour is normal")
        let late = BackupAlert.of(s, gate: .unreachable, lastError: "Can't reach photos.example.com", lastBackup: now.addingTimeInterval(-26 * 3600), now: now)
        XCTAssertEqual(late?.fix, .retry)
        XCTAssertEqual(late?.detail, "Can't reach photos.example.com")
        XCTAssertNotNil(BackupAlert.of(s, gate: .unreachable, lastError: nil, lastBackup: nil, now: now), "never backed up and never reached")
    }

    func testRunningWithAnErrorAndQuietWaits() {
        var s = BackupSettings()
        s.enabled = true
        let go = BackupGate.go(cellular: false, videosToo: true)
        XCTAssertNil(BackupAlert.of(s, gate: go, lastError: nil, lastBackup: nil))
        XCTAssertEqual(BackupAlert.of(s, gate: go, lastError: "Your server answered 500.", lastBackup: nil)?.fix, .retry)
        // the person's own choices and the phone's state are waits, not failures
        for g: BackupGate in [.paused(until: .distantFuture), .pausedInPhotos, .offline, .waitingForWiFi, .lowDataMode, .lowPowerMode, .waitingForPower] {
            XCTAssertNil(BackupAlert.of(s, gate: g, lastError: nil, lastBackup: nil), "\(g)")
        }
    }

    func testPromptOnlyWhenOff() {
        var s = BackupSettings()
        XCTAssertTrue(BackupPrompt.shouldAsk(s, photosAvailable: true))
        XCTAssertFalse(BackupPrompt.shouldAsk(s, photosAvailable: false), "no Photos for this person: nothing to ask")
        s.enabled = true
        XCTAssertFalse(BackupPrompt.shouldAsk(s, photosAvailable: true), "already on")
        s.enabled = false
        s.onboarded = true
        XCTAssertTrue(BackupPrompt.shouldAsk(s, photosAvailable: true), "turned off before, or reset by a sign-out: ask again")
    }
}

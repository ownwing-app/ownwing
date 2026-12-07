import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore
@testable import FilesCore

/// Files phase 6 on the iPhone: what the File Provider, the Share sheet and the scanner decide
/// without UIKit (item ids, capabilities, what is never shown, conflict names, change tracking,
/// whole-folder uploads, the resumable upload).
final class FilesProviderTests: XCTestCase {
    func node(_ id: Int, _ name: String, parent: Int = 1, folder: Bool = false, ver: String = "a", readonly: Bool = false, app: String? = nil, vault: Bool = false, trashed: Bool = false) -> FilesNode {
        var j: [String: Any] = ["id": id, "parent": parent, "name": name, "folder": folder, "ver": ver, "kind": folder ? "folder" : "text", "readonly": readonly, "vault": vault]
        if let app { j["app"] = app }
        if trashed { j["trashed_at"] = 1_000 }
        return try! JSONDecoder().decode(FilesNode.self, from: JSONSerialization.data(withJSONObject: j))
    }

    func testIdentifiers() {
        XCTAssertEqual(FilesProviderID.parse(FilesProviderID.rootRaw), .root)
        XCTAssertEqual(FilesProviderID.parse("1"), .root, "My Drive is node 1")
        XCTAssertEqual(FilesProviderID.parse(FilesProviderID.trashRaw), .trash)
        XCTAssertEqual(FilesProviderID.parse(FilesProviderID.workingSetRaw), .workingSet)
        XCTAssertEqual(FilesProviderID.parse("42"), .node(42))
        XCTAssertEqual(FilesProviderID.parse("42")?.nodeID, 42)
        XCTAssertNil(FilesProviderID.parse("0"))
        XCTAssertNil(FilesProviderID.parse("abc"))
        XCTAssertEqual(FilesProviderID.raw(for: 1), FilesProviderID.rootRaw)
        XCTAssertEqual(FilesProviderID.raw(for: 7), "7")
        XCTAssertEqual(FilesProviderID.parentRaw(of: node(5, "x", parent: 3)), "3")
        XCTAssertEqual(FilesProviderID.parentRaw(of: node(5, "x", trashed: true)), FilesProviderID.trashRaw)
    }

    func testCapabilities() {
        let file = FilesProviderRules.caps(for: node(2, "a.txt"))
        XCTAssertTrue(file.write && file.rename && file.reparent && file.trash)
        XCTAssertFalse(file.addSub || file.delete)
        let folder = FilesProviderRules.caps(for: node(3, "Docs", folder: true))
        XCTAssertTrue(folder.addSub && folder.enumerate && folder.trash)
        XCTAssertFalse(folder.write)
        // Photos' folder keeps its name and place, but people add to it
        let photos = FilesProviderRules.caps(for: node(4, "Photos", folder: true, app: "photos"))
        XCTAssertTrue(photos.addSub)
        XCTAssertFalse(photos.rename || photos.reparent || photos.trash)
        let managed = FilesProviderRules.caps(for: node(5, "Notes", folder: true, readonly: true, app: "notes"))
        XCTAssertFalse(managed.addSub || managed.write || managed.trash)
        XCTAssertTrue(managed.read && managed.enumerate)
        let gone = FilesProviderRules.caps(for: node(6, "old.txt", trashed: true))
        XCTAssertTrue(gone.delete && gone.reparent, "Recently Deleted: put back or delete for good")
        XCTAssertFalse(gone.write || gone.rename)
        XCTAssertTrue(FilesProviderRules.rootCaps.addSub)
        XCTAssertFalse(FilesProviderRules.rootCaps.trash)
    }

    func testTheVaultAndTheNASsNamesAreNeverShown() {
        XCTAssertFalse(FilesProviderRules.visible(node(9, "Vault", folder: true, vault: true), in: 1))
        XCTAssertFalse(FilesProviderRules.visible(node(10, ".files", folder: true), in: 1))
        XCTAssertFalse(FilesProviderRules.visible(node(11, "#recycle", folder: true), in: 1))
        XCTAssertTrue(FilesProviderRules.visible(node(12, ".hidden", parent: 3), in: 3), "only the top of My Drive")
        XCTAssertTrue(FilesProviderRules.visible(node(13, "Docs", folder: true), in: 1))
        var state = FilesProviderState()
        state.absorb(folder: 1, children: [node(9, "Vault", folder: true, vault: true), node(13, "Docs", folder: true)])
        XCTAssertEqual(Set(state.entries.keys), [13], "the Vault isn't even remembered")
    }

    func testConflictNames() {
        let day = Date(timeIntervalSince1970: 1_796_100_000)
        let utc = TimeZone(identifier: "UTC")!
        XCTAssertEqual(FilesProviderRules.conflictName("report.pdf", device: "Alice's iPhone", date: day, timeZone: utc), "report (conflict from Alice's iPhone 2026-12-01).pdf")
        XCTAssertEqual(FilesProviderRules.conflictName("notes", device: "", date: day, timeZone: utc), "notes (conflict from iPhone 2026-12-01)")
        XCTAssertEqual(FilesProviderRules.conflictName("a.txt", device: "x/y", date: day, timeZone: utc), "a (conflict from x-y 2026-12-01).txt")
        let long = String(repeating: "é", count: 200) + ".md"
        let n = FilesProviderRules.conflictName(long, device: "iPhone", date: day, timeZone: utc)
        XCTAssertLessThanOrEqual(n.utf8.count, 255)
        XCTAssertTrue(n.hasSuffix(".md"))
        XCTAssertNil(FilesRules.problem(with: n))
    }

    func testScanName() {
        let d = Date(timeIntervalSince1970: 1_796_136_300)
        let name = FilesProviderRules.scanName(d, timeZone: TimeZone(identifier: "UTC")!)
        XCTAssertEqual(name, "Scan 2026-12-01 14.45.pdf")
        XCTAssertNil(FilesRules.problem(with: name))
    }

    func testChangesFromListings() {
        var s = FilesProviderState()
        let a = node(2, "a.txt", ver: "1"), b = node(3, "Docs", folder: true, ver: "1")
        // the first listing is what Files was just given: nothing to report, nothing to anchor
        let first = s.apply(folder: 1, children: [a, b])
        XCTAssertTrue(first.isEmpty)
        XCTAssertEqual(s.anchor, 0)
        XCTAssertTrue(s.canResume(from: s.anchorData))
        XCTAssertFalse(s.canResume(from: Data("7".utf8)))
        XCTAssertTrue(s.apply(folder: 1, children: [a, b]).isEmpty, "unchanged")
        // a content change, a new file and a removal
        let c = node(4, "new.txt", ver: "1")
        let d = s.apply(folder: 1, children: [node(2, "a.txt", ver: "2"), c])
        XCTAssertEqual(Set(d.updated.map(\.id)), [2, 4])
        XCTAssertEqual(d.deleted, [3])
        XCTAssertEqual(s.anchor, 1)
        // a rename is a change too
        XCTAssertEqual(s.apply(folder: 1, children: [node(2, "b.txt", ver: "2"), c]).updated.map(\.id), [2])
        XCTAssertEqual(s.anchor, 2)
    }

    func testAMoveIsNotADeletion() {
        var s = FilesProviderState()
        let folder = node(3, "Docs", folder: true)
        s.absorb(folder: 1, children: [folder, node(2, "a.txt")])
        s.absorb(folder: 3, children: [])
        var delta = FilesProviderState.Delta()
        // a.txt moved into Docs: the root loses it, Docs gains it
        delta.merge(s.apply(folder: 1, children: [folder]))
        delta.merge(s.apply(folder: 3, children: [node(2, "a.txt", parent: 3)]))
        XCTAssertEqual(delta.updated.map(\.id), [2])
        XCTAssertTrue(delta.deleted.isEmpty, "it arrived somewhere else")
        // the other order too
        var t = FilesProviderState()
        t.absorb(folder: 1, children: [folder, node(2, "a.txt")])
        t.absorb(folder: 3, children: [])
        var other = FilesProviderState.Delta()
        other.merge(t.apply(folder: 3, children: [node(2, "a.txt", parent: 3)]))
        other.merge(t.apply(folder: 1, children: [folder]))
        XCTAssertEqual(other.updated.map(\.id), [2])
        XCTAssertTrue(other.deleted.isEmpty)
    }

    func testTrashIsAFolderOfItsOwn() {
        var s = FilesProviderState()
        let a = node(2, "a.txt")
        s.absorb(folder: 1, children: [a])
        s.absorb(folder: 0, children: [])
        var delta = s.apply(folder: 1, children: [])
        delta.merge(s.apply(folder: 0, children: [node(2, "a.txt", trashed: true)]))
        XCTAssertEqual(delta.updated.map(\.id), [2])
        XCTAssertTrue(delta.deleted.isEmpty)
        XCTAssertEqual(FilesProviderID.parentRaw(of: delta.updated[0]), FilesProviderID.trashRaw)
        // emptied for good
        XCTAssertEqual(s.apply(folder: 0, children: []).deleted, [2])
    }

    func testAGoneFolderTakesItsContentsWithIt() {
        var s = FilesProviderState()
        s.absorb(folder: 1, children: [node(3, "Docs", folder: true)])
        s.absorb(folder: 3, children: [node(8, "x.txt", parent: 3)])
        XCTAssertEqual(s.apply(folder: 1, children: []).deleted, [3])
        XCTAssertNil(s.entries[8])
        XCTAssertFalse(s.listed.contains(3))
        XCTAssertEqual(s.foldersToRefresh(named: nil), [1])
    }

    func testWhichFoldersAreListedAgain() {
        var s = FilesProviderState()
        s.absorb(folder: 1, children: [])
        s.absorb(folder: 5, children: [])
        s.absorb(folder: 0, children: [])
        XCTAssertEqual(s.foldersToRefresh(named: nil), [0, 1, 5])
        XCTAssertEqual(s.foldersToRefresh(named: [5, 9]), [5], "only what Files has looked at")
        XCTAssertEqual(s.foldersToRefresh(named: []), [0, 1, 5])
    }

    func testStateSurvivesTheFile() throws {
        var s = FilesProviderState()
        s.absorb(folder: 1, children: [node(2, "a.txt")])
        _ = s.apply(folder: 1, children: [])
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("provider-\(UUID().uuidString)/state.json")
        s.save(to: url)
        defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
        XCTAssertEqual(FilesProviderState.load(from: url), s)
        XCTAssertEqual(FilesProviderState.load(from: url.appendingPathExtension("none")), FilesProviderState())
    }

    func testTheLinkTravelsThroughTheKeychainGroup() {
        let store = MemoryCredentialStore()
        XCTAssertNil(FilesProviderLink.load(from: store))
        let link = FilesProviderLink(url: URL(string: "https://files.example.com")!, token: "tok", sub: "u1", username: "alice", device: "Alice's iPhone")
        FilesProviderLink.save(link, to: store)
        XCTAssertEqual(FilesProviderLink.load(from: store), link)
        XCTAssertEqual(FilesProviderLink.service(appBundleID: "app.example.ownwing"), "app.example.ownwing.files-provider")
        FilesProviderLink.save(nil, to: store)
        XCTAssertNil(FilesProviderLink.load(from: store))
    }

    func testAWholeFolderBecomesFilesAndFolders() throws {
        let fm = FileManager.default
        let root = fm.temporaryDirectory.appendingPathComponent("walk-\(UUID().uuidString)/Trip", isDirectory: true)
        defer { try? fm.removeItem(at: root.deletingLastPathComponent()) }
        try fm.createDirectory(at: root.appendingPathComponent("Day 1/Raw"), withIntermediateDirectories: true)
        try fm.createDirectory(at: root.appendingPathComponent("Empty"), withIntermediateDirectories: true)
        try Data("a".utf8).write(to: root.appendingPathComponent("notes.txt"))
        try Data("b".utf8).write(to: root.appendingPathComponent("Day 1/one.jpg"))
        try Data("c".utf8).write(to: root.appendingPathComponent("Day 1/Raw/one.dng"))
        try Data("x".utf8).write(to: root.appendingPathComponent(".DS_Store"))
        let plan = FilesFolderWalk.plan(root)
        XCTAssertEqual(Set(plan.files.map { $0.dirs.joined(separator: "/") + "/" + $0.name }), ["Trip/notes.txt", "Trip/Day 1/one.jpg", "Trip/Day 1/Raw/one.dng"])
        XCTAssertEqual(plan.emptyDirs, [["Trip", "Empty"]])
        XCTAssertEqual(plan.tooDeep, 0)
    }

    // MARK: the resumable upload

    func testUploadSkipsWhatTheServerHasAndPlacesTheFile() async throws {
        TransferStub.reset()
        let new = try String(data: Fixtures.data("files", "upload-new.json"), encoding: .utf8)!
            .replacingOccurrences(of: "\"chunks\": 1", with: "\"chunks\": 3").replacingOccurrences(of: "\"chunk\": 16777216", with: "\"chunk\": 4").replacingOccurrences(of: "\"size\": 5", with: "\"size\": 10").replacingOccurrences(of: "\"received\": []", with: "\"received\": [0]")
        TransferStub.answers = ["POST /api/uploads": new]
        let done = try String(data: Fixtures.data("files", "upload-done.json"), encoding: .utf8)!
        TransferStub.answers["PUT /api/uploads/8YbEoPs5Pmh2XQrt2ZEhmg/1"] = "{\"done\":false}"
        TransferStub.answers["PUT /api/uploads/8YbEoPs5Pmh2XQrt2ZEhmg/2"] = done
        let config = APIClient.configuration()
        config.protocolClasses = [TransferStub.self]
        let client = APIClient(module: .files, baseURL: URL(string: "https://files.test")!, store: MemoryCredentialStore(["files": .bearer("t")]), session: URLSession(configuration: config))
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("up-\(UUID().uuidString).bin")
        try Data("0123456789".utf8).write(to: file)
        defer { try? FileManager.default.removeItem(at: file) }
        let seen = ProgressSeen()
        let placed = try await FilesTransfer(api: FilesAPI(client: client)).upload(file: file, name: "contract.txt", parent: 1, dirs: ["A"], conflict: .replace, progress: { await seen.add($0) })
        XCTAssertEqual(placed?.name, "contract.txt")
        let calls = TransferStub.calls
        XCTAssertEqual(calls.map(\.key), ["POST /api/uploads", "PUT /api/uploads/8YbEoPs5Pmh2XQrt2ZEhmg/1", "PUT /api/uploads/8YbEoPs5Pmh2XQrt2ZEhmg/2"], "chunk 0 was already there")
        let manifest = try XCTUnwrap(JSONSerialization.jsonObject(with: calls[0].body) as? [String: Any])
        XCTAssertEqual(manifest["conflict"] as? String, "replace")
        XCTAssertEqual(manifest["dirs"] as? [String], ["A"])
        XCTAssertEqual(manifest["size"] as? Int, 10)
        XCTAssertEqual(calls[1].body, Data("4567".utf8))
        XCTAssertEqual(calls[2].body, Data("89".utf8))
        let progress = await seen.values
        XCTAssertEqual(progress, [4, 8, 10])
    }
}

actor ProgressSeen {
    var values: [Int64] = []
    func add(_ n: Int64) { values.append(n) }
}

/// Answers `METHOD /path` with a canned body and records what was sent.
final class TransferStub: URLProtocol, @unchecked Sendable {
    struct Call { let key: String; let body: Data }
    nonisolated(unsafe) static var answers: [String: String] = [:]
    nonisolated(unsafe) static var calls: [Call] = []
    static let lock = NSLock()

    static func reset() { lock.withLock { answers = [:]; calls = [] } }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        var body = request.httpBody ?? Data()
        if body.isEmpty, let s = request.httpBodyStream {
            s.open()
            var buf = [UInt8](repeating: 0, count: 4096)
            while s.hasBytesAvailable { let n = s.read(&buf, maxLength: buf.count); if n <= 0 { break }; body.append(buf, count: n) }
            s.close()
        }
        let url = request.url!
        let key = "\(request.httpMethod ?? "GET") \(url.path)"
        let answer = TransferStub.lock.withLock { () -> String in
            TransferStub.calls.append(Call(key: key, body: body))
            return TransferStub.answers[key] ?? "{}"
        }
        let res = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: [:])!
        client?.urlProtocol(self, didReceive: res, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(answer.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }

    override func stopLoading() {}
}

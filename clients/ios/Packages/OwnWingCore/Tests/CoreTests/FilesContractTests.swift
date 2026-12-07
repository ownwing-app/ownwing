import XCTest
import OwnWingCore
@testable import FilesCore

/// Every packages/contracts/files fixture decodes into its Swift model (real answers of a dev server), and the
/// rules the phone shares with the server and the web hold.
final class FilesContractTests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("files", name))
    }

    func testEveryFixtureDecodes() throws {
        let all: [(String, any Decodable.Type)] = [
            ("me.json", FilesMe.self), ("children.json", FilesListing.self), ("children-nested.json", FilesListing.self),
            ("details-folder.json", FilesDetails.self), ("recent.json", FilesItems.self), ("starred.json", FilesItems.self),
            ("search.json", FilesItems.self), ("trash.json", FilesItems.self), ("upload-new.json", FilesUpload.self),
            ("upload-done.json", FilesChunkAnswer.self),
            // phase 3 (FilesWorkspaceTests)
            ("versions.json", FilesVersions.self), ("search-content.json", FilesItems.self), ("preview-docx.json", FilesPreviewAnswer.self),
            ("preview-xlsx.json", FilesPreviewAnswer.self), ("preview-pptx.json", FilesPreviewAnswer.self), ("vault.json", FilesVault.self),
            // phase 5 (FilesWorkspaceTests): earlier days
            ("snapshots.json", FilesSnapshots.self), ("snapshots-off.json", FilesSnapshots.self), ("snapshot-day.json", FilesSnapshotDayItems.self), ("snapshot-restore.json", FilesSnapshotRestored.self),
            // across the apps (packages/contracts/workspace/README.md; WorkspaceContractTests checks the values)
            ("usage.json", AppUsage.self), ("search-hits.json", SearchHits.self),
        ]
        for (name, type) in all {
            XCTAssertNoThrow(try JSONDecoder().decode(type, from: Fixtures.data("files", name)), name)
        }
    }

    func testMe() throws {
        let me = try fixture("me.json", as: FilesMe.self)
        XCTAssertTrue(me.drive)
        // the fixture's person and folder: any name, the folder is theirs
        XCTAssertFalse(me.person.username.isEmpty)
        XCTAssertTrue(me.location?.hasSuffix("/\(me.person.username)") ?? false)
        XCTAssertEqual(me.chunk, 16 << 20)
        let s = try XCTUnwrap(me.storage)
        XCTAssertNil(s.quota)
        let line = FilesRules.storageLine(s)
        XCTAssertEqual(line.used, s.used + s.trash)
        XCTAssertEqual(line.of, line.used + s.diskFree)
    }

    func testMyDriveListsTheAppFolders() throws {
        let l = try fixture("children.json", as: FilesListing.self)
        XCTAssertEqual(l.folder.id, 1)
        XCTAssertNil(l.folder.parent)
        XCTAssertEqual(l.total, l.items.count)
        let notes = try XCTUnwrap(l.items.first { $0.name == "Sample Notes" })
        XCTAssertEqual(notes.app, "sample-notes")
        XCTAssertTrue(notes.readonly)
        XCTAssertTrue(FilesRules.fixed(notes))
        let photos = try XCTUnwrap(l.items.first { $0.name == "Photos" })
        XCTAssertEqual(photos.app, "photos")
        XCTAssertFalse(photos.readonly)
        XCTAssertTrue(FilesRules.fixed(photos), "Photos' library folder keeps its name and place")
        let archive = try XCTUnwrap(l.items.first { $0.name == "Archive" })
        XCTAssertFalse(FilesRules.fixed(archive))
        XCTAssertNil(archive.folderName, "a folder's own list doesn't name the folder")
        XCTAssertFalse(l.items.contains { FilesRules.hiddenAtTop($0.name) }, ".files and #recycle are never listed")
    }

    func testNestedFolderAndDetails() throws {
        let l = try fixture("children-nested.json", as: FilesListing.self)
        XCTAssertEqual(l.path.first, FilesCrumb(id: 1, name: "My Drive"))
        XCTAssertEqual(l.path.last?.id, l.folder.id)
        let d = try fixture("details-folder.json", as: FilesDetails.self)
        XCTAssertEqual(d.node.color, "green")
        XCTAssertEqual(d.node.emoji, "🧾")
        XCTAssertEqual(d.path.map(\.name), ["My Drive", "Documents"])
        XCTAssertTrue(d.where.hasSuffix("/Documents/Taxes 2026"))
        XCTAssertEqual(d.contents, .init(files: 2, folders: 0, bytes: 450))
    }

    func testListsNameTheFolder() throws {
        let s = try fixture("search.json", as: FilesItems.self)
        let lease = try XCTUnwrap(s.items.first)
        XCTAssertEqual(lease.kind, .pdf)
        XCTAssertTrue(lease.thumb)
        XCTAssertEqual(FilesRules.whereLabel(lease), "Taxes 2026")
        XCTAssertNotNil(lease.openedDate)
        let t = try fixture("trash.json", as: FilesItems.self)
        XCTAssertTrue(t.items.allSatisfy { $0.folderName != nil }, "the trash names each item's folder")
        XCTAssertTrue(t.items.contains { $0.isTrashed })
        // an item inside a trashed folder: the key is there, its value null
        let inside = try JSONDecoder().decode(FilesNode.self, from: Data(#"{"id":9,"parent":8,"name":"a.txt","folder":false,"kind":"text","folderName":null}"#.utf8))
        XCTAssertEqual(FilesRules.whereLabel(inside), "In a trashed folder")
    }

    func testUploads() throws {
        let u = try fixture("upload-new.json", as: FilesUpload.self)
        XCTAssertEqual(u.chunks, FilesRules.chunks(size: u.size, chunk: u.chunk))
        XCTAssertTrue(u.received.isEmpty)
        let done = try fixture("upload-done.json", as: FilesChunkAnswer.self)
        XCTAssertTrue(done.done)
        XCTAssertEqual(done.node?.name, "contract.txt")
        XCTAssertEqual(FilesRules.chunks(size: 0, chunk: 16), 1)
        XCTAssertEqual(FilesRules.chunks(size: 32, chunk: 16), 2)
        XCTAssertEqual(FilesRules.chunks(size: 33, chunk: 16), 3)
        XCTAssertEqual(FilesRules.range(of: 2, size: 33, chunk: 16), 32..<33)
    }

    func testANewerKindReadsAsOther() throws {
        let n = try JSONDecoder().decode(FilesNode.self, from: Data(#"{"id":3,"parent":1,"name":"x.blend","folder":false,"kind":"model3d"}"#.utf8))
        XCTAssertEqual(n.kind, .other)
        XCTAssertFalse(n.readonly)
    }

    func testANodeRoundTrips() throws {
        let l = try fixture("children.json", as: FilesListing.self)
        let again = try JSONDecoder().decode(FilesListing.self, from: JSONEncoder().encode(l))
        XCTAssertEqual(again.items, l.items)
    }

    /// The search's date chips count whole days from midnight, as the web does (`whens` in Lists.tsx).
    func testWhenStartsAtMidnight() {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC")!
        let now = Date(timeIntervalSince1970: 1_780_000_000) // an afternoon
        let midnight = cal.startOfDay(for: now)
        XCTAssertEqual(FilesWhen.today.after(now: now, calendar: cal), midnight)
        XCTAssertEqual(FilesWhen.week.after(now: now, calendar: cal), midnight.addingTimeInterval(-6 * 86_400))
        XCTAssertEqual(FilesWhen.month.after(now: now, calendar: cal), midnight.addingTimeInterval(-29 * 86_400))
        XCTAssertEqual(FilesWhen.year.after(now: now, calendar: cal), midnight.addingTimeInterval(-364 * 86_400))
        XCTAssertEqual(FilesWhen.allCases.map(\.rawValue), ["today", "week", "month", "year"])
    }

    func testNames() {
        for bad in ["", "  ", ".", "..", "a/b", "a\\b", "tab\there", String(repeating: "x", count: 256)] {
            XCTAssertNotNil(FilesRules.problem(with: bad), bad)
        }
        XCTAssertNil(FilesRules.problem(with: "  Résumé.pdf "))
        XCTAssertEqual(FilesRules.clean("Re\u{301}sume\u{301}"), "Résumé")
        XCTAssertTrue(FilesRules.hiddenAtTop(".files"))
        XCTAssertTrue(FilesRules.hiddenAtTop("#recycle"))
        XCTAssertFalse(FilesRules.hiddenAtTop("Documents"))
        XCTAssertEqual(FilesRules.stem("report.pdf", folder: false), "report")
        XCTAssertEqual(FilesRules.stem("archive.tar.gz", folder: false), "archive.tar")
        XCTAssertEqual(FilesRules.stem(".env", folder: false), ".env")
        XCTAssertEqual(FilesRules.stem("Photos.2024", folder: true), "Photos.2024")
        XCTAssertEqual(FilesRules.safeFileName("../etc"), ".._etc")
    }

    func testEvents() throws {
        let e = try JSONDecoder().decode(FilesEvent.self, from: Data(#"{"type":"changed","folders":[0,3]}"#.utf8))
        XCTAssertEqual(e.folders, [0, 3])
    }
}

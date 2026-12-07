import XCTest
@testable import NotesCore
import OwnWingCore

/// Every packages/contracts/notes fixture decodes into its Swift model, and the rules the phone shares with
/// the server (tags, the outbox's three-way payloads, editing without losing marks) hold.
final class NotesContractTests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("notes", name))
    }

    struct NotesList: Decodable { let notes: [NotesSummary] }
    struct FolderList: Decodable { let folders: [NotesFolder] }
    struct VersionList: Decodable { let versions: [NotesVersion] }

    func testEveryFixtureDecodes() throws {
        let all: [(String, any Decodable.Type)] = [
            ("me.json", NotesMe.self), ("folders.json", FolderList.self), ("notes.json", NotesList.self),
            ("note.json", NotesNote.self), ("versions.json", VersionList.self), ("shares.json", NotesShares.self),
            ("search.json", NotesSearch.self),
        ]
        for (name, type) in all {
            XCTAssertNoThrow(try JSONDecoder().decode(type, from: Fixtures.data("notes", name)), name)
        }
    }

    func testMeAndFolders() throws {
        let me = try fixture("me.json", as: NotesMe.self)
        XCTAssertTrue(me.canShare)
        XCTAssertEqual(me.trashDays, 30)
        XCTAssertGreaterThan(me.storage?.used ?? 0, 0)
        let folders = try fixture("folders.json", as: FolderList.self).folders
        let nested = try XCTUnwrap(folders.first { $0.parent != nil })
        XCTAssertTrue(folders.contains { $0.id == nested.parent }, "a folder's parent is in the list")
        let theirs = try XCTUnwrap(folders.first { $0.owner != nil })
        XCTAssertEqual(theirs.role, .editor)
        XCTAssertTrue(theirs.role.canEdit)
    }

    func testNotesList() throws {
        let notes = try fixture("notes.json", as: NotesList.self).notes
        let locked = try XCTUnwrap(notes.first { $0.locked })
        XCTAssertEqual(locked.snippet, "", "a locked note shows nothing of itself")
        XCTAssertNil(locked.thumb)
        XCTAssertTrue(notes.contains { $0.pinned })
        XCTAssertNotNil(notes.first { $0.trashedAt != nil }?.trashed)
        XCTAssertNotNil(notes.first { $0.shared && $0.owner != nil })
    }

    func testNoteBlocksRoundTrip() throws {
        let note = try fixture("note.json", as: NotesNote.self)
        XCTAssertEqual(note.id, "n_q7s2u5w8y3")
        let kinds = note.blocks.map(\.kind.raw)
        XCTAssertEqual(kinds, ["heading", "paragraph", "check", "check", "bullet", "quote", "code", "divider", "image", "file", "table"])
        XCTAssertEqual(note.blocks[0].level, 1)
        XCTAssertEqual(note.blocks[1].runs?[1].bold, true)
        XCTAssertEqual(note.blocks[2].checked, true)
        XCTAssertEqual(note.blocks[3].runs?.first?.color, "#E5484D")
        XCTAssertEqual(note.blocks[4].runs?[1].link, "https://example.com/tart")
        XCTAssertEqual(note.blocks[9].size, 48213)
        XCTAssertEqual(note.blocks[10].rows?.first, ["Ingredient", "Grams"])
        XCTAssertEqual(NotesRules.title(note.blocks), "Lemon tart")
        XCTAssertEqual(NotesRules.tags(in: NotesRules.plainText(note.blocks)), ["baking", "dessert"])
        // what the phone sends back decodes to the same blocks (marks that are off aren't written)
        let data = try JSONEncoder().encode(note.blocks)
        XCTAssertEqual(try JSONDecoder().decode([NotesBlock].self, from: data), note.blocks)
        let json = String(decoding: data, as: UTF8.self)
        XCTAssertFalse(json.contains("\"bold\":false"))
        // a kind a newer server adds comes back unchanged
        let odd = try JSONDecoder().decode(NotesBlock.self, from: Data(#"{"type":"drawing","runs":[{"text":"x"}]}"#.utf8))
        XCTAssertEqual(odd.kind.raw, "drawing")
        XCTAssertTrue(String(decoding: try JSONEncoder().encode(odd), as: UTF8.self).contains(#""type":"drawing""#))
    }

    func testVersionsSharesSearchAndErrors() throws {
        let v = try fixture("versions.json", as: VersionList.self).versions
        XCTAssertEqual(v.count, 2)
        XCTAssertGreaterThan(v[0].createdAt, v[1].createdAt, "newest first")
        let s = try fixture("shares.json", as: NotesShares.self)
        XCTAssertTrue(s.grants.contains(NotesGrant(grantee: .family, role: .viewer)))
        XCTAssertEqual(s.grants.first?.grantee.kind, .person)
        let found = try fixture("search.json", as: NotesSearch.self)
        XCTAssertEqual(found.app, "notes")
        XCTAssertTrue(found.items.allSatisfy { $0.kind == "note" })
        XCTAssertTrue(NotesRules.needsStepUp(status: 403, body: try Fixtures.data("notes", "locked.json")))
        XCTAssertFalse(NotesRules.needsStepUp(status: 401, body: try Fixtures.data("notes", "error.json")))
        XCTAssertFalse(NotesRules.needsStepUp(status: 403, body: try Fixtures.data("notes", "error.json")))
    }
}

/// The phone's offline edits and its editor (no Yjs on the phone: the server merges three-way).
final class NotesRulesTests: XCTestCase {
    let a = NotesBlock.paragraph("one")
    let b = NotesBlock.paragraph("two")
    let c = NotesBlock.paragraph("three")

    func testOutboxKeepsTheFirstBaseAndOneEntryPerNote() {
        var q = NotesOutboxQueue()
        q.enqueue(noteID: "n_1", base: [a], blocks: [a], now: Date())
        XCTAssertTrue(q.isEmpty, "nothing changed: nothing to send")
        q.enqueue(noteID: "n_1", base: [a], blocks: [a, b])
        q.enqueue(noteID: "n_1", base: [a, b], blocks: [a, b, c])
        XCTAssertEqual(q.entries.count, 1)
        XCTAssertEqual(q.pending("n_1")?.base, [a], "the base is what the server had")
        XCTAssertEqual(q.pending("n_1")?.blocks, [a, b, c])
        // edited back to where it started: nothing to send
        q.enqueue(noteID: "n_1", base: nil, blocks: [a])
        XCTAssertTrue(q.isEmpty)
    }

    func testOutboxAfterASend() {
        var q = NotesOutboxQueue()
        q.enqueue(noteID: "n_1", base: [a], blocks: [a, b])
        q.enqueue(noteID: "n_2", base: [], blocks: [c])
        XCTAssertEqual(q.entries.map(\.noteID), ["n_1", "n_2"], "in the order first saved")
        q.sent("n_2", blocks: [c])
        XCTAssertNil(q.pending("n_2"))
        // n_1 changed again while its send was on the wire: what was sent is the server's now
        q.enqueue(noteID: "n_1", base: nil, blocks: [a, b, c])
        q.sent("n_1", blocks: [a, b])
        XCTAssertEqual(q.pending("n_1"), NotesPendingEdit(noteID: "n_1", base: [a, b], blocks: [a, b, c], folder: nil, savedAt: q.pending("n_1")!.savedAt))
        q.drop("n_1")
        XCTAssertTrue(q.isEmpty)
    }

    func testOutboxNewNotes() throws {
        var q = NotesOutboxQueue()
        let id = q.enqueueNew(blocks: [a], folder: "f_1")
        XCTAssertTrue(id.hasPrefix(NotesOutboxQueue.localPrefix))
        XCTAssertTrue(try XCTUnwrap(q.pending(id)).isNew)
        // typed on before it reached the server, then sent: it takes the server's id
        q.enqueue(noteID: id, base: nil, blocks: [a, b])
        q.sent(id, blocks: [a], serverID: "n_9")
        let e = try XCTUnwrap(q.pending("n_9"))
        XCTAssertEqual(e.base, [a])
        XCTAssertFalse(e.isNew)
        XCTAssertNil(e.folder)
        // the payload the server merges
        let body = try JSONEncoder().encode(NotesMergeRequest(base: e.base, blocks: e.blocks))
        let back = try JSONDecoder().decode(NotesMergeRequest.self, from: body)
        XCTAssertEqual(back.base, [a])
        XCTAssertEqual(back.blocks, [a, b])
    }

    func testOutboxSurvivesARestart() async throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("notes-outbox-\(UUID().uuidString).json")
        defer { try? FileManager.default.removeItem(at: file) }
        let o = NotesOutbox(file: file)
        await o.enqueue(noteID: "n_1", base: [a], blocks: [a, b])
        let again = NotesOutbox(file: file)
        let e = await again.pending("n_1")
        XCTAssertEqual(e?.blocks, [a, b])
    }

    func testWhichFailuresDropAnEdit() {
        XCTAssertTrue(NotesRules.isPermanent(NotesLockedError(message: "locked")))
        XCTAssertTrue(NotesRules.isPermanent(APIError.server(status: 404, message: "gone")))
        XCTAssertTrue(NotesRules.isPermanent(APIError.server(status: 403, message: "viewer")))
        XCTAssertFalse(NotesRules.isPermanent(APIError.server(status: 503, message: "down")))
        XCTAssertFalse(NotesRules.isPermanent(APIError.transport("offline")))
        XCTAssertFalse(NotesRules.isPermanent(APIError.unauthorized("")), "a new session sends it later")
    }

    func testTags() {
        XCTAssertEqual(NotesRules.tags(in: "Buy #Milk and #eggs, #milk again; a#b no, (#café) #2024 #-"), ["milk", "eggs", "café"])
    }

    func testTypingKeepsTheMarks() {
        let runs = [NotesRun("Preheat to "), NotesRun("180°C", bold: true), NotesRun(".")]
        // typed inside the bold part: bold
        XCTAssertEqual(NotesEditing.replaceText(runs, with: "Preheat to 1800°C."), [NotesRun("Preheat to "), NotesRun("1800°C", bold: true), NotesRun(".")])
        // typed at the end: the last run's marks
        XCTAssertEqual(NotesEditing.replaceText(runs, with: "Preheat to 180°C. Then"), [NotesRun("Preheat to "), NotesRun("180°C", bold: true), NotesRun(". Then")])
        // the bold part deleted
        XCTAssertEqual(NotesEditing.replaceText(runs, with: "Preheat to ."), [NotesRun("Preheat to .")])
        XCTAssertEqual(NotesEditing.replaceText([], with: "new"), [NotesRun("new")])
        XCTAssertEqual(NotesEditing.replaceText(runs, with: ""), [])
    }

    func testToggleAMarkOnTheBlock() {
        let runs = [NotesRun("a "), NotesRun("b", bold: true)]
        let bold = NotesEditing.toggle(.bold, in: runs)
        XCTAssertEqual(bold, [NotesRun("a b", bold: true)])
        XCTAssertEqual(NotesEditing.toggle(.bold, in: bold), [NotesRun("a b")])
        XCTAssertEqual(NotesEditing.color("#F2711C", in: runs).map(\.color), ["#F2711C", "#F2711C"])
    }

    func testReturnSplitsABlock() {
        let item = NotesBlock(.check, runs: [NotesRun("Milk", bold: true)], indent: 0, checked: true)
        let split = NotesEditing.splitAtReturn(item, text: "Milk\nEggs")
        XCTAssertEqual(split.count, 2)
        XCTAssertEqual(split[0].runs, [NotesRun("Milk", bold: true)])
        XCTAssertEqual(split[1].kind, .check)
        XCTAssertEqual(split[1].checked, false, "a new checklist item starts unticked")
        XCTAssertEqual(split[1].runs, [NotesRun("Eggs", bold: true)])
        let heading = NotesBlock(.heading, runs: [NotesRun("Title")], level: 1)
        XCTAssertEqual(NotesEditing.splitAtReturn(heading, text: "Title\n").map(\.kind), [.heading, .paragraph])
        // Return on an empty list item ends the list
        let empty = NotesBlock(.bullet, runs: [], indent: 0)
        XCTAssertEqual(NotesEditing.splitAtReturn(empty, text: "\n").map(\.kind), [.paragraph])
        XCTAssertEqual(NotesRules.blocks(fromText: "a\nb\n\n").count, 2)
    }
}

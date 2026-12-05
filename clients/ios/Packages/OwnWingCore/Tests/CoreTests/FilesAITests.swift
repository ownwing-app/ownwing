import XCTest
@testable import FilesCore

/// Files phase 4's fixtures (packages/contracts/files/README.md § Phase 4; made with the server's
/// deterministic stand-in for the models) decode, and the phone's rules about them hold.
final class FilesAITests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("files", name))
    }

    func testStatus() throws {
        let s = try fixture("ai-status.json", as: FilesAIStatus.self)
        XCTAssertTrue(s.on)
        XCTAssertTrue(s.ml)
        XCTAssertTrue(s.gpu)
        XCTAssertEqual(s.total, s.indexed)
        XCTAssertTrue(s.done)
        XCTAssertEqual(s.progress, 1)
        XCTAssertEqual(s.sensitive, 1)
        XCTAssertTrue(s.types.contains { $0.type == .invoice && $0.count == 1 })
    }

    func testSearchByMeaning() throws {
        let s = try fixture("search-meaning.json", as: FilesItems.self)
        let hit = try XCTUnwrap(s.items.first)
        XCTAssertEqual(hit.match, "meaning")
        XCTAssertTrue(hit.byMeaning)
        XCTAssertEqual(FilesDocType(code: hit.doctype), .contract)
        XCTAssertNotNil(hit.snippet)
        XCTAssertTrue(hit.sensitive.isEmpty)
        // a node from an older list has none of it
        let plain = try fixture("children.json", as: FilesListing.self)
        XCTAssertTrue(plain.items.allSatisfy { $0.match == nil && $0.doctype == nil && $0.sensitive.isEmpty && !$0.copy })
    }

    func testNodeAI() throws {
        let n = try fixture("ai-node.json", as: FilesNodeAI.self)
        XCTAssertTrue(n.indexed)
        XCTAssertTrue(n.ocr)
        XCTAssertEqual(n.sensitive, ["iban"])
        XCTAssertNil(n.summary)
        XCTAssertFalse(FilesSensitive.label("iban").isEmpty)
    }

    func testSimilarDuplicatesAndTips() throws {
        let s = try fixture("similar.json", as: FilesItems.self)
        XCTAssertEqual(s.items.first?.copy, true)
        XCTAssertEqual(s.items.first?.similarity, 1)
        let d = try fixture("duplicates.json", as: FilesDuplicates.self)
        XCTAssertEqual(d.groups.count, 1)
        XCTAssertTrue(d.groups[0].copies)
        XCTAssertEqual(d.groups[0].items.count, 2)
        XCTAssertEqual(d.wasted, d.groups[0].wasted)
        let t = try fixture("tips.json", as: FilesTips.self)
        XCTAssertEqual(t.duplicates.groups, 1)
        XCTAssertEqual(t.duplicates.wasted, d.wasted)
        XCTAssertTrue(t.largest.isEmpty)
        XCTAssertEqual(t.trash.items, 0)
    }

    func testSuggestions() throws {
        struct L: Decodable { let items: [FilesSuggestion] }
        let s = try fixture("suggestions.json", as: L.self).items
        let f = try XCTUnwrap(s.first)
        XCTAssertEqual(f.why, "type")
        XCTAssertNil(f.folder.id)
        XCTAssertTrue(f.folder.new)
        XCTAssertEqual(f.folder.name, "Invoices")
        XCTAssertEqual(FilesDocType(code: f.item.doctype), .invoice)
        XCTAssertFalse(f.reason.isEmpty)
    }

    func testAsk() throws {
        struct A: Decodable { let answer: String; let sources: [FilesAskSource] }
        let a = try fixture("ask.json", as: A.self)
        XCTAssertEqual(a.sources.map(\.n), [1])
        XCTAssertEqual(a.sources.first?.kind, .text)
        XCTAssertEqual(FilesAIRules.cited(a.answer), [1])
        XCTAssertEqual(FilesAIRules.cited("It ends in June [2], see [1] and [2]."), [2, 1])
        XCTAssertEqual(FilesAIRules.cited("no marks [x]"), [])
        let gpu = try Fixtures.data("files", "ask-needs-gpu.json")
        XCTAssertNotNil(FilesAIRules.needsGPU(gpu))
        XCTAssertNil(FilesAIRules.needsGPU(Data(#"{"error":"nope"}"#.utf8)))
    }

    func testDocTypes() {
        XCTAssertEqual(FilesDocType(code: "letter"), .letter)
        XCTAssertEqual(FilesDocType(code: "something-new"), .other)
        XCTAssertEqual(FilesDocType(code: nil), .other)
        XCTAssertFalse(FilesDocType.chips.contains(.other))
        XCTAssertEqual(FilesDocType.chips.count, 11)
    }
}

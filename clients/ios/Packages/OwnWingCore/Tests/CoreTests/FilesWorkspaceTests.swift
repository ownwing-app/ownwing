import XCTest
@testable import FilesCore

/// Files phase 3's fixtures (versions, comments, tags, a search hit inside a document, the Office
/// previews, the Vault) decode, and the rules the phone shares with the server hold.
final class FilesWorkspaceTests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("files", name))
    }

    func testVersions() throws {
        let v = try fixture("versions.json", as: FilesVersions.self)
        XCTAssertEqual(v.keepDays, 30)
        XCTAssertEqual(v.max, 100)
        XCTAssertEqual(v.items.count, 2)
        XCTAssertGreaterThanOrEqual(v.items[0].created, v.items[1].created, "newest first")
        XCTAssertTrue(v.items.contains { $0.keep }, "one kept forever")
        XCTAssertTrue(v.items.allSatisfy { $0.size > 0 })
        XCTAssertEqual(v.items.compactMap(\.via), ["Claude Code"], "a coding agent's replacement says so (shown under the version)")
    }

    func testEarlierDays() throws {
        let s = try fixture("snapshots.json", as: FilesSnapshots.self)
        XCTAssertTrue(s.enabled)
        XCTAssertEqual(s.days.map(\.day), ["2026-12-01", "2026-11-30"], "newest first")
        XCTAssertEqual(s.days[0].snapshot, "daily-2026-12-01_0300")
        XCTAssertEqual(s.days[0].items, 3)
        let d = try XCTUnwrap(s.days[0].date)
        XCTAssertEqual(Calendar.current.component(.day, from: d), 1)
        let off = try fixture("snapshots-off.json", as: FilesSnapshots.self)
        XCTAssertFalse(off.enabled)
        XCTAssertTrue(off.days.isEmpty, "off: nothing to show")
        let day = try fixture("snapshot-day.json", as: FilesSnapshotDayItems.self)
        XCTAssertEqual(day.items.map(\.state), [.missing, .same, .changed])
        XCTAssertEqual(day.differing.map(\.name), ["Old", "Return 2025.pdf"], "what a restore would bring back")
        let r = try fixture("snapshot-restore.json", as: FilesSnapshotRestored.self)
        XCTAssertEqual(r, FilesSnapshotRestored(day: "2026-12-01", restored: 2, replaced: 1, skipped: 0))
        XCTAssertEqual(r.count, 3)
        let odd = Data(#"{"name":"x","folder":false,"size":1,"mtime":1,"state":"later-state"}"#.utf8)
        XCTAssertEqual(try JSONDecoder().decode(FilesSnapshotItem.self, from: odd).state, .same, "an unknown state brings nothing back")
    }

    func testCommentsAndTags() throws {
        let c = try fixture("comments.json", as: [String: [FilesComment]].self)["items"] ?? []
        XCTAssertEqual(c.count, 1)
        XCTAssertTrue(c[0].mine)
        XCTAssertFalse(c[0].author.name.isEmpty)
        XCTAssertFalse(c[0].body.isEmpty)
        let t = try fixture("tags.json", as: [String: [FilesTagCount]].self)["items"] ?? []
        XCTAssertEqual(t.map(\.tag), ["2026", "Garden"])
        XCTAssertEqual(t.last?.count, 2)
        XCTAssertEqual(FilesWorkspaceRules.adding(" garden ", to: ["Garden"]), ["Garden"], "one per case")
        XCTAssertEqual(FilesWorkspaceRules.adding("Taxes", to: ["Garden"]), ["Garden", "Taxes"])
        XCTAssertNil(FilesWorkspaceRules.cleanTag(String(repeating: "x", count: 41)))
    }

    func testASearchHitInsideADocument() throws {
        let s = try fixture("search-content.json", as: FilesItems.self)
        let hit = try XCTUnwrap(s.items.first)
        XCTAssertEqual(hit.tags, ["Garden"])
        let snippet = try XCTUnwrap(hit.snippet)
        let parts = FilesSnippet.parts(snippet)
        XCTAssertEqual(parts.filter(\.hit).map(\.text), ["basil"])
        XCTAssertFalse(FilesSnippet.plain(snippet).contains("\u{2}"))
        XCTAssertEqual(FilesSnippet.parts("a \u{2}b\u{3} c"), [.init(text: "a ", hit: false), .init(text: "b", hit: true), .init(text: " c", hit: false)])
    }

    func testOfficePreviews() throws {
        let d = try fixture("preview-docx.json", as: FilesPreviewAnswer.self)
        XCTAssertEqual(d.preview.kind, "doc")
        XCTAssertEqual(d.preview.format, "docx")
        XCTAssertTrue(FilesWorkspaceRules.hasOfficePreview(d.node))
        guard case .heading(1, let title) = d.preview.blocks.first else { return XCTFail("a title first: \(d.preview.blocks)") }
        XCTAssertEqual(title.first?.text, "Garden plan")
        XCTAssertTrue(d.preview.blocks.contains { if case .paragraph(let r) = $0 { r.contains { $0.bold && $0.text == "tomatoes" } } else { false } })
        XCTAssertTrue(d.preview.blocks.contains { if case .item(true, 0, _) = $0 { true } else { false } }, "a numbered item")
        XCTAssertTrue(d.preview.blocks.contains { if case .table(let rows) = $0 { rows.first == ["Bed", "Crop"] } else { false } })

        let x = try fixture("preview-xlsx.json", as: FilesPreviewAnswer.self)
        XCTAssertEqual(x.preview.sheets.first?.name, "Budget")
        XCTAssertEqual(x.preview.sheets.first?.rows[1], ["Compost", "12.5", ""])
        XCTAssertEqual(x.preview.sheets.first?.totalRows, 3)

        let p = try fixture("preview-pptx.json", as: FilesPreviewAnswer.self)
        XCTAssertEqual(p.preview.slides.map(\.title), ["Harvest", "What grew"])
        let pic = try XCTUnwrap(p.preview.slides[1].images.first?.url)
        XCTAssertTrue(pic.hasPrefix("/api/nodes/\(p.node.id)/preview/media?name="))
        // a block a newer server adds is skipped, not a failure
        let newer = try JSONDecoder().decode([FilesBlock].self, from: Data(#"[{"type":"chart","x":1},{"type":"paragraph","runs":[{"text":"ok"}]}]"#.utf8))
        XCTAssertEqual(newer, [.unknown, .paragraph(runs: try JSONDecoder().decode([FilesRun].self, from: Data(#"[{"text":"ok"}]"#.utf8)))])
    }

    func testTheVault() throws {
        let v = try fixture("vault.json", as: FilesVault.self)
        let node = try XCTUnwrap(v.node)
        XCTAssertTrue(node.vault)
        XCTAssertTrue(node.folder)
        XCTAssertFalse(v.open)
        XCTAssertNil(v.untilDate)
        XCTAssertEqual(v.openMinutes, 10)
    }

    func testWhatIsEditedInPlace() throws {
        let s = try fixture("search-content.json", as: FilesItems.self)
        let doc = try XCTUnwrap(s.items.first)
        XCTAssertFalse(FilesWorkspaceRules.editable(doc), "a .docx is previewed, not edited")
        let md = try JSONDecoder().decode(FilesNode.self, from: Data(#"{"id":5,"parent":1,"name":"Notes.md","folder":false,"size":20,"kind":"text","ver":"a"}"#.utf8))
        XCTAssertTrue(FilesWorkspaceRules.editable(md))
        XCTAssertFalse(FilesWorkspaceRules.hasOfficePreview(md))
    }
}

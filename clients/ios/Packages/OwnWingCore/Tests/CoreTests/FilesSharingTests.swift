import XCTest
@testable import FilesCore

/// Sharing's packages/contracts/files fixtures (real answers of a dev server with made-up sharing) decode into
/// their Swift models, and the share sheet's rules hold.
final class FilesSharingTests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("files", name))
    }

    func testEverySharingFixtureDecodes() throws {
        let all: [(String, any Decodable.Type)] = [
            ("sharing.json", FilesSharing.self), ("grant.json", FilesGrantAnswer.self), ("people.json", FilesPeople.self),
            ("shared.json", FilesShared.self), ("shared-children.json", FilesSharedListing.self), ("family-children.json", FilesSharedListing.self),
            ("links.json", FilesLinks.self), ("link-new.json", FilesLinkAnswer.self), ("activity.json", FilesActivityList.self),
            ("public-request.json", FilesPublicLink.self),
        ]
        for (name, type) in all {
            XCTAssertNoThrow(try JSONDecoder().decode(type, from: Fixtures.data("files", name)), name)
        }
    }

    func testGrantsAreTheSuitesShape() throws {
        let g = try fixture("grant.json", as: FilesGrantAnswer.self).grant
        XCTAssertEqual(g.grantee.kind, "person")
        XCTAssertFalse(g.grantee.sub.isEmpty)
        XCTAssertEqual(g.role, .editor)
        let s = try fixture("sharing.json", as: FilesSharing.self)
        XCTAssertTrue(s.canShare && s.canLink)
        XCTAssertTrue(s.grants.contains { $0.grantee.isFamily && $0.grantee.sub == FilesGrantee.family.sub && $0.role == .viewer })
        XCTAssertEqual(s.links.count, 1)
        let people = try fixture("people.json", as: FilesPeople.self)
        XCTAssertTrue(people.family)
        // everyone is already granted: nothing left to pick
        XCTAssertTrue(FilesRules.shareChoices(people: people, grants: s.grants).isEmpty)
        XCTAssertEqual(FilesRules.shareChoices(people: people, grants: []).first, .family)
    }

    func testSharedWithMeAndAFolderInIt() throws {
        let shared = try fixture("shared.json", as: FilesShared.self)
        XCTAssertTrue(shared.family)
        // shared with her and with the family: shown once, as the editor's grant
        XCTAssertEqual(shared.items.count, 1)
        let it = try XCTUnwrap(shared.items.first)
        XCTAssertEqual(it.role, .editor)
        XCTAssertFalse(it.viaFamily)
        XCTAssertNil(it.node.parent, "the shared item is the top of what she sees")
        let l = try fixture("shared-children.json", as: FilesSharedListing.self)
        XCTAssertEqual(l.role, .editor)
        XCTAssertEqual(l.path.first?.name, it.node.name)
        XCTAssertTrue(l.items.contains { $0.name == "Packing list.txt" })
        XCTAssertFalse(l.items.contains { $0.readonly }, "an editor's items can change")
        let fam = try fixture("family-children.json", as: FilesSharedListing.self)
        XCTAssertEqual(fam.path.first?.name, "Family")
        XCTAssertTrue(fam.items.contains { $0.name == "Recipes" && $0.folder })
    }

    func testLinksAndTheirSummary() throws {
        let made = try fixture("link-new.json", as: FilesLinkAnswer.self).link
        XCTAssertTrue(made.url?.contains("/s/") ?? false, "the address comes once, when it is made")
        XCTAssertTrue(made.password)
        XCTAssertFalse(made.downloads)
        let s = FilesRules.linkSummary(made, now: Date(timeIntervalSince1970: 0), format: { _ in "D" })
        XCTAssertEqual(s, "Expires D · Password · Downloads off")
        let links = try fixture("links.json", as: FilesLinks.self).links
        let request = try XCTUnwrap(links.first { $0.isRequest })
        XCTAssertNil(request.url, "the list never carries an address")
        XCTAssertEqual(request.uploads, 1)
        XCTAssertEqual(FilesRules.linkSummary(request), "No expiry")
        let pub = try fixture("public-request.json", as: FilesPublicLink.self)
        XCTAssertEqual(pub.link.kind, "request")
        XCTAssertFalse(pub.locked)
    }

    func testActivityInWords() throws {
        let items = try fixture("activity.json", as: FilesActivityList.self).items
        let up = try XCTUnwrap(items.first { $0.what == "upload" })
        XCTAssertEqual(up.sentence, "\(up.who.name) added \(up.item)")
        XCTAssertTrue(items.contains { $0.what == "share" && $0.sentence.contains("shared") })
        XCTAssertEqual(items.map(\.at), items.map(\.at).sorted(by: >), "the newest first")
    }
}

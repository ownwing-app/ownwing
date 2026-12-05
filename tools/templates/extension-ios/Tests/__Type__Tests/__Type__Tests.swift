import XCTest
@testable import __Type__Core

/// The Swift models read what the server answers: the fixtures in `contract/` (shared with the
/// server's own tests, which check a real answer has exactly their keys).
final class __Type__Tests: XCTestCase {
    static func fixture(_ name: String) throws -> Data {
        // …/extensions/__id__/ios/Tests/__Type__Tests/__Type__Tests.swift → extensions/__id__/contract
        var u = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { u.deleteLastPathComponent() }
        return try Data(contentsOf: u.appendingPathComponent("contract").appendingPathComponent(name))
    }

    func testListsDecode() throws {
        let lists = try JSONDecoder().decode(Lists.self, from: Self.fixture("__id__.json"))
        XCTAssertEqual(lists.viewer.username, "sam")
        XCTAssertFalse(lists.viewer.canEdit)
        XCTAssertEqual(lists.shared.count, 2)
        XCTAssertEqual(lists.mine.first?.title, "Recipes")
        XCTAssertEqual(lists.mine.first?.host, "example.com")
        XCTAssertNotNil(lists.shared.first?.date)
    }

    func testSignInAnswerDecodes() throws {
        struct Answer: Decodable { let ok: Bool; let session: String; let expiresIn: Int }
        let a = try JSONDecoder().decode(Answer.self, from: Self.fixture("auth-phone.json"))
        XCTAssertTrue(a.ok)
        XCTAssertFalse(a.session.isEmpty)
        XCTAssertLessThanOrEqual(a.expiresIn, 86400)
    }

    func testListKinds() {
        XCTAssertEqual(ListKind.allCases.map(\.rawValue), ["shared", "mine"])
    }
}

import XCTest
@testable import OwnWingCore

/// Settings' search matches as the web and Android do (packages/contracts/auth/settings-search.json).
final class SettingsSearchTests: XCTestCase {
    func testTheSharedCases() throws {
        struct Case: Decodable { let query: String; let text: String; let match: Bool }
        struct File: Decodable { let cases: [Case] }
        let file = try JSONDecoder().decode(File.self, from: Fixtures.data("auth", "settings-search.json"))
        XCTAssertFalse(file.cases.isEmpty)
        for c in file.cases {
            XCTAssertEqual(SettingsSearchRules.matches(c.query, c.text), c.match, "\(c.query) in \(c.text)")
        }
    }
}

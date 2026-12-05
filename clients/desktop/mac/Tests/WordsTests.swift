import XCTest

final class WordsTests: XCTestCase {
    private let have: Set<String> = ["de", "fr", "pt_BR", "pt_PT", "zh_TW", "et_EE", "en"]

    func testCatalogCode() {
        XCTAssertEqual(catalogCode(for: "pt-BR", available: have), "pt_BR")
        XCTAssertEqual(catalogCode(for: "de-AT", available: have), "de")
        XCTAssertEqual(catalogCode(for: "zh-Hant-TW", available: have), "zh_TW")
        XCTAssertEqual(catalogCode(for: "et", available: have), "et_EE")
        XCTAssertEqual(catalogCode(for: "fr_CA", available: have), "fr")
        XCTAssertNil(catalogCode(for: "xx-YY", available: have))
        XCTAssertNil(catalogCode(for: "", available: have))
    }
}

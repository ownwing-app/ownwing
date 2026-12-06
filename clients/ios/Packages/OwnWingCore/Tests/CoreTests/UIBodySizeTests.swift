import XCTest
@testable import UICore

/// `env.width` and `env.height` are the body's own space (README § 5.6): a tab page's, without its bars, when the body is tabs.
final class UIBodySizeTests: XCTestCase {
    func testATabPageWinsOverTheScreen() {
        let screen = UIBodySize(width: 402, height: 762), page = UIBodySize(width: 402, height: 620)
        XCTAssertEqual(UIBodySize.reported(screen: screen, tabPage: page), page)
        XCTAssertEqual(UIBodySize.reported(screen: screen, tabPage: nil), screen)
    }
}

import XCTest
@testable import UICore

/// Path data and arcs (README § 4.12.4): arcs become cubic Béziers by SVG 2's B.2.4, at most 90° each.
final class UIPathTests: XCTestCase {
    typealias P = UIPathData.Point

    func testQuarterCircleIsOneCubic() {
        let segs = UIPathData.parse("M 10 0 A 10 10 0 0 1 0 10")
        XCTAssertEqual(segs.count, 2)
        guard case .cubic(let end, let c1, let c2) = segs[1] else { return XCTFail("a cubic") }
        XCTAssertEqual(end, P(0, 10))
        // the magic number: 4/3 tan(π/8) = 0.5522847498
        XCTAssertEqual(c1.x, 10, accuracy: 1e-9)
        XCTAssertEqual(c1.y, 10 * 0.5522847498307936, accuracy: 1e-6)
        XCTAssertEqual(c2.x, 10 * 0.5522847498307936, accuracy: 1e-6)
        XCTAssertEqual(c2.y, 10, accuracy: 1e-9)
    }

    func testHalfCircleIsTwoCubicsAndStaysOnTheCircle() {
        let segs = UIPathData.parse("M 0 0 a 5 5 0 0 1 10 0")
        XCTAssertEqual(segs.count, 3)
        guard case .cubic(let mid, _, _) = segs[1] else { return XCTFail("a cubic") }
        XCTAssertEqual(mid.x, 5, accuracy: 1e-9)
        XCTAssertEqual(abs(mid.y), 5, accuracy: 1e-9)
        XCTAssertLessThan(mid.y, 0)  // sweep 1 goes clockwise on screen: through the top
    }

    func testLargeArcAndSweepPickTheOtherSide() {
        let near = UIPathData.parse("M 0 0 A 10 10 0 0 1 10 10")
        let far = UIPathData.parse("M 0 0 A 10 10 0 1 1 10 10")
        XCTAssertEqual(near.count, 2)
        XCTAssertEqual(far.count, 4)  // 270° is three curves
    }

    func testRadiiTooSmallAreScaledAndZeroRadiusIsALine() {
        let scaled = UIPathData.parse("M 0 0 A 1 1 0 0 1 10 0")
        XCTAssertEqual(scaled.count, 3)  // scaled to a half circle: two curves
        XCTAssertEqual(UIPathData.parse("M 0 0 A 0 5 0 0 1 10 0")[1], .line(P(10, 0)))
        XCTAssertEqual(UIPathData.parse("M 3 3 A 5 5 0 0 1 3 3").count, 1)  // identical end points: nothing
    }

    func testFlagsMayRunTogetherAndRelativeCommandsAreAbsolute() {
        let segs = UIPathData.parse("m1 1 l 2 0 v 3 h-2 z")
        XCTAssertEqual(segs, [.move(P(1, 1)), .line(P(3, 1)), .line(P(3, 4)), .line(P(1, 4)), .close])
        let tight = UIPathData.parse("M0 0a5 5 0 1010 0")
        XCTAssertEqual(tight.count, 3)
    }

    func testRotatedEllipseEndsWhereItWasTold() {
        let segs = UIPathData.parse("M 0 0 A 20 10 30 0 1 15 15")
        guard case .cubic(let end, _, _)? = segs.last else { return XCTFail("a cubic") }
        XCTAssertEqual(end, P(15, 15))
    }
}

final class UIBadgeTests: XCTestCase {
    func testBadges() {
        XCTAssertEqual(UIBadge.parse(.number(3)), .text("3"))
        XCTAssertEqual(UIBadge.parse(.number(99)), .text("99"))
        XCTAssertEqual(UIBadge.parse(.number(100)), .text("99+"))
        XCTAssertNil(UIBadge.parse(.number(0)))
        XCTAssertNil(UIBadge.parse(.number(-2)))
        XCTAssertEqual(UIBadge.parse(.bool(true)), .dot)
        XCTAssertNil(UIBadge.parse(.bool(false)))
        XCTAssertNil(UIBadge.parse(.null))
        XCTAssertEqual(UIBadge.parse(.string("new")), .text("new"))
        XCTAssertNil(UIBadge.parse(.string("long")))
        XCTAssertNil(UIBadge.parse(.string("")))
    }
}

final class UITokensTests: XCTestCase {
    func testTypingMakesTokensTrimmedUniqueAndLimited() {
        XCTAssertEqual(UITokens.adding("  a@b.example ", to: [], maxItems: 3), ["a@b.example"])
        XCTAssertEqual(UITokens.adding("a@b.example", to: ["a@b.example"], maxItems: 3), ["a@b.example"])
        XCTAssertEqual(UITokens.adding("   ", to: ["x"], maxItems: 3), ["x"])
        XCTAssertEqual(UITokens.adding("d", to: ["a", "b", "c"], maxItems: 3), ["a", "b", "c"])
        XCTAssertEqual(UITokens.addingAll("a@x.example, b@x.example c@x.example", to: [], kind: "email", maxItems: 100), ["a@x.example", "b@x.example", "c@x.example"])
        XCTAssertEqual(UITokens.addingAll("red apple, green", to: [], kind: "text", maxItems: 100), ["red apple", "green"])
        XCTAssertEqual(UITokens.maxItems(nil), 100)
        XCTAssertEqual(UITokens.maxItems(.number(500)), 100)
        XCTAssertEqual(UITokens.maxItems(.number(0)), 1)
    }

    func testKindsValidate() {
        XCTAssertTrue(UITokens.isValid("ada@example.com", kind: "email"))
        XCTAssertFalse(UITokens.isValid("ada@", kind: "email"))
        XCTAssertFalse(UITokens.isValid("ada example.com", kind: "email"))
        XCTAssertTrue(UITokens.isValid("https://example.com/x", kind: "url"))
        XCTAssertTrue(UITokens.isValid("http://example.com", kind: "url"))
        XCTAssertFalse(UITokens.isValid("ftp://example.com", kind: "url"))
        XCTAssertFalse(UITokens.isValid("https://", kind: "url"))
        XCTAssertTrue(UITokens.isValid("anything", kind: "text"))
    }

    func testSuggestionsMatchLabelsWithoutCaseOrAccents() {
        let options = [(value: "ada@example.com", label: "Ada Lovelace"), (value: "e@example.com", label: "Élodie Martin"), (value: "acc@example.com", label: "Accounts")]
        XCTAssertEqual(UITokens.matches("a", in: options, excluding: [], limit: 8).map(\.value), ["ada@example.com", "e@example.com", "acc@example.com"])
        XCTAssertEqual(UITokens.matches("elodie", in: options, excluding: [], limit: 8).map(\.value), ["e@example.com"])
        XCTAssertEqual(UITokens.matches("AD", in: options, excluding: ["ada@example.com"], limit: 8).map(\.value), [])
        XCTAssertEqual(UITokens.matches("", in: options, excluding: [], limit: 8).count, 0)
    }
}

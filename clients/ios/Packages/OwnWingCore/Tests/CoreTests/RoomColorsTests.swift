import XCTest
@testable import OwnWingCore

/// The rooms' colours are the design's (`node docs/brand/system/tokens.mjs` prints them), and read everywhere they are used.
final class RoomColorsTests: XCTestCase {
    typealias P = RoomColors.Pair

    /// One app as tokens.mjs prints it: its colour, paint, text, soft.
    static let printed: [(String, UInt32, P, P, P)] = [
        ("photos", 0xFF7FA8, P(0xFF7FA8, 0xA15376), P(0x975279, 0xFF8CB1), P(0xFFE8EF, 0x4D3257)),
        ("files", 0x36A9FF, P(0x36A9FF, 0x266FAF), P(0x286CAD, 0x4AB2FF), P(0xDBF0FF, 0x1D3C6C)),
        ("notes", 0x9A7BFF, P(0x9A7BFF, 0x6F5ABE), P(0x6B58BB, 0xAD94FF), P(0xEDE7FF, 0x35316C)),
        ("calendar", 0xFF6152, P(0xFF6152, 0xB64845), P(0xA8464A, 0xFF7769), P(0xFFE3E0, 0x4D2B42)),
        ("reminders", 0x2DBE8D, P(0x2DBE8D, 0x207A65), P(0x22746A, 0x42C598), P(0xD9F3EA, 0x1B4150)),
        ("contacts", 0x17B8C4, P(0x17B8C4, 0x127788), P(0x167189, 0x2EBFCA), P(0xD5F2F4, 0x15405D)),
        ("pomodoro", 0xEE5596, P(0xEE5596, 0xAA3F74), P(0xA54178, 0xF275AA), P(0xFCE0EC, 0x492852)),
    ]

    func testTheDesignsApps() {
        for (name, piece, paint, text, soft) in Self.printed {
            let c = RoomColors(piece)
            XCTAssertEqual(c.piece, piece, name)
            XCTAssertEqual(c.paint, paint, name)
            XCTAssertEqual(c.on, P(0x14183D, 0xFFFFFF), name)
            XCTAssertEqual(c.text, text, name)
            XCTAssertEqual(c.soft, soft, name)
        }
    }

    func testATooDarkColourIsLightenedFirst() {
        let green = RoomColors(0x2A8240)
        XCTAssertEqual(green.piece, 0x48945B)
        XCTAssertEqual(green.paint, P(0x48945B, 0x356C4B))
        XCTAssertEqual(green.text, P(0x3A7253, 0x71AC80))
        XCTAssertEqual(green.soft, P(0xDEECE1, 0x213744))
        XCTAssertEqual(RoomColors(0x5B5BD6).piece, 0x7979DD)
    }

    func testAnyColourReads() {
        for given: UInt32 in [0x000000, 0xFFFFFF, 0x7F7F7F, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFFD60A, 0x0A0A0A] {
            let c = RoomColors(given), name = String(given, radix: 16)
            XCTAssertGreaterThanOrEqual(RoomColors.contrast(c.on.light, c.paint.light), 4.5, name)
            XCTAssertGreaterThanOrEqual(RoomColors.contrast(c.on.dark, c.paint.dark), 4.5, name)
            for g: UInt32 in [0xFFFFFF, 0xF5F7FF, 0xEAEFFD, c.soft.light] { XCTAssertGreaterThanOrEqual(RoomColors.contrast(c.text.light, g), 4.5, name) }
            for g: UInt32 in [0x151A3D, 0x0A0D26, 0x20264F, c.soft.dark] { XCTAssertGreaterThanOrEqual(RoomColors.contrast(c.text.dark, g), 4.5, name) }
        }
        let own = RoomColors.ownwing
        XCTAssertGreaterThanOrEqual(RoomColors.contrast(own.on.light, own.paint.light), 4.5)
        XCTAssertGreaterThanOrEqual(RoomColors.contrast(own.on.dark, own.paint.dark), 4.5)
    }
}

import XCTest
@testable import OwnWingCore

/// Every accent used as text reads at 4.5:1 on the dim surfaces of both modes (the web's `--accent-text`).
final class AccentTextTests: XCTestCase {
    /// The fixed accents: OwnWing's, the core modules', and the manifest colours extensions ship.
    static let accents: [UInt32] = [
        0x1068F0, 0x3D8BFF, 0x5B6CFF, 0xF4CE23, 0xBF4E0A, 0xC8282E, 0x008474, 0x5B6983, 0x63728C, 0x8E8E94,
        0xFF8A3D, 0xE5484D, 0x30A46C, 0xFFFF00, 0x000000, 0xFFFFFF, 0x7F7F7F, 0xFF00FF, 0x00FFFF, 0x0A0A0A,
    ]

    func testEveryTextVariantReads() {
        for a in Self.accents {
            let light = AccentText.hex(a, dark: false), dark = AccentText.hex(a, dark: true)
            XCTAssertGreaterThanOrEqual(AccentText.contrast(light, 0xF2F2F7), 4.5, String(a, radix: 16))
            XCTAssertGreaterThanOrEqual(AccentText.contrast(light, 0xFFFFFF), 4.5, String(a, radix: 16))
            for surface: UInt32 in [0x000000, 0x1C1C1E, 0x2C2C2E] {
                XCTAssertGreaterThanOrEqual(AccentText.contrast(dark, surface), 4.5, "\(String(a, radix: 16)) on \(String(surface, radix: 16))")
            }
        }
    }

    func testAnAccentThatAlreadyReadsIsKept() {
        XCTAssertEqual(AccentText.hex(0xF4CE23, dark: true), 0xF4CE23)
        XCTAssertEqual(AccentText.hex(0x0B5AD6, dark: false), 0x0B5AD6)
    }

    func testTheHueIsKept() {
        // iris, lightened for dark: still blue-violet (blue channel dominates, red above green)
        let v = AccentText.hex(0x5B6CFF, dark: true)
        XCTAssertGreaterThan(v & 0xff, (v >> 8) & 0xff)
        XCTAssertGreaterThan(v & 0xff, (v >> 16) & 0xff)
        XCTAssertNotEqual(v, 0x5B6CFF)
    }
}

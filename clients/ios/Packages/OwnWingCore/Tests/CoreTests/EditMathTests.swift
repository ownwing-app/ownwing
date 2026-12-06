import XCTest
@testable import PhotosCore

/// The editor's on-device math against reference vectors computed by the server's renderer
/// (`packages/contracts/photos/edit-golden.json`, from `edit::tests::golden_vectors` in apps/photos/server).
final class EditMathTests: XCTestCase {
    struct Golden: Decodable {
        struct AutoImage: Decodable { let name: String; let pixels: [UInt8] }
        struct Case: Decodable {
            let name: String
            let edit: PhotoEdit
            let auto_image: Int?
            let adjusting: Bool
            let levels: [Double]
            let lut: [Int]
            let out: [[[Int]]]
        }
        let size: [Int]
        let positions: [[Int]]
        let colors: [[UInt8]]
        let auto_images: [AutoImage]
        let cases: [Case]
    }

    func golden() throws -> Golden {
        try JSONDecoder().decode(Golden.self, from: Fixtures.data("photos", "edit-golden.json"))
    }

    func testGoldenVectors() throws {
        let g = try golden()
        XCTAssertGreaterThan(g.cases.count, 40)
        for c in g.cases {
            let (e, mono) = EditMath.effective(c.edit)
            XCTAssertEqual(EditMath.adjusting(e, mono: mono), c.adjusting, c.name)
            var lv = EditMath.Levels.none
            if let i = c.auto_image, e.auto {
                lv = EditMath.autoLevels(histogram: EditMath.histogram(g.auto_images[i].pixels, bands: 3))
            }
            XCTAssertEqual(lv.black, c.levels[0], accuracy: 1e-9, "\(c.name) black")
            XCTAssertEqual(lv.white, c.levels[1], accuracy: 1e-9, "\(c.name) white")
            XCTAssertEqual(lv.gamma, c.levels[2], accuracy: 1e-9, "\(c.name) gamma")
            let shade = EditMath.Shade(e, mono: mono, levels: lv, width: Double(g.size[0]), height: Double(g.size[1]))
            XCTAssertEqual(shade.lut.count, 256)
            for (i, (have, want)) in zip(shade.lut, c.lut).enumerated() {
                XCTAssertLessThanOrEqual(abs(Int(have) - want), 1, "\(c.name) lut[\(i)] \(have) vs \(want)")
            }
            for (p, pos) in g.positions.enumerated() {
                for (k, col) in g.colors.enumerated() {
                    let input = (col[0], col[1], col[2])
                    let o = c.adjusting ? shade.pixel(input, x: pos[0], y: pos[1]) : input
                    let want = c.out[p][k]
                    let diff = max(abs(Int(o.0) - want[0]), abs(Int(o.1) - want[1]), abs(Int(o.2) - want[2]))
                    XCTAssertLessThanOrEqual(diff, 1, "\(c.name) at \(pos) colour \(col): \([o.0, o.1, o.2]) vs \(want)")
                }
            }
        }
    }

    func testIdentityLeavesPixelsAlone() {
        let (e, mono) = EditMath.effective(PhotoEdit())
        XCTAssertFalse(EditMath.adjusting(e, mono: mono))
        XCTAssertEqual(EditMath.lut(e, .none), (0..<256).map { UInt8($0) })
        // brilliance alone still adjusts (it folds into shadows, highlights and contrast)
        let (b, m) = EditMath.effective(PhotoEdit(brilliance: 0.5))
        XCTAssertTrue(EditMath.adjusting(b, mono: m))
    }

    func testInscribed() {
        let (w, h) = EditMath.inscribed(4000, 3000, deg: 0)
        XCTAssertEqual(w, 4000, accuracy: 1e-6)
        XCTAssertEqual(h, 3000, accuracy: 1e-6)
        let (w2, h2) = EditMath.inscribed(4000, 3000, deg: 10)
        XCTAssertLessThan(w2, 4000)
        XCTAssertLessThan(h2, 3000)
        // its corners, turned back by the angle, stay inside the original
        let a = 10 * Double.pi / 180
        for (sx, sy) in [(1.0, 1.0), (1, -1), (-1, 1), (-1, -1)] {
            let x = sx * w2 / 2, y = sy * h2 / 2
            XCTAssertLessThanOrEqual(abs(x * cos(a) + y * sin(a)), 2000 + 1e-6)
            XCTAssertLessThanOrEqual(abs(-x * sin(a) + y * cos(a)), 1500 + 1e-6)
        }
    }
}

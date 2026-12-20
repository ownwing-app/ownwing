import XCTest
@testable import UICore

/// Revision 5's `scanner` (README § 4.13): what it reports, held equal to the SDK by `barcodes` in vectors.json, and
/// "once while it stays in view".
final class UIBarcodeTests: XCTestCase {
    func testBarcodeVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let cases = doc["barcodes"]["cases"].list ?? []
        XCTAssertGreaterThanOrEqual(cases.count, 57)
        var failures: [String] = []
        for c in cases {
            let text = c["text"].string ?? "", format = c["format"].string ?? ""
            let formats = c["formats"].list.map { $0.compactMap(\.string) }
            let got = UIBarcode.normalize(text, format: format, formats: formats)
            let want = c["expect"].map.map { UIBarcode.Scanned(code: $0["code"]?.string ?? "", format: $0["format"]?.string ?? "") }
            if got != want {
                failures.append("\(format) \(text.prefix(40).debugDescription) \(formats ?? []): \(got.map { "\($0.code) \($0.format)" } ?? "nil"), wanted \(want.map { "\($0.code) \($0.format)" } ?? "nil")")
            }
        }
        for f in failures.prefix(60) { XCTFail(f) }
        XCTAssertTrue(failures.isEmpty, "\(failures.count) of \(cases.count) barcode vectors failed")
    }

    func testCheckDigitsAndUPCE() {
        XCTAssertEqual(UIBarcode.gtinCheckDigit("400638133393"), 1)
        XCTAssertEqual(UIBarcode.gtinCheckDigit("9638507"), 4)
        XCTAssertEqual(UIBarcode.upceToUpca("04252614"), "042100005264")
        XCTAssertNil(UIBarcode.upceToUpca("24252614"))
        XCTAssertNil(UIBarcode.upceToUpca("0425261"))
        XCTAssertEqual(UIBarcode.wanted(nil), UIBarcode.defaultFormats)
        XCTAssertEqual(UIBarcode.wanted([]), UIBarcode.defaultFormats)
        XCTAssertEqual(UIBarcode.wanted(["qr"]), ["qr"])
        XCTAssertEqual(UIBarcode.Scanned(code: "1", format: "qr").event, .map(["code": .string("1"), "format": .string("qr")]))
    }

    func ean(_ code: String) -> UIBarcode.Scanned { UIBarcode.Scanned(code: code, format: "ean13") }

    func testACodeIsReportedOnceWhileInView() {
        var d = UIBarcode.Dedup()
        XCTAssertEqual(d.frame([ean("A")], now: 0, reporting: true), ean("A"))
        XCTAssertNil(d.frame([ean("A")], now: 100, reporting: true))
        // still in view, frame after frame: never again, however long
        for t in stride(from: 200.0, through: 10_000, by: 200) { XCTAssertNil(d.frame([ean("A")], now: t, reporting: true)) }
    }

    func testTheSameCodeAgainAfterMoreThanASecondAndAHalfOutOfView() {
        var d = UIBarcode.Dedup()
        XCTAssertEqual(d.frame([ean("A")], now: 0, reporting: true), ean("A"))
        XCTAssertNil(d.frame([], now: 700, reporting: true))
        XCTAssertNil(d.frame([ean("A")], now: 1500, reporting: true))   // exactly 1.5 s: the same sighting
        XCTAssertNil(d.frame([ean("A")], now: 2900, reporting: true))   // 1.4 s since it was last seen
        XCTAssertEqual(d.frame([ean("A")], now: 4401, reporting: true), ean("A"))   // more than 1.5 s out of view
        XCTAssertEqual(d.at, 4401)
    }

    func testAnotherCodeIsReportedAtOnce() {
        var d = UIBarcode.Dedup()
        XCTAssertEqual(d.frame([ean("A")], now: 0, reporting: true), ean("A"))
        XCTAssertEqual(d.frame([ean("A"), ean("B")], now: 200, reporting: true), ean("B"))
        XCTAssertEqual(d.frame([ean("A")], now: 400, reporting: true), ean("A"))
        XCTAssertEqual(d.last, "A")
        // two new codes in one frame: the first is reported
        XCTAssertEqual(d.frame([ean("C"), ean("D")], now: 600, reporting: true), ean("C"))
    }

    func testWhileNotReportingTheLastCodeStaysInViewAndOthersAreDropped() {
        var d = UIBarcode.Dedup()
        XCTAssertEqual(d.frame([ean("A")], now: 0, reporting: true), ean("A"))
        // paused (or onScan's actions running) for three seconds with A in front of the camera, B passing by
        XCTAssertNil(d.frame([ean("A")], now: 1000, reporting: false))
        XCTAssertNil(d.frame([ean("A"), ean("B")], now: 2000, reporting: false))
        XCTAssertNil(d.frame([ean("A")], now: 3000, reporting: false))
        XCTAssertEqual(d.last, "A")
        XCTAssertEqual(d.at, 3000)
        // reporting again: A still in view isn't reported, B is
        XCTAssertNil(d.frame([ean("A")], now: 3200, reporting: true))
        XCTAssertEqual(d.frame([ean("B")], now: 3400, reporting: true), ean("B"))
        d.reset()
        XCTAssertNil(d.last)
        XCTAssertEqual(d.frame([ean("B")], now: 3600, reporting: true), ean("B"))
    }
}

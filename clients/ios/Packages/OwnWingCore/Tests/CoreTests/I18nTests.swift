import XCTest
@testable import OwnWingCore

/// The Swift runtime against what every OwnWing runtime agrees on: tools/i18n/tests/icu.json (ICU cases),
/// tools/i18n/plurals.test.json (CLDR categories from Node's Intl) and tools/i18n/locales.json (the languages).
final class I18nTests: XCTestCase {
    private func repoJSON(_ path: String) throws -> [String: Any] {
        let url = Fixtures.repo.appendingPathComponent(path)
        return try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [String: Any]
    }

    /// Foundation's older ICU (Linux) writes Arabic-Indic digits for `ar`, where Intl and iOS 26 write
    /// Latin ones; the shared cases are in Latin digits, so compare after mapping them.
    private func latin(_ s: String) -> String {
        String(s.unicodeScalars.map { u in (0x660...0x669).contains(u.value) ? Character(UnicodeScalar(u.value - 0x660 + 0x30)!) : Character(u) })
    }

    func testIcuCases() throws {
        let cases = try repoJSON("tools/i18n/tests/icu.json")
        for c in cases["format"] as! [[String: Any]] {
            let msg = c["msg"] as! String
            let code = I18n.match(c["locale"] as? String)!
            let tr = Translator(code: code, catalog: [:])
            XCTAssertEqual(latin(try tr.format(msg, c["vars"] as! [String: Any])), c["out"] as? String, msg)
            XCTAssertEqual(try Translator.args(of: msg), c["args"] as? [String], msg)
        }
        for bad in cases["bad"] as! [String] {
            XCTAssertFalse(Translator.isValid(bad), bad)
        }
    }

    func testPluralCategoriesMatchCLDR() throws {
        let tests = try repoJSON("tools/i18n/plurals.test.json")["locales"] as! [String: [String: String]]
        for (code, samples) in tests {
            for (n, want) in samples {
                XCTAssertEqual(Plural.cardinal(code, Double(n)!), want, "\(code) \(n)")
            }
        }
    }

    /// The language list: English, what at least one app has, and the one already chosen; each with who has it.
    func testLanguageCoverage() {
        let apps = [LanguageCoverage.App(name: "OwnWing", tags: ["fr", "ar"]), LanguageCoverage.App(name: "Sample Notes", tags: ["fr"])]
        let list = LanguageCoverage.offered(apps, chosen: "ja")
        XCTAssertEqual(list.map(\.language.code), ["en", "ar", "fr", "ja"])
        XCTAssertEqual(list.map(\.lacks), [[], ["Sample Notes"], [], ["OwnWing", "Sample Notes"]])
        XCTAssertEqual(list[1].has, ["OwnWing"])
        XCTAssertEqual(list[0].summary, "In every app")
        XCTAssertEqual(list[1].summary, "In every app but Sample Notes")
        XCTAssertEqual(list[3].summary, "In no app yet: they show English")
        let n = LanguageCoverage.notice(app: "Sample Notes", chosen: "ar", speaks: I18n.speaksTags(["fr"]))
        XCTAssertEqual(n?.tag, "ar")
        XCTAssertEqual(n?.text, "Sample Notes isn’t in Arabic yet. Showing English.")
        XCTAssertNil(LanguageCoverage.notice(app: "Sample Notes", chosen: "fr", speaks: I18n.speaksTags(["fr"])))
        XCTAssertNil(LanguageCoverage.notice(app: "Sample Notes", chosen: nil, speaks: I18n.speaksTags([])))
    }

    func testLanguagesAndNegotiation() throws {
        let list = try repoJSON("tools/i18n/locales.json")["locales"] as! [[String: Any]]
        XCTAssertEqual(I18n.locales.map(\.code), list.map { $0["code"] as! String })
        XCTAssertEqual(
            ["fr-CA", "de-DE", "zh-Hant", "zh-Hans-SG", "pt", "es-419", "ar-u-nu-latn", "tlh", "x-klingon"].map { I18n.match($0) },
            ["fr", "de_DE", "zh_TW", "zh_CN", "pt_BR", "es_MX", "ar", nil, nil])
        let speaks: (String) -> Bool = { ["fr", "de", "ar"].contains($0) }
        // chosen: that one, its fallback, or English; never one of the phone's instead
        XCTAssertEqual(I18n.negotiate(chosen: "de-DE", asked: ["fr"], speaks: speaks), "de")
        XCTAssertEqual(I18n.negotiate(chosen: "ja", asked: ["fr"], speaks: speaks), "en")
        // automatic: the first the app speaks
        XCTAssertEqual(I18n.negotiate(chosen: nil, asked: ["tlh", "ja", "ar", "fr"], speaks: speaks), "ar")
        XCTAssertEqual(I18n.negotiate(chosen: nil, asked: ["en-CA", "fr"], speaks: speaks), "en")
        XCTAssertEqual(I18n.negotiate(chosen: nil, asked: ["tlh"], speaks: speaks), "en")
        XCTAssertEqual(I18n.unspoken("ja", speaks: speaks)?.bcp47, "ja")
        XCTAssertNil(I18n.unspoken("de-DE", speaks: speaks))
        XCTAssertNil(I18n.unspoken("en-GB", speaks: speaks))
        XCTAssertNil(I18n.unspoken(nil, speaks: speaks))
        XCTAssertEqual(I18n.unspoken("fr", speaks: I18n.speaksTags(["ar"]))?.code, "fr")
        XCTAssertNil(I18n.unspoken("fr", speaks: I18n.speaksTags(["ar", "fr"])))
        XCTAssertTrue(I18n.info("ar").rightToLeft)
        XCTAssertFalse(I18n.info("fr").rightToLeft)
    }

    func testTranslatorUsesCatalogThenEnglish() {
        let fr = Translator(code: "fr", catalog: ["x.files": "{n, plural, one {# fichier} other {# fichiers}}", "x.broken": "{n, plural, one {"])
        let english = "{n, plural, one {# file} other {# files}}"
        XCTAssertEqual(fr.t("x.files", english, ["n": 0]), "0 fichier")
        XCTAssertEqual(fr.t("x.files", english, ["n": 5]), "5 fichiers")
        XCTAssertEqual(fr.t("x.missing", english, ["n": 1]), "1 file")
        XCTAssertEqual(fr.t("x.broken", "Hello {name}", ["name": "Sam"]), "Hello Sam")
    }

    func testRightToLeftIsolatesNames() {
        let ar = Translator(code: "ar", catalog: [:])
        XCTAssertEqual(ar.t("x.hi", "Hi {name}", ["name": "Sam"]), "Hi \u{2068}Sam\u{2069}")
    }

    func testGlobalTUsesEnglishWithoutCatalog() {
        I18n.use("en")
        defer { I18n.use(nil) }
        XCTAssertEqual(t("x.count", "{n, plural, one {# item} other {# items}}", ["n": 2]), "2 items")
    }

    /// Every bundled catalog message of every language parses and formats (a hang or crash here is a
    /// blank screen on the phone).
    func testEveryBundledMessageFormats() throws {
        let root = Fixtures.repo
        let dirs = ["clients/ios/OwnWing/Resources/Locales"] + ((try? FileManager.default.contentsOfDirectory(atPath: root.appendingPathComponent("extensions").path)) ?? []).map { "extensions/\($0)/ios/Sources/Locales" }
        for dir in dirs {
            let base = root.appendingPathComponent(dir)
            guard let files = try? FileManager.default.contentsOfDirectory(atPath: base.path) else { continue }
            for f in files where f.hasSuffix(".json") {
                let code = String(f.dropLast(5))
                let cat = try JSONDecoder().decode([String: String].self, from: Data(contentsOf: base.appendingPathComponent(f)))
                let tr = Translator(code: code, catalog: cat)
                for (id, msg) in cat {
                    let names = (try? Translator.args(of: msg)) ?? []
                    var vars: [String: Any] = [:]
                    for n in names { vars[n] = 3 }
                    XCTAssertNoThrow(try tr.format(msg, vars), "\(code) \(id)")
                    for n in names { vars[n] = 0 }
                    XCTAssertNoThrow(try tr.format(msg, vars), "\(code) \(id)")
                }
            }
        }
    }

    /// The current translator loads its catalog while the runtime's lock is free (it once deadlocked
    /// the launch in every language but English).
    func testCurrentTranslatorLoadsCatalogWithoutDeadlock() {
        I18n.catalogLoader = { _ in ["x.y": "مرحبا"] }
        I18n.speaks = { _ in true }
        defer { I18n.use(nil); I18n.catalogLoader = { _ in nil }; I18n.speaks = { _ in false } }
        I18n.use("ar")
        let done = expectation(description: "t() returns")
        DispatchQueue.global().async {
            XCTAssertEqual(t("x.y", "Hello"), "مرحبا")
            done.fulfill()
        }
        wait(for: [done], timeout: 5)
    }

    func testSegmentsKeepOneMessageAndMarkTheStyledValue() {
        let tr = Translator(code: "en", catalog: [:])
        _ = tr
        let runs = tSegments("x.fee", "Deduct the {fee} fee, {n} times.", ["fee": "$4.00", "n": 2], styled: ["fee"])
        XCTAssertEqual(runs.map { $0.text }, ["Deduct the ", "$4.00", " fee, 2 times."])
        XCTAssertEqual(runs.map { $0.key }, [nil, "fee", nil])
        // a translator may put the value first
        I18n.catalogLoader = { _ in ["x.fee": "{fee} yatan"] }
        I18n.speaks = { _ in true }
        defer { I18n.use(nil); I18n.catalogLoader = { _ in nil }; I18n.speaks = { _ in false } }
        I18n.use("fr")
        XCTAssertEqual(tSegments("x.fee", "Deduct the {fee} fee.", ["fee": "$4.00"], styled: ["fee"]).map { $0.text }, ["$4.00", " yatan"])
    }
}

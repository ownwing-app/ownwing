import XCTest
@testable import UICore

/// Every case of packages/contracts/ui/vectors.json through the Swift evaluator (README § 8): values bit for
/// bit, warning codes, parse errors, the step budget. `loose` cases compare after turning U+00A0,
/// U+202F and U+2009 into spaces; one the platform's CLDR words differently is listed in
/// `cldrSkips` with the words it gives (the spec allows that, never changing the vector).
final class UIVectorTests: XCTestCase {
    /// Cases whose CLDR words differ on this platform (Foundation on Linux), by expression + locale.
    static let cldrSkips: Set<String> = [
        // CLDR 44+ joins a date and a time with "at" in the medium style; the vector has the comma
        "formatDate('2026-03-09T14:05:00Z', 'datetime')",
        // swift-corelibs-foundation has no unit formatting: `compact` falls back to English narrow letters on Linux
        // (on iOS it is `Measurement.FormatStyle` `.narrow`, which gives the vectors' words)
        "formatDuration(3661000, 'compact')", "formatDuration(3665000, 'compact')", "formatDuration(65000, 'compact')",
    ]

    static func loose(_ s: String) -> String {
        s.replacingOccurrences(of: "\u{00A0}", with: " ").replacingOccurrences(of: "\u{202F}", with: " ").replacingOccurrences(of: "\u{2009}", with: " ")
    }

    func testEveryVector() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let cases = doc["cases"].list ?? []
        XCTAssertGreaterThanOrEqual(cases.count, 718)
        try run(cases, doc)
    }

    /// Revision 2: durationSince and formatDuration (§ 8.4), the same rules as `cases`.
    func testDurationVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let cases = doc["durations"]["cases"].list ?? []
        XCTAssertGreaterThanOrEqual(cases.count, 104)
        try run(cases, doc)
    }

    /// Revision 3: sqrt, sin, cos, atan2, pi (§ 8.4); a case with `approx` allows a relative error of 1e-12.
    func testMathVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let cases = doc["math"]["cases"].list ?? []
        XCTAssertGreaterThanOrEqual(cases.count, 81)
        try run(cases, doc)
    }

    /// Revision 3: parseNumber, parseDuration, urlEncode (§ 8.4, Parsing).
    func testParsingVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let cases = doc["parsing"]["cases"].list ?? []
        XCTAssertGreaterThanOrEqual(cases.count, 253)
        try run(cases, doc)
    }

    /// Revision 3: keyboard shortcuts' canonical forms and refusals (§ 4.4).
    func testShortcutVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let cases = doc["shortcuts"]["cases"].list ?? []
        XCTAssertGreaterThanOrEqual(cases.count, 146)
        var failures: [String] = []
        for c in cases {
            let input = c["input"].string ?? ""
            switch UIShortcut.parse(input) {
            case .success(let s):
                if c["canonical"].string != s.canonical { failures.append("\(input): canonical \(s.canonical), wanted \(c["canonical"].string ?? "refusal \(c["refused"].string ?? "")")") }
                else if c["bare"].bool != s.bare { failures.append("\(input): bare \(s.bare)") }
            case .failure(let why):
                if c["refused"].string != why.rawValue { failures.append("\(input): refused as \(why.rawValue), wanted \(c["refused"].string ?? c["canonical"].string ?? "")") }
            }
        }
        report(failures)
    }

    /// Revision 3: which pattern fills are drawn and which ink they ask for (§ 3, Pattern fills).
    func testPatternFillVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let patterns = doc["fills"]["patterns"]
        let valid = patterns["valid"].list ?? []
        XCTAssertGreaterThanOrEqual(valid.count, 40)
        var failures: [String] = []
        for c in valid {
            let ok = UIFill.problem(c["fill"]) == nil
            if ok != (c["ok"].bool ?? false) { failures.append("valid \(c["name"].string ?? ""): \(UIFill.problem(c["fill"]) ?? "ok")") }
        }
        let inks = patterns["ink"].list ?? []
        XCTAssertGreaterThanOrEqual(inks.count, 24)
        let tokenSets = patterns["tokens"].map != nil ? patterns["tokens"] : doc["fills"]["tokens"]
        for c in inks {
            let scheme = c["scheme"].string ?? "light"
            let tokens = tokenSets[scheme].map ?? JSONMap()
            let resolve: UIFill.Resolve = { name in (tokens[name]?.string ?? (name.hasPrefix("#") ? name : nil)).flatMap(UIFill.parseHex) }
            guard let fill = UIFill.parse(c["fill"]), let backdrop = resolve("surface") else { failures.append("ink \(c["name"].string ?? ""): fill not parsed"); continue }
            let l = fill.luminance(resolve, backdrop: backdrop)
            if abs((l ?? -1) - (c["luminance"].number ?? 0)) > 0.0001 { failures.append("ink \(c["name"].string ?? ""): luminance \(l.map { String($0) } ?? "nil"), wanted \(c["luminance"].number ?? 0)") }
            if fill.ink(resolve, backdrop: backdrop)?.rawValue != c["ink"].string { failures.append("ink \(c["name"].string ?? ""): wrong ink") }
        }
        report(failures)
    }

    /// One XCTFail per failed vector, each on one line: xcbeautify (the Mac CI job) keeps only the first
    /// line of a failure's message, so a joined list would hide which vectors failed.
    func report(_ failures: [String], of total: Int? = nil, file: StaticString = #filePath, line: UInt = #line) {
        guard !failures.isEmpty else { return }
        for f in failures.prefix(60) { XCTFail(f, file: file, line: line) }
        XCTFail("\(failures.count)\(total.map { " of \($0)" } ?? "") vectors failed", file: file, line: line)
    }

    func run(_ cases: [JSON], _ doc: JSON) throws {
        let baseEnv = doc["env"].map ?? JSONMap()
        let scopeRoots = doc["scope"].map ?? JSONMap()
        var roots: [String: JSON] = [:]
        for (k, v) in scopeRoots.entries { roots[k] = v }
        let scope = DictScope(roots)
        var failures: [String] = []
        var skipped: [String] = []
        for c in cases {
            let expr = c["expr"].string ?? ""
            var envMap = baseEnv
            for (k, v) in (c["env"].map ?? JSONMap()).entries { envMap[k] = v }
            let env = UIEnv(.map(envMap))
            let budget = c["budget"].int ?? Expr.defaultBudget
            let label = "[\(c["group"].string ?? "")] \(expr)"
            if c["error"].string == "parse" {
                if Expr.parseError(expr) == nil { failures.append("\(label): should not parse") }
                let r = Expr.evaluate(expr, scope: scope, env: env)
                if !r.value.isNull || r.warnings.first?.code != "parse" { failures.append("\(label): run time should be null + parse") }
                continue
            }
            let r = Expr.evaluate(expr, scope: scope, env: env, budget: budget)
            let want = c["expect"]
            let warn = c["warn"].string
            var got = r.value
            var exp = want
            if c["loose"].bool == true, case .string(let g) = got, case .string(let w) = want { got = .string(Self.loose(g)); exp = .string(Self.loose(w)) }
            if c["approx"].bool == true, case .number(let g) = got, case .number(let w) = want {
                // revision 3 math: each platform's sin, cos and atan2 differ in the last digits (a relative error of 1e-12)
                if w == 0 ? g != 0 : abs(g - w) > 1e-12 * abs(w) { failures.append("\(label): wanted \(want.serialized()) within 1e-12, got \(r.value.serialized())") }
                if r.warnings.isEmpty == false { failures.append("\(label): unexpected warnings \(r.warnings)") }
                continue
            }
            if got != exp {
                if c["loose"].bool == true, Self.cldrSkips.contains(expr) { skipped.append("\(label) [\(envMap["locale"]?.string ?? "")]: wanted \(want.serialized()), got \(r.value.serialized())") } else {
                    failures.append("\(label): wanted \(want.serialized()), got \(r.value.serialized())")
                }
                continue
            }
            if let warn {
                if !r.warnings.contains(where: { $0.code == warn }) { failures.append("\(label): wanted warning \(warn), got \(r.warnings)") }
            } else if !r.warnings.isEmpty {
                failures.append("\(label): unexpected warnings \(r.warnings)")
            }
        }
        if !skipped.isEmpty { print("UI vectors: \(skipped.count) loose case(s) worded differently by this platform's CLDR:\n" + skipped.joined(separator: "\n")) }
        report(failures, of: cases.count)
    }

    /// Revision 2: a timer's text and its next change at an instant (§ 4.7).
    func testTimerVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let cases = doc["timers"]["cases"].list ?? []
        XCTAssertGreaterThanOrEqual(cases.count, 26)
        var failures: [String] = []
        for c in cases {
            let spec = UITimerSpec(countdown: c["spec"]["countdown"].bool ?? false, at: c["spec"]["at"].number, running: c["spec"]["running"].bool ?? true, base: c["spec"]["base"].number ?? 0)
            let now = c["now"].number ?? 0
            let format = c["format"].string ?? "auto"
            let locale = c["locale"].string ?? "en-US"
            let text = spec.text(now: now, format: format, locale: locale)
            let next = spec.nextChange(now: now, format: format)
            let name = c["name"].string ?? ""
            if Self.loose(text ?? "") != Self.loose(c["expect"].string ?? "") { failures.append("\(name): text \(text ?? "nil"), wanted \(c["expect"].string ?? "")") }
            if next != c["next"].number { failures.append("\(name): next \(next.map { String($0) } ?? "nil"), wanted \(c["next"].number.map { String($0) } ?? "nil")") }
        }
        report(failures)
    }

    /// Revision 2: which fills are drawn, and which ink a fill asks for (§ 3).
    func testFillVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let fills = doc["fills"]
        let valid = fills["valid"].list ?? []
        XCTAssertGreaterThanOrEqual(valid.count, 46)
        var failures: [String] = []
        for c in valid {
            let ok = UIFill.problem(c["fill"]) == nil
            if ok != (c["ok"].bool ?? false) { failures.append("valid \(c["name"].string ?? ""): \(UIFill.problem(c["fill"]) ?? "ok")") }
            if ok != (UIFill.parse(c["fill"]) != nil) { failures.append("parse \(c["name"].string ?? "")") }
        }
        let inks = fills["ink"].list ?? []
        XCTAssertGreaterThanOrEqual(inks.count, 22)
        for c in inks {
            let scheme = c["scheme"].string ?? "light"
            let tokens = fills["tokens"][scheme].map ?? JSONMap()
            let resolve: UIFill.Resolve = { name in (tokens[name]?.string ?? (name.hasPrefix("#") ? name : nil)).flatMap(UIFill.parseHex) }
            guard let fill = UIFill.parse(c["fill"]), let backdrop = resolve("surface") else { failures.append("ink \(c["name"].string ?? ""): fill not parsed"); continue }
            let l = fill.luminance(resolve, backdrop: backdrop)
            if abs((l ?? -1) - (c["luminance"].number ?? 0)) > 0.0001 { failures.append("ink \(c["name"].string ?? ""): luminance \(l.map { String($0) } ?? "nil"), wanted \(c["luminance"].number ?? 0)") }
            if fill.ink(resolve, backdrop: backdrop)?.rawValue != c["ink"].string { failures.append("ink \(c["name"].string ?? ""): wrong ink") }
        }
        report(failures)
    }
}

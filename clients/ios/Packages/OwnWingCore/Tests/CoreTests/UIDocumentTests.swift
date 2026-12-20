import XCTest
@testable import UICore

/// packages/contracts/ui/examples/ decode into documents, every expression in them parses, every block and
/// action is one this renderer knows; the actions run as § 4.5 says; the offline cache keeps what it
/// should; JSON keeps key order and prints numbers as ECMAScript does.
final class UIDocumentTests: XCTestCase {
    static let examples = ["tasks", "task", "task-new", "settings", "overview", "planner-month", "planner-week", "timer", "document", "table", "richtext", "gradients", "ambient", "scanner"]
    static let actionKinds: Set<String> = ["http", "navigate", "back", "set", "refresh", "more", "open", "share", "copy", "haptic", "confirm", "toast", "scroll", "allowNotifications"]

    /// Runs on the main actor (XCTest on Linux can't discover `@MainActor` test methods).
    static func main(_ body: @MainActor () async throws -> Void) async throws { try await body() }

    func example(_ name: String) throws -> JSON { try JSON.parse(Fixtures.data("ui", "examples/\(name).json")) }

    /// Every JSON string that starts with "=" in a tree.
    func expressions(_ j: JSON, _ out: inout [String]) {
        switch j {
        case .string(let s): if s.hasPrefix("=") { out.append(String(s.dropFirst())) }
        case .list(let l): for x in l { expressions(x, &out) }
        case .map(let m): for v in m.values { expressions(v, &out) }
        default: break
        }
    }

    func blockTypes(_ j: JSON, _ types: inout Set<String>, _ actions: inout Set<String>) {
        switch j {
        case .list(let l): for x in l { blockTypes(x, &types, &actions) }
        case .map(let m):
            if let t = m["type"]?.string { types.insert(t) }
            if let d = m["do"]?.string { actions.insert(d) }
            for (k, v) in m.entries where k != "animate" && k != "content" { blockTypes(v, &types, &actions) }  // `animate`'s type is a curve, `content` a richtext literal
        default: break
        }
    }

    func testEveryExampleDecodes() throws {
        for name in Self.examples {
            let json = try example(name)
            let doc = try UIScreenDocument(json: json, size: try Fixtures.data("ui", "examples/\(name).json").count)
            XCTAssertEqual(doc.version, 1, name)
            XCTAssertFalse(doc.isNewer, name)
            XCTAssertFalse(doc.body.type.isEmpty, name)
            var exprs: [String] = []
            expressions(json, &exprs)
            for e in exprs { XCTAssertNil(Expr.parseError(e), "\(name): \(e)") }
            var types = Set<String>(), actions = Set<String>()
            blockTypes(doc.body.props.isEmpty ? .null : .map(doc.body.props), &types, &actions)
            // `type` also names a field's kind-less sub-blocks only; blocks are the known set
            XCTAssertTrue(types.isSubset(of: UIBlock.known), "\(name): \(types.subtracting(UIBlock.known))")
            XCTAssertTrue(actions.isSubset(of: Self.actionKinds), "\(name): \(actions.subtracting(Self.actionKinds))")
        }
    }

    func testDocumentFields() throws {
        let tasks = try UIScreenDocument(json: try example("tasks"))
        XCTAssertEqual(tasks.title, .string("Tasks"))
        XCTAssertTrue(tasks.largeTitle)
        XCTAssertEqual(tasks.searchBind, "query")
        XCTAssertEqual(tasks.eventsURL, "/api/ui/events")
        XCTAssertEqual(tasks.toolbar.map(\.id), ["add", "more"])
        XCTAssertNotNil(tasks.toolbar[1].menu)
        let s = try XCTUnwrap(tasks.sources.first)
        XCTAssertEqual(s.name, "tasks")
        XCTAssertTrue(s.paged)
        XCTAssertEqual(s.pageParam, "cursor")
        XCTAssertEqual(s.on, ["tasks"])
        let week = try UIScreenDocument(json: try example("planner-week"))
        XCTAssertEqual(week.state["scale"], .number(0.8))
        XCTAssertEqual(week.state["drag"], .null)
        XCTAssertEqual(week.body.type, "vstack")
        let overview = try UIScreenDocument(json: try example("overview"))
        XCTAssertEqual(overview.sources.first?.interval, 300)
        let settings = try UIScreenDocument(json: try example("settings"))
        XCTAssertEqual(settings.onAppear.first?.kind, "set")
    }

    func testTheIconsAreTheContractsAndUnknownOnesDrawACircle() throws {
        let json = try JSON.parse(Fixtures.data("ui", "icons.json"))
        let icons = json["icons"].map ?? JSONMap()
        XCTAssertEqual(UIIcons.symbols.count, icons.count, "run clients/ios/scripts/ui-icons.py")
        for (name, v) in icons.entries { XCTAssertEqual(UIIcons.symbols[name], v["sf"].string, name) }
        XCTAssertEqual(UIIcons.symbol("nonsense"), "circle")
    }

    func testANewerVersionIsThePlaceholderAlone() throws {
        let doc = try UIScreenDocument(json: try JSON.parse(#"{"version": 2, "body": {"type": "text", "text": "x"}}"#))
        XCTAssertTrue(doc.isNewer)
        XCTAssertEqual(doc.body.type, "newer")
    }

    func testLimits() throws {
        XCTAssertThrowsError(try UIScreenDocument(json: .map(["version": .number(1)]), size: UIScreenDocument.maxBytes + 1))
        var deep: JSON = .map(["type": .string("text"), "text": .string("x")])
        for _ in 0..<50 { deep = .map(["type": .string("vstack"), "children": .list([deep])]) }
        XCTAssertThrowsError(try UIScreenDocument(json: .map(["version": .number(1), "body": deep])))
        XCTAssertNoThrow(try UIScreenDocument(json: .map(["version": .number(1), "body": .map(["type": .string("text")])])))
    }

    func testFieldRules() {
        func p(_ v: JSON, kind: String = "text", required: Bool = false, min: JSON? = nil, max: JSON? = nil, minLength: Int? = nil, maxLength: Int? = nil) -> UIValidation.Problem? {
            UIValidation.problem(kind: kind, value: v, required: required, min: min, max: max, minLength: minLength, maxLength: maxLength)
        }
        XCTAssertEqual(p(.string(""), required: true), .required)
        XCTAssertEqual(p(.null, required: true), .required)
        XCTAssertEqual(p(.list([]), required: true), .required)
        XCTAssertNil(p(.bool(false), required: true))
        XCTAssertNil(p(.number(0), required: true))
        XCTAssertNil(p(.string(""), minLength: 3), "empty is only refused when required")
        XCTAssertEqual(p(.string("ab"), minLength: 3), .tooShort(3))
        XCTAssertEqual(p(.string("😀😀😀"), maxLength: 2), .tooLong(2), "code points, not UTF-16 units")
        XCTAssertNil(p(.string("😀😀"), maxLength: 2))
        XCTAssertEqual(p(.number(1), kind: "number", min: .number(5)), .below(5))
        XCTAssertEqual(p(.number(9), kind: "number", max: .number(5)), .above(5))
        XCTAssertEqual(p(.string("2026-03-01"), kind: "date", min: .string("2026-03-02")), .beforeDate("2026-03-02"))
        XCTAssertNil(p(.string("2026-03-02"), kind: "date", min: .string("2026-03-02"), max: .string("2026-03-02")))
    }

    func testPaths() {
        XCTAssertTrue(UIPath.isValid("/api/ui/home"))
        XCTAssertFalse(UIPath.isValid("https://evil.example/x"))
        XCTAssertFalse(UIPath.isValid("//evil.example/x"))
        XCTAssertFalse(UIPath.isValid("api/x"))
        XCTAssertEqual(UIPath.params("/api/ui/task?id=7&q=a%20b+c"), ["id": .string("7"), "q": .string("a b c")])
        XCTAssertEqual(UIPath.adding("/api/tasks?done=false", param: "cursor", value: "a b"), "/api/tasks?done=false&cursor=a%20b")
        XCTAssertEqual(UIPath.adding("/api/tasks", param: "cursor", value: "9"), "/api/tasks?cursor=9")
    }

    func testJSONKeepsKeyOrderAndPrintsNumbersLikeECMAScript() throws {
        let j = try JSON.parse(#"{"b": 1, "a": [1.5, 1e21, 1e-7, 100, 0.1, -0], "c": "é\n"}"#)
        XCTAssertEqual(j.map?.keys, ["b", "a", "c"])
        XCTAssertEqual(j.serialized(), #"{"b":1,"a":[1.5,1e+21,1e-7,100,0.1,0],"c":"é\n"}"#)
        XCTAssertEqual(JSON.esNumber(123456789012345680000), "123456789012345680000")
        XCTAssertEqual(JSON.esNumber(0.000001), "0.000001")
        XCTAssertEqual(JSON.esNumber(1.7976931348623157e308), "1.7976931348623157e+308")
        XCTAssertEqual(JSON.esNumber(3.0), "3")
        XCTAssertEqual(JSON.esNumber(-0.5), "-0.5")
    }

    func testSources() throws {
        let doc = try UIScreenDocument(json: try example("tasks"))
        let spec = doc.sources[0]
        let answer = try JSON.parse(#"{"items": [{"id": 1}, {"id": 2}], "next": "abc"}"#)
        let p = UISource.page(spec, answer)
        XCTAssertEqual(p.items.count, 2)
        XCTAssertEqual(p.next, "abc")
        XCTAssertNil(UISource.page(spec, try JSON.parse(#"{"items": [], "next": null}"#)).next)
        XCTAssertEqual(UISource.select("data.items", in: try JSON.parse(#"{"data": {"items": [1]}}"#)), .list([.number(1)]))
        XCTAssertEqual(UISource.select("data.nope.x", in: try JSON.parse(#"{"data": {}}"#)), .null)
    }

    // MARK: the cache

    func testCacheKeepsAndEvicts() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("ui-cache-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let cache = UIScreenCache(root: root, person: "sub-1", ext: "notes", limitBytes: 3000)
        let big = JSON.string(String(repeating: "x", count: 1200))
        cache.store(.init(path: "/api/ui/a", document: big, sources: ["tasks": .list([.number(1)])], updatedAt: "2026-03-07T15:30:00Z"))
        let got = try XCTUnwrap(cache.load("/api/ui/a"))
        XCTAssertEqual(got.sources["tasks"], .list([.number(1)]))
        XCTAssertEqual(got.updatedAt, "2026-03-07T15:30:00Z")
        XCTAssertNil(cache.load("/api/ui/other"))
        // the least recently opened go first
        Thread.sleep(forTimeInterval: 0.05)
        cache.store(.init(path: "/api/ui/b", document: big, sources: [:], updatedAt: ""))
        Thread.sleep(forTimeInterval: 0.05)
        _ = cache.load("/api/ui/a")
        Thread.sleep(forTimeInterval: 0.05)
        cache.store(.init(path: "/api/ui/c", document: big, sources: [:], updatedAt: ""))
        XCTAssertTrue(cache.has("/api/ui/a"))
        XCTAssertFalse(cache.has("/api/ui/b"))
        XCTAssertTrue(cache.has("/api/ui/c"))
        XCTAssertLessThanOrEqual(cache.size(), 3000)
        // another person's screens are another folder; signing out removes the person's
        XCTAssertNil(UIScreenCache(root: root, person: "sub-2", ext: "notes").load("/api/ui/a"))
        UIScreenCache.removeAll(root: root, person: "sub-1")
        XCTAssertNil(cache.load("/api/ui/a"))
    }

    // MARK: actions

    @MainActor final class FakeHost: UIActionHost {
        var state: [String: JSON] = [:]
        var log: [String] = []
        var calls: [UIHTTPCall] = []
        var answers: [String: UIHTTPResult] = [:]
        var confirmAnswer = true
        var stepToken = "tok"
        var offline = false

        func eval(_ value: JSON, scope: ExprScope) -> JSON {
            switch value {
            case .string(let s) where s.hasPrefix("="):
                let all = LayeredScope(["state": .map(JSONMap(state))], over: scope)
                return Expr.evaluate(String(s.dropFirst()), scope: all, env: UIEnv(locale: "en-US", timeZone: "UTC", now: "2026-03-07T15:30:00Z")).value
            case .list(let l): return .list(l.map { eval($0, scope: scope) })
            case .map(let m):
                var o = JSONMap()
                for (k, v) in m.entries { o[k] = eval(v, scope: scope) }
                return .map(o)
            default: return value
            }
        }
        func setState(_ values: [(String, JSON)], animate: JSON?) { for (k, v) in values { state[k] = v; log.append("set \(k)=\(v.serialized())") } }
        func performHTTP(_ call: UIHTTPCall) async -> UIHTTPResult { calls.append(call); return answers[call.path] ?? UIHTTPResult(status: 200, body: .map(["ok": .bool(true)])) }
        func refresh(_ sources: [String]?) async { log.append("refresh \(sources.map { $0.joined(separator: ",") } ?? "all")") }
        func more(_ source: String) async { log.append("more \(source)") }
        func navigate(to path: String, present: String) async { log.append("navigate \(path) \(present)") }
        func replaceScreen(with body: JSON) { log.append("replace") }
        func back() { log.append("back") }
        func open(url: URL) { log.append("open \(url)") }
        func share(text: String?, url: String?, title: String?) { log.append("share \(text ?? "")") }
        func copy(_ text: String, toast: String?) { log.append("copy \(text)") }
        func haptic(_ style: String) { log.append("haptic \(style)") }
        var toastActions: [UIToastAction] = []
        var downloads: [UIDownloadCall] = []
        var downloadAnswer = UIDownloadResult(status: 200, file: URL(fileURLWithPath: "/tmp/x.csv"), fileName: "x.csv")
        var delivered = true
        var captureKnown = true
        func toast(_ message: String, style: String, action: UIToastAction?, duration: Double?) {
            log.append("toast \(style): \(message)" + (action.map { " [\($0.label)]" } ?? "") + (duration.map { " \(Int($0))ms" } ?? ""))
            if let action { toastActions.append(action) }
        }
        func download(_ call: UIDownloadCall) async -> UIDownloadResult { downloads.append(call); return downloadAnswer }
        func deliver(_ file: UIDownloadResult, mode: String) async -> Bool { log.append("deliver \(file.fileName) \(mode)"); return delivered }
        func capture(field: String) async -> Bool { log.append("capture \(field)"); return captureKnown }
        func scroll(to id: String, anchor: String, animate: Bool) { log.append("scroll \(id)") }
        func confirm(title: String, message: String?, confirm: String?, cancel: String?, role: String?) async -> Bool { log.append("confirm \(title)"); return confirmAnswer }
        func stepUp(reason: String?) async throws -> String { log.append("stepUp \(reason ?? "")"); return stepToken }
        var isOffline: Bool { offline }
        func log(_ message: String) { log.append("log \(message)") }
        var notificationsGranted = true
        func allowNotifications() async -> Bool { log.append("allowNotifications"); return notificationsGranted }
    }

    @MainActor func run(_ json: String, host: FakeHost, locals: [String: JSON] = [:]) async throws {
        await UIActionRunner(host: host).run(UIScreenAction.list(try JSON.parse(json)), scope: DictScope([:]), locals: locals)
    }

    func testSetThenHTTPRefreshThen() async throws {
        try await Self.main {
            let h = FakeHost()
            h.state["week"] = .string("2026-03-02")
            try await run(#"""
            [{"do": "set", "values": {"a": "=state.week", "b": 2}},
             {"do": "http", "method": "PATCH", "path": "='/api/events/' + event.id", "body": {"start": "=event.at", "n": 1},
              "busy": "saving", "refresh": ["events"], "then": {"do": "toast", "message": "=str(result.status)", "style": "success"}},
             {"do": "haptic", "style": "success", "if": "=false"}]
            """#, host: h, locals: ["event": .map(["id": .string("e1"), "at": .string("x")])])
            XCTAssertEqual(h.state["a"], .string("2026-03-02"))
            XCTAssertEqual(h.calls.count, 1)
            XCTAssertEqual(h.calls[0].method, "PATCH")
            XCTAssertEqual(h.calls[0].path, "/api/events/e1")
            XCTAssertEqual(h.calls[0].body, .map(["start": .string("x"), "n": .number(1)]))
            XCTAssertEqual(h.log, ["set a=\"2026-03-02\"", "set b=2", "set saving=true", "refresh events", "toast success: 200", "set saving=false"])
        }
    }

    func testAFailureStopsTheListAndGoesToCatch() async throws {
        try await Self.main {
            let h = FakeHost()
            h.answers["/api/x"] = UIHTTPResult(status: 409, body: .map(["error": .string("Taken")]))
            try await run(#"""
            [{"do": "http", "path": "/api/x", "catch": {"do": "toast", "message": "=coalesce(result.body.error, 'Not moved.')", "style": "error"}, "then": {"do": "back"}},
             {"do": "haptic", "style": "success"}]
            """#, host: h)
            XCTAssertEqual(h.log, ["toast error: Taken"])
            // no catch: the server's message in a toast, and the list stops
            let h2 = FakeHost()
            h2.answers["/api/x"] = UIHTTPResult(status: 500, body: .map(["error": .string("Boom")]))
            try await run(#"[{"do": "http", "path": "/api/x"}, {"do": "back"}]"#, host: h2)
            XCTAssertEqual(h2.log, ["toast error: Boom"])
            // no answer at all: the renderer's words
            let h3 = FakeHost()
            h3.answers["/api/x"] = UIHTTPResult(status: 0, message: "Couldn't reach Notes")
            try await run(#"[{"do": "http", "path": "/api/x"}]"#, host: h3)
            XCTAssertEqual(h3.log, ["toast error: Couldn't reach Notes"])
        }
    }

    func testOfflineFailsAtOnceExceptGET() async throws {
        try await Self.main {
            let h = FakeHost()
            h.offline = true
            try await run(#"[{"do": "http", "path": "/api/x"}]"#, host: h)
            XCTAssertTrue(h.calls.isEmpty)
            XCTAssertEqual(h.log, ["toast error: You're offline"])
            let g = FakeHost()
            g.offline = true
            try await run(#"[{"do": "http", "method": "GET", "path": "/api/x", "then": {"do": "back"}}]"#, host: g)
            XCTAssertEqual(g.calls.count, 1)
            XCTAssertEqual(g.log, ["back"])
        }
    }

    func testConfirmWithStepUpServesTheHTTPInItsThen() async throws {
        try await Self.main {
            let h = FakeHost()
            let json = #"[{"do": "confirm", "title": "Delete?", "stepUp": true, "reason": "Delete all", "then": {"do": "http", "method": "DELETE", "path": "/api/me/data", "then": {"do": "toast", "message": "Gone", "style": "success"}}}]"#
            try await run(json, host: h)
            XCTAssertEqual(h.log, ["confirm Delete?", "stepUp Delete all", "toast success: Gone"])
            XCTAssertEqual(h.calls.first?.stepUpToken, "tok")
            // cancelling stops quietly
            let c = FakeHost()
            c.confirmAnswer = false
            try await run(json, host: c)
            XCTAssertEqual(c.log, ["confirm Delete?"])
            XCTAssertTrue(c.calls.isEmpty)
        }
    }

    func testNavigateAndOpenOnlyTakeSafeAddresses() async throws {
        try await Self.main {
            let h = FakeHost()
            try await run(#"[{"do": "navigate", "to": "https://evil.example/x"}, {"do": "back"}]"#, host: h)
            XCTAssertEqual(h.log.count, 1)
            XCTAssertTrue(h.log[0].hasPrefix("log navigate"))
            let o = FakeHost()
            try await run(#"[{"do": "open", "url": "http://insecure.example"}]"#, host: o)
            XCTAssertTrue(o.log[0].hasPrefix("log open"))
            let n = FakeHost()
            try await run(#"[{"do": "navigate", "to": "='/api/ui/task?id=' + 7", "present": "sheet"}, {"do": "open", "url": "https://example.com"}, {"do": "copy", "text": "x"}, {"do": "nonsense"}]"#, host: n)
            XCTAssertEqual(Array(n.log.prefix(3)), ["navigate /api/ui/task?id=7 sheet", "open https://example.com", "copy x"])
            XCTAssertTrue(n.log[3].hasPrefix("log an action this version doesn't know"))
        }
    }

    func testReplaceAndRefreshTrue() async throws {
        try await Self.main {
            let h = FakeHost()
            try await run(#"[{"do": "http", "path": "/api/x", "replace": true, "refresh": true}]"#, host: h)
            XCTAssertEqual(h.log, ["replace", "refresh all"])
        }
    }

    // MARK: revision 3

    func testToastActionAndDurationReachTheHost() async throws {
        try await Self.main {
            let h = FakeHost()
            try await run(#"[{"do": "toast", "message": "Deleted", "duration": 6000, "action": {"label": "Undo", "action": {"do": "http", "path": "/api/undo"}}}]"#, host: h)
            XCTAssertEqual(h.log, ["toast info: Deleted [Undo] 6000ms"])
            XCTAssertEqual(h.toastActions.first?.actions.first?.kind, "http")
        }
    }

    func testDownloadDeliversThenRunsThenAndACancelStopsQuietly() async throws {
        try await Self.main {
            let h = FakeHost()
            try await run(#"[{"do": "download", "path": "/api/export.csv", "mode": "share", "progress": "p", "stepUp": true, "reason": "Export", "then": {"do": "toast", "message": "Done", "style": "success"}}]"#, host: h)
            XCTAssertEqual(h.downloads.first?.mode, "share")
            XCTAssertEqual(h.downloads.first?.progress, "p")
            XCTAssertEqual(h.downloads.first?.method, "GET")
            XCTAssertEqual(h.log, ["deliver x.csv share", "toast success: Done"])
            let c = FakeHost()
            c.delivered = false
            try await run(#"[{"do": "download", "path": "/api/export.csv", "then": {"do": "toast", "message": "Done"}}]"#, host: c)
            XCTAssertEqual(c.log, ["deliver x.csv save"])
            let f = FakeHost()
            f.downloadAnswer = UIDownloadResult(status: 500, body: .map(["error": .string("Boom")]))
            try await run(#"[{"do": "download", "path": "/api/x", "catch": {"do": "toast", "message": "=result.body.error", "style": "error"}}]"#, host: f)
            XCTAssertEqual(f.log, ["toast error: Boom"])
        }
    }

    func testCaptureNeedsAFieldAndTheNameOfADownload() async throws {
        try await Self.main {
            let h = FakeHost()
            try await run(#"[{"do": "capture", "field": "expense.receipt"}]"#, host: h)
            XCTAssertEqual(h.log, ["capture expense.receipt"])
            let m = FakeHost()
            m.captureKnown = false
            try await run(#"[{"do": "capture", "field": "nope"}, {"do": "back"}]"#, host: m)
            XCTAssertEqual(m.log.count, 2)  // the capture, its log; the list stopped
        }
        XCTAssertEqual(UIDownloadResult.name(contentDisposition: "attachment; filename=\"invoices.csv\"", filename: "x", path: "/api/a"), "invoices.csv")
        XCTAssertEqual(UIDownloadResult.name(contentDisposition: "attachment; filename*=UTF-8''%E2%82%AC%20list.csv", filename: nil, path: "/api/a"), "€ list.csv")
        XCTAssertEqual(UIDownloadResult.name(contentDisposition: nil, filename: "mine.csv", path: "/api/a"), "mine.csv")
        XCTAssertEqual(UIDownloadResult.name(contentDisposition: nil, filename: nil, path: "/api/invoices/export.csv?x=1"), "export.csv")
        XCTAssertEqual(UIDownloadResult.name(contentDisposition: "attachment; filename=\"../../etc/passwd\"", filename: nil, path: "/api/a"), "passwd")
    }

    func testDocumentKeepsAccentPersistAndValidShortcuts() throws {
        let doc = try UIScreenDocument(json: JSON.parse(Data(#"""
        {"version": 1, "accent": "=state.accent", "persist": {"accent": "app", "tab": "screen", "bad": "forever"},
         "shortcuts": [{"keys": "g a", "label": "All", "action": {"do": "back"}}, {"keys": "mod+c", "label": "Copy", "action": {"do": "back"}}, {"keys": "Shift+Mod+K", "label": "K", "action": {"do": "back"}}],
         "body": {"type": "vstack"}}
        """#.utf8)))
        XCTAssertEqual(doc.persist, ["accent": "app", "tab": "screen"])
        XCTAssertEqual(doc.shortcuts.map(\.shortcut.canonical), ["g a", "mod+shift+k"])
        XCTAssertEqual(doc.accent, .string("=state.accent"))
    }

    func testPersistedStateKeepsScopesAndTheLimit() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("persist-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = UIPersistStore(root: root, person: "sub-1", ext: "inv")
        XCTAssertEqual(UIPersistStore.scopeKey("screen", path: "/api/ui/a?x=1"), "screen:/api/ui/a")
        XCTAssertEqual(UIPersistStore.scopeKey("app", path: "/api/ui/a"), "app")
        XCTAssertTrue(store.save("app", ["accent": .string("pink")]))
        XCTAssertTrue(store.save("screen:/api/ui/a", ["tab": .string("drafts")]))
        XCTAssertEqual(store.load("app")["accent"], .string("pink"))
        XCTAssertEqual(store.load("screen:/api/ui/a")["tab"], .string("drafts"))
        XCTAssertTrue(store.load("screen:/api/ui/b").isEmpty)
        // a write beyond 64 KiB is dropped, what was kept stays
        XCTAssertFalse(store.save("app", ["big": .string(String(repeating: "x", count: UIPersistStore.limit))]))
        XCTAssertEqual(store.load("app")["accent"], .string("pink"))
        XCTAssertNil(store.load("app")["big"])
        // the cache's folder holds it, and signing out deletes both
        UIScreenCache.removeAll(root: root, person: "sub-1")
        XCTAssertTrue(store.load("app").isEmpty)
    }

    // MARK: revision 2

    func testTheNewBlocksAreKnown() {
        for t in ["timer", "document", "table", "richtext", "scanner"] { XCTAssertTrue(UIBlock.known.contains(t), t) }
    }

    func testRichTextKeepsWhatItKnowsAndDropsTheRest() throws {
        let json = try example("richtext")["body"]["children"].list?[0]["children"].list?[1]["content"] ?? .null
        let doc = try XCTUnwrap(UIRichDoc(json))
        XCTAssertFalse(doc.blocks.isEmpty)
        XCTAssertTrue(doc.plain.contains("Your invoice is due"))
        // hostile input: the text stays, the link, the image and the colour don't
        let hostile = try JSON.parse(Data(#"""
        {"blocks":[
          {"type":"script","inline":["x"]},
          {"type":"paragraph","onclick":"x","inline":[
            {"type":"link","href":"javascript:alert(1)","inline":["bad"]},
            {"type":"link","href":"java\nscript:alert(1)","inline":["split"]},
            {"type":"link","href":"https://user@example.com/","inline":["creds"]},
            {"type":"link","href":"//example.com","inline":["relative"]},
            {"type":"link","href":"https://example.com/a b","inline":["space"]},
            {"type":"link","href":"mailto:a@example.com","inline":["mail"]},
            {"type":"link","href":"HTTPS://example.com/ok","inline":["ok"]},
            {"type":"text","text":"c","color":"url(x)","bold":true},
            {"type":"blink","text":"z"}]},
          {"type":"image","src":"https://example.com/a.png","alt":"remote"},
          {"type":"image","src":"data:image/svg+xml;base64,AAAA","alt":"svg"},
          {"type":"image","src":"//example.com/a.png","alt":"host"},
          {"type":"image","src":"/api/a.png"},
          {"type":"image","src":"/api/a.png","alt":"fine"},
          {"type":"image","src":"data:image/png;base64,iVBORw0KGgo=","decorative":true},
          {"type":"heading","level":9,"inline":["x"]},
          {"type":"spacer","size":9000}
        ]}
        """#.utf8))
        let h = try XCTUnwrap(UIRichDoc(hostile))
        guard case .paragraph(let inl, _) = h.blocks[0] else { return XCTFail("the unknown block should be dropped") }
        var links: [String] = [], texts: [String] = []
        for i in inl {
            switch i {
            case .link(let u, _): links.append(u.absoluteString)
            case .text(let t, let m): texts.append(t); if t == "c" { XCTAssertNil(m.color); XCTAssertTrue(m.bold) }
            case .lineBreak: break
            }
        }
        XCTAssertEqual(links, ["mailto:a@example.com", "HTTPS://example.com/ok"])
        for w in ["bad", "split", "creds", "relative", "space", "mail", "ok"] { XCTAssertTrue(texts.contains(w) || links.count > 0, w) }
        XCTAssertTrue(texts.contains("bad") && texts.contains("split") && texts.contains("creds") && texts.contains("relative") && texts.contains("space"))
        XCTAssertFalse(texts.contains("z"))
        let images = h.blocks.compactMap { b -> UIRichDoc.Image? in if case .image(let i) = b { return i }; return nil }
        XCTAssertEqual(images.map { $0.alt ?? "(decorative)" }, ["fine", "(decorative)"])
        guard case .spacer(let size) = h.blocks.last else { return XCTFail("spacer") }
        XCTAssertEqual(size, 200)
        XCTAssertEqual(h.blocks.count, 4, "paragraph, two images, a spacer; the level 9 heading is dropped")
    }

    func testRichTextLimits() throws {
        // 8 levels deep: a ninth quote is dropped
        var inner: JSON = .map(["type": .string("paragraph"), "inline": .list([.string("deep")])])
        for _ in 0..<12 { inner = .map(["type": .string("quote"), "blocks": .list([inner])]) }
        let doc = try XCTUnwrap(UIRichDoc(.map(["blocks": .list([inner])])))
        func depth(_ bs: [UIRichDoc.Block]) -> Int {
            for b in bs { if case .quote(let c) = b { return 1 + depth(c) } }
            return 0
        }
        XCTAssertLessThanOrEqual(depth(doc.blocks), UIRichDoc.maxDepth)
        // 2,000 nodes
        let many = JSON.map(["blocks": .list((0..<5000).map { _ in .map(["type": .string("divider")]) })])
        XCTAssertEqual(UIRichDoc(many)?.blocks.count, UIRichDoc.maxNodes)
        XCTAssertNil(UIRichDoc(.string("=state.x")))
    }

    func testGradientGeometryAndBlending() {
        // 180° runs top to bottom, 90° toward the end, and mirrors in right-to-left
        var p = UIFill.linearPoints(angle: 180, width: 100, height: 50, rtl: false)
        XCTAssertEqual(p.sy, 0, accuracy: 1e-9); XCTAssertEqual(p.ey, 1, accuracy: 1e-9); XCTAssertEqual(p.sx, 0.5, accuracy: 1e-9)
        p = UIFill.linearPoints(angle: 90, width: 100, height: 50, rtl: false)
        XCTAssertEqual(p.sx, 0, accuracy: 1e-9); XCTAssertEqual(p.ex, 1, accuracy: 1e-9)
        p = UIFill.linearPoints(angle: 90, width: 100, height: 50, rtl: true)
        XCTAssertEqual(p.sx, 1, accuracy: 1e-9); XCTAssertEqual(p.ex, 0, accuracy: 1e-9)
        // 135° in a square: the first colour on the top-start corner, the last on the bottom-end one (CSS's rule)
        p = UIFill.linearPoints(angle: 135, width: 100, height: 100, rtl: false)
        XCTAssertEqual(p.sx, 0, accuracy: 1e-9); XCTAssertEqual(p.sy, 0, accuracy: 1e-9)
        XCTAssertEqual(p.ex, 1, accuracy: 1e-9); XCTAssertEqual(p.ey, 1, accuracy: 1e-9)
        // premultiplied: transparent black to opaque red is red all the way (not a dark red), at alpha t
        let stops = UIFill.premultipliedStops([(UIFill.RGBA(0, 0, 0, 0), 0), (UIFill.RGBA(255, 0, 0, 1), 1)])
        XCTAssertGreaterThan(stops.count, 2)
        for s in stops.dropFirst() { XCTAssertEqual(s.color.r, 255, accuracy: 1e-6); XCTAssertEqual(s.color.g, 0, accuracy: 1e-6) }
        XCTAssertEqual(UIFill.premultipliedStops([(UIFill.RGBA(1, 2, 3, 1), 0), (UIFill.RGBA(4, 5, 6, 1), 1)]).count, 2, "opaque stops are left alone")
        XCTAssertEqual(UIFill.Ink.light.color(for: "ink2"), "#FFFFFFCC")
        XCTAssertEqual(UIFill.Ink.dark.color(for: "ink3"), "#0000008C")
        XCTAssertNil(UIFill.Ink.dark.color(for: "accent"))
    }

    func testTableSortIsStableWithNullsLast() {
        let keys: [JSON] = [.number(2), .null, .string("b"), .number(1), .number(2), .bool(true), .string("a"), .null, .bool(false)]
        XCTAssertEqual(UITable.order(keys: keys, descending: false), [3, 0, 4, 6, 2, 8, 5, 1, 7])
        XCTAssertEqual(UITable.order(keys: keys, descending: true), [5, 8, 2, 6, 0, 4, 3, 1, 7].map { $0 })
        // descending keeps equal keys in source order and nulls last
        let d = UITable.order(keys: keys, descending: true)
        XCTAssertEqual(Array(d.suffix(2)), [1, 7])
        XCTAssertEqual(d.firstIndex(of: 0)! < d.firstIndex(of: 4)!, true)
        var s = UITable.Sort()
        s = s.tapped("a"); XCTAssertEqual(s, UITable.Sort(by: "a", descending: false))
        s = s.tapped("a"); XCTAssertEqual(s, UITable.Sort(by: "a", descending: true))
        s = s.tapped("a"); XCTAssertEqual(s, UITable.Sort())
        XCTAssertEqual(UITable.Sort(by: "a", descending: true).tapped("b"), UITable.Sort(by: "b", descending: false))
        XCTAssertTrue(UITable.usesCompact(width: 599, hasCompact: true))
        XCTAssertFalse(UITable.usesCompact(width: 600, hasCompact: true))
        XCTAssertFalse(UITable.usesCompact(width: 300, hasCompact: false))
    }

    func testTableWidthsAndCells() {
        let w = UITable.widths([(120, 90), (nil, 140), (nil, 140), (90, 80)], available: 600, overrides: [nil, nil, nil, nil])
        XCTAssertEqual(w, [120, 195, 195, 90])
        XCTAssertEqual(UITable.widths([(nil, 140), (nil, 140)], available: 200, overrides: [nil, nil]), [140, 140], "wider than the table: it scrolls")
        XCTAssertEqual(UITable.widths([(100, 80)], available: 600, overrides: [30]), [80], "a drag can't go under minWidth")
        let env = UIEnv(locale: "en-US", timeZone: "UTC", now: "2026-12-04T10:00:00Z")
        XCTAssertEqual(UITable.cell(.null, format: "number", options: [:], env: env).text, "")
        XCTAssertEqual(UITable.cell(.number(1875), format: "currency", options: ["currency": .string("EUR")], env: env).text, "€1,875.00")
        XCTAssertEqual(UITable.cell(.number(3_600_000), format: "duration", options: ["durationFormat": .string("hm")], env: env).text, "1:00")
        XCTAssertEqual(UITable.cell(.string("2026-12-03"), format: "date", options: [:], env: env).text, "Dec 3, 2026")
        let bad = UITable.cell(.string("x"), format: "number", options: [:], env: env)
        XCTAssertEqual(bad.text, "x"); XCTAssertTrue(bad.failed)
        XCTAssertEqual(UITable.defaultAlign(format: "percent"), "end")
        XCTAssertEqual(UITable.widthKey(extensionID: "time", screenPath: "/api/ui/e?x=1", table: "entries", column: "date"), UITable.widthKey(extensionID: "time", screenPath: "/api/ui/e?x=2", table: "entries", column: "date"))
    }

    func testDocumentLimits() {
        XCTAssertNil(UIDocLimits.check(kind: "pdf", status: 200, contentType: "application/pdf; charset=binary", bytes: 1000))
        XCTAssertEqual(UIDocLimits.check(kind: "pdf", status: 200, contentType: "text/html", bytes: 10), .wrongType)
        XCTAssertEqual(UIDocLimits.check(kind: "image", status: 200, contentType: "image/svg+xml", bytes: 10), .wrongType)
        XCTAssertEqual(UIDocLimits.check(kind: "image", status: 200, contentType: "image/png", bytes: (10 << 20) + 1), .tooLarge(megabytes: 10))
        XCTAssertEqual(UIDocLimits.check(kind: "pdf", status: 200, contentType: "application/pdf", bytes: (25 << 20) + 1), .tooLarge(megabytes: 25))
        XCTAssertEqual(UIDocLimits.check(kind: "pdf", status: 0, contentType: nil, bytes: 0), .offline)
        XCTAssertEqual(UIDocLimits.check(kind: "pdf", status: 404, contentType: nil, bytes: 0), .request(404))
        XCTAssertTrue(UIDocLimits.followsRedirect(from: URL(string: "https://a.example.com/x")!, to: URL(string: "https://a.example.com/y")!))
        XCTAssertFalse(UIDocLimits.followsRedirect(from: URL(string: "https://a.example.com/x")!, to: URL(string: "https://b.example.com/y")!))
    }

    func testTimerSpecFromValues() {
        XCTAssertEqual(UITimerSpec.epoch(.number(1_800_000_000_000), timeZone: "UTC"), 1_800_000_000_000)
        XCTAssertEqual(UITimerSpec.epoch(.string("2026-12-04T10:00:00Z"), timeZone: "Europe/Paris"), 1_796_378_400_000)
        XCTAssertEqual(UITimerSpec.epoch(.string("2026-12-04T10:00:00"), timeZone: "Europe/Paris"), 1_796_374_800_000)
        XCTAssertNil(UITimerSpec.epoch(.null, timeZone: "UTC"))
        XCTAssertNil(UITimerSpec.epoch(.string("soon"), timeZone: "UTC"))
        // a count up never accumulates: the same inputs at the same clock give the same text, however often it is asked
        let spec = UITimerSpec(countdown: false, at: 1_000_000, running: true, base: 5000)
        XCTAssertEqual(spec.text(now: 1_065_000, format: "auto", locale: "en-US"), "1:10")
        XCTAssertEqual(spec.text(now: 1_065_000, format: "auto", locale: "en-US"), "1:10")
        // whole seconds
        XCTAssertEqual(spec.nextChange(now: 1_065_300, format: "auto"), 1_066_000)
    }
}

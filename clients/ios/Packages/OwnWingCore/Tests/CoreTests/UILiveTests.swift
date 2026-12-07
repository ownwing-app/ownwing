import XCTest
@testable import UICore

/// Revision 4 (packages/contracts/ui/README.md § 2.2, § 2.3, § 4.5, § 4.7): the live document decodes leniently, its alerts
/// become the right notification requests, the timer's ring and the ambient screen's shift follow the spec, and
/// `allowNotifications` answers its `then`.
final class UILiveTests: XCTestCase {
    static let sample = #"""
    { "version": 1,
      "activity": {
        "id": "round-3f9a", "title": "Focus", "subtitle": "Write the report", "icon": "timer", "color": "#E5533D",
        "timer": {"until": 1765012345000, "running": true, "base": 0, "total": 1500000},
        "actions": [{"id": "pause", "label": "Pause", "icon": "pause", "path": "/api/timer/pause"},
                    {"id": "skip", "label": "Skip", "icon": "skip", "path": "/api/timer/skip", "method": "put", "body": {"why": "done"}}],
        "open": "/api/ui/timer", "sound": "brown", "volume": 0.4 },
      "alerts": [{"id": "end-3f9a", "at": 1765012345000, "title": "Focus done", "body": "Time for a short break.", "sound": true, "actions": true}],
      "refreshAt": 1765012345000 }
    """#

    func testTheSpecsExampleDecodes() throws {
        let doc = try UILiveDocument.decode(Data(Self.sample.utf8))
        let a = try XCTUnwrap(doc.activity)
        XCTAssertEqual(a.id, "round-3f9a")
        XCTAssertEqual(a.title, "Focus")
        XCTAssertEqual(a.subtitle, "Write the report")
        XCTAssertEqual(a.color, "#E5533D")
        XCTAssertEqual(UILiveActivity.rgb(a.color), 0xE5533D)
        XCTAssertEqual(a.timer, UILiveTimer(countdown: true, at: 1765012345000, running: true, base: 0, total: 1500000))
        XCTAssertEqual(a.actions.map(\.id), ["pause", "skip"])
        XCTAssertEqual(a.actions[0].method, "POST")
        XCTAssertEqual(a.actions[1].method, "PUT")
        XCTAssertEqual(a.actions[1].body, #"{"why":"done"}"#)
        XCTAssertEqual(a.open, "/api/ui/timer")
        XCTAssertEqual(a.sound, .brown)
        XCTAssertEqual(a.volume, 0.4)
        XCTAssertEqual(doc.alerts.count, 1)
        XCTAssertEqual(doc.refreshAt, 1765012345000)
    }

    /// The contract's example live document (`packages/contracts/ui/examples/live/`), every part kept.
    func testTheContractsLiveExampleDecodes() throws {
        let data = try Fixtures.data("ui", "examples/live/live.json")
        let doc = try UILiveDocument.decode(data)
        XCTAssertFalse(doc.isNewer)
        let a = try XCTUnwrap(doc.activity)
        XCTAssertNotNil(a.timer)
        XCTAssertEqual(a.actions.count, (try JSON.parse(data))["activity"]["actions"].list?.count)
        XCTAssertEqual(doc.alerts.count, (try JSON.parse(data))["alerts"].list?.count)
    }

    func testWrongPartsAreDroppedNotTheDocument() throws {
        let json = #"""
        { "version": 1,
          "activity": {"id": "r1", "title": "\#(String(repeating: "x", count: 90))", "icon": "nonsense", "color": "red",
                       "timer": {"since": 1, "until": 2}, "sound": "rain", "volume": 7,
                       "actions": [{"id": "a", "label": "A", "path": "//evil.example.com/x"},
                                   {"id": "b", "label": "B", "path": "/b", "method": "GET"},
                                   {"id": "c", "label": "C", "path": "/c"}, {"id": "c", "label": "C again", "path": "/c2"},
                                   {"id": "d", "label": "D", "path": "/d"}, {"id": "e", "label": "E", "path": "/e"}, {"id": "f", "label": "F", "path": "/f"}],
                       "open": "https://example.com"},
          "alerts": [{"id": "ok", "at": 5, "title": "T"}, {"id": "bad id!", "at": 5, "title": "T"}, {"id": "no-at", "title": "T"}, {"id": "ok", "at": 6, "title": "dup"}],
          "refreshAt": "soon", "extra": true }
        """#
        let doc = try UILiveDocument.decode(Data(json.utf8))
        let a = try XCTUnwrap(doc.activity)
        XCTAssertEqual(a.title.count, 80)
        XCTAssertEqual(a.icon, "timer")
        XCTAssertNil(a.color)
        XCTAssertNil(a.timer, "both since and until")
        XCTAssertNil(a.sound)
        XCTAssertEqual(a.volume, 1)
        XCTAssertEqual(a.actions.map(\.id), ["c", "d", "e"], "bad path, GET and a repeated id are left out; at most three")
        XCTAssertNil(a.open)
        XCTAssertEqual(doc.alerts.map(\.id), ["ok"])
        XCTAssertEqual(doc.alerts[0].sound, true)
        XCTAssertEqual(doc.alerts[0].actions, false)
        XCTAssertNil(doc.refreshAt)
    }

    func testNullActivityNothingAndBrokenDocumentsFail() throws {
        XCTAssertNil(try UILiveDocument.decode(Data(#"{"version": 1, "activity": null}"#.utf8)).activity)
        XCTAssertNil(try UILiveDocument.decode(Data(#"{"version": 1}"#.utf8)).activity)
        XCTAssertThrowsError(try UILiveDocument.decode(Data("[1]".utf8)))
        XCTAssertThrowsError(try UILiveDocument.decode(Data("not json".utf8)))
        XCTAssertThrowsError(try UILiveDocument.decode(Data(#"{"version": 1, "activity": {"title": "no id"}}"#.utf8)))
        XCTAssertThrowsError(try UILiveDocument.decode(Data(#"{"version": 1, "activity": 3}"#.utf8)))
        let big = #"{"version": 1, "activity": {"id": "a", "title": "T", "actions": [{"id": "x", "label": "X", "path": "/x", "body": "\#(String(repeating: "y", count: 5000))"}]}}"#
        XCTAssertThrowsError(try UILiveDocument.decode(Data(big.utf8))) { XCTAssertEqual($0 as? UILiveDocument.Failure, .activityTooLarge) }
        XCTAssertTrue(try UILiveDocument.decode(Data(#"{"version": 2}"#.utf8)).isNewer)
    }

    func testTimerIntervalsAndProgress() {
        let now = 1_800_000_000_000.0
        let down = UILiveTimer(countdown: true, at: now + 600_000, running: true, total: 1_500_000)
        XCTAssertEqual(down.interval(now: now)?.start, now - 900_000)
        XCTAssertEqual(down.interval(now: now)?.end, now + 600_000)
        XCTAssertEqual(down.progress(now: now)!, 0.6, accuracy: 1e-9)
        XCTAssertEqual(down.end, now + 600_000)
        XCTAssertNil(UILiveTimer(countdown: true, at: now - 1, running: true).interval(now: now), "an ended countdown")
        let paused = UILiveTimer(countdown: true, at: now, running: false, base: 300_000, total: 1_500_000)
        XCTAssertNil(paused.interval(now: now))
        XCTAssertNil(paused.end)
        XCTAssertEqual(paused.progress(now: now)!, 0.8, accuracy: 1e-9)
        let up = UILiveTimer(countdown: false, at: now - 60_000, running: true, base: 30_000)
        XCTAssertEqual(up.interval(now: now)?.start, now - 90_000)
        XCTAssertNil(up.progress(now: now), "no total")
    }

    func testAlertPlanReplacesTheExtensionsAlertsOnly() throws {
        let doc = try UILiveDocument.decode(Data(Self.sample.utf8))
        let pending = ["live.sample.end-old", "live.samplex.end", "live.other.a", "photos.backup"]
        let plan = UILiveAlertPlan(document: doc, ext: "sample", now: 1765012000000, pending: pending)
        XCTAssertEqual(plan.remove, ["live.sample.end-old"])
        XCTAssertEqual(plan.add.map(\.identifier), ["live.sample.end-3f9a"])
        XCTAssertEqual(plan.add[0].category, "live.sample")
        XCTAssertEqual(plan.category?.id, "live.sample")
        XCTAssertEqual(plan.category?.controls.map(\.id), ["pause", "skip"])
        // an alert whose instant passed is skipped; nothing ahead: no category either
        let later = UILiveAlertPlan(document: doc, ext: "sample", now: 1765012345000, pending: [])
        XCTAssertTrue(later.add.isEmpty)
        XCTAssertNil(later.category)
        // no activity: an alert with `actions` has no controls to carry
        var bare = doc
        bare.activity = nil
        let plain = UILiveAlertPlan(document: bare, ext: "sample", now: 0, pending: [])
        XCTAssertNil(plain.add[0].category)
        XCTAssertEqual(UILiveAlertPlan.extensionID(ofCategory: "live.sample", known: ["other", "sample"]), "sample")
    }

    func testRingFractionFollowsTheDigits() {
        let now = 1_800_000_000_000.0
        // a countdown with 10:00.4 left of 25:00: the digits show 10:01, so the arc is 601/1500
        let down = UITimerSpec(countdown: true, at: now + 600_400, running: true)
        XCTAssertEqual(UITimerRing.fraction(down, now: now, total: 1_500_000), 601.0 / 1500, accuracy: 1e-12)
        XCTAssertEqual(UITimerRing.fraction(down, now: now, total: 1_500_000, show: .elapsed), 1 - 601.0 / 1500, accuracy: 1e-12)
        XCTAssertEqual(UITimerRing.fraction(down, now: now, total: .infinity), 0)
        XCTAssertEqual(UITimerRing.fraction(down, now: now, total: nil), 0)
        // sizes
        XCTAssertEqual(UITimerRing.side(width: nil, height: nil, offered: 390), 280)
        XCTAssertEqual(UITimerRing.side(width: nil, height: nil, offered: 200), 200)
        XCTAssertEqual(UITimerRing.side(width: 320, height: 100, offered: 200), 320)
        XCTAssertEqual(UITimerRing.side(width: nil, height: 150, offered: 390), 150)
        XCTAssertEqual(UITimerRing.strokeWidth(nil), 8)
        XCTAssertEqual(UITimerRing.strokeWidth(100), 40)
        XCTAssertEqual(UITimerRing.strokeWidth(0), 1)
    }

    /// `timers.ring` in vectors.json (revision 4).
    func testRingVectors() throws {
        let doc = try JSON.parse(Fixtures.data("ui", "vectors.json"))
        let cases = doc["timers"]["ring"]["cases"].list ?? []
        XCTAssertGreaterThanOrEqual(cases.count, 23)
        var failures: [String] = []
        for c in cases {
            let spec = UITimerSpec(countdown: c["spec"]["countdown"].bool ?? false, at: c["spec"]["at"].number, running: c["spec"]["running"].bool ?? true, base: c["spec"]["base"].number ?? 0)
            let show = UITimerRing.Show(rawValue: c["show"].string ?? "remaining") ?? .remaining
            let got = UITimerRing.fraction(spec, now: c["now"].number ?? 0, total: c["total"].number, show: show)
            let want = c["expect"].number ?? -1
            if abs(got - want) > 1e-9 { failures.append("\(c["name"].string ?? ""): \(got), wanted \(want)") }
        }
        XCTAssertTrue(failures.isEmpty, failures.joined(separator: "\n"))
    }

    func testAmbientShiftAndDim() {
        XCTAssertEqual(UIAmbient.shiftCycle.count, 8)
        for p in UIAmbient.shiftCycle { XCTAssertLessThanOrEqual((p.x * p.x + p.y * p.y).squareRoot(), 6.0001) }
        // every step differs from the one before, and the cycle comes back to the centre after eight minutes
        for i in 0..<8 { XCTAssertFalse(UIAmbient.shiftCycle[i] == UIAmbient.shiftCycle[(i + 1) % 8]) }
        let t0 = 8.0 * 60_000 * 1_000_000
        XCTAssertTrue(UIAmbient.shift(at: t0) == (0, 0))
        XCTAssertTrue(UIAmbient.shift(at: t0 + 59_999) == (0, 0))
        XCTAssertTrue(UIAmbient.shift(at: t0 + 60_000) == (4, -4))
        XCTAssertTrue(UIAmbient.shift(at: t0 + 8 * 60_000) == (0, 0))
        XCTAssertEqual(UIAmbient.nextShift(after: t0 + 10), t0 + 60_000)
        XCTAssertNil(UIAmbient.dimSeconds(0))
        XCTAssertNil(UIAmbient.dimSeconds(nil))
        XCTAssertEqual(UIAmbient.dimSeconds(3), 10)
        XCTAssertEqual(UIAmbient.dimSeconds(30), 30)
        XCTAssertEqual(UIAmbient.dimSeconds(99999), 3600)
    }

    func testDocumentKeepsAmbient() throws {
        let doc = try UIScreenDocument(json: try JSON.parse(#"{"version": 1, "ambient": {"dim": 60}, "body": {"type": "text", "text": "x"}}"#))
        XCTAssertEqual(doc.ambient?["dim"], .number(60))
        XCTAssertNil(try UIScreenDocument(json: try JSON.parse(#"{"version": 1, "body": {"type": "text", "text": "x"}}"#)).ambient)
        if let data = try? Fixtures.data("ui", "examples/ambient.json") {
            let ambient = try UIScreenDocument(json: try JSON.parse(data), size: data.count)
            XCTAssertNotNil(ambient.ambient)
        }
    }

    func testAllowNotificationsAnswersItsThen() async throws {
        try await UIDocumentTests.main {
            let host = UIDocumentTests.FakeHost()
            let json = #"{"do": "allowNotifications", "then": {"do": "set", "state": "granted", "value": "=result.body.granted"}}"#
            await UIActionRunner(host: host).run(UIScreenAction.list(try JSON.parse(json)), scope: DictScope([:]))
            XCTAssertEqual(host.state["granted"], .bool(true))
            host.notificationsGranted = false
            await UIActionRunner(host: host).run(UIScreenAction.list(try JSON.parse(json)), scope: DictScope([:]))
            XCTAssertEqual(host.state["granted"], .bool(false))
        }
    }
}

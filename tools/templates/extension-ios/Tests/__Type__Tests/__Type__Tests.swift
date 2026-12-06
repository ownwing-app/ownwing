import XCTest
@testable import __Type__Core

/// The Swift models read what the server answers: the fixtures in `contract/` (shared with the
/// server's own tests, which check a real answer has exactly their keys).
final class __Type__Tests: XCTestCase {
    static func fixture(_ name: String) throws -> Data {
        // …/extensions/__id__/ios/Tests/__Type__Tests/__Type__Tests.swift → extensions/__id__/contract
        var u = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { u.deleteLastPathComponent() }
        return try Data(contentsOf: u.appendingPathComponent("contract").appendingPathComponent(name))
    }

    func testStateDecodes() throws {
        let state = try JSONDecoder().decode(Snapshot.self, from: Self.fixture("__id__.json"))
        XCTAssertEqual(state.timer.phase, "focus")
        XCTAssertTrue(state.timer.running)
        XCTAssertEqual(state.tasks.count, 2)
        XCTAssertEqual(state.tasks.first?.title, "Write the report")
        XCTAssertEqual(state.tasks.first?.id, state.timer.taskId)
        XCTAssertNil(state.tasks.first?.completedAt)
        XCTAssertTrue(state.tasks[1].completed)
        XCTAssertEqual(state.today.goal, 8)
        // the time left comes from the server's endsAt; paused or idle, from its answer
        let end = Date(timeIntervalSince1970: (state.timer.endsAt ?? 0) / 1000)
        XCTAssertEqual(state.remaining(at: end.addingTimeInterval(-60)), 60, accuracy: 0.001)
        XCTAssertEqual(state.remaining(at: end.addingTimeInterval(60)), 0)
    }

    func testSignInAnswerDecodes() throws {
        struct Answer: Decodable { let ok: Bool; let session: String; let expiresIn: Int }
        let a = try JSONDecoder().decode(Answer.self, from: Self.fixture("auth-phone.json"))
        XCTAssertTrue(a.ok)
        XCTAssertFalse(a.session.isEmpty)
        XCTAssertLessThanOrEqual(a.expiresIn, 86400)
    }

    func testTimerOpsAndSafeIds() {
        XCTAssertEqual(TimerOp.allCases.map(\.rawValue), ["start", "pause", "resume", "skip", "reset"])
        XCTAssertEqual(__Type__API.safe("Lp4s/../N6"), "Lp4sN6")
    }
}

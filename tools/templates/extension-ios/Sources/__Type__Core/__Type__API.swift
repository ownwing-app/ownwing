import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

/// One task: the shape of `contract/__id__.json`'s `tasks` (the server's `Task`, src/storage.ts). It starts
/// as Pomodoro's (the example this extension was made from): replace it with your own data, on both
/// sides, in the same commit.
public struct TaskItem: Codable, Identifiable, Hashable, Sendable {
    public let id: String
    public let title: String
    /// Rounds it should take, and rounds done.
    public let estimate: Int
    public let done: Int
    public let completed: Bool
    public let notes: String
    /// Epoch milliseconds, as the server writes them.
    public let createdAt: Double
    public let completedAt: Double?
}

/// The timer, settled by the server up to `now` (`phase`: focus, short or long; `status`: idle, running or paused).
public struct TimerState: Codable, Hashable, Sendable {
    public let phase: String
    public let status: String
    public let endsAt: Double?
    /// Milliseconds left in this phase, and its whole length.
    public let remaining: Double
    public let total: Double
    public let round: Int
    public let taskId: String?

    public var running: Bool { status == "running" }
}

/// Today against the daily goal.
public struct Today: Codable, Hashable, Sendable {
    public let pomodoros: Int
    public let focusMinutes: Int
    public let goal: Int
}

/// `GET /api/state`: everything a screen draws, the answer of every write too.
public struct Snapshot: Codable, Sendable {
    /// The server's clock (epoch milliseconds) when it answered.
    public let now: Double
    public let timer: TimerState
    public let tasks: [TaskItem]
    public let today: Today

    /// What is left of the running phase at `date`, from the server's own `endsAt` (paused: as it answered).
    public func remaining(at date: Date) -> TimeInterval {
        guard timer.running, let endsAt = timer.endsAt else { return timer.remaining / 1000 }
        return max(0, endsAt / 1000 - date.timeIntervalSince1970)
    }
}

/// What the timer can be told (`POST /api/timer/<op>`).
public enum TimerOp: String, CaseIterable, Sendable {
    case start, pause, resume, skip, reset
}

/// __Name__'s server (extensions/__id__, contract/README.md). Sign-in is OwnWing ID: the app's
/// five-minute OwnWing token becomes this server's own session, a bearer kept in the keychain.
/// Every write carries `X-OwnWing-UI: 1` (the server refuses one without it) and answers the new state.
public struct __Type__API: Sendable {
    public let client: APIClient
    public init(client: APIClient) { self.client = client }

    static let write = ["X-OwnWing-UI": "1", "Content-Type": "application/json"]

    /// `POST /api/auth/phone {token, deviceName}` → `{ok, session}`: the session is the credential.
    public func signIn(ownwingToken: String, deviceName: String) async throws {
        struct Body: Encodable { let token: String; let deviceName: String }
        struct Answer: Decodable { let ok: Bool; let session: String?; let error: String? }
        let body = try JSONEncoder().encode(Body(token: ownwingToken, deviceName: deviceName))
        let (data, http) = try await client.raw("POST", "/api/auth/phone", body: body, headers: Self.write, answerErrors: true)
        let a = try client.decode(Answer.self, from: data)
        guard a.ok, let session = a.session else {
            let msg = a.error ?? t("__key__.ios.api.no_session", "__Name__ didn't start a session.")
            throw http.statusCode == 401 || http.statusCode == 403 ? APIError.unauthorized(msg) : APIError.server(status: http.statusCode, message: msg)
        }
        await client.setCredential(.bearer(session))
    }

    /// Ends this phone's session on the server, then forgets it.
    public func signOut() async {
        _ = try? await client.raw("DELETE", "/api/session", headers: Self.write)
        await client.setCredential(nil)
    }

    /// Days are counted in the phone's time zone.
    var zone: [URLQueryItem] { [URLQueryItem(name: "tz", value: TimeZone.current.identifier)] }

    public func state() async throws -> Snapshot {
        try await client.get("/api/state", query: zone)
    }

    @discardableResult
    func write(_ method: String, _ path: String, _ body: (any Encodable)? = nil) async throws -> Snapshot {
        let data = try body.map { try JSONEncoder().encode($0) } ?? Data("{}".utf8)
        let (answer, _) = try await client.raw(method, path, query: zone, body: data, headers: Self.write)
        return try client.decode(Snapshot.self, from: answer)
    }

    @discardableResult
    public func timer(_ op: TimerOp) async throws -> Snapshot {
        try await write("POST", "/api/timer/\(op.rawValue)")
    }

    @discardableResult
    public func addTask(title: String, estimate: Int) async throws -> Snapshot {
        struct Body: Encodable { let title: String; let estimate: Int }
        return try await write("POST", "/api/tasks", Body(title: title, estimate: estimate))
    }

    @discardableResult
    public func complete(id: String, _ done: Bool = true) async throws -> Snapshot {
        try await write("POST", "/api/tasks/\(Self.safe(id))/\(done ? "complete" : "uncomplete")")
    }

    @discardableResult
    public func remove(id: String) async throws -> Snapshot {
        try await write("DELETE", "/api/tasks/\(Self.safe(id))")
    }

    static func safe(_ id: String) -> String { id.filter { $0.isLetter || $0.isNumber || $0 == "_" || $0 == "-" } }
}

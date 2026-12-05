import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

/// One thing in a list: the shape of `contract/__id__.json` (the server's `Link`, src/storage.ts).
/// Replace it with your own data, on both sides, in the same commit.
public struct Item: Codable, Identifiable, Hashable, Sendable {
    public let id: String
    public let title: String
    public let url: String
    public let addedBy: String
    /// ISO 8601 with milliseconds, as the server writes it.
    public let addedAt: String

    /// The address's host, for the row's second line.
    public var host: String { URL(string: url)?.host ?? url }
    public var date: Date? {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return f.date(from: addedAt)
    }
}

/// Who is asking, and whether their role lets them change the shared list (`edit`).
public struct Viewer: Codable, Hashable, Sendable {
    public let name: String
    public let username: String
    public let canEdit: Bool
}

/// `GET /api/links`: both lists.
public struct Lists: Codable, Sendable {
    public let viewer: Viewer
    public let shared: [Item]
    public let mine: [Item]
}

/// The shared list (editors change it) or the person's own (in their folder).
public enum ListKind: String, Codable, CaseIterable, Identifiable, Sendable {
    case shared, mine
    public var id: String { rawValue }
}

/// __Name__'s server (extensions/__id__, contract/README.md). Sign-in is OwnWing ID: the app's
/// five-minute OwnWing token becomes this server's own session, a bearer kept in the keychain.
public struct __Type__API: Sendable {
    public let client: APIClient
    public init(client: APIClient) { self.client = client }

    /// `POST /api/auth/phone {token, deviceName}` → `{ok, session}`: the session is the credential.
    public func signIn(ownwingToken: String, deviceName: String) async throws {
        struct Body: Encodable { let token: String; let deviceName: String }
        struct Answer: Decodable { let ok: Bool; let session: String?; let error: String? }
        let body = try JSONEncoder().encode(Body(token: ownwingToken, deviceName: deviceName))
        let (data, http) = try await client.raw("POST", "/api/auth/phone", body: body, answerErrors: true)
        let a = try client.decode(Answer.self, from: data)
        guard a.ok, let session = a.session else {
            let msg = a.error ?? t("__key__.ios.api.no_session", "__Name__ didn't start a session.")
            throw http.statusCode == 401 || http.statusCode == 403 ? APIError.unauthorized(msg) : APIError.server(status: http.statusCode, message: msg)
        }
        await client.setCredential(.bearer(session))
    }

    /// Ends this phone's session on the server, then forgets it.
    public func signOut() async {
        _ = try? await client.raw("DELETE", "/api/session")
        await client.setCredential(nil)
    }

    public func lists() async throws -> Lists {
        try await client.get("/api/links")
    }

    @discardableResult
    public func add(_ kind: ListKind, title: String, url: String) async throws -> Item {
        struct Body: Encodable { let title: String; let url: String }
        struct Answer: Decodable { let ok: Bool; let link: Item }
        let a: Answer = try await client.send("POST", "/api/links/\(kind.rawValue)", json: Body(title: title, url: url))
        return a.link
    }

    public func remove(_ kind: ListKind, id: String) async throws {
        let safe = id.filter { $0.isLetter || $0.isNumber || $0 == "_" || $0 == "-" }
        try await client.raw("DELETE", "/api/links/\(kind.rawValue)/\(safe)")
    }
}

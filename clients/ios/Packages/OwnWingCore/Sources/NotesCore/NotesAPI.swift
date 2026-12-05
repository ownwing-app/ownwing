import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

/// A locked note asked for while this session isn't unlocked (403 `{error, stepUp: true}`): the
/// phone asks Face ID (OwnWing ID's step-up), then `unlock`, then asks again.
public struct NotesLockedError: Error, LocalizedError, Sendable, Equatable {
    public let message: String
    public var errorDescription: String? { message }
}

/// Notes' API, the same one the web uses (packages/contracts/notes/README.md). Sign-in is OwnWing ID: an
/// OwnWing token (aud "notes") becomes a Notes session, sent as `Authorization: Bearer`. Every
/// change sends `X-Notes: 1` (the server's CSRF guard).
///
/// The web edits a note's Yjs document live; the phone has no Yjs (no Swift port): it sends its
/// blocks with the blocks it started from (`putBlocks(base:blocks:)`), and the server merges them
/// three-way into the document as Yjs operations, so what others changed elsewhere stays.
public struct NotesAPI: Sendable {
    public let client: APIClient
    public init(client: APIClient) { self.client = client }

    public static let guardHeader = ["X-Notes": "1"]

    // MARK: sign-in

    @discardableResult
    public func signIn(ownwingToken: String, deviceName: String? = nil) async throws -> NotesSession {
        struct Body: Encodable { let token: String; let deviceName: String? }
        let s: NotesSession = try await write("POST", "/api/auth/phone", Body(token: ownwingToken, deviceName: deviceName))
        await client.setCredential(.bearer(s.token))
        return s
    }

    public func signOut() async {
        _ = try? await client.raw("POST", "/api/logout", body: Data("{}".utf8), headers: Self.guardHeader)
        await client.setCredential(nil)
    }

    /// Unlocks this session's locked notes for a while, with a step-up token for "notes" (Face ID).
    public func unlock(stepUpToken: String) async throws {
        var h = Self.guardHeader
        h[OwnWingStepUp.header] = stepUpToken
        _ = try await client.raw("POST", "/api/unlock", body: Data("{}".utf8), headers: h)
    }

    // MARK: reading

    public func me() async throws -> NotesMe { try await client.get("/api/me") }

    public func folders() async throws -> [NotesFolder] {
        struct A: Decodable { let folders: [NotesFolder] }
        return try await (client.get("/api/folders") as A).folders
    }

    /// A list: a view (all, pinned, recent, trash, shared, locked), or a folder's notes, or a tag's.
    public func notes(view: NotesView = .all, folder: String? = nil, tag: String? = nil) async throws -> [NotesSummary] {
        struct A: Decodable { let notes: [NotesSummary] }
        var q = [URLQueryItem(name: "view", value: view.rawValue)]
        if let folder { q.append(.init(name: "folder", value: folder)) }
        if let tag { q.append(.init(name: "tag", value: tag)) }
        return try await (client.get("/api/notes", query: q) as A).notes
    }

    /// A whole note; a locked one throws `NotesLockedError` until the session is unlocked.
    public func note(_ id: String) async throws -> NotesNote {
        let (data, http) = try await client.raw("GET", "/api/notes/\(id)", answerErrors: true)
        try Self.check(data, http)
        return try client.decode(NotesNote.self, from: data)
    }

    public func tags() async throws -> [NotesTag] {
        struct A: Decodable { let tags: [NotesTag] }
        return try await (client.get("/api/tags") as A).tags
    }

    public func search(_ q: String, limit: Int = 50) async throws -> NotesSearch {
        try await client.get("/api/search", query: [.init(name: "q", value: q), .init(name: "limit", value: String(limit))])
    }

    public func versions(_ id: String) async throws -> [NotesVersion] {
        struct A: Decodable { let versions: [NotesVersion] }
        let (data, http) = try await client.raw("GET", "/api/notes/\(id)/versions", answerErrors: true)
        try Self.check(data, http)
        return try client.decode(A.self, from: data).versions
    }

    public func version(_ id: String, _ v: String) async throws -> NotesVersionContent {
        let (data, http) = try await client.raw("GET", "/api/notes/\(id)/versions/\(v)", answerErrors: true)
        try Self.check(data, http)
        return try client.decode(NotesVersionContent.self, from: data)
    }

    public func shares(_ kind: ShareKind, _ id: String) async throws -> NotesShares {
        try await client.get("/api/shares/\(kind.rawValue)/\(id)")
    }

    public enum ShareKind: String, Sendable { case note, folder }

    // MARK: changes

    /// A new note, empty or from blocks, in a folder (nil: at the top).
    public func create(folder: String?, blocks: [NotesBlock] = []) async throws -> NotesNote {
        struct Body: Encodable { let folder: String?; let blocks: [NotesBlock] }
        struct A: Decodable { let note: NotesNote }
        return try await (write("POST", "/api/notes", Body(folder: folder, blocks: blocks)) as A).note
    }

    /// Move (`folder: .some(nil)` = to the top), pin, lock. Answers the summary.
    public func change(_ id: String, folder: String?? = nil, pinned: Bool? = nil, locked: Bool? = nil) async throws -> NotesSummary {
        var body: [String: Any] = [:]
        if let folder { body["folder"] = folder ?? NSNull() }
        if let pinned { body["pinned"] = pinned }
        if let locked { body["locked"] = locked }
        struct A: Decodable { let note: NotesSummary }
        let (data, http) = try await client.raw("PATCH", "/api/notes/\(id)", body: try JSONSerialization.data(withJSONObject: body), headers: Self.guardHeader, answerErrors: true)
        try Self.check(data, http)
        return try client.decode(A.self, from: data).note
    }

    /// The phone's edit: what it started from (`base`) and what it has now; the server merges.
    public func putBlocks(_ id: String, base: [NotesBlock]?, blocks: [NotesBlock]) async throws -> NotesNote {
        let body = try JSONEncoder().encode(NotesMergeRequest(base: base, blocks: blocks))
        let (data, http) = try await client.raw("PUT", "/api/notes/\(id)/blocks", body: body, headers: Self.guardHeader, answerErrors: true)
        try Self.check(data, http)
        return try client.decode(NotesNote.self, from: data)
    }

    public func trash(_ id: String) async throws { _ = try await client.raw("POST", "/api/notes/\(id)/trash", body: Data("{}".utf8), headers: Self.guardHeader) }
    public func restore(_ id: String) async throws { _ = try await client.raw("POST", "/api/notes/\(id)/restore", body: Data("{}".utf8), headers: Self.guardHeader) }
    /// For good (a note in the trash).
    public func purge(_ id: String) async throws { _ = try await client.raw("DELETE", "/api/notes/\(id)", headers: Self.guardHeader) }

    public func emptyTrash() async throws -> Int {
        struct A: Decodable { let deleted: Int }
        let (data, _) = try await client.raw("DELETE", "/api/trash", headers: Self.guardHeader)
        return (try? client.decode(A.self, from: data).deleted) ?? 0
    }

    public func saveVersion(_ id: String) async throws {
        _ = try await client.raw("POST", "/api/notes/\(id)/versions", body: Data("{}".utf8), headers: Self.guardHeader)
    }

    /// Puts an earlier version back (the current text is kept as a version first).
    public func restoreVersion(_ id: String, _ v: String) async throws -> NotesNote {
        let (data, http) = try await client.raw("POST", "/api/notes/\(id)/versions/\(v)/restore", body: Data("{}".utf8), headers: Self.guardHeader, answerErrors: true)
        try Self.check(data, http)
        return try client.decode(NotesNote.self, from: data)
    }

    public func setShares(_ kind: ShareKind, _ id: String, grants: [NotesGrant]) async throws -> [NotesGrant] {
        struct Body: Encodable { let grants: [NotesGrant] }
        struct A: Decodable { let grants: [NotesGrant] }
        return try await (write("PUT", "/api/shares/\(kind.rawValue)/\(id)", Body(grants: grants)) as A).grants
    }

    public func createFolder(name: String, parent: String?) async throws -> NotesFolder {
        struct Body: Encodable { let name: String; let parent: String? }
        struct A: Decodable { let folder: NotesFolder }
        return try await (write("POST", "/api/folders", Body(name: name, parent: parent)) as A).folder
    }

    public func renameFolder(_ id: String, name: String) async throws -> NotesFolder {
        struct Body: Encodable { let name: String }
        struct A: Decodable { let folder: NotesFolder }
        return try await (write("PATCH", "/api/folders/\(id)", Body(name: name)) as A).folder
    }

    /// Its notes and folders go to the trash.
    public func deleteFolder(_ id: String) async throws {
        _ = try await client.raw("DELETE", "/api/folders/\(id)", headers: Self.guardHeader)
    }

    /// A picture or a file for a note (a scanned page, a photo).
    public func upload(note: String, data: Data, name: String, mime: String) async throws -> NotesAttachment {
        var h = Self.guardHeader
        h["Content-Type"] = mime
        h["X-Filename"] = name.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? "file"
        struct A: Decodable { let attachment: NotesAttachment }
        let (body, _) = try await client.raw("POST", "/api/attachments", query: [.init(name: "note", value: note)], body: data, headers: h)
        return try client.decode(A.self, from: body).attachment
    }

    // MARK: addresses

    public func attachmentURL(_ id: String) async -> URL { await client.url("/api/attachments/\(id)") }

    /// The note as Markdown or PDF (for the share sheet).
    public func exportURL(_ id: String, format: ExportFormat) async -> URL {
        await client.url("/api/notes/\(id)/export", query: [.init(name: "format", value: format.rawValue)])
    }

    public enum ExportFormat: String, Sendable { case md, pdf }

    /// The live socket of an open note (presence and "someone changed it").
    public func liveURL(_ id: String) async -> URL {
        let u = await client.url("/api/notes/\(id)/live")
        var c = URLComponents(url: u, resolvingAgainstBaseURL: false)
        c?.scheme = u.scheme == "http" ? "ws" : "wss"
        return c?.url ?? u
    }

    // MARK: helpers

    /// Throws for a 4xx body the client handed back: a locked note's `stepUp`, else the server's words.
    static func check(_ data: Data, _ http: HTTPURLResponse) throws {
        guard (400..<500).contains(http.statusCode) else { return }
        let message = APIClient.message(in: data) ?? HTTPURLResponse.localizedString(forStatusCode: http.statusCode)
        if http.statusCode == 401 { throw APIError.unauthorized(APIClient.message(in: data) ?? "") }
        if NotesRules.needsStepUp(status: http.statusCode, body: data) { throw NotesLockedError(message: message) }
        throw APIError.server(status: http.statusCode, message: message)
    }

    func write<T: Decodable>(_ method: String, _ path: String, _ body: some Encodable) async throws -> T {
        let (data, _) = try await client.raw(method, path, body: try JSONEncoder().encode(body), headers: Self.guardHeader)
        return try client.decode(T.self, from: data)
    }
}

/// The body of `PUT /api/notes/{id}/blocks`.
public struct NotesMergeRequest: Codable, Sendable, Equatable {
    public let base: [NotesBlock]?
    public let blocks: [NotesBlock]
    public init(base: [NotesBlock]?, blocks: [NotesBlock]) { self.base = base; self.blocks = blocks }
}

import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
#if canImport(CryptoKit)
import CryptoKit
#endif
import OwnWingCore

/// Files' API, the same one the web uses (packages/contracts/files/README.md). Sign-in is OwnWing ID: a Home
/// token (aud "files") becomes an Files session, sent as `Authorization: Bearer`. Every change sends
/// `X-Files: 1` (the server's CSRF guard).
public struct FilesAPI: Sendable {
    public let client: APIClient
    public init(client: APIClient) { self.client = client }

    static let guardHeader = ["X-Files": "1"]

    // MARK: sign-in

    /// A five-minute OwnWing token → an Files session (400 days, re-checked with OwnWing ID daily).
    @discardableResult
    public func signIn(ownwingToken: String) async throws -> FilesSession {
        let s: FilesSession = try await write("POST", "/api/auth/phone", ["token": ownwingToken])
        await client.setCredential(.bearer(s.token))
        return s
    }

    public func signOut() async {
        _ = try? await client.raw("POST", "/api/logout", body: Data("{}".utf8), headers: Self.guardHeader)
        await client.setCredential(nil)
    }

    // MARK: reading

    public func me() async throws -> FilesMe { try await client.get("/api/me") }

    /// A folder (`nil` = My Drive), every page of it.
    public func children(_ id: Int?) async throws -> FilesListing {
        let path = "/api/nodes/\(id.map(String.init) ?? "root")/children"
        var first: FilesListing = try await client.get(path, query: [.init(name: "limit", value: "2000")])
        while first.items.count < first.total {
            let next: FilesListing = try await client.get(path, query: [.init(name: "limit", value: "2000"), .init(name: "offset", value: String(first.items.count))])
            if next.items.isEmpty { break }
            first.items += next.items
        }
        return first
    }

    public func details(_ id: Int) async throws -> FilesDetails { try await client.get("/api/nodes/\(id)") }
    public func recent() async throws -> [FilesNode] { try await (client.get("/api/recent") as FilesItems).items }
    public func starred() async throws -> [FilesNode] { try await (client.get("/api/starred") as FilesItems).items }
    public func trash() async throws -> [FilesNode] { try await (client.get("/api/trash") as FilesItems).items }

    /// Names (any part, any case) and the words inside documents (P3), with the web's filters: a
    /// type, changed since (`after`), starred, a tag.
    public func search(_ q: String, kind: FilesKind? = nil, after: Date? = nil, starred: Bool = false, within: Int? = nil, tag: String? = nil) async throws -> [FilesNode] {
        var query = [URLQueryItem(name: "q", value: q)]
        if let tag, !tag.isEmpty { query.append(.init(name: "tag", value: tag)) }
        if let kind { query.append(.init(name: "type", value: kind.rawValue)) }
        if let after { query.append(.init(name: "after", value: String(Int64((after.timeIntervalSince1970 * 1000).rounded())))) }
        if starred { query.append(.init(name: "starred", value: "true")) }
        if let within { query.append(.init(name: "in", value: String(within))) }
        return try await (client.get("/api/search", query: query) as FilesItems).items
    }

    // MARK: changes

    /// A new folder; `keep`: take "name (2)" when the name is used, rather than refusing.
    public func mkdir(in parent: Int, name: String, keep: Bool = false) async throws -> FilesNode {
        struct Body: Encodable { let parent: Int; let name: String; let keep: Bool }
        struct Answer: Decodable { let node: FilesNode }
        let a: Answer = try await write("POST", "/api/nodes", Body(parent: parent, name: name, keep: keep))
        return a.node
    }

    /// Rename, star, colour or emoji (`.some(nil)` clears a colour or an emoji).
    public func change(_ id: Int, name: String? = nil, starred: Bool? = nil, color: String?? = nil, emoji: String?? = nil) async throws -> FilesNode {
        var body: [String: Any] = [:]
        if let name { body["name"] = name }
        if let starred { body["starred"] = starred }
        if let color { body["color"] = color ?? NSNull() }
        if let emoji { body["emoji"] = emoji ?? NSNull() }
        struct Answer: Decodable { let node: FilesNode }
        let (data, _) = try await client.raw("PATCH", "/api/nodes/\(id)", body: try JSONSerialization.data(withJSONObject: body), headers: Self.guardHeader)
        return try client.decode(Answer.self, from: data).node
    }

    /// Recent (`POST /api/nodes/{id}/opened`).
    public func opened(_ id: Int) async {
        _ = try? await client.raw("POST", "/api/nodes/\(id)/opened", body: Data("{}".utf8), headers: Self.guardHeader)
    }

    /// Moves items; a name already used there becomes "name (2)". Answers the moved items.
    public func move(_ ids: [Int], to parent: Int) async throws -> [FilesNode] {
        struct Body: Encodable { let ids: [Int]; let parent: Int }
        return try await (write("POST", "/api/nodes/move", Body(ids: ids, parent: parent)) as FilesItems).items
    }

    public func copy(_ ids: [Int], to parent: Int) async throws -> [FilesNode] {
        struct Body: Encodable { let ids: [Int]; let parent: Int }
        return try await (write("POST", "/api/nodes/copy", Body(ids: ids, parent: parent)) as FilesItems).items
    }

    public func trash(_ ids: [Int]) async throws {
        struct Body: Encodable { let ids: [Int] }
        let _: Empty = try await write("POST", "/api/nodes/trash", Body(ids: ids))
    }

    /// Back where they were (My Drive when that folder is gone or read-only).
    public func restore(_ ids: [Int]) async throws -> [FilesNode] {
        struct Body: Encodable { let ids: [Int] }
        return try await (write("POST", "/api/trash/restore", Body(ids: ids)) as FilesItems).items
    }

    /// Deletes a trashed item for good.
    public func purge(_ id: Int) async throws {
        _ = try await client.raw("DELETE", "/api/trash/\(id)", headers: Self.guardHeader)
    }

    /// Empties the trash; answers how many items left the NAS.
    public func emptyTrash() async throws -> Int {
        struct Answer: Decodable { let deleted: Int }
        let (data, _) = try await client.raw("DELETE", "/api/trash", headers: Self.guardHeader)
        return try client.decode(Answer.self, from: data).deleted
    }

    // MARK: files

    /// The file itself (Range and ETag; `download`: as an attachment).
    public func fileURL(_ node: FilesNode, download: Bool = false) async -> URL {
        await client.url("/api/files/\(node.id)", query: download ? [.init(name: "download", value: "1")] : [.init(name: "v", value: node.ver)])
    }

    public func thumbURL(_ node: FilesNode, _ size: FilesThumb) async -> URL {
        await client.url("/t/\(node.id)/\(size.rawValue)", query: [.init(name: "v", value: node.ver)])
    }

    /// The first `limit` bytes of a file (text previews).
    public func head(_ node: FilesNode, limit: Int) async throws -> Data {
        let (data, _) = try await client.raw("GET", "/api/files/\(node.id)", headers: ["Range": "bytes=0-\(max(0, limit - 1))"])
        return data
    }

    #if !canImport(FoundationNetworking)
    /// Downloads a file into `folder` under its own name (sharing, Save to Files, PDFs).
    public func download(_ node: FilesNode, into folder: URL, session: URLSession = .shared) async throws -> URL {
        try await fetch(await fileURL(node, download: true), as: node.name, into: folder, session: session)
    }

    /// Folders, or several items, as one ZIP (`GET /api/zip`, the web's "Download as ZIP"), saved
    /// into `folder` as `name`. Over the server's limits it answers 413 with a sentence to show.
    public func downloadZip(_ ids: [Int], as name: String, into folder: URL, session: URLSession = .shared) async throws -> URL {
        let url = await client.url("/api/zip", query: [.init(name: "ids", value: ids.map(String.init).joined(separator: ","))])
        return try await fetch(url, as: name, into: folder, session: session)
    }

    private func fetch(_ url: URL, as name: String, into folder: URL, session: URLSession) async throws -> URL {
        var req = URLRequest(url: url)
        for (k, v) in await client.authHeaders() { req.setValue(v, forHTTPHeaderField: k) }
        let (tmp, response) = try await session.download(for: req)
        guard let http = response as? HTTPURLResponse else { throw APIError.transport(t("ios.files.error.no_response", "No HTTP response")) }
        if http.statusCode == 401 { throw APIError.unauthorized("") }
        guard (200..<300).contains(http.statusCode) else {
            // the body is the server's `{error}` (a ZIP that is too big, say), saved where the file would be
            let body = (try? Data(contentsOf: tmp)) ?? Data()
            try? FileManager.default.removeItem(at: tmp)
            throw APIError.server(status: http.statusCode, message: APIClient.message(in: body) ?? HTTPURLResponse.localizedString(forStatusCode: http.statusCode))
        }
        let fm = FileManager.default
        try fm.createDirectory(at: folder, withIntermediateDirectories: true)
        let dest = folder.appendingPathComponent(FilesRules.safeFileName(name))
        try? fm.removeItem(at: dest)
        try fm.moveItem(at: tmp, to: dest)
        return dest
    }
    #endif

    // MARK: uploads (Photos' backup protocol: a manifest, then chunks with a digest)

    /// Starts an upload. `conflict`: "keep" (a taken name becomes "name (2)") or "replace" (the old
    /// file keeps its id and its content becomes an earlier version). `dirs`: folders to make under `parent` first.
    public func startUpload(parent: Int, name: String, size: Int64, mtime: Int64? = nil, dirs: [String] = [], conflict: String = "keep") async throws -> FilesUpload {
        struct Body: Encodable { let parent: Int; let name: String; let size: Int64; let mtime: Int64?; let dirs: [String]; let conflict: String }
        return try await write("POST", "/api/uploads", Body(parent: parent, name: name, size: size, mtime: mtime, dirs: dirs, conflict: conflict))
    }

    public func uploadStatus(_ id: String) async throws -> FilesUpload { try await client.get("/api/uploads/\(id)") }

    /// One chunk; the last one places the file and answers it.
    public func putChunk(_ id: String, _ n: Int, _ bytes: Data) async throws -> FilesChunkAnswer {
        var h = Self.guardHeader
        h["Content-Type"] = "application/octet-stream"
        if let d = FilesRules.digest(bytes) { h["Content-Digest"] = d }
        let (data, _) = try await client.raw("PUT", "/api/uploads/\(id)/\(n)", body: bytes, headers: h)
        return try client.decode(FilesChunkAnswer.self, from: data)
    }

    /// Folders made under `parent`, one inside the next (`dirs`), as a whole-folder upload does for a
    /// folder with nothing in it. Answers the deepest one.
    @discardableResult
    public func makeDirs(in parent: Int, _ dirs: [String]) async throws -> FilesNode {
        struct Body: Encodable { let parent: Int; let dirs: [String] }
        struct Answer: Decodable { let node: FilesNode }
        let a: Answer = try await write("POST", "/api/nodes", Body(parent: parent, dirs: dirs))
        return a.node
    }

    public func cancelUpload(_ id: String) async {
        _ = try? await client.raw("DELETE", "/api/uploads/\(id)", headers: Self.guardHeader)
    }

    // MARK: helpers

    func write<T: Decodable>(_ method: String, _ path: String, _ body: some Encodable) async throws -> T {
        let (data, _) = try await client.raw(method, path, body: try JSONEncoder().encode(body), headers: Self.guardHeader)
        return try client.decode(T.self, from: data)
    }
}

/// What the phone decides the same way the server and the web do (Foundation only, tested on Linux).
public enum FilesRules {
    /// A name people may give (the server's `names::clean`): `nil` when fine, else why not.
    public static func problem(with name: String) -> String? {
        let n = name.precomposedStringWithCanonicalMapping.trimmingCharacters(in: .whitespacesAndNewlines)
        if n.isEmpty { return t("ios.files.name.empty", "Give it a name.") }
        if n == "." || n == ".." { return t("ios.files.name.reserved", "That name is reserved.") }
        if n.contains("/") || n.contains("\\") { return t("ios.files.name.slash", "A name can't contain / or \\.") }
        if n.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }) { return t("ios.files.name.control", "A name can't contain control characters.") }
        if n.utf8.count > 255 { return t("ios.files.name.long", "That name is too long.") }
        return nil
    }

    public static func clean(_ name: String) -> String {
        name.precomposedStringWithCanonicalMapping.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// At My Drive's top, names starting with . # @ belong to the NAS (`.files`, `#recycle`).
    public static func hiddenAtTop(_ name: String) -> Bool {
        guard let c = clean(name).first else { return false }
        return c == "." || c == "#" || c == "@"
    }

    /// Can't be renamed, moved or trashed in Files: read-only (a read-only app folder), or an app's own
    /// top folder (`Photos`, an extension's), which keeps its name and place (the web's `fixed`).
    public static func fixed(_ n: FilesNode) -> Bool {
        n.readonly || (n.parent == 1 && n.folder && n.app != nil)
    }

    /// The part of a name selected for renaming: the name without its extension, as in Finder.
    public static func stem(_ name: String, folder: Bool) -> String {
        guard !folder, let dot = name.lastIndex(of: "."), dot > name.startIndex else { return name }
        let ext = name[name.index(after: dot)...]
        guard !ext.isEmpty, ext.count <= 9 else { return name }
        return String(name[..<dot])
    }

    /// How many chunks a file of `size` bytes takes (an empty file is one empty chunk).
    public static func chunks(size: Int64, chunk: Int64) -> Int {
        guard chunk > 0 else { return 1 }
        return size == 0 ? 1 : Int((size + chunk - 1) / chunk)
    }

    /// The byte range of chunk `n`.
    public static func range(of n: Int, size: Int64, chunk: Int64) -> Range<Int64> {
        let start = Int64(n) * chunk
        return start..<min(size, start + chunk)
    }

    /// `Content-Digest: sha-256=:<base64>:` (only where CryptoKit is; the server takes chunks without one).
    public static func digest(_ bytes: Data) -> String? {
        #if canImport(CryptoKit)
        return "sha-256=:\(Data(SHA256.hash(data: bytes)).base64EncodedString()):"
        #else
        return nil
        #endif
    }

    /// A file name safe on this phone (a name from the NAS can't climb out of a temp folder).
    public static func safeFileName(_ name: String) -> String {
        let s = name.replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: ":", with: "_")
        return s.isEmpty || s == "." || s == ".." ? "file" : s
    }

    /// Where a listed item is, for a row's second line: its folder, "My Drive", or a trashed folder.
    public static func whereLabel(_ n: FilesNode) -> String? {
        switch n.folderName {
        case .none: return nil
        case .some(.none): return t("ios.files.row.in_trashed", "In a trashed folder")
        case .some(.some(let f)): return f
        }
    }

    /// Storage as the web's Settings shows it: what is used of what there is.
    public static func storageLine(_ s: FilesMe.Storage) -> (used: Int64, of: Int64) {
        let used = s.used + s.trash
        return (used, s.quota ?? (used + s.diskFree))
    }
}

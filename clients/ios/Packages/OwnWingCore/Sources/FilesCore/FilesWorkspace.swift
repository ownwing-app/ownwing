import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

// Files phase 3 (packages/contracts/files/README.md § Phase 3): earlier versions, comments, tags, the words
// inside documents in search, light Office previews, text saved in place, the Vault. The same
// endpoints the web uses.

/// An earlier version of a file (`versions.json` items).
public struct FilesVersion: Codable, Sendable, Identifiable, Hashable {
    public let id: Int
    public let size: Int64
    /// the content's last change, ms
    public let mtime: Int64
    /// when it was replaced and kept, ms
    public let created: Int64
    public let by: String?
    /// the tool that did it for them ("Claude Code"), when a coding agent replaced the file
    public let via: String?
    /// kept forever
    public var keep: Bool

    public var modified: Date { Date(timeIntervalSince1970: Double(mtime) / 1000) }
    public var replaced: Date { Date(timeIntervalSince1970: Double(created) / 1000) }
}

/// `GET /api/nodes/{id}/versions`.
public struct FilesVersions: Codable, Sendable {
    public let items: [FilesVersion]
    /// how long a version not kept forever stays
    public let keepDays: Int
    public let max: Int
}

/// A comment (`comments.json` items).
public struct FilesComment: Codable, Sendable, Identifiable, Hashable {
    public struct Author: Codable, Sendable, Hashable {
        public let sub: String
        public let name: String
        public let username: String
    }
    public let id: Int
    public let body: String
    /// ms
    public let created: Int64
    public let author: Author
    /// written by the person asking: they may delete it
    public let mine: Bool

    public var date: Date { Date(timeIntervalSince1970: Double(created) / 1000) }
}

/// One of the person's tags and how many items carry it (`tags.json` items).
public struct FilesTagCount: Codable, Sendable, Hashable, Identifiable {
    public let tag: String
    public let count: Int
    public var id: String { tag.lowercased() }
}

/// A run of text in an Office preview.
public struct FilesRun: Codable, Sendable, Hashable {
    public let text: String
    public let bold: Bool
    public let italic: Bool

    enum CodingKeys: String, CodingKey { case text, bold, italic }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        text = try c.decodeIfPresent(String.self, forKey: .text) ?? ""
        bold = try c.decodeIfPresent(Bool.self, forKey: .bold) ?? false
        italic = try c.decodeIfPresent(Bool.self, forKey: .italic) ?? false
    }
    public func encode(to e: Encoder) throws {
        var c = e.container(keyedBy: CodingKeys.self)
        try c.encode(text, forKey: .text)
        if bold { try c.encode(true, forKey: .bold) }
        if italic { try c.encode(true, forKey: .italic) }
    }
}

/// A block of an Office preview: a heading, a paragraph, a list item or a table. A kind a newer
/// server adds reads as `.unknown` (skipped), never failing the whole preview.
public enum FilesBlock: Codable, Sendable, Hashable {
    case heading(level: Int, runs: [FilesRun])
    case paragraph(runs: [FilesRun])
    case item(ordered: Bool, level: Int, runs: [FilesRun])
    case table(rows: [[String]])
    case unknown

    enum CodingKeys: String, CodingKey { case type, level, runs, ordered, rows }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        let runs = (try? c.decodeIfPresent([FilesRun].self, forKey: .runs)) ?? []
        switch try c.decodeIfPresent(String.self, forKey: .type) {
        case "heading": self = .heading(level: (try? c.decodeIfPresent(Int.self, forKey: .level)) ?? 1, runs: runs)
        case "paragraph": self = .paragraph(runs: runs)
        case "item": self = .item(ordered: (try? c.decodeIfPresent(Bool.self, forKey: .ordered)) ?? false, level: (try? c.decodeIfPresent(Int.self, forKey: .level)) ?? 0, runs: runs)
        case "table": self = .table(rows: (try? c.decodeIfPresent([[String]].self, forKey: .rows)) ?? [])
        default: self = .unknown
        }
    }

    public func encode(to e: Encoder) throws {
        var c = e.container(keyedBy: CodingKeys.self)
        switch self {
        case .heading(let level, let runs):
            try c.encode("heading", forKey: .type); try c.encode(level, forKey: .level); try c.encode(runs, forKey: .runs)
        case .paragraph(let runs):
            try c.encode("paragraph", forKey: .type); try c.encode(runs, forKey: .runs)
        case .item(let ordered, let level, let runs):
            try c.encode("item", forKey: .type); try c.encode(ordered, forKey: .ordered); try c.encode(level, forKey: .level); try c.encode(runs, forKey: .runs)
        case .table(let rows):
            try c.encode("table", forKey: .type); try c.encode(rows, forKey: .rows)
        case .unknown:
            try c.encode("unknown", forKey: .type)
        }
    }

    /// Its plain text (a heading, paragraph or item).
    public var text: String {
        switch self {
        case .heading(_, let r), .paragraph(let r), .item(_, _, let r): r.map(\.text).joined()
        case .table(let rows): rows.map { $0.joined(separator: "\t") }.joined(separator: "\n")
        case .unknown: ""
        }
    }
}

/// The light Office preview (`preview-docx.json`, `preview-xlsx.json`, `preview-pptx.json`).
public struct FilesOfficePreview: Codable, Sendable {
    public struct Sheet: Codable, Sendable, Hashable {
        public let name: String
        public let rows: [[String]]
        public let totalRows: Int
    }
    public struct Picture: Codable, Sendable, Hashable {
        public let name: String
        /// the picture's address on the server (`/api/nodes/{id}/preview/media?name=`)
        public let url: String?
    }
    public struct Slide: Codable, Sendable, Hashable, Identifiable {
        public let n: Int
        public let title: String?
        public let blocks: [FilesBlock]
        public let images: [Picture]
        public var id: Int { n }
    }
    /// doc | sheet | slides
    public let kind: String
    /// docx xlsx pptx odt ods odp
    public let format: String
    public let blocks: [FilesBlock]
    public let sheets: [Sheet]
    public let slides: [Slide]
    /// the preview shows the beginning only
    public let truncated: Bool

    enum CodingKeys: String, CodingKey { case kind, format, blocks, sheets, slides, truncated }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        kind = try c.decodeIfPresent(String.self, forKey: .kind) ?? "doc"
        format = try c.decodeIfPresent(String.self, forKey: .format) ?? ""
        blocks = (try? c.decodeIfPresent([FilesBlock].self, forKey: .blocks)) ?? []
        sheets = (try? c.decodeIfPresent([Sheet].self, forKey: .sheets)) ?? []
        slides = (try? c.decodeIfPresent([Slide].self, forKey: .slides)) ?? []
        truncated = try c.decodeIfPresent(Bool.self, forKey: .truncated) ?? false
    }
}

/// `GET /api/nodes/{id}/preview`.
public struct FilesPreviewAnswer: Codable, Sendable {
    public let node: FilesNode
    public let preview: FilesOfficePreview
}

/// `GET /api/vault`: the Vault's folder (or none yet) and whether this session has it open.
public struct FilesVault: Codable, Sendable {
    public let node: FilesNode?
    public let open: Bool
    /// ms
    public let until: Int64?
    public let openMinutes: Int

    public var untilDate: Date? { until.map { Date(timeIntervalSince1970: Double($0) / 1000) } }
}

/// A search hit's passage, split into plain and matched parts (the server marks a match with
/// U+0002 … U+0003), so a row can bold what matched.
public enum FilesSnippet {
    public struct Part: Sendable, Hashable {
        public let text: String
        public let hit: Bool
    }

    public static func parts(_ s: String) -> [Part] {
        var out: [Part] = []
        var cur = ""
        var hit = false
        for ch in s {
            if ch == "\u{2}" || ch == "\u{3}" {
                if !cur.isEmpty { out.append(Part(text: cur, hit: hit)) }
                cur = ""
                hit = ch == "\u{2}"
            } else {
                cur.append(ch)
            }
        }
        if !cur.isEmpty { out.append(Part(text: cur, hit: hit)) }
        return out
    }

    /// The passage without its marks.
    public static func plain(_ s: String) -> String { parts(s).map(\.text).joined() }
}

/// What the phone decides the same way the server does about P3 (tested on Linux).
public enum FilesWorkspaceRules {
    /// The Office kinds the server previews.
    public static func hasOfficePreview(_ n: FilesNode) -> Bool {
        guard !n.folder, let ext = n.name.split(separator: ".").last?.lowercased(), n.name.contains(".") else { return false }
        return ["docx", "xlsx", "pptx", "odt", "ods", "odp"].contains(ext)
    }

    /// Text, Markdown and code are edited in place (5 MB at most; the viewer reads the first 1 MB).
    public static func editable(_ n: FilesNode) -> Bool {
        (n.kind == .text || n.kind == .code) && !n.readonly && !n.isTrashed && n.size <= 1 << 20
    }

    /// A tag as the server keeps it (trimmed, 1 to 40 characters), or nil.
    public static func cleanTag(_ tag: String) -> String? {
        let t = tag.unicodeScalars.filter { !CharacterSet.controlCharacters.contains($0) }
        let s = String(String.UnicodeScalarView(t)).trimmingCharacters(in: .whitespacesAndNewlines)
        return s.isEmpty || s.count > 40 ? nil : s
    }

    /// `tags` with `tag` added (once, ignoring case) or removed.
    public static func adding(_ tag: String, to tags: [String]) -> [String] {
        guard let t = cleanTag(tag), !tags.contains(where: { $0.caseInsensitiveCompare(t) == .orderedSame }) else { return tags }
        return tags + [t]
    }
}

public extension FilesAPI {
    // MARK: versions

    func versions(_ id: Int) async throws -> FilesVersions { try await client.get("/api/nodes/\(id)/versions") }

    func keepVersion(_ id: Int, _ vid: Int, keep: Bool) async throws {
        struct Body: Encodable { let keep: Bool }
        _ = try await client.raw("PATCH", "/api/nodes/\(id)/versions/\(vid)", body: try JSONEncoder().encode(Body(keep: keep)), headers: Self.guardHeader)
    }

    func deleteVersion(_ id: Int, _ vid: Int) async throws {
        _ = try await client.raw("DELETE", "/api/nodes/\(id)/versions/\(vid)", headers: Self.guardHeader)
    }

    /// Puts a version back; what was there becomes a version itself.
    func restoreVersion(_ id: Int, _ vid: Int) async throws -> FilesNode {
        struct Answer: Decodable { let node: FilesNode }
        let (data, _) = try await client.raw("POST", "/api/nodes/\(id)/versions/\(vid)/restore", body: Data("{}".utf8), headers: Self.guardHeader)
        return try client.decode(Answer.self, from: data).node
    }

    func versionURL(_ id: Int, _ vid: Int) async -> URL { await client.url("/api/nodes/\(id)/versions/\(vid)/file") }

    // MARK: text saved in place

    /// Saves a text over the file (it keeps the old text as a version). 409: it changed since `node.ver`.
    func saveText(_ node: FilesNode, _ text: String) async throws -> FilesNode {
        struct Answer: Decodable { let node: FilesNode }
        var h = Self.guardHeader
        h["Content-Type"] = "text/plain; charset=utf-8"
        h["If-Match"] = "\"\(node.ver)\""
        let (data, _) = try await client.raw("PUT", "/api/nodes/\(node.id)/content", body: Data(text.utf8), headers: h)
        return try client.decode(Answer.self, from: data).node
    }

    // MARK: comments

    func comments(_ id: Int) async throws -> [FilesComment] {
        struct Answer: Decodable { let items: [FilesComment] }
        return try await (client.get("/api/nodes/\(id)/comments") as Answer).items
    }

    func addComment(_ id: Int, _ body: String) async throws -> FilesComment {
        struct Body: Encodable { let body: String }
        struct Answer: Decodable { let comment: FilesComment }
        return try await (write("POST", "/api/nodes/\(id)/comments", Body(body: body)) as Answer).comment
    }

    func deleteComment(_ id: Int, _ cid: Int) async throws {
        _ = try await client.raw("DELETE", "/api/nodes/\(id)/comments/\(cid)", headers: Self.guardHeader)
    }

    // MARK: tags

    func tags() async throws -> [FilesTagCount] {
        struct Answer: Decodable { let items: [FilesTagCount] }
        return try await (client.get("/api/tags") as Answer).items
    }

    /// Sets all of an item's tags.
    func setTags(_ id: Int, _ tags: [String]) async throws -> FilesNode {
        struct Body: Encodable { let tags: [String] }
        struct Answer: Decodable { let node: FilesNode }
        return try await (write("PUT", "/api/nodes/\(id)/tags", Body(tags: tags)) as Answer).node
    }

    // MARK: Office previews

    func officePreview(_ node: FilesNode) async throws -> FilesOfficePreview {
        try await (client.get("/api/nodes/\(node.id)/preview", query: [.init(name: "v", value: node.ver)]) as FilesPreviewAnswer).preview
    }

    /// A picture of a preview (its `url`, a path on the server).
    func previewMediaURL(_ path: String) async -> URL {
        let parts = path.split(separator: "?", maxSplits: 1).map(String.init)
        let query = parts.count > 1 ? (URLComponents(string: "?" + parts[1])?.queryItems ?? []) : []
        return await client.url(parts[0], query: query)
    }

    // MARK: the Vault

    func vault() async throws -> FilesVault { try await client.get("/api/vault") }

    func makeVault() async throws -> FilesVault { try await write("POST", "/api/vault", [String: String]()) }

    /// Opens the Vault on this session with a fresh step-up token (Face ID, `OwnWingStepUp`).
    func unlockVault(stepUp token: String) async throws -> FilesVault {
        var h = Self.guardHeader
        h[OwnWingStepUp.header] = token
        h["Content-Type"] = "application/json"
        let (data, _) = try await client.raw("POST", "/api/vault/unlock", body: Data("{}".utf8), headers: h)
        return try client.decode(FilesVault.self, from: data)
    }

    func lockVault() async throws -> FilesVault { try await write("POST", "/api/vault/lock", [String: String]()) }
}

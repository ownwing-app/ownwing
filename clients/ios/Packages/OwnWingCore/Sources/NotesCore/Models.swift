import Foundation
import OwnWingCore

/// What the Notes server answers (packages/contracts/notes/README.md, apps/notes/server/src/api.rs). Ids are
/// random strings unique across the install (`n_…` notes, `f_…` folders, `a_…` attachments, `v_…`
/// versions); times are milliseconds since 1970. Decoding is lenient: a field a newer server adds is
/// ignored, a missing optional one is nil.

/// Who owns something shared with you.
public struct NotesOwner: Codable, Sendable, Hashable {
    public let sub: String
    public let name: String
    public init(sub: String, name: String) { self.sub = sub; self.name = name }
}

/// Your part in a note or a folder.
public enum NotesRole: String, Codable, Sendable, CaseIterable {
    case owner, editor, viewer

    /// a role a newer server adds reads as "viewer" (the safe side)
    public init(from decoder: Decoder) throws {
        self = NotesRole(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .viewer
    }

    public var canEdit: Bool { self != .viewer }
}

/// A folder (`folders.json`): yours, or one someone shared with you (`owner`).
public struct NotesFolder: Codable, Sendable, Identifiable, Hashable {
    public let id: String
    public let parent: String?
    public var name: String
    public let count: Int
    public let createdAt: Int64
    public let updatedAt: Int64
    public let role: NotesRole
    public let shared: Bool
    public let owner: NotesOwner?

    enum CodingKeys: String, CodingKey { case id, parent, name, count, createdAt, updatedAt, role, shared, owner }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        parent = try c.decodeIfPresent(String.self, forKey: .parent)
        name = try c.decode(String.self, forKey: .name)
        count = try c.decodeIfPresent(Int.self, forKey: .count) ?? 0
        createdAt = try c.decodeIfPresent(Int64.self, forKey: .createdAt) ?? 0
        updatedAt = try c.decodeIfPresent(Int64.self, forKey: .updatedAt) ?? 0
        role = try c.decodeIfPresent(NotesRole.self, forKey: .role) ?? .owner
        shared = try c.decodeIfPresent(Bool.self, forKey: .shared) ?? false
        owner = try c.decodeIfPresent(NotesOwner.self, forKey: .owner)
    }

    public var updated: Date { Date(timeIntervalSince1970: Double(updatedAt) / 1000) }
}

/// A note in a list (`notes.json` items). A locked note's `snippet` is empty and it has no `thumb`.
public struct NotesSummary: Codable, Sendable, Identifiable, Hashable {
    public let id: String
    public var folder: String?
    public var title: String
    public var snippet: String
    public var tags: [String]
    public var pinned: Bool
    public var locked: Bool
    public let createdAt: Int64
    public var updatedAt: Int64
    public let trashedAt: Int64?
    /// an attachment id: the note's first image
    public let thumb: String?
    public let role: NotesRole
    public let shared: Bool
    public let owner: NotesOwner?
    public let words: Int

    enum CodingKeys: String, CodingKey { case id, folder, title, snippet, tags, pinned, locked, createdAt, updatedAt, trashedAt, thumb, role, shared, owner, words }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        folder = try c.decodeIfPresent(String.self, forKey: .folder)
        title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        snippet = try c.decodeIfPresent(String.self, forKey: .snippet) ?? ""
        tags = try c.decodeIfPresent([String].self, forKey: .tags) ?? []
        pinned = try c.decodeIfPresent(Bool.self, forKey: .pinned) ?? false
        locked = try c.decodeIfPresent(Bool.self, forKey: .locked) ?? false
        createdAt = try c.decodeIfPresent(Int64.self, forKey: .createdAt) ?? 0
        updatedAt = try c.decodeIfPresent(Int64.self, forKey: .updatedAt) ?? 0
        trashedAt = try c.decodeIfPresent(Int64.self, forKey: .trashedAt)
        thumb = try c.decodeIfPresent(String.self, forKey: .thumb)
        role = try c.decodeIfPresent(NotesRole.self, forKey: .role) ?? .owner
        shared = try c.decodeIfPresent(Bool.self, forKey: .shared) ?? false
        owner = try c.decodeIfPresent(NotesOwner.self, forKey: .owner)
        words = try c.decodeIfPresent(Int.self, forKey: .words) ?? 0
    }

    public var updated: Date { Date(timeIntervalSince1970: Double(updatedAt) / 1000) }
    public var created: Date { Date(timeIntervalSince1970: Double(createdAt) / 1000) }
    public var trashed: Date? { trashedAt.map { Date(timeIntervalSince1970: Double($0) / 1000) } }
}

/// One stretch of text with the same marks (contract § Block, `Run`).
public struct NotesRun: Codable, Sendable, Hashable {
    public var text: String
    public var bold: Bool
    public var italic: Bool
    public var underline: Bool
    public var strike: Bool
    public var code: Bool
    /// `#RRGGBB`
    public var color: String?
    public var link: String?

    public init(_ text: String, bold: Bool = false, italic: Bool = false, underline: Bool = false, strike: Bool = false, code: Bool = false, color: String? = nil, link: String? = nil) {
        self.text = text; self.bold = bold; self.italic = italic; self.underline = underline; self.strike = strike
        self.code = code; self.color = color; self.link = link
    }

    enum CodingKeys: String, CodingKey { case text, bold, italic, underline, strike, code, color, link }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        text = try c.decodeIfPresent(String.self, forKey: .text) ?? ""
        bold = try c.decodeIfPresent(Bool.self, forKey: .bold) ?? false
        italic = try c.decodeIfPresent(Bool.self, forKey: .italic) ?? false
        underline = try c.decodeIfPresent(Bool.self, forKey: .underline) ?? false
        strike = try c.decodeIfPresent(Bool.self, forKey: .strike) ?? false
        code = try c.decodeIfPresent(Bool.self, forKey: .code) ?? false
        color = try c.decodeIfPresent(String.self, forKey: .color)
        link = try c.decodeIfPresent(String.self, forKey: .link)
    }

    /// Only the marks that are on, as the server writes them.
    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(text, forKey: .text)
        if bold { try c.encode(true, forKey: .bold) }
        if italic { try c.encode(true, forKey: .italic) }
        if underline { try c.encode(true, forKey: .underline) }
        if strike { try c.encode(true, forKey: .strike) }
        if code { try c.encode(true, forKey: .code) }
        try c.encodeIfPresent(color, forKey: .color)
        try c.encodeIfPresent(link, forKey: .link)
    }

    /// The same marks on other text.
    public func with(text: String) -> NotesRun { var r = self; r.text = text; return r }
}

/// What a block is. A kind a newer server adds is kept as it came (`other`), shown as text, and
/// sent back unchanged.
public enum NotesBlockKind: Sendable, Hashable {
    case paragraph, heading, bullet, ordered, check, quote, code, divider, image, file, table
    case other(String)

    public init(raw: String) {
        switch raw {
        case "paragraph": self = .paragraph
        case "heading": self = .heading
        case "bullet": self = .bullet
        case "ordered": self = .ordered
        case "check": self = .check
        case "quote": self = .quote
        case "code": self = .code
        case "divider": self = .divider
        case "image": self = .image
        case "file": self = .file
        case "table": self = .table
        default: self = .other(raw)
        }
    }

    public var raw: String {
        switch self {
        case .paragraph: "paragraph"
        case .heading: "heading"
        case .bullet: "bullet"
        case .ordered: "ordered"
        case .check: "check"
        case .quote: "quote"
        case .code: "code"
        case .divider: "divider"
        case .image: "image"
        case .file: "file"
        case .table: "table"
        case .other(let s): s
        }
    }

    /// Blocks whose words live in `runs` (the rest: `text`, an attachment, rows, nothing).
    public var hasRuns: Bool {
        switch self {
        case .paragraph, .heading, .bullet, .ordered, .check, .quote, .other: true
        case .code, .divider, .image, .file, .table: false
        }
    }

    /// A list item: consecutive ones of the same kind form one list.
    public var isListItem: Bool {
        switch self {
        case .bullet, .ordered, .check: true
        default: false
        }
    }
}

/// One block of a note (contract § Block): what the phone edits, what exports and imports read.
public struct NotesBlock: Codable, Sendable, Hashable {
    public var kind: NotesBlockKind
    public var level: Int?
    public var indent: Int?
    public var checked: Bool?
    public var runs: [NotesRun]?
    public var language: String?
    public var text: String?
    public var attachment: String?
    public var name: String?
    public var size: Int64?
    public var mime: String?
    public var rows: [[String]]?

    public init(_ kind: NotesBlockKind, runs: [NotesRun]? = nil, level: Int? = nil, indent: Int? = nil, checked: Bool? = nil, language: String? = nil, text: String? = nil, attachment: String? = nil, name: String? = nil, size: Int64? = nil, mime: String? = nil, rows: [[String]]? = nil) {
        self.kind = kind; self.runs = runs; self.level = level; self.indent = indent; self.checked = checked
        self.language = language; self.text = text; self.attachment = attachment; self.name = name
        self.size = size; self.mime = mime; self.rows = rows
    }

    /// A paragraph of plain text.
    public static func paragraph(_ text: String) -> NotesBlock { NotesBlock(.paragraph, runs: text.isEmpty ? [] : [NotesRun(text)]) }

    enum CodingKeys: String, CodingKey { case type, level, indent, checked, runs, language, text, attachment, name, size, mime, rows }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        kind = NotesBlockKind(raw: try c.decodeIfPresent(String.self, forKey: .type) ?? "paragraph")
        level = try c.decodeIfPresent(Int.self, forKey: .level)
        indent = try c.decodeIfPresent(Int.self, forKey: .indent)
        checked = try c.decodeIfPresent(Bool.self, forKey: .checked)
        runs = try c.decodeIfPresent([NotesRun].self, forKey: .runs)
        language = try c.decodeIfPresent(String.self, forKey: .language)
        text = try c.decodeIfPresent(String.self, forKey: .text)
        attachment = try c.decodeIfPresent(String.self, forKey: .attachment)
        name = try c.decodeIfPresent(String.self, forKey: .name)
        size = try c.decodeIfPresent(Int64.self, forKey: .size)
        mime = try c.decodeIfPresent(String.self, forKey: .mime)
        rows = try c.decodeIfPresent([[String]].self, forKey: .rows)
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(kind.raw, forKey: .type)
        try c.encodeIfPresent(level, forKey: .level)
        try c.encodeIfPresent(indent, forKey: .indent)
        try c.encodeIfPresent(checked, forKey: .checked)
        try c.encodeIfPresent(runs, forKey: .runs)
        try c.encodeIfPresent(language, forKey: .language)
        try c.encodeIfPresent(text, forKey: .text)
        try c.encodeIfPresent(attachment, forKey: .attachment)
        try c.encodeIfPresent(name, forKey: .name)
        try c.encodeIfPresent(size, forKey: .size)
        try c.encodeIfPresent(mime, forKey: .mime)
        try c.encodeIfPresent(rows, forKey: .rows)
    }

    /// Its words as plain text (runs joined, a code block's text, a table's cells).
    public var plainText: String {
        switch kind {
        case .code: return text ?? ""
        case .table: return (rows ?? []).map { $0.joined(separator: " ") }.joined(separator: "\n")
        case .image, .file: return name ?? ""
        case .divider: return ""
        default: return (runs ?? []).map(\.text).joined()
        }
    }
}

/// A whole note (`note.json`): its summary, the blocks, and the server's Yjs document (`doc`,
/// base64; the phone doesn't read it) with its state vector (`version`).
public struct NotesNote: Decodable, Sendable, Hashable {
    public var summary: NotesSummary
    public var blocks: [NotesBlock]
    public let doc: String
    public let version: String

    enum CodingKeys: String, CodingKey { case blocks, doc, version }

    public init(from decoder: Decoder) throws {
        summary = try NotesSummary(from: decoder)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        blocks = try c.decodeIfPresent([NotesBlock].self, forKey: .blocks) ?? []
        doc = try c.decodeIfPresent(String.self, forKey: .doc) ?? ""
        version = try c.decodeIfPresent(String.self, forKey: .version) ?? ""
    }

    public var id: String { summary.id }
}

/// `/api/me`.
public struct NotesMe: Codable, Sendable {
    public struct Person: Codable, Sendable, Hashable {
        public let sub: String
        public let username: String
        public let name: String
    }
    public struct Storage: Codable, Sendable, Hashable {
        public let used: Int64
        public let notes: Int64
        public let attachments: Int64
        public let versions: Int64

        enum CodingKeys: String, CodingKey { case used, notes, attachments, versions }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            used = try c.decodeIfPresent(Int64.self, forKey: .used) ?? 0
            notes = try c.decodeIfPresent(Int64.self, forKey: .notes) ?? 0
            attachments = try c.decodeIfPresent(Int64.self, forKey: .attachments) ?? 0
            versions = try c.decodeIfPresent(Int64.self, forKey: .versions) ?? 0
        }
    }
    public let person: Person
    public let scopes: [String]
    public let theme: String?
    public let locale: String?
    public let storage: Storage?
    public let trashDays: Int?

    /// Sharing needs `share` in the person's scopes at OwnWing ID.
    public var canShare: Bool { scopes.contains("share") }
}

/// A version of a note (`versions.json` items).
public struct NotesVersion: Codable, Sendable, Identifiable, Hashable {
    public let id: String
    public let createdAt: Int64
    public let by: NotesOwner?
    public let title: String
    public let words: Int

    enum CodingKeys: String, CodingKey { case id, createdAt, by, title, words }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        createdAt = try c.decodeIfPresent(Int64.self, forKey: .createdAt) ?? 0
        by = try c.decodeIfPresent(NotesOwner.self, forKey: .by)
        title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        words = try c.decodeIfPresent(Int.self, forKey: .words) ?? 0
    }

    public var created: Date { Date(timeIntervalSince1970: Double(createdAt) / 1000) }
}

/// One version's content (`GET /api/notes/{id}/versions/{v}`).
public struct NotesVersionContent: Decodable, Sendable {
    public let version: NotesVersion
    public let blocks: [NotesBlock]
}

/// Who a grant is for: a person (`sub`) or the whole household (`family`, sub "family").
public struct NotesGrantee: Codable, Sendable, Hashable {
    public enum Kind: String, Codable, Sendable { case person, family }
    public let kind: Kind
    public let sub: String
    public init(kind: Kind, sub: String) { self.kind = kind; self.sub = sub }
    public static let family = NotesGrantee(kind: .family, sub: "family")
}

/// The suite's sharing shape: `{grantee:{kind, sub}, role}`.
public struct NotesGrant: Codable, Sendable, Hashable {
    public enum Role: String, Codable, Sendable, CaseIterable { case viewer, editor }
    public var grantee: NotesGrantee
    public var role: Role
    public init(grantee: NotesGrantee, role: Role) { self.grantee = grantee; self.role = role }
}

/// Someone the share sheet can pick (people who use Notes on this install).
public struct NotesPerson: Codable, Sendable, Hashable, Identifiable {
    public let sub: String
    public let username: String
    public let name: String
    public var id: String { sub }
}

/// `GET /api/shares/{note|folder}/{id}`.
public struct NotesShares: Codable, Sendable {
    public var grants: [NotesGrant]
    public var people: [NotesPerson]

    enum CodingKeys: String, CodingKey { case grants, people }
    public init(grants: [NotesGrant], people: [NotesPerson]) { self.grants = grants; self.people = people }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        grants = try c.decodeIfPresent([NotesGrant].self, forKey: .grants) ?? []
        people = try c.decodeIfPresent([NotesPerson].self, forKey: .people) ?? []
    }
}

/// The suite's search answer (`/api/search`): the hub groups these by app.
public struct NotesSearch: Codable, Sendable {
    public struct Item: Codable, Sendable, Identifiable, Hashable {
        public let id: String
        public let title: String
        public let subtitle: String?
        public let kind: String
        public let url: String?
        public let date: Int64?
    }
    public let app: String
    public let items: [Item]
}

/// A tag and how many notes carry it (`/api/tags`).
public struct NotesTag: Codable, Sendable, Hashable, Identifiable {
    public let tag: String
    public let count: Int
    public var id: String { tag }
}

/// An uploaded file (`POST /api/attachments`).
public struct NotesAttachment: Codable, Sendable, Hashable {
    public let id: String
    public let name: String
    public let mime: String
    public let size: Int64
}

/// The phone's session (`POST /api/auth/phone`).
public struct NotesSession: Codable, Sendable {
    public let token: String
}

/// The lists the server keeps (`/api/notes?view=`).
public enum NotesView: String, Sendable, CaseIterable, Hashable {
    case all, pinned, recent, trash, shared, locked
}

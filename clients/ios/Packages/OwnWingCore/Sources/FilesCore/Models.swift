import Foundation
import OwnWingCore

/// What Files' server answers (packages/contracts/files/README.md, apps/files/server/src/api.rs). Ids are per
/// person; `1` (`"root"`) is My Drive, the person's own `<users>/<username>/` folder.
public enum FilesKind: String, Codable, Sendable, CaseIterable {
    case folder, image, video, audio, pdf, doc, sheet, slides, text, code, archive, other

    /// a kind a newer server adds reads as "other"
    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = FilesKind(rawValue: raw) ?? .other
    }

    /// The search filter's words (the web's type chips).
    public var label: String {
        switch self {
        case .folder: t("ios.files.kind.folders", "Folders")
        case .image: t("ios.files.kind.images", "Images")
        case .video: t("ios.files.kind.videos", "Videos")
        case .audio: t("ios.files.kind.audio", "Audio")
        case .pdf: t("ios.files.kind.pdfs", "PDFs")
        case .doc: t("ios.files.kind.documents", "Documents")
        case .sheet: t("ios.files.kind.spreadsheets", "Spreadsheets")
        case .slides: t("ios.files.kind.presentations", "Presentations")
        case .text: t("ios.files.kind.text", "Text")
        case .code: t("ios.files.kind.code", "Code")
        case .archive: t("ios.files.kind.archives", "Archives")
        case .other: t("ios.files.kind.other", "Other")
        }
    }
}

/// The search's date filter (the web's "When" chips, pages/Lists.tsx `whens`): changed today, in
/// the last 7 or 30 days, or the last 12 months, counted in whole days from midnight.
public enum FilesWhen: String, Sendable, CaseIterable {
    case today, week, month, year

    public var days: Int {
        switch self {
        case .today: 1
        case .week: 7
        case .month: 30
        case .year: 365
        }
    }

    public var label: String {
        switch self {
        case .today: t("ios.files.when.today", "Today")
        case .week: t("ios.files.when.week", "Last 7 days")
        case .month: t("ios.files.when.month", "Last 30 days")
        case .year: t("ios.files.when.year", "Last 12 months")
        }
    }

    /// The search's `after`: midnight, `days - 1` days before today (the web's way).
    public func after(now: Date = Date(), calendar: Calendar = .current) -> Date {
        let midnight = calendar.startOfDay(for: now)
        return calendar.date(byAdding: .day, value: -(days - 1), to: midnight) ?? midnight
    }
}

/// A file or folder (`children.json` items).
public struct FilesNode: Codable, Sendable, Identifiable, Hashable {
    public let id: Int
    public let parent: Int?
    public var name: String
    public let folder: Bool
    public let size: Int64
    /// last change on disk, ms
    public let mtime: Int64
    /// when Files first saw it, ms
    public let added: Int64
    public let kind: FilesKind
    public let mime: String
    public var starred: Bool
    public var color: String?
    public var emoji: String?
    public let trashedAt: Int64?
    public let openedAt: Int64?
    /// changes with the content: the cache key for files and thumbnails
    public let ver: String
    /// a thumbnail can be made (`/t/{id}/{s|m|l}`)
    public let thumb: Bool
    /// inside a top-level folder another OwnWing app uses: that app's id ("photos", an extension's)
    public let app: String?
    /// Files only reads it (a read-only app folder and everything in it)
    public let readonly: Bool
    /// Lists outside a folder (Recent, Starred, Trash, search) name the item's folder: `.some(nil)`
    /// is an item inside a trashed folder, `nil` a list that doesn't say.
    public let folderName: String??
    /// its tags, as typed (P3); empty when none
    public var tags: [String]
    /// the person's Vault (P3): it opens after a fresh OwnWing ID check
    public let vault: Bool
    /// a search hit inside the file: the passage, each match between U+0002 and U+0003 (`FilesSnippet`)
    public let snippet: String?
    /// P4, search: how it was found, `words`, `meaning` or `both` (absent: words only, no blending)
    public let match: String?
    /// P4: what the document is, when the rules recognise it (`FilesDocType`)
    public let doctype: String?
    /// P4: why the sensitive-file guard flagged it (`id`, `iban`, `card`); empty when it didn't
    public let sensitive: [String]
    /// P4, similar files: how alike (0–1), and whether it is an exact copy
    public let similarity: Double?
    public let copy: Bool

    enum CodingKeys: String, CodingKey {
        case id, parent, name, folder, size, mtime, added, kind, mime, starred, color, emoji, ver, thumb, app, readonly, folderName, tags, vault, snippet
        case match, doctype, sensitive, similarity, copy
        case trashedAt = "trashed_at"
        case openedAt = "opened_at"
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(Int.self, forKey: .id)
        parent = try c.decodeIfPresent(Int.self, forKey: .parent)
        name = try c.decode(String.self, forKey: .name)
        folder = try c.decode(Bool.self, forKey: .folder)
        size = try c.decodeIfPresent(Int64.self, forKey: .size) ?? 0
        mtime = try c.decodeIfPresent(Int64.self, forKey: .mtime) ?? 0
        added = try c.decodeIfPresent(Int64.self, forKey: .added) ?? 0
        kind = try c.decodeIfPresent(FilesKind.self, forKey: .kind) ?? (folder ? .folder : .other)
        mime = try c.decodeIfPresent(String.self, forKey: .mime) ?? ""
        starred = try c.decodeIfPresent(Bool.self, forKey: .starred) ?? false
        color = try c.decodeIfPresent(String.self, forKey: .color)
        emoji = try c.decodeIfPresent(String.self, forKey: .emoji)
        trashedAt = try c.decodeIfPresent(Int64.self, forKey: .trashedAt)
        openedAt = try c.decodeIfPresent(Int64.self, forKey: .openedAt)
        ver = try c.decodeIfPresent(String.self, forKey: .ver) ?? ""
        thumb = try c.decodeIfPresent(Bool.self, forKey: .thumb) ?? false
        app = try c.decodeIfPresent(String.self, forKey: .app)
        readonly = try c.decodeIfPresent(Bool.self, forKey: .readonly) ?? false
        tags = (try? c.decodeIfPresent([String].self, forKey: .tags)) ?? []
        vault = (try? c.decodeIfPresent(Bool.self, forKey: .vault)) ?? false
        snippet = try? c.decodeIfPresent(String.self, forKey: .snippet)
        match = try? c.decodeIfPresent(String.self, forKey: .match)
        doctype = try? c.decodeIfPresent(String.self, forKey: .doctype)
        sensitive = (try? c.decodeIfPresent([String].self, forKey: .sensitive)) ?? []
        similarity = try? c.decodeIfPresent(Double.self, forKey: .similarity)
        copy = (try? c.decodeIfPresent(Bool.self, forKey: .copy)) ?? false
        if c.contains(.folderName) {
            folderName = .some(try c.decodeIfPresent(String.self, forKey: .folderName))
        } else {
            folderName = .none
        }
    }

    public func encode(to e: Encoder) throws {
        var c = e.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encodeIfPresent(parent, forKey: .parent)
        try c.encode(name, forKey: .name)
        try c.encode(folder, forKey: .folder)
        try c.encode(size, forKey: .size)
        try c.encode(mtime, forKey: .mtime)
        try c.encode(added, forKey: .added)
        try c.encode(kind, forKey: .kind)
        try c.encode(mime, forKey: .mime)
        try c.encode(starred, forKey: .starred)
        try c.encodeIfPresent(color, forKey: .color)
        try c.encodeIfPresent(emoji, forKey: .emoji)
        try c.encodeIfPresent(trashedAt, forKey: .trashedAt)
        try c.encodeIfPresent(openedAt, forKey: .openedAt)
        try c.encode(ver, forKey: .ver)
        try c.encode(thumb, forKey: .thumb)
        try c.encodeIfPresent(app, forKey: .app)
        if readonly { try c.encode(true, forKey: .readonly) }
        if let f = folderName { try c.encode(f, forKey: .folderName) }
        if !tags.isEmpty { try c.encode(tags, forKey: .tags) }
        if vault { try c.encode(true, forKey: .vault) }
        try c.encodeIfPresent(snippet, forKey: .snippet)
        try c.encodeIfPresent(match, forKey: .match)
        try c.encodeIfPresent(doctype, forKey: .doctype)
        if !sensitive.isEmpty { try c.encode(sensitive, forKey: .sensitive) }
        try c.encodeIfPresent(similarity, forKey: .similarity)
        if copy { try c.encode(true, forKey: .copy) }
    }

    /// Found by its meaning only (search's "By meaning" mark).
    public var byMeaning: Bool { match == "meaning" }

    public var isTrashed: Bool { trashedAt != nil }
    public var modified: Date { Date(timeIntervalSince1970: Double(mtime) / 1000) }
    public var addedDate: Date { Date(timeIntervalSince1970: Double(added) / 1000) }
    public var openedDate: Date? { openedAt.map { Date(timeIntervalSince1970: Double($0) / 1000) } }
    public var trashedDate: Date? { trashedAt.map { Date(timeIntervalSince1970: Double($0) / 1000) } }
}

/// A folder on the way down from My Drive.
public struct FilesCrumb: Codable, Sendable, Hashable, Identifiable {
    public let id: Int
    public let name: String
    public init(id: Int, name: String) { self.id = id; self.name = name }
}

/// A folder's contents (`GET /api/nodes/{id}/children`).
public struct FilesListing: Codable, Sendable {
    public var folder: FilesNode
    public var path: [FilesCrumb]
    public var items: [FilesNode]
    public var total: Int
    public var offset: Int
}

/// `GET /api/nodes/{id}`: an item, where it is, what a folder holds.
public struct FilesDetails: Codable, Sendable {
    public struct Contents: Codable, Sendable, Equatable {
        public let files: Int
        public let folders: Int
        public let bytes: Int64
    }
    public let node: FilesNode
    public let path: [FilesCrumb]
    /// where it is on the NAS (`/users/sara/Documents/…`), or "Trash"
    public let `where`: String
    public let contents: Contents?
}

/// Recent, Starred, Trash, search, moves, copies, restores: `{items}`.
public struct FilesItems: Codable, Sendable {
    public let items: [FilesNode]
}

/// `GET /api/me`.
public struct FilesMe: Codable, Sendable {
    public struct Person: Codable, Sendable, Equatable {
        public let sub: String
        public let username: String
        public let name: String
        public let scopes: [String]
    }
    public struct Storage: Codable, Sendable, Equatable {
        public let used: Int64
        public let trash: Int64
        public let quota: Int64?
        public let diskFree: Int64
        public let diskTotal: Int64
    }
    public let person: Person
    public let scopes: [String]
    /// false: this role has no drive of its own (a guest with Shared only)
    public let drive: Bool
    public let storage: Storage?
    /// My Drive on the NAS (`/users/sara`)
    public let location: String?
    public let trashDays: Int?
    public let chunk: Int64?
    /// the suite's light or dark (OwnWing ID); the phone takes `ownwing.appearance` instead
    public let theme: String?
}

/// An upload (`POST /api/uploads`, `GET /api/uploads/{id}`).
public struct FilesUpload: Codable, Sendable {
    public let id: String
    public let size: Int64
    public let chunk: Int64
    public let chunks: Int
    /// the chunks the server has
    public let received: [Int]
    public let node: FilesNode?
}

/// What a chunk answers: `{done:false}`, or the placed file.
public struct FilesChunkAnswer: Codable, Sendable {
    public let done: Bool
    public let node: FilesNode?
}

/// The phone's sign-in: an OwnWing token became an Files session (`POST /api/auth/phone`).
public struct FilesSession: Codable, Sendable {
    public let token: String
    public let person: FilesMe.Person
}

/// A server event (`/api/events`): `{"type":"changed","folders":[ids]}` (0 = the trash); for
/// what is shared with this person, `{"type":"shared"}` (a grant came or went) and changes to a
/// shared folder with `shared` (the grant's id, or `family`).
public struct FilesEvent: Codable, Sendable, Equatable {
    public let type: String
    public let folders: [Int]?
    public let shared: String?
}

/// The size a thumbnail is asked for (`/t/{id}/{s|m|l}`: 320, 720, 2048 px).
public enum FilesThumb: String, Sendable {
    case small = "s", medium = "m", large = "l"
}

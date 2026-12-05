import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

// Sharing (P2, packages/contracts/files/README.md § Sharing): grants to people and the family, Shared with
// me and its shortcuts, the family space, links and file requests, activity. The same API the web
// uses (apps/files/web/src/sharing.ts); the server roots every shared access at the shared item.

public enum FilesRole: String, Codable, Sendable, CaseIterable {
    case viewer, editor

    public var label: String {
        switch self {
        case .viewer: t("ios.files.share.role.viewer", "Can view")
        case .editor: t("ios.files.share.role.editor", "Can edit")
        }
    }
}

/// Who a grant is for: the suite's shape, `{"kind":"person"|"family","sub":"…"}`.
public struct FilesGrantee: Codable, Sendable, Hashable {
    public let kind: String
    public let sub: String
    public let name: String?
    public init(kind: String, sub: String, name: String? = nil) { self.kind = kind; self.sub = sub; self.name = name }
    public static let family = FilesGrantee(kind: "family", sub: "_family")
    public var isFamily: Bool { kind == "family" }
}

public struct FilesGrant: Codable, Sendable, Identifiable, Hashable {
    public let id: String
    public let grantee: FilesGrantee
    public let role: FilesRole
    public let createdAt: Int64
}

/// Someone one can share with (`GET /api/people`).
public struct FilesPerson: Codable, Sendable, Identifiable, Hashable {
    public let sub: String
    public let username: String
    public let name: String
    public let family: Bool
    public var id: String { sub }
}

public struct FilesPeople: Codable, Sendable {
    public let people: [FilesPerson]
    /// this person is in the family (may share with it, sees the family space)
    public let family: Bool
}

public struct FilesLink: Codable, Sendable, Identifiable, Hashable {
    public struct Item: Codable, Sendable, Hashable {
        public let id: Int
        public let name: String
        public let folder: Bool
        public let kind: FilesKind
    }
    public let id: String
    /// view | request (a file request: upload only)
    public let kind: String
    /// own | family
    public let space: String
    public let node: Item?
    public let expiresAt: Int64?
    public let expired: Bool
    public let password: Bool
    public let downloads: Bool
    public let by: String
    public let createdAt: Int64
    public let opened: Int
    public let uploads: Int
    /// only in the answer that made it: the address, shown once
    public let url: String?

    public var isRequest: Bool { kind == "request" }
    public var expiry: Date? { expiresAt.map { Date(timeIntervalSince1970: Double($0) / 1000) } }
}

/// An item's share sheet (`GET /api/nodes/{id}/sharing`).
public struct FilesSharing: Codable, Sendable {
    public let grants: [FilesGrant]
    public let links: [FilesLink]
    public let canShare: Bool
    public let canLink: Bool
}

/// One entry of Shared with me.
public struct FilesSharedItem: Codable, Sendable, Identifiable, Hashable {
    public struct Owner: Codable, Sendable, Hashable {
        public let sub: String
        public let name: String
    }
    /// the grant's id: the key of `/api/shared/{key}/…`
    public let id: String
    public let role: FilesRole
    public let owner: Owner
    public let node: FilesNode
    public let sharedAt: Int64
    public let shortcut: Bool
    public let viaFamily: Bool
}

public struct FilesShared: Codable, Sendable {
    public let items: [FilesSharedItem]
    /// the family space is theirs
    public let family: Bool
}

/// A shared folder's contents (`GET /api/shared/{key}/nodes/{id|root}/children`).
public struct FilesSharedListing: Codable, Sendable {
    public var folder: FilesNode
    public var path: [FilesCrumb]
    public var items: [FilesNode]
    public var total: Int
    public let role: FilesRole
    public let downloads: Bool
}

public struct FilesActivity: Codable, Sendable, Identifiable, Hashable {
    public struct Who: Codable, Sendable, Hashable {
        public let sub: String?
        public let name: String
        public let link: Bool?
    }
    public let id: Int
    public let at: Int64
    public let node: Int
    public let item: String
    public let who: Who
    public let what: String
    public let detail: String?

    public var date: Date { Date(timeIntervalSince1970: Double(at) / 1000) }

    /// The line, in words (the web's Activity.tsx `sentence`).
    public var sentence: String {
        let who = who.name.isEmpty ? t("ios.files.activity.someone", "Someone") : who.name
        switch what {
        case "upload": return t("ios.files.activity.upload", "{who} added {item}", ["who": who, "item": item])
        case "request": return t("ios.files.activity.request", "{who} sent {item} through a file request", ["who": who, "item": item])
        case "folder": return t("ios.files.activity.folder", "{who} made the folder {item}", ["who": who, "item": item])
        case "rename": return t("ios.files.activity.rename", "{who} renamed {before} to {item}", ["who": who, "item": item, "before": detail ?? ""])
        case "move": return t("ios.files.activity.move", "{who} moved {item}", ["who": who, "item": item])
        case "trash": return t("ios.files.activity.trash", "{who} moved {item} to the trash", ["who": who, "item": item])
        case "restore": return t("ios.files.activity.restore", "{who} restored {item}", ["who": who, "item": item])
        case "version": return t("ios.files.activity.version", "{who} restored an earlier version of {item}", ["who": who, "item": item])
        case "snapshot": return t("ios.files.activity.snapshot", "{who} brought back {item} as it was on {day}", ["who": who, "item": item, "day": detail ?? ""])
        case "share": return t("ios.files.activity.share", "{who} shared {item} with {whom}", ["who": who, "item": item, "whom": detail ?? ""])
        case "unshare": return t("ios.files.activity.unshare", "{who} stopped sharing {item} with {whom}", ["who": who, "item": item, "whom": detail ?? ""])
        case "link":
            return detail == "request"
                ? t("ios.files.activity.link_request", "{who} made a file request for {item}", ["who": who, "item": item])
                : t("ios.files.activity.link", "{who} made a link to {item}", ["who": who, "item": item])
        case "unlink": return t("ios.files.activity.unlink", "{who} removed a link to {item}", ["who": who, "item": item])
        default: return t("ios.files.activity.other", "{who} changed {item}", ["who": who, "item": item])
        }
    }
}

struct FilesActivityList: Codable, Sendable {
    let items: [FilesActivity]
}

/// A link's public answer (`GET /api/public/{token}`), as its page sees it.
public struct FilesPublicLink: Codable, Sendable {
    public struct Settings: Codable, Sendable {
        public let kind: String
        public let downloads: Bool
        public let expiresAt: Int64?
        public let password: Bool
    }
    public struct Owner: Codable, Sendable { public let name: String }
    public let link: Settings
    public let owner: Owner
    public let title: String?
    public let node: FilesNode?
    public let locked: Bool
}

/// `{grant}`, `{link}`.
public struct FilesGrantAnswer: Codable, Sendable { public let grant: FilesGrant }
public struct FilesLinkAnswer: Codable, Sendable { public let link: FilesLink }
public struct FilesLinks: Codable, Sendable { public let links: [FilesLink] }

/// The key of the family space wherever a grant's id would be (`/api/shared/family/…`).
public let filesFamilyKey = "family"

extension FilesAPI {
    static func sharedBase(_ key: String) -> String {
        "/api/shared/\(key.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? key)"
    }

    public func people() async throws -> FilesPeople { try await client.get("/api/people") }

    /// An own item's share sheet; `family`: an item of the family space (links only).
    public func sharing(_ id: Int, family: Bool = false) async throws -> FilesSharing {
        try await client.get(family ? "\(Self.sharedBase(filesFamilyKey))/nodes/\(id)/sharing" : "/api/nodes/\(id)/sharing")
    }

    public func grant(_ id: Int, to who: FilesGrantee, role: FilesRole) async throws -> FilesGrant {
        struct G: Encodable { let kind: String; let sub: String }
        struct Body: Encodable { let grantee: G; let role: FilesRole }
        let a: FilesGrantAnswer = try await write("POST", "/api/nodes/\(id)/grants", Body(grantee: G(kind: who.kind, sub: who.sub), role: role))
        return a.grant
    }

    public func setRole(_ grant: String, _ role: FilesRole) async throws {
        struct Body: Encodable { let role: FilesRole }
        let _: FilesGrantAnswer = try await write("PATCH", "/api/grants/\(grant)", Body(role: role))
    }

    public func ungrant(_ grant: String) async throws {
        _ = try await client.raw("DELETE", "/api/grants/\(grant)", headers: Self.guardHeader)
    }

    public func shared() async throws -> FilesShared { try await client.get("/api/shared") }

    public func shortcut(_ key: String, _ on: Bool) async throws {
        _ = try await client.raw(on ? "PUT" : "DELETE", "\(Self.sharedBase(key))/shortcut", body: on ? Data() : nil, headers: Self.guardHeader)
    }

    /// A shared folder (`nil` = the shared item itself, or the family space's top).
    public func sharedChildren(_ key: String, _ id: Int?) async throws -> FilesSharedListing {
        try await client.get("\(Self.sharedBase(key))/nodes/\(id.map(String.init) ?? "root")/children")
    }

    public func sharedMkdir(_ key: String, in parent: Int, name: String) async throws {
        struct Body: Encodable { let parent: String; let name: String }
        struct Answer: Decodable { let node: FilesNode }
        let _: Answer = try await write("POST", "\(Self.sharedBase(key))/nodes", Body(parent: String(parent), name: name))
    }

    public func sharedRename(_ key: String, _ id: Int, to name: String) async throws {
        struct Body: Encodable { let name: String }
        struct Answer: Decodable { let node: FilesNode }
        let _: Answer = try await write("PATCH", "\(Self.sharedBase(key))/nodes/\(id)", Body(name: name))
    }

    public func sharedTrash(_ key: String, _ ids: [Int]) async throws {
        struct Body: Encodable { let ids: [String] }
        struct Answer: Decodable { let ok: Bool }
        let _: Answer = try await write("POST", "\(Self.sharedBase(key))/nodes/trash", Body(ids: ids.map(String.init)))
    }

    public func sharedFileURL(_ key: String, _ node: FilesNode, download: Bool = false) async -> URL {
        await client.url("\(Self.sharedBase(key))/files/\(node.id)", query: download ? [.init(name: "download", value: "1")] : [.init(name: "v", value: node.ver)])
    }

    public func sharedThumbURL(_ key: String, _ node: FilesNode) async -> URL {
        await client.url("\(Self.sharedBase(key))/t/\(node.id)/s", query: [.init(name: "v", value: node.ver)])
    }

    /// Uploads one file into a shared folder (an editor's): the manifest, then each chunk.
    public func sharedUpload(_ key: String, into parent: Int, name: String, data: Data) async throws -> FilesChunkAnswer {
        struct Body: Encodable { let parent: String; let name: String; let size: Int64 }
        let base = Self.sharedBase(key)
        let up: FilesUpload = try await write("POST", "\(base)/uploads", Body(parent: String(parent), name: name, size: Int64(data.count)))
        var last = FilesChunkAnswer(done: false, node: nil)
        for n in 0..<up.chunks {
            let r = FilesRules.range(of: n, size: Int64(data.count), chunk: up.chunk)
            let bytes = data.subdata(in: Int(r.lowerBound)..<Int(r.upperBound))
            var h = Self.guardHeader
            h["Content-Type"] = "application/octet-stream"
            if let d = FilesRules.digest(bytes) { h["Content-Digest"] = d }
            let (answer, _) = try await client.raw("PUT", "\(base)/uploads/\(up.id)/\(n)", body: bytes, headers: h)
            last = try client.decode(FilesChunkAnswer.self, from: answer)
        }
        return last
    }

    public func activity(_ id: Int, key: String? = nil) async throws -> [FilesActivity] {
        let path = key.map { "\(Self.sharedBase($0))/nodes/\(id)/activity" } ?? "/api/nodes/\(id)/activity"
        return try await (client.get(path) as FilesActivityList).items
    }

    public func links() async throws -> [FilesLink] { try await (client.get("/api/links") as FilesLinks).links }

    /// A new link; the answer carries its address (`url`), once.
    public func makeLink(_ node: Int, family: Bool = false, request: Bool = false, expires: Date? = nil, password: String? = nil, downloads: Bool = true) async throws -> FilesLink {
        struct Body: Encodable { let node: Int; let space: String?; let kind: String; let expiresAt: Int64?; let password: String?; let downloads: Bool }
        let at = expires.map { Int64(($0.timeIntervalSince1970 * 1000).rounded()) }
        let a: FilesLinkAnswer = try await write("POST", "/api/links", Body(node: node, space: family ? "family" : nil, kind: request ? "request" : "view", expiresAt: at, password: password, downloads: downloads))
        return a.link
    }

    /// Changes a link: `.some(nil)` removes an expiry or a password.
    public func changeLink(_ id: String, expires: Date?? = nil, password: String?? = nil, downloads: Bool? = nil) async throws {
        var body: [String: Any] = [:]
        if let expires { body["expiresAt"] = expires.map { Int64(($0.timeIntervalSince1970 * 1000).rounded()) } ?? NSNull() }
        if let password { body["password"] = password ?? NSNull() }
        if let downloads { body["downloads"] = downloads }
        _ = try await client.raw("PATCH", "/api/links/\(id)", body: try JSONSerialization.data(withJSONObject: body), headers: Self.guardHeader)
    }

    public func removeLink(_ id: String) async throws {
        _ = try await client.raw("DELETE", "/api/links/\(id)", headers: Self.guardHeader)
    }
}

extension FilesRules {
    /// A link's settings in a few words, as the web's share sheet says them: "No expiry · Password ·
    /// Downloads off".
    public static func linkSummary(_ l: FilesLink, now: Date = Date(), format: (Date) -> String = { $0.formatted(date: .abbreviated, time: .omitted) }) -> String {
        var parts: [String] = []
        if l.expired || (l.expiry.map { $0 <= now } ?? false) { parts.append(t("ios.files.link.expired", "Expired")) }
        else if let e = l.expiry { parts.append(t("ios.files.link.expires", "Expires {date}", ["date": format(e)])) }
        else { parts.append(t("ios.files.link.no_expiry", "No expiry")) }
        if l.password { parts.append(t("ios.files.link.password", "Password")) }
        if !l.isRequest && !l.downloads { parts.append(t("ios.files.link.downloads_off", "Downloads off")) }
        return parts.joined(separator: " · ")
    }

    /// Who may still be picked in the share sheet: people not yet granted, and the family when this
    /// person is in it and it isn't granted yet.
    public static func shareChoices(people: FilesPeople, grants: [FilesGrant]) -> [FilesGrantee] {
        let taken = Set(grants.map { "\($0.grantee.kind):\($0.grantee.sub)" })
        var out: [FilesGrantee] = []
        if people.family && !taken.contains("family:_family") { out.append(.family) }
        for p in people.people where !taken.contains("person:\(p.sub)") {
            out.append(FilesGrantee(kind: "person", sub: p.sub, name: p.name))
        }
        return out
    }
}

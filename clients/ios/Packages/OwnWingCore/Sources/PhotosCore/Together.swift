import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

// Living together (apps/photos/server/src/spaces.rs and family.rs; packages/contracts/photos/README.md
// § Family and shared albums): the family library beside your own, shared albums between the people
// of the install, and the phone backup's rules for the family library.

/// Which library a timeline shows: your own, the family's, or both together.
public enum LibrarySpace: String, Codable, Hashable, Sendable, CaseIterable {
    case personal, family, both
}

/// A family-library photo's id, as `space=family|both` timelines send it (the gateway sets this bit).
public enum FamilyID {
    public static let bit: UInt32 = 0x8000_0000
    public static func isFamily(_ id: UInt32) -> Bool { id & bit != 0 }
}

/// The sharing shape every OwnWing app uses: `{"grantee":{"kind":"person"|"family","sub":…},"role":"viewer"|"editor"}`.
public struct Grant: Codable, Hashable, Sendable {
    public struct Grantee: Codable, Hashable, Sendable {
        public enum Kind: String, Codable, Hashable, Sendable { case person, family }
        public let kind: Kind
        public let sub: String
        public init(kind: Kind, sub: String) { self.kind = kind; self.sub = sub }
        /// The whole family (its sub is `_family`).
        public static let family = Grantee(kind: .family, sub: "_family")
        public static func person(_ sub: String) -> Grantee { Grantee(kind: .person, sub: sub) }
    }
    public enum Role: String, Codable, Hashable, Sendable { case viewer, editor }
    public let grantee: Grantee
    public let role: Role
    public init(grantee: Grantee, role: Role) { self.grantee = grantee; self.role = role }
}

/// What you may do in a shared album: its owner everything, a contributor (`editor`) adds and
/// removes what they added, a viewer looks.
public enum SharedRole: String, Codable, Hashable, Sendable { case owner, editor, viewer }

/// `GET /api/shared-albums`: the shared albums you own or that are shared with you.
public struct SharedAlbumList: Codable, Hashable, Sendable {
    public let albums: [SharedAlbum]
}

public struct SharedAlbum: Codable, Hashable, Sendable, Identifiable {
    public struct Owner: Codable, Hashable, Sendable {
        public let sub: String
        public let name: String?
    }
    public let id: Int64
    public let name: String
    public let owner: Owner
    public let role: SharedRole
    public let count: Int
    /// thumbnail key of the newest photo, served by the album's own routes (`PhotosAPI.Paths.sharedThumb`)
    public let cover: String?
    public let color: UInt32?
    public let from: Int64?
    public let to: Int64?
    public let updated_at: Int64
}

/// `GET /api/shared-albums/{id}`: who is in it and who added what (`names`: sub → display name).
public struct SharedAlbumDetail: Codable, Hashable, Sendable {
    public struct Item: Codable, Hashable, Sendable {
        public let id: UInt32
        public let added_by: String
        public let added_at: Int64
    }
    public let id: Int64
    public let name: String
    public let owner: String
    public let role: SharedRole
    public let grants: [Grant]
    public let items: [Item]
    public let names: [String: String?]

    /// A person's name as the album knows it (the family for `_family`).
    public func name(of sub: String) -> String? { names[sub] ?? nil }
    /// How many photos each person added.
    public var added: [String: Int] { items.reduce(into: [:]) { $0[$1.added_by, default: 0] += 1 } }
}

/// `GET /api/sharing/people`: the people Photos knows, to share with (everyone but you).
public struct SharingPeople: Codable, Hashable, Sendable {
    public struct Person: Codable, Hashable, Sendable, Identifiable {
        public let sub: String
        public let name: String?
        public let username: String
        public var id: String { sub }
    }
    public let people: [Person]
}

/// `GET|POST /api/family/auto`: when the phone's backup sends photos to the family library.
public struct FamilyRules: Codable, Hashable, Sendable {
    public struct Home: Codable, Hashable, Sendable {
        public var lat: Double
        public var lon: Double
        /// metres
        public var radius_m: Double
        public init(lat: Double, lon: Double, radius_m: Double) { self.lat = lat; self.lon = lon; self.radius_m = radius_m }
    }
    public var on: Bool
    public var home: Home?
    /// people of your own People
    public var people: [Int64]
    public init(on: Bool, home: Home? = nil, people: [Int64] = []) { self.on = on; self.home = home; self.people = people }
}

/// `GET /api/family`: what the family library holds.
public struct FamilyInfo: Codable, Hashable, Sendable {
    public let photos: Int
    public let videos: Int
}

/// `POST /api/family/move`, `POST|DELETE /api/shared-albums/{id}/items`.
public struct TogetherChange: Codable, Hashable, Sendable {
    public let moved: Int?
    public let added: Int?
    public let removed: Int?
}

extension PhotosAPI {
    private struct IDList: Encodable { let ids: [UInt32] }
    private struct OK: Decodable {}

    // MARK: the family library

    /// `GET /api/family`
    public func family() async throws -> FamilyInfo { try await client.get("/api/family") }

    /// `POST /api/family/move {ids, to}`: your photos into the family library (`to: .family`), or
    /// family photos (ids with `FamilyID.bit`) into yours (`to: .personal`). Moves the files.
    public func moveFamily(_ ids: [UInt32], to: LibrarySpace) async throws -> Int {
        struct Body: Encodable { let ids: [UInt32]; let to: String }
        let r: TogetherChange = try await client.send("POST", "/api/family/move", json: Body(ids: ids, to: to == .family ? "family" : "personal"))
        return r.moved ?? 0
    }

    /// `GET /api/family/auto`
    public func familyRules() async throws -> FamilyRules { try await client.get("/api/family/auto") }

    /// `POST /api/family/auto`: the rules as saved.
    public func setFamilyRules(_ r: FamilyRules) async throws -> FamilyRules { try await client.send("POST", "/api/family/auto", json: r) }

    // MARK: shared albums

    /// `GET /api/shared-albums`
    public func sharedAlbums() async throws -> [SharedAlbum] {
        let r: SharedAlbumList = try await client.get("/api/shared-albums")
        return r.albums
    }

    /// `GET /api/shared-albums/{id}`
    public func sharedAlbum(_ id: Int64) async throws -> SharedAlbumDetail { try await client.get("/api/shared-albums/\(id)") }

    /// `POST /api/shared-albums {name, grants}` → the new album's id.
    public func createSharedAlbum(name: String, grants: [Grant] = []) async throws -> Int64 {
        struct Body: Encodable { let name: String; let grants: [Grant] }
        let r: Created = try await client.send("POST", "/api/shared-albums", json: Body(name: name, grants: grants))
        return r.id
    }

    /// `PATCH /api/shared-albums/{id} {name}` (its owner)
    public func renameSharedAlbum(_ id: Int64, to name: String) async throws {
        struct Body: Encodable { let name: String }
        let _: OK = try await client.send("PATCH", "/api/shared-albums/\(id)", json: Body(name: name))
    }

    /// `DELETE /api/shared-albums/{id}` (its owner): gone for everyone; the libraries keep their photos.
    public func deleteSharedAlbum(_ id: Int64) async throws {
        let _: OK = try await client.send("DELETE", "/api/shared-albums/\(id)")
    }

    /// `POST /api/shared-albums/{id}/grants {grantee, role}` (its owner): invite, or change a role.
    public func grant(_ id: Int64, _ g: Grant) async throws -> SharedAlbumDetail {
        try await client.send("POST", "/api/shared-albums/\(id)/grants", json: g)
    }

    /// `DELETE /api/shared-albums/{id}/grants {grantee}` (its owner): remove someone.
    public func revoke(_ id: Int64, _ grantee: Grant.Grantee) async throws -> SharedAlbumDetail {
        struct Body: Encodable { let grantee: Grant.Grantee }
        return try await client.send("DELETE", "/api/shared-albums/\(id)/grants", json: Body(grantee: grantee))
    }

    /// `POST /api/shared-albums/{id}/leave`
    public func leaveSharedAlbum(_ id: Int64) async throws {
        let _: OK = try await client.send("POST", "/api/shared-albums/\(id)/leave")
    }

    /// `POST /api/shared-albums/{id}/items {ids}` (owner or contributor): copies of your photos
    /// (or family photos) go in → how many.
    public func addToShared(_ id: Int64, _ ids: [UInt32]) async throws -> Int {
        let r: TogetherChange = try await client.send("POST", "/api/shared-albums/\(id)/items", json: IDList(ids: ids))
        return r.added ?? 0
    }

    /// `DELETE /api/shared-albums/{id}/items {ids}`: what you added (its owner: anything) → how many.
    public func removeFromShared(_ id: Int64, _ ids: [UInt32]) async throws -> Int {
        let r: TogetherChange = try await client.send("DELETE", "/api/shared-albums/\(id)/items", json: IDList(ids: ids))
        return r.removed ?? 0
    }

    /// `GET /api/sharing/people`
    public func sharingPeople() async throws -> [SharingPeople.Person] {
        let r: SharingPeople = try await client.get("/api/sharing/people")
        return r.people
    }
}

extension PhotosAPI.Paths {
    /// A shared album's media: the same routes as a share link's, under the album.
    public static func sharedThumb(_ album: Int64, _ key: String, _ size: PhotosAPI.ThumbSize) -> String { "/api/shared-albums/\(album)/t/\(key)/\(size.rawValue)" }
    public static func sharedFull(_ album: Int64, _ id: UInt32) -> String { "/api/shared-albums/\(album)/full/\(id)" }
    public static func sharedVideo(_ album: Int64, _ id: UInt32) -> String { "/api/shared-albums/\(album)/video/\(id)" }
    public static func sharedOriginal(_ album: Int64, _ id: UInt32) -> String { "/api/shared-albums/\(album)/original/\(id)" }
}

import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

// Phone backup (apps/photos/server/src/backup.rs, docs/decisions/0006-phone-backup.md): the routes
// under /api/backup. Shapes in packages/contracts/photos/backup*.json.

/// `GET /api/backup`: where uploads go, the limits to respect, space, and every backed-up device.
public struct BackupOverview: Codable, Hashable, Sendable {
    /// The library's inbox ("Camera Uploads"); each device has its own folder in it.
    public let destination: String
    /// active: the sorter files uploads at once; shadow/off: they wait in the inbox.
    public let sorter_mode: String
    public let chunk_size: Int64
    /// Chunks the server takes at once; more just wait (429).
    public let max_parallel: Int
    public let max_file: Int64
    public let storage: BackupStorage
    public let devices: [BackupDevice]
}

public struct BackupStorage: Codable, Hashable, Sendable {
    public let free: Int64
    /// Backup stops when free space falls under this.
    public let floor: Int64
    /// The person's backup space, when one is set.
    public let quota: Int64?
    public let used: Int64
}

/// One phone or tablet that backs up here.
public struct BackupDevice: Codable, Hashable, Sendable, Identifiable {
    public let id: Int64
    public let name: String
    /// "Camera Uploads/<name>"
    public let folder: String
    public let model: String?
    public let created: Int64
    public let last_seen: Int64
    /// Paused from Photos (web or another phone): the device sends nothing until resumed.
    public let paused: Bool
    /// What the device last said it still has to send.
    public let report: BackupReport?
    public let report_at: Int64?
    public let backed_up: Int
    public let bytes: Int64
    public let last_backup: Int64?
    public let in_flight: Int
    public let failed: Int
}

/// The device's heartbeat (`POST /api/backup/devices/{id}/report`), shown on the web.
public struct BackupReport: Codable, Hashable, Sendable {
    public var state: String
    public var pending: Int
    public var pending_bytes: Int64
    public var issues: Int
    public var current: String?
    public init(state: String, pending: Int, pending_bytes: Int64, issues: Int, current: String? = nil) {
        self.state = state; self.pending = pending; self.pending_bytes = pending_bytes; self.issues = issues; self.current = current
    }
}

/// What the dedupe check knows about one item.
public enum BackupCheckState: String, Codable, Sendable {
    /// These exact bytes are in the library, or were backed up before (even if since deleted).
    case have
    /// A library photo with the same capture second and size (copies from before, e.g. uploaded through Files).
    case likely
    case missing
}

/// One item of `POST /api/backup/check`. Without `sha256`, only `likely` and this device's own
/// earlier backups can answer; with it, exact copies anywhere in the library are found too.
public struct BackupCheckItem: Codable, Hashable, Sendable {
    public var key: String
    public var sha256: String?
    public var name: String?
    /// Local wall-clock seconds (as the library stores dates).
    public var taken: Int64?
    public var w: Int?
    public var h: Int?
    /// photo or video
    public var kind: String?
    public init(key: String, sha256: String? = nil, name: String? = nil, taken: Int64? = nil, w: Int? = nil, h: Int? = nil, kind: String? = nil) {
        self.key = key; self.sha256 = sha256; self.name = name; self.taken = taken; self.w = w; self.h = h; self.kind = kind
    }
}

public struct BackupCheckAnswer: Codable, Hashable, Sendable {
    public struct Result: Codable, Hashable, Sendable {
        public let key: String
        public let state: BackupCheckState
    }
    public let results: [Result]
}

/// The roles a photo's files play (`resources[].role`).
public enum BackupRole: String, Codable, Sendable, CaseIterable {
    case photo, video, live_video, raw, render
}

public struct BackupResource: Codable, Hashable, Sendable {
    public var role: BackupRole
    /// "IMG_1234.HEIC": the photo's name stem with this file's extension.
    public var name: String
    public var size: Int64
    /// Lowercase hex.
    public var sha256: String
    public init(role: BackupRole, name: String, size: Int64, sha256: String) {
        self.role = role; self.name = name; self.size = size; self.sha256 = sha256
    }
}

/// `POST /api/backup/assets`: one photo's files. Sending it again resumes it.
public struct BackupManifest: Codable, Hashable, Sendable {
    public var device: Int64
    /// This phone's own id for the photo (PHAsset.localIdentifier).
    public var key: String
    /// Local wall-clock seconds; used only when the file has no date of its own.
    public var taken: Int64?
    /// Minutes east of UTC.
    public var tz: Int?
    public var lat: Double?
    public var lon: Double?
    public var favorite: Bool
    public var resources: [BackupResource]
    /// "Back up again" for a photo deleted in Photos: sent afresh (nil otherwise: backup is one-way).
    public var again: Bool?
    public init(device: Int64, key: String, taken: Int64? = nil, tz: Int? = nil, lat: Double? = nil, lon: Double? = nil, favorite: Bool = false, resources: [BackupResource], again: Bool? = nil) {
        self.device = device; self.key = key; self.taken = taken; self.tz = tz; self.lat = lat; self.lon = lon; self.favorite = favorite; self.resources = resources
        self.again = again
    }
}

/// Where one photo is on the server.
public struct BackupAssetState: Codable, Hashable, Sendable {
    /// nil when the server already had everything (`state == "have"`).
    public let id: Int64?
    public let device: Int64?
    /// receiving, verifying, placed (in the inbox), filed (in the library), done (catalogued),
    /// failed, or have
    public let state: String
    public let error: String?
    /// The library photo, once catalogued.
    public let asset_id: UInt32?
    public let resources: [BackupUploadState]

    /// The bytes are safe on the NAS.
    public var isBackedUp: Bool { ["placed", "filed", "done", "have"].contains(state) }
    public var isFailed: Bool { state == "failed" }
}

public struct BackupUploadState: Codable, Hashable, Sendable {
    public let upload: String
    public let role: BackupRole
    public let name: String
    public let size: Int64
    public let chunk_size: Int64
    public let chunks: Int
    /// Chunk indexes the server still needs.
    public let missing: [Int]
    /// In the inbox, then where the sorter filed it.
    public let path: String?
}

/// `PUT /api/backup/uploads/{upload}/{n}`
public struct BackupChunkResult: Codable, Hashable, Sendable {
    public let received: Int
    public let chunks: Int
    /// receiving, or verifying when this chunk completed the photo
    public let state: String
}

/// `GET /api/backup/devices/{id}/gone`: photos this device backed up that the library no longer holds.
public struct BackupGoneList: Codable, Hashable, Sendable {
    public struct Item: Codable, Hashable, Sendable {
        public let key: String
        /// trash, deleted or missing
        public let why: String
        /// In Photos' trash: the library photo to restore.
        public let asset: UInt32?
        public var inTrash: Bool { why == "trash" }
    }
    public let gone: [Item]
}

public struct BackupPaused: Codable, Hashable, Sendable {
    public let paused: Bool
}

/// `Content-Digest: sha-256=:<base64>:` (RFC 9530) for a chunk.
public enum BackupDigest {
    public static func header(sha256 bytes: [UInt8]) -> String {
        "sha-256=:\(Data(bytes).base64EncodedString()):"
    }
    /// Lowercase hex, as manifests carry it.
    public static func hex(_ bytes: [UInt8]) -> String {
        bytes.map { String(format: "%02x", $0) }.joined()
    }
}

extension PhotosAPI {
    // MARK: phone backup

    /// `GET /api/backup`
    public func backupOverview() async throws -> BackupOverview { try await client.get("/api/backup") }

    /// `POST /api/backup/devices {install_id, name, model}`: this phone, registered once (the same
    /// install id answers the same device).
    public func registerBackupDevice(installID: String, name: String, model: String?) async throws -> BackupDevice {
        struct Body: Encodable { let install_id: String; let name: String; let model: String? }
        return try await client.send("POST", "/api/backup/devices", json: Body(install_id: installID, name: name, model: model))
    }

    /// `PATCH /api/backup/devices/{id} {name?, paused?}`: a new name renames its folder for later uploads.
    public func updateBackupDevice(_ id: Int64, name: String? = nil, paused: Bool? = nil) async throws -> BackupDevice {
        struct Body: Encodable { let name: String?; let paused: Bool? }
        return try await client.send("PATCH", "/api/backup/devices/\(id)", json: Body(name: name, paused: paused))
    }

    /// `DELETE /api/backup/devices/{id}`: forgets the device and its unfinished uploads. Its photos stay.
    public func forgetBackupDevice(_ id: Int64) async throws {
        let _: Empty = try await client.send("DELETE", "/api/backup/devices/\(id)")
    }

    /// `POST /api/backup/devices/{id}/report` → whether Photos paused this device.
    public func reportBackup(_ device: Int64, _ report: BackupReport) async throws -> Bool {
        let r: BackupPaused = try await client.send("POST", "/api/backup/devices/\(device)/report", json: report)
        return r.paused
    }

    /// `GET /api/backup/devices/{id}/gone`: what this phone backed up that was deleted in Photos since.
    public func backupGone(device: Int64) async throws -> [BackupGoneList.Item] {
        let r: BackupGoneList = try await client.get("/api/backup/devices/\(device)/gone")
        return r.gone
    }

    /// `POST /api/backup/check {device, items}` (up to 500) → state per key.
    public func checkBackup(device: Int64, items: [BackupCheckItem]) async throws -> [String: BackupCheckState] {
        struct Body: Encodable { let device: Int64; let items: [BackupCheckItem] }
        let r: BackupCheckAnswer = try await client.send("POST", "/api/backup/check", json: Body(device: device, items: items))
        return r.results.reduce(into: [:]) { $0[$1.key] = $1.state }
    }

    /// `POST /api/backup/assets`: start or resume one photo.
    public func beginBackup(_ manifest: BackupManifest) async throws -> BackupAssetState {
        try await client.send("POST", "/api/backup/assets", json: manifest)
    }

    /// `GET /api/backup/assets/{id}`
    public func backupAsset(_ id: Int64) async throws -> BackupAssetState { try await client.get("/api/backup/assets/\(id)") }

    /// `PUT /api/backup/uploads/{upload}/{n}` from memory (foreground). The background session
    /// sends the same request from a file (`chunkRequest`).
    public func uploadChunk(upload: String, index: Int, data: Data, sha256: [UInt8]) async throws -> BackupChunkResult {
        let (d, _) = try await client.raw("PUT", "/api/backup/uploads/\(upload)/\(index)", body: data, headers: ["Content-Type": "application/octet-stream", "Content-Digest": BackupDigest.header(sha256: sha256)])
        return try client.decode(BackupChunkResult.self, from: d)
    }

    /// The chunk request for a background `URLSession` upload task (body from a file): URL,
    /// method, digest and this session's cookie.
    public func chunkRequest(upload: String, index: Int, sha256: [UInt8]) async -> URLRequest {
        var r = URLRequest(url: await client.url("/api/backup/uploads/\(upload)/\(index)"))
        r.httpMethod = "PUT"
        r.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        r.setValue("application/json", forHTTPHeaderField: "Accept")
        r.setValue(BackupDigest.header(sha256: sha256), forHTTPHeaderField: "Content-Digest")
        for (k, v) in await client.authHeaders() { r.setValue(v, forHTTPHeaderField: k) }
        return r
    }
}

import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

// Files phase 5: earlier days of a folder, from the filesystem's snapshots (packages/contracts/files/README.md
// § Phase 5). The server answers `enabled: false` when it has none; the phone then shows nothing.

/// One day a folder can go back to (`snapshots.json` days).
public struct FilesSnapshotDay: Codable, Sendable, Identifiable, Hashable {
    /// `2026-12-01`
    public let day: String
    /// the snapshot's name on the server (opaque)
    public let snapshot: String
    /// what the folder held that day
    public let items: Int
    public var id: String { snapshot }

    /// Noon of that day in the phone's time zone (a day, not a moment).
    public var date: Date? {
        var c = DateComponents()
        let p = day.split(separator: "-").compactMap { Int($0) }
        guard p.count == 3 else { return nil }
        (c.year, c.month, c.day, c.hour) = (p[0], p[1], p[2], 12)
        return Calendar.current.date(from: c)
    }
}

/// `GET /api/nodes/{id}/snapshots`.
public struct FilesSnapshots: Codable, Sendable {
    public let enabled: Bool
    public let days: [FilesSnapshotDay]
}

/// An item of a folder on an earlier day, against the folder now (`snapshot-day.json` items).
public struct FilesSnapshotItem: Codable, Sendable, Identifiable, Hashable {
    public enum State: String, Codable, Sendable { case missing, changed, same }
    public let name: String
    public let folder: Bool
    public let size: Int64
    public let mtime: Int64
    /// an unknown state reads as `same` (nothing to bring back)
    public let state: State
    public var id: String { name }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = try c.decode(String.self, forKey: .name)
        folder = try c.decode(Bool.self, forKey: .folder)
        size = try c.decode(Int64.self, forKey: .size)
        mtime = try c.decode(Int64.self, forKey: .mtime)
        state = (try? c.decode(State.self, forKey: .state)) ?? .same
    }
}

/// `GET /api/nodes/{id}/snapshots/{snapshot}`.
public struct FilesSnapshotDayItems: Codable, Sendable {
    public let day: String
    public let snapshot: String
    public let items: [FilesSnapshotItem]

    /// What a restore would bring back: the missing and the changed.
    public var differing: [FilesSnapshotItem] { items.filter { $0.state != .same } }
}

/// `POST …/restore`: what came back, and nothing is deleted.
public struct FilesSnapshotRestored: Codable, Sendable, Equatable {
    public let day: String
    public let restored: Int
    public let replaced: Int
    public let skipped: Int
    /// everything that is back
    public var count: Int { restored + replaced }
}

public extension FilesAPI {
    func snapshots(_ id: Int) async throws -> FilesSnapshots { try await client.get("/api/nodes/\(id)/snapshots") }

    func snapshotDay(_ id: Int, _ snapshot: String) async throws -> FilesSnapshotDayItems {
        try await client.get("/api/nodes/\(id)/snapshots/\(FilesSnapshotPath.escape(snapshot))")
    }

    /// Brings a day back (`names`: only these items of the folder). Never deletes; a file that changed
    /// keeps what it had as an earlier version.
    func restoreSnapshot(_ id: Int, _ snapshot: String, names: [String]?) async throws -> FilesSnapshotRestored {
        struct Body: Encodable { let names: [String]? }
        let (data, _) = try await client.raw("POST", "/api/nodes/\(id)/snapshots/\(FilesSnapshotPath.escape(snapshot))/restore", body: try JSONEncoder().encode(Body(names: names)), headers: Self.guardHeader)
        return try client.decode(FilesSnapshotRestored.self, from: data)
    }
}

enum FilesSnapshotPath {
    /// A snapshot's name as one path segment.
    static func escape(_ s: String) -> String {
        s.addingPercentEncoding(withAllowedCharacters: CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._~")) ?? s
    }
}

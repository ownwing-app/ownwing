import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

// "Free up space" (docs/decisions/0006-phone-backup.md § Free up space): delete from the phone the
// photos and videos the NAS already holds, as Google Photos does. These are the rules that decide
// what may go; PhotosFeature feeds them what PhotoKit and the NAS say, right before deleting.
//
// A photo may leave the phone only when all of these hold:
// - the phone's own record says it is backed up (never enough on its own: see the last point);
// - the person did not ask to keep it (recent days, favorites);
// - every file backup sends for it (same settings: edited or original, the Live Photo's video,
//   the ProRAW DNG and its render) was read from the phone and hashed;
// - the NAS confirms, right now, that its library holds each of those files: same SHA-256 and
//   size, in a photo that is not in Photos' trash, on disk unchanged (`POST /api/backup/verify`).

// MARK: the server's answer

/// One file of a photo, as the phone has it now: what `POST /api/backup/verify` is asked about.
public struct BackupHeldFile: Codable, Hashable, Sendable {
    public var role: BackupRole
    public var size: Int64
    /// Lowercase hex.
    public var sha256: String
    public init(role: BackupRole, size: Int64, sha256: String) { self.role = role; self.size = size; self.sha256 = sha256 }
}

public struct BackupHeldItem: Codable, Hashable, Sendable {
    public var key: String
    public var files: [BackupHeldFile]
    public init(key: String, files: [BackupHeldFile]) { self.key = key; self.files = files }
}

/// `POST /api/backup/verify`: per key, whether the library holds each file now (same order).
public struct BackupVerifyAnswer: Codable, Hashable, Sendable {
    public struct Result: Codable, Hashable, Sendable {
        public let key: String
        public let held: [Bool]
    }
    public let results: [Result]
}

extension PhotosAPI {
    /// `POST /api/backup/verify {device, items}` (up to 500) → per key, held or not, file by file.
    /// Stricter than `checkBackup`: a hash that was only ever backed up, a key this phone sent, or
    /// a likely match never count.
    public func verifyBackup(device: Int64, items: [BackupHeldItem]) async throws -> [String: [Bool]] {
        struct Body: Encodable { let device: Int64; let items: [BackupHeldItem] }
        let r: BackupVerifyAnswer = try await client.send("POST", "/api/backup/verify", json: Body(device: device, items: items))
        return r.results.reduce(into: [:]) { $0[$1.key] = $1.held }
    }
}

// MARK: what the phone knows

/// SHA-256 and size of one file as read from the phone, and the asset's modification date then.
public struct FileHash: Codable, Hashable, Sendable {
    public var size: Int64
    public var sha256: String
    public var modified: Date?
    public init(size: Int64, sha256: String, modified: Date?) { self.size = size; self.sha256 = sha256; self.modified = modified }

    /// Read from the photo as it is now: the same modification date (to the millisecond, as a
    /// stored date comes back), or neither has one.
    public func isCurrent(for a: LocalAsset) -> Bool {
        switch (modified, a.modified) {
        case (nil, nil): return true
        case let (m?, n?): return abs(m.timeIntervalSince(n)) < 0.001
        default: return false
        }
    }
}

/// One photo on the phone, as Free up space weighs it.
public struct FreeUpCandidate: Hashable, Sendable {
    /// With its resources (and sizes) listed.
    public var asset: LocalAsset
    /// The phone's own backup record (nil: never looked at).
    public var state: BackupItemState?
    /// Backed up, then deleted in Photos (`GET /api/backup/devices/{id}/gone`): it never goes.
    public var deletedInPhotos = false
    /// Hashes of its files read from the phone; a file missing here could not be read (only in
    /// iCloud, or gone).
    public var hashes: [LocalAsset.Resource: FileHash]
    public init(asset: LocalAsset, state: BackupItemState?, hashes: [LocalAsset.Resource: FileHash] = [:], deletedInPhotos: Bool = false) {
        self.asset = asset; self.state = state; self.hashes = hashes; self.deletedInPhotos = deletedInPhotos
    }
}

/// What the person chose to keep on the phone anyway. Kept on the phone (`FreeUpOptions.key`).
public struct FreeUpOptions: Codable, Hashable, Sendable {
    public static let key = "photos.freeup.options"
    /// Keep photos taken in the last N days (0: none).
    public var keepDays = 0
    public var keepFavorites = false
    public init(keepDays: Int = 0, keepFavorites: Bool = false) { self.keepDays = keepDays; self.keepFavorites = keepFavorites }
    /// The choices the sheet offers.
    public static let dayChoices = [0, 7, 30, 90]
}

/// Why a photo stays on the phone.
public enum FreeUpReason: String, CaseIterable, Hashable, Sendable {
    /// Not backed up yet: waiting, going up, failed, or left out by the settings.
    case notBackedUp
    /// Backed up, then deleted in Photos: the NAS no longer holds it, so it stays on the phone.
    case deletedInPhotos
    case recent
    case favorite
    /// A file could not be read from the phone (only in iCloud, or it changed meanwhile).
    case notOnPhone
    /// The NAS does not hold every file (trashed in Photos, not catalogued yet, another version).
    case notConfirmed
    /// A Live Photo whose video is not on the NAS.
    case livePartial
}

public enum FreeUpVerdict: Hashable, Sendable {
    case delete
    case keep(FreeUpReason)
    public var deletes: Bool { self == .delete }
}

public enum FreeUpRules {
    /// The files the NAS must hold before the photo may go: exactly what backup sends with these settings.
    public static func required(_ a: LocalAsset, _ s: BackupSettings) -> [BackupPick] {
        BackupPlanner.picks(a, s)
    }

    /// Kept before any hashing or asking: not backed up, or the person keeps it. Cheap, so the
    /// floating button's estimate and the sheet both start here.
    public static func prefilter(_ a: LocalAsset, state: BackupItemState?, deletedInPhotos: Bool = false, _ s: BackupSettings, _ o: FreeUpOptions, now: Date = Date(), calendar: Calendar = .current) -> FreeUpReason? {
        // skipped, failed, still partial (uploading, verifying), queued, or never seen
        guard state == .done, BackupPlanner.wants(a, s) else { return .notBackedUp }
        if deletedInPhotos { return .deletedInPhotos }
        if o.keepFavorites && a.favorite { return .favorite }
        if o.keepDays > 0, let c = a.created {
            let since = calendar.date(byAdding: .day, value: -o.keepDays, to: calendar.startOfDay(for: now)) ?? now
            if c >= since { return .recent }
        }
        return nil
    }

    /// The question for the NAS: one entry per required file, in the order of `required`; nil
    /// when a required file was not read from the phone (nothing to ask: it stays).
    public static func question(_ c: FreeUpCandidate, _ s: BackupSettings) -> BackupHeldItem? {
        let picks = required(c.asset, s)
        guard !picks.isEmpty else { return nil }
        var files: [BackupHeldFile] = []
        for p in picks {
            guard let h = c.hashes[p.resource], h.size > 0, h.isCurrent(for: c.asset) else { return nil }
            files.append(BackupHeldFile(role: p.role, size: h.size, sha256: h.sha256))
        }
        return BackupHeldItem(key: c.asset.key, files: files)
    }

    /// The verdict for one photo, with the NAS's answer for its question (`held`, nil: not asked
    /// or no answer). Only `.delete` lets it go.
    public static func verdict(_ c: FreeUpCandidate, held: [Bool]?, _ s: BackupSettings, _ o: FreeUpOptions, now: Date = Date(), calendar: Calendar = .current) -> FreeUpVerdict {
        if let r = prefilter(c.asset, state: c.state, deletedInPhotos: c.deletedInPhotos, s, o, now: now, calendar: calendar) { return .keep(r) }
        let picks = required(c.asset, s)
        guard !picks.isEmpty else { return .keep(.notConfirmed) }
        // a Live Photo goes only with its motion
        if c.asset.isLive && !picks.contains(where: { $0.role == .live_video }) { return .keep(.livePartial) }
        guard let q = question(c, s) else { return .keep(.notOnPhone) }
        guard let held, held.count == q.files.count else { return .keep(.notConfirmed) }
        for (f, ok) in zip(q.files, held) where !ok {
            return .keep(f.role == .live_video ? .livePartial : .notConfirmed)
        }
        return .delete
    }

    /// Every verdict together: what goes, how much space it frees, and why the rest stays.
    public static func plan(_ cs: [FreeUpCandidate], held: [String: [Bool]], _ s: BackupSettings, _ o: FreeUpOptions, now: Date = Date(), calendar: Calendar = .current) -> FreeUpPlan {
        var p = FreeUpPlan()
        for c in cs {
            switch verdict(c, held: held[c.asset.key], s, o, now: now, calendar: calendar) {
            case .delete:
                p.keys.append(c.asset.key)
                let b = c.asset.bytesOnPhone
                p.bytes += b > 0 ? b : c.hashes.values.reduce(0) { $0 + $1.size }
                if c.asset.kind == .video { p.videos += 1 } else { p.photos += 1 }
            case .keep(let r):
                p.kept[r, default: 0] += 1
            }
        }
        return p
    }
}

/// What one Free up space would delete.
public struct FreeUpPlan: Hashable, Sendable {
    /// PhotoKit local identifiers, newest first as given.
    public var keys: [String] = []
    public var photos = 0
    public var videos = 0
    public var bytes: Int64 = 0
    public var kept: [FreeUpReason: Int] = [:]
    public init(keys: [String] = [], photos: Int = 0, videos: Int = 0, bytes: Int64 = 0, kept: [FreeUpReason: Int] = [:]) {
        self.keys = keys; self.photos = photos; self.videos = videos; self.bytes = bytes; self.kept = kept
    }
    public var count: Int { photos + videos }
    public var isEmpty: Bool { keys.isEmpty }
}

// MARK: words

public enum FreeUpText {
    /// The floating button: "Free up 2.4 GB".
    public static func button(_ bytes: Int64) -> String { t("ios.photos.freeup.button", "Free up {size}", ["size": BackupText.bytes(bytes)]) }

    /// "1,198 photos and 86 videos", "1 photo", "3 videos".
    public static func items(photos: Int, videos: Int) -> String {
        switch (photos, videos) {
        case (0, 0): return t("ios.photos.freeup.nothing", "Nothing")
        case (_, 0): return t("ios.photos.count.photos", "{n, plural, one {# photo} other {# photos}}", ["n": photos])
        case (0, _): return t("ios.photos.count.videos", "{n, plural, one {# video} other {# videos}}", ["n": videos])
        default: return t("ios.photos.freeup.photos_and_videos", "{photos, plural, one {# photo} other {# photos}} and {videos, plural, one {# video} other {# videos}}", ["photos": photos, "videos": videos])
        }
    }

    /// The big confirm button.
    public static func confirm(_ p: FreeUpPlan) -> String {
        t("ios.photos.freeup.confirm", "{n, plural, one {Delete # item from this iPhone} other {Delete # items from this iPhone}}", ["n": p.count])
    }

    public static func reason(_ r: FreeUpReason, _ n: Int) -> String {
        let v: [String: Any] = ["n": n]
        switch r {
        case .notBackedUp: return t("ios.photos.freeup.kept_not_backed_up", "{n, plural, one {# isn''t backed up yet} other {# aren''t backed up yet}}", v)
        case .deletedInPhotos: return t("ios.photos.freeup.kept_deleted", "{n, plural, one {# was deleted in OwnWing Photos} other {# were deleted in OwnWing Photos}}", v)
        case .recent: return t("ios.photos.freeup.kept_recent", "{n, plural, one {# is recent} other {# are recent}}", v)
        case .favorite: return t("ios.photos.freeup.kept_favorite", "{n, plural, one {# is a favorite} other {# are favorites}}", v)
        case .notOnPhone: return t("ios.photos.freeup.kept_icloud", "{n, plural, one {# is only in iCloud} other {# are only in iCloud}}", v)
        case .notConfirmed: return t("ios.photos.freeup.kept_unconfirmed", "{n, plural, one {# isn''t confirmed on your server} other {# aren''t confirmed on your server}}", v)
        case .livePartial: return t("ios.photos.freeup.kept_live", "{n, plural, one {# Live Photo''s video isn''t on your server} other {# Live Photos'' videos aren''t on your server}}", v)
        }
    }

    /// "Keep recent photos" choices.
    public static func keepDays(_ d: Int) -> String { d == 0 ? t("ios.photos.freeup.keep_off", "Off") : t("ios.photos.freeup.keep_days", "{n, plural, one {Last # day} other {Last # days}}", ["n": d]) }
}

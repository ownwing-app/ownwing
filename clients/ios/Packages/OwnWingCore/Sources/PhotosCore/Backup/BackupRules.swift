import Foundation
import OwnWingCore

// The rules of phone backup, with no PhotoKit or UIKit: what to send, when, and how to say where it
// stands. PhotosFeature feeds them what the phone knows; these tests run on Linux too.

// MARK: settings

/// What the person chose in Photos › Backup. Kept on the phone (UserDefaults, `BackupSettings.key`).
public struct BackupSettings: Codable, Hashable, Sendable {
    public static let key = "photos.backup.settings"

    public enum Edits: String, Codable, Sendable, CaseIterable {
        /// What Photos shows (iPhone edits applied). The owner's default (2026-11-30), as Google Photos.
        case edited
        /// The untouched capture.
        case original
    }

    public var enabled = false
    public var photos = true
    public var videos = true
    /// Album local identifiers to back up; empty = the whole library.
    public var albums: [String] = []
    /// Only photos taken from this day on; nil = everything.
    public var startDate: Date?
    public var edits: Edits = .edited
    public var cellular = false
    public var cellularVideos = false
    public var lowPower = false
    public var chargingOnly = false
    /// Paused until then (`.distantFuture`: until resumed).
    public var pausedUntil: Date?
    /// The first-run sheet was answered.
    public var onboarded = false

    public init() {}

    public func isPaused(at now: Date) -> Bool { pausedUntil.map { $0 > now } ?? false }

    /// Settings saved by an older version keep working: missing keys take their defaults.
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = BackupSettings.init()
        enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? d.enabled
        photos = try c.decodeIfPresent(Bool.self, forKey: .photos) ?? d.photos
        videos = try c.decodeIfPresent(Bool.self, forKey: .videos) ?? d.videos
        albums = try c.decodeIfPresent([String].self, forKey: .albums) ?? d.albums
        startDate = try c.decodeIfPresent(Date.self, forKey: .startDate)
        edits = try c.decodeIfPresent(Edits.self, forKey: .edits) ?? d.edits
        cellular = try c.decodeIfPresent(Bool.self, forKey: .cellular) ?? d.cellular
        cellularVideos = try c.decodeIfPresent(Bool.self, forKey: .cellularVideos) ?? d.cellularVideos
        lowPower = try c.decodeIfPresent(Bool.self, forKey: .lowPower) ?? d.lowPower
        chargingOnly = try c.decodeIfPresent(Bool.self, forKey: .chargingOnly) ?? d.chargingOnly
        pausedUntil = try c.decodeIfPresent(Date.self, forKey: .pausedUntil)
        onboarded = try c.decodeIfPresent(Bool.self, forKey: .onboarded) ?? d.onboarded
    }
}

// MARK: when

/// What the phone can tell about right now.
public struct BackupConditions: Hashable, Sendable {
    public enum Network: String, Sendable { case none, wifi, cellular, other }
    public var network: Network = .wifi
    /// Low Data Mode.
    public var constrained = false
    public var lowPower = false
    public var charging = true
    /// The server answered recently.
    public var reachable = true
    public var signedIn = true
    /// The person's OwnWing role includes a Photos library of their own (403 otherwise).
    public var hasLibrary = true
    /// Photo access: full or limited.
    public var photoAccess = true
    /// Paused from Photos (the web or another phone).
    public var serverPaused = false
    /// The NAS is out of space or this person's quota is used up.
    public var serverFull = false
    public init() {}
}

/// Whether backup may run now, and if not, the reason the status line gives.
public enum BackupGate: Hashable, Sendable {
    /// Go. `cellular`: on mobile data now (videos only if `videosToo`).
    case go(cellular: Bool, videosToo: Bool)
    case off
    case noAccess
    case signedOut
    case noLibrary
    case paused(until: Date)
    case pausedInPhotos
    case offline
    case waitingForWiFi
    case lowDataMode
    case lowPowerMode
    case waitingForPower
    case unreachable
    case serverFull

    public var canRun: Bool { if case .go = self { return true } else { return false } }

    /// The status line's words when backup is waiting ("" when it runs).
    public func reason(now: Date = Date(), calendar: Calendar = .current) -> String {
        switch self {
        case .go: return ""
        case .off: return t("ios.photos.gate.off", "Backup is off")
        case .noAccess: return t("ios.photos.gate.no_access", "OwnWing Photos needs access to your photos")
        case .signedOut: return t("ios.photos.gate.signed_out", "Sign in to OwnWing Photos to back up")
        case .noLibrary: return t("ios.photos.gate.no_library", "Your OwnWing role has no library to back up to")
        case .paused(let until):
            if until == .distantFuture || until.timeIntervalSince(now) > 30 * 86400 { return t("ios.photos.gate.paused", "Paused") }
            let f = DateFormatter()
            f.calendar = calendar
            f.timeZone = calendar.timeZone
            let sameDay = calendar.isDate(until, inSameDayAs: now)
            if I18n.current.code == "en" {
                f.locale = Locale(identifier: "en_US_POSIX")  // plain "9:15 PM", as the web writes it
                f.dateFormat = sameDay ? "h:mm a" : "EEEE h:mm a"
            } else {
                f.locale = I18n.locale
                f.setLocalizedDateFormatFromTemplate(sameDay ? "jmm" : "EEEEjmm")
            }
            return t("ios.photos.gate.paused_until", "Paused until {when}", ["when": f.string(from: until)])
        case .pausedInPhotos: return t("ios.photos.gate.paused_in_photos", "Paused in OwnWing Photos")
        case .offline: return t("ios.photos.gate.offline", "Waiting for a connection")
        case .waitingForWiFi: return t("ios.photos.gate.wifi", "Waiting for Wi-Fi")
        case .lowDataMode: return t("ios.photos.gate.low_data", "Paused: Low Data Mode")
        case .lowPowerMode: return t("ios.photos.gate.low_power", "Paused: Low Power Mode")
        case .waitingForPower: return t("ios.photos.gate.charge", "Waiting to charge")
        case .unreachable: return t("ios.photos.gate.unreachable", "Waiting for your server")
        case .serverFull: return t("ios.photos.gate.server_full", "Your server is full")
        }
    }
}

public enum BackupPolicy {
    /// First match wins: the person's own switches, then what the phone and the NAS allow.
    public static func gate(_ s: BackupSettings, _ c: BackupConditions, now: Date = Date()) -> BackupGate {
        if !s.enabled { return .off }
        if !c.photoAccess { return .noAccess }
        if !c.signedIn { return .signedOut }
        if !c.hasLibrary { return .noLibrary }
        if s.isPaused(at: now), let until = s.pausedUntil { return .paused(until: until) }
        if c.serverPaused { return .pausedInPhotos }
        if c.network == .none { return .offline }
        if c.constrained { return .lowDataMode }
        if c.lowPower && !s.lowPower { return .lowPowerMode }
        if s.chargingOnly && !c.charging { return .waitingForPower }
        if c.network == .cellular && !s.cellular { return .waitingForWiFi }
        if !c.reachable { return .unreachable }
        if c.serverFull { return .serverFull }
        let cell = c.network == .cellular
        return .go(cellular: cell, videosToo: !cell || s.cellularVideos)
    }

    /// When a pause chosen now ends: an hour, tomorrow morning (6:00), or until resumed.
    public enum PauseLength: String, CaseIterable, Sendable { case hour, tomorrow, untilResumed }
    public static func pauseEnd(_ l: PauseLength, now: Date = Date(), calendar: Calendar = .current) -> Date {
        switch l {
        case .hour: return now.addingTimeInterval(3600)
        case .tomorrow:
            let start = calendar.startOfDay(for: now)
            let next = calendar.date(byAdding: .day, value: 1, to: start) ?? now.addingTimeInterval(86400)
            return calendar.date(byAdding: .hour, value: 6, to: next) ?? next
        case .untilResumed: return .distantFuture
        }
    }
}

// MARK: needs you

/// Photos' backup card turns red when backup is off, or on but not getting anywhere: what's wrong,
/// in a line, and the one thing that fixes it. nil: nothing to warn about (it runs, or it waits for
/// something the person chose, such as Wi-Fi, charging or a pause). The same rule on Android.
public struct BackupAlert: Hashable, Sendable {
    public enum Fix: Hashable, Sendable {
        /// Backup is off: turn it on (the photo permission first).
        case turnOn
        /// The Photos session ended and couldn't be renewed: sign in again.
        case signIn
        /// No photo permission: ask, or open Settings.
        case allowAccess
        /// Try a pass again now.
        case retry
        /// Nothing here fixes it (the server is full, no library): the Backup page says more.
        case open
    }

    public let title: String
    public let detail: String
    public let fix: Fix

    /// How long the server may stay out of reach before it counts as failing (away from home a day is normal).
    public static let unreachableGrace: TimeInterval = 24 * 3600

    public static func of(_ s: BackupSettings, gate: BackupGate, lastError: String?, lastBackup: Date?, now: Date = Date()) -> BackupAlert? {
        if !s.enabled {
            return BackupAlert(title: t("ios.photos.alert.off", "Backup is off"),
                               detail: t("ios.photos.alert.off_detail", "Photos on this iPhone aren't on your server. Turn on backup to keep them safe."), fix: .turnOn)
        }
        switch gate {
        case .signedOut:
            return BackupAlert(title: t("ios.photos.alert.stopped", "Backup stopped"),
                               detail: lastError ?? t("ios.photos.alert.signed_out", "Your session with Photos ended. Sign in again to keep backing up."), fix: .signIn)
        case .noAccess:
            return BackupAlert(title: t("ios.photos.alert.no_access", "Backup can't see your photos"),
                               detail: t("ios.photos.alert.no_access_detail", "Allow access to your photos to back them up."), fix: .allowAccess)
        case .noLibrary:
            return BackupAlert(title: t("ios.photos.alert.stopped", "Backup stopped"), detail: gate.reason(now: now), fix: .open)
        case .serverFull:
            return BackupAlert(title: t("ios.photos.alert.stopped", "Backup stopped"), detail: gate.reason(now: now), fix: .open)
        case .unreachable:
            // a phone away from home waits quietly; a day without reaching the server is a problem
            if let last = lastBackup, now.timeIntervalSince(last) < unreachableGrace { return nil }
            return BackupAlert(title: t("ios.photos.alert.unreachable", "Backup can't reach your server"),
                               detail: lastError ?? gate.reason(now: now), fix: .retry)
        case .go:
            guard let lastError else { return nil }
            return BackupAlert(title: t("ios.photos.alert.problem", "Backup ran into a problem"), detail: lastError, fix: .retry)
        default:
            return nil
        }
    }
}

/// After each sign-in (OwnWing, or Photos connecting again), the phone asks once whether to back up
/// its photos, unless backup is already on. "Not now" holds until the next sign-in.
public enum BackupPrompt {
    public static func shouldAsk(_ s: BackupSettings, photosAvailable: Bool) -> Bool { photosAvailable && !s.enabled }
}

// MARK: what

/// One photo as PhotoKit describes it (filled by PhotosFeature).
public struct LocalAsset: Hashable, Sendable {
    public enum Kind: String, Sendable { case photo, video }
    /// PhotoKit's file kinds for this asset (PHAssetResourceType).
    public enum Resource: String, Hashable, Sendable {
        case photo, fullSizePhoto, alternatePhoto, pairedVideo, fullSizePairedVideo, video, fullSizeVideo, adjustmentData
    }
    public var key: String
    public var kind: Kind
    public var created: Date?
    /// Each resource PhotoKit has, with its original file name ("IMG_1234.HEIC", "FullSizeRender.jpg").
    public var resources: [Resource: String]
    /// The `.photo` resource is a DNG (ProRAW, or RAW only).
    public var photoIsRAW = false
    public var favorite = false
    public var pixelWidth = 0
    public var pixelHeight = 0
    /// Where Photos says it was taken (the server writes it only into files that have no place).
    public var lat: Double?
    public var lon: Double?
    /// When Photos last changed it (an edit, a revert): a hash of its files is good while this holds.
    public var modified: Date?
    /// Bytes of each file on the phone (as PhotoKit reports them), for "Free up 2.4 GB".
    public var sizes: [Resource: Int64] = [:]
    public init(key: String, kind: Kind, created: Date?, resources: [Resource: String], photoIsRAW: Bool = false, favorite: Bool = false,
                pixelWidth: Int = 0, pixelHeight: Int = 0, lat: Double? = nil, lon: Double? = nil) {
        self.key = key; self.kind = kind; self.created = created; self.resources = resources
        self.photoIsRAW = photoIsRAW; self.favorite = favorite; self.pixelWidth = pixelWidth; self.pixelHeight = pixelHeight
        self.lat = lat; self.lon = lon
    }

    /// The main file's name ("IMG_1234.HEIC"), for the dedupe check and the status line.
    public var name: String? { resources[.photo] ?? resources[.video] }

    public var isEdited: Bool { resources[.fullSizePhoto] != nil || resources[.fullSizeVideo] != nil }
    public var isLive: Bool { resources[.pairedVideo] != nil }
    /// The space this photo takes on the phone, all its files together.
    public var bytesOnPhone: Int64 { sizes.values.reduce(0, +) }
}

/// One file to send: which PhotoKit resource, in which role, under which name.
public struct BackupPick: Hashable, Sendable {
    public let role: BackupRole
    public let resource: LocalAsset.Resource
    public let name: String
}

public enum BackupPlanner {
    /// Does this photo belong in the backup at all (kind and start date; albums are checked by the caller)?
    public static func wants(_ a: LocalAsset, _ s: BackupSettings) -> Bool {
        if a.kind == .photo && !s.photos { return false }
        if a.kind == .video && !s.videos { return false }
        if let start = s.startDate, let c = a.created, c < start { return false }
        return true
    }

    /// The files to send for one photo. Edited (default): what Photos shows; Original: the capture.
    /// A ProRAW DNG always goes (it is the original), with the edited render beside it when edited;
    /// a Live Photo keeps its motion. Every file takes the photo's own name stem ("IMG_1234") with
    /// its own extension, so the files stay together ("FullSizeRender.jpg" becomes "IMG_1234.jpg").
    public static func picks(_ a: LocalAsset, _ s: BackupSettings) -> [BackupPick] {
        let edited = s.edits == .edited
        let stemSource = a.resources[.photo] ?? a.resources[.video] ?? a.resources.values.sorted().first ?? "IMG"
        let stem = stemOf(stemSource)
        func pick(_ role: BackupRole, _ r: LocalAsset.Resource) -> BackupPick? {
            guard let file = a.resources[r] else { return nil }
            return BackupPick(role: role, resource: r, name: "\(stem).\(extOf(file))")
        }
        var out: [BackupPick] = []
        switch a.kind {
        case .video:
            if edited, let p = pick(.video, .fullSizeVideo) { out.append(p) } else if let p = pick(.video, .video) { out.append(p) }
        case .photo:
            if a.photoIsRAW {
                if let p = pick(.raw, .photo) { out.append(p) }
                if edited, let p = pick(.render, .fullSizePhoto) { out.append(p) }
            } else {
                if edited, let p = pick(.photo, .fullSizePhoto) { out.append(p) } else if let p = pick(.photo, .photo) { out.append(p) }
                // RAW + JPEG from a camera app: the JPEG is the photo, the RAW rides beside it
                if let alt = a.resources[.alternatePhoto], extOf(alt).lowercased() == "dng", let p = pick(.raw, .alternatePhoto) { out.append(p) }
            }
            if a.isLive {
                if edited, let p = pick(.live_video, .fullSizePairedVideo) { out.append(p) } else if let p = pick(.live_video, .pairedVideo) { out.append(p) }
            }
        }
        // the server wants one extension per file of a photo
        var seen = Set<String>()
        return out.filter { seen.insert(extOf($0.name).lowercased()).inserted }
    }

    static func stemOf(_ name: String) -> String {
        guard let dot = name.lastIndex(of: "."), dot != name.startIndex else { return name }
        return String(name[..<dot])
    }
    static func extOf(_ name: String) -> String {
        guard let dot = name.lastIndex(of: ".") else { return "" }
        return String(name[name.index(after: dot)...])
    }

    /// Local wall-clock seconds for a capture instant, as the library stores dates, and the offset
    /// (minutes east of UTC) of the phone's time zone then.
    public static func localSeconds(_ date: Date, timeZone: TimeZone = .current) -> (seconds: Int64, offsetMinutes: Int) {
        let off = timeZone.secondsFromGMT(for: date)
        return (Int64(date.timeIntervalSince1970.rounded(.down)) + Int64(off), off / 60)
    }
}

// MARK: how

public enum ChunkPlan {
    public static func count(size: Int64, chunk: Int64) -> Int {
        guard size > 0, chunk > 0 else { return 0 }
        return Int((size + chunk - 1) / chunk)
    }
    /// Byte range of chunk `i`.
    public static func range(_ i: Int, size: Int64, chunk: Int64) -> Range<Int64> {
        let lo = Int64(i) * chunk
        return lo..<min(lo + chunk, size)
    }
}

/// What the phone remembers about one photo.
public enum BackupItemState: String, Codable, Sendable, CaseIterable {
    /// Seen, not looked at yet.
    case queued
    /// Files exported and hashed, manifest sent, chunks on their way.
    case uploading
    /// All chunks sent; the server is checking them.
    case verifying
    /// Safe on the NAS (sent now, or found there already).
    case done
    /// Last try failed; tried again after a pause.
    case failed
    /// Left out by the settings (start date, albums, kind).
    case skipped
}

public enum BackupRetry {
    /// 30 s, 2 min, 10 min, 1 h, then every 6 h.
    public static func delay(afterAttempt n: Int) -> TimeInterval {
        switch n {
        case ..<1: return 0
        case 1: return 30
        case 2: return 120
        case 3: return 600
        case 4: return 3600
        default: return 6 * 3600
        }
    }
    /// HTTP answers worth retrying by themselves (busy, server trouble); others need a look.
    public static func isTransient(status: Int) -> Bool {
        status == 429 || status == 408 || status == 423 || status >= 500
    }
}

// MARK: saying where it stands

public struct BackupCounts: Hashable, Sendable {
    public var done = 0
    public var pending = 0
    public var pendingBytes: Int64 = 0
    public var failed = 0
    /// Backed up once, then deleted in Photos (trash, emptied, missing): not counted in `done`.
    public var gone = 0
    public init(done: Int = 0, pending: Int = 0, pendingBytes: Int64 = 0, failed: Int = 0, gone: Int = 0) {
        self.done = done; self.pending = pending; self.pendingBytes = pendingBytes; self.failed = failed; self.gone = gone
    }
    public var total: Int { done + pending + failed }
    /// "Back up now" has something to do: photos waiting or on their way (what needs a look
    /// tries again on its own schedule, or from Needs a look).
    public var hasWork: Bool { pending > 0 }
    /// For the ring: how much is safe.
    public var fraction: Double { total == 0 ? 1 : Double(done) / Double(total) }
}

public enum BackupText {
    public static func count(_ n: Int) -> String {
        let f = NumberFormatter()
        f.numberStyle = .decimal
        f.locale = I18n.locale
        return f.string(from: NSNumber(value: n)) ?? "\(n)"
    }

    public static func bytes(_ b: Int64) -> String {
        let units = ["bytes", "KB", "MB", "GB", "TB"]
        var v = Double(b)
        var i = 0
        while v >= 1000 && i < units.count - 1 { v /= 1000; i += 1 }
        if i == 0 { return t("ios.photos.bytes", "{n} bytes", ["n": b]) }
        return v >= 10 ? "\(Int(v.rounded())) \(units[i])" : String(format: "%.1f %@", locale: I18n.locale, v, units[i])
    }

    /// The status card's title and detail line.
    public static func status(_ c: BackupCounts, gate: BackupGate, running: Bool, lastBackup: Date?, now: Date = Date()) -> (title: String, detail: String) {
        if case .off = gate { return (t("ios.photos.gate.off", "Backup is off"), t("ios.photos.status.turn_on", "Turn it on to keep this iPhone's photos on your server.")) }
        let left = t("ios.photos.status.left", "{n, plural, one {# left} other {# left}}", ["n": c.pending])
        if c.pending > 0 {
            if gate.canRun {
                let title = running ? t("ios.photos.status.backing_up", "Backing up · {left}", ["left": left]) : t("ios.photos.status.ready", "Ready · {left}", ["left": left])
                return (title, t("ios.photos.status.to_go", "{size} to go", ["size": bytes(c.pendingBytes)]))
            }
            return (gate.reason(now: now), t("ios.photos.status.left_size", "{left} · {size}", ["left": left, "size": bytes(c.pendingBytes)]))
        }
        let safe = t("ios.photos.status.all_backed_up", "{n, plural, one {1 photo or video backed up} other {All # photos and videos backed up}}", ["n": c.done])
        let issues = t("ios.photos.status.need_a_look", "{n, plural, one {# needs a look} other {# need a look}}", ["n": c.failed])
        if !gate.canRun, case .paused = gate { return (gate.reason(now: now), c.done > 0 ? safe : t("ios.photos.status.nothing_waiting", "Nothing waiting to go up")) }
        // nothing on the NAS from this iPhone yet: say what is going on, never "All 0 … backed up"
        if c.done == 0 {
            if c.failed > 0 { return (t("ios.photos.status.nothing_yet", "Nothing backed up yet"), issues) }
            if running { return (t("ios.photos.status.looking", "Looking for photos"), t("ios.photos.status.checking", "Checking what's on this iPhone")) }
            if c.gone > 0 { return (t("ios.photos.status.nothing_to_back_up", "Nothing to back up"), t("ios.photos.status.deleted_in_photos", "{n, plural, one {# was deleted in OwnWing Photos} other {# were deleted in OwnWing Photos}}", ["n": c.gone])) }
            return (t("ios.photos.status.nothing_to_back_up_yet", "Nothing to back up yet"), t("ios.photos.status.new_photos", "New photos go up as you take them"))
        }
        return (safe, c.failed > 0 ? issues : t("ios.photos.status.backed_up_ago", "Backed up {when}", ["when": ago(lastBackup, now: now)]))
    }

    public static func ago(_ d: Date?, now: Date = Date()) -> String {
        guard let d else { return t("ios.photos.ago.never", "never") }
        let s = now.timeIntervalSince(d)
        if s < 90 { return t("ios.photos.ago.now", "just now") }
        if s < 3600 { return t("ios.photos.ago.minutes", "{n} min ago", ["n": Int(s / 60)]) }
        if s < 86400 { return t("ios.photos.ago.hours", "{n, plural, one {an hour ago} other {# hours ago}}", ["n": Int(s / 3600)]) }
        return t("ios.photos.ago.days", "{n, plural, one {yesterday} other {# days ago}}", ["n": Int(s / 86400)])
    }
}

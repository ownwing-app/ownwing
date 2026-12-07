import Foundation

// Request bodies. Optionals left nil are not sent (the server reads a missing key as "unchanged").

/// `POST /api/assets/meta` — `{ids, …change}`, written into the files (exiftool) and undoable.
public struct MetaChange: Codable, Hashable, Sendable {
    /// "YYYY-MM-DDTHH:MM:SS" local wall-clock time
    public var taken_local: String?
    /// "+02:00"; only read together with `taken_local`
    public var tz: String?
    /// shift every date by this many seconds (the camera clock was wrong)
    public var shift_secs: Int64?
    /// [lat, lon]
    public var gps: [Double]?
    /// remove the location
    public var clear_gps: Bool?
    /// the owner's caption ("" clears it)
    public var description: String?
    /// quarter turns clockwise (negative = counter-clockwise)
    public var rotate: Int?

    public init(taken_local: String? = nil, tz: String? = nil, shift_secs: Int64? = nil, gps: [Double]? = nil, clear_gps: Bool? = nil, description: String? = nil, rotate: Int? = nil) {
        self.taken_local = taken_local; self.tz = tz; self.shift_secs = shift_secs; self.gps = gps
        self.clear_gps = clear_gps; self.description = description; self.rotate = rotate
    }

    /// A new date, as local wall-clock time, with its UTC offset when known ("+02:00").
    public static func date(_ local: String, tz: String? = nil) -> MetaChange { MetaChange(taken_local: local, tz: tz) }
    /// A new date from components (seconds are kept; the offset in minutes east of UTC).
    public static func date(year: Int, month: Int, day: Int, hour: Int, minute: Int, second: Int = 0, offsetMinutes: Int? = nil) -> MetaChange {
        .date(String(format: "%04d-%02d-%02dT%02d:%02d:%02d", year, month, day, hour, minute, second), tz: offsetMinutes.map(MetaChange.offset))
    }
    public static func shift(seconds: Int64) -> MetaChange { MetaChange(shift_secs: seconds) }
    public static func location(lat: Double, lon: Double) -> MetaChange { MetaChange(gps: [lat, lon]) }
    public static let clearLocation = MetaChange(clear_gps: true)
    public static func caption(_ text: String) -> MetaChange { MetaChange(description: text) }
    public static func rotate(quarterTurns: Int) -> MetaChange { MetaChange(rotate: quarterTurns) }

    /// 120 → "+02:00", -270 → "-04:30".
    public static func offset(_ minutes: Int) -> String {
        (minutes < 0 ? "-" : "+") + String(format: "%02d:%02d", abs(minutes) / 60, abs(minutes) % 60)
    }
}

/// The meta body: the ids next to the change's own keys (serde `flatten` on the server).
struct MetaBody: Encodable {
    let ids: [UInt32]
    let change: MetaChange

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        try c.encode(ids, forKey: Key("ids"))
        try change.encode(to: encoder)
    }

    struct Key: CodingKey {
        var stringValue: String
        var intValue: Int? { nil }
        init(_ s: String) { stringValue = s }
        init?(stringValue: String) { self.stringValue = stringValue }
        init?(intValue: Int) { nil }
    }
}

/// `POST /api/assets/flags`: any of favorite, archived, private, for every id.
public struct FlagsChange: Codable, Hashable, Sendable {
    public var ids: [UInt32]
    public var favorite: Bool?
    public var archived: Bool?
    /// the owner marks a photo private or not; Photos never overrides that choice
    public var `private`: Bool?

    public init(ids: [UInt32], favorite: Bool? = nil, archived: Bool? = nil, private isPrivate: Bool? = nil) {
        self.ids = ids; self.favorite = favorite; self.archived = archived; self.private = isPrivate
    }
}

/// `POST /api/albums` and `PATCH /api/albums/{id}`.
public struct AlbumEdit: Codable, Hashable, Sendable {
    public var name: String?
    public var description: String?
    public var cover_asset_id: UInt32?
    /// create only: photos to put in at once
    public var ids: [UInt32]?

    public init(name: String? = nil, description: String? = nil, cover_asset_id: UInt32? = nil, ids: [UInt32]? = nil) {
        self.name = name; self.description = description; self.cover_asset_id = cover_asset_id; self.ids = ids
    }
}

/// `PATCH /api/people/{id}`. A name of "" clears it.
public struct PersonEdit: Codable, Hashable, Sendable {
    public var name: String?
    public var hidden: Bool?
    public var cover_face_id: Int64?

    public init(name: String? = nil, hidden: Bool? = nil, cover_face_id: Int64? = nil) {
        self.name = name; self.hidden = hidden; self.cover_face_id = cover_face_id
    }
}

/// `POST /api/shares`: an album or a list of photos (one of them is required).
public struct ShareRequest: Codable, Hashable, Sendable {
    public var title: String?
    public var album_id: Int64?
    public var ids: [UInt32]?
    /// empty or nil = no password
    public var password: String?
    /// nil or 0 = never expires
    public var expires_days: Int?
    /// the server's default is true
    public var allow_download: Bool?

    public init(title: String? = nil, album_id: Int64? = nil, ids: [UInt32]? = nil, password: String? = nil, expires_days: Int? = nil, allow_download: Bool? = nil) {
        self.title = title; self.album_id = album_id; self.ids = ids; self.password = password
        self.expires_days = expires_days; self.allow_download = allow_download
    }
}

/// `POST /api/sorter/file`: file photos into a category, or (category nil) apply the sorter's own plan.
public struct SorterFileRequest: Codable, Hashable, Sendable {
    public var ids: [UInt32]
    /// a category key (camera, received, screenshot, meme, document, unsure)
    public var category: String?

    public init(ids: [UInt32], category: String? = nil) { self.ids = ids; self.category = category }
}

/// `POST /api/sorter/plan`: these photos, or every photo in a folder.
public struct SorterPlanRequest: Codable, Hashable, Sendable {
    public var ids: [UInt32]?
    public var folder: String?

    public init(ids: [UInt32]? = nil, folder: String? = nil) { self.ids = ids; self.folder = folder }
}

/// `POST /api/settings`: values are clamped by the server (trash 1…365 days, hour 0…23).
public struct SettingsChange: Codable, Hashable, Sendable {
    public var trash_days: Int?
    public var nightly_hour: Int?

    public init(trash_days: Int? = nil, nightly_hour: Int? = nil) { self.trash_days = trash_days; self.nightly_hour = nightly_hour }
}

/// `POST /api/faces/{id}/assign {person_id}`: null is sent, not left out (null = nobody).
struct FaceAssignBody: Encodable {
    let person_id: Int64?
    enum CodingKeys: CodingKey { case person_id }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(person_id, forKey: .person_id)
    }
}

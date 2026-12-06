import Foundation
import OwnWingCore

// Shapes of Photos' JSON answers (apps/photos/server/src/api.rs builds them with `json!()` in each
// handler, so the handler is the source of truth; fixtures in packages/contracts/photos/). Field names are the
// server's own snake_case. Ids: assets are `UInt32` (the timeline's record id), everything else
// (people, faces, albums, shares) `Int64`. Times are Unix seconds; `taken_at` is local wall-clock
// time (not UTC), like the timeline's `taken`.

// MARK: session & status

/// `GET /api/session`. Once signed in: the person's light or dark ("system", "light", "dark", from
/// OwnWing ID; the web applies it, the phone keeps the app's own `ownwing.appearance`) and who they
/// are.
public struct PhotosSession: Codable, Sendable {
    public let signed_in: Bool
    public let theme: String?
    public let user: User?
    /// behind the gateway: takes part in shared albums (`shared` scope)
    public let sharing: Bool?
    /// in the family: sees the family library (Together.swift)
    public let family: Bool?

    public struct User: Codable, Hashable, Sendable {
        public let name: String?
        public let username: String?
        /// who you are to OwnWing (what a shared album's `added_by` names)
        public let sub: String?
    }
}

/// `GET /api/status`: counts, background work and the change counter (`generation`).
public struct PhotosStatus: Codable, Hashable, Sendable {
    public let photos: Int?
    public let videos: Int?
    public let favorites: Int?
    public let archived: Int?
    public let trashed: Int?
    public let missing: Int?
    public let jobs: Jobs?
    public let last_scan: Int64?
    /// Set when the last scan stopped short because too many files seemed gone (a share offline).
    public let scan_guard: ScanGuard?
    public let generation: Int?

    public struct Jobs: Codable, Hashable, Sendable {
        public let thumbs: Int?
        public let proxy: Int?
        public let embed: Int?
        public let faces: Int?
        public let failed: Int?
        /// Queued work still to do (failures not counted).
        public var pending: Int { (thumbs ?? 0) + (proxy ?? 0) + (embed ?? 0) + (faces ?? 0) }
    }

    public struct ScanGuard: Codable, Hashable, Sendable {
        public let at: Int64?
        public let would_miss: Int?
        public let present: Int?
    }
}

// MARK: one photo

public struct Place: Codable, Hashable, Sendable {
    public let name: String?
    public let name_fr: String?
    public let name_ar: String?
    public let admin1: String?
    public let country: String?

    public var label: String? {
        [name, admin1 == name ? nil : admin1, country].compactMap { $0 }.filter { !$0.isEmpty }.prefix(2).joined(separator: ", ").nilIfEmpty
    }
}

/// A face on a photo; x, y, w, h are fractions of the picture.
public struct AssetFace: Codable, Hashable, Sendable, Identifiable {
    public let id: Int64
    public let person_id: Int64?
    public let name: String?
    public let x: Double
    public let y: Double
    public let w: Double
    public let h: Double
}

/// A file on disk. `role` is main, live (a Live Photo's motion), sidecar…; `mtime` is absent for
/// files in the trash.
public struct AssetFile: Codable, Hashable, Sendable {
    public let path: String
    public let size: Int64?
    public let role: String?
    public let mtime: Int64?
}

public struct AlbumRef: Codable, Hashable, Sendable, Identifiable {
    public let id: Int64
    public let name: String
}

/// `GET /api/asset/{id}`. Optionals wherever the file may not have the value.
/// Where a photo came from when the phone backup sent it ("Backed up from …" in Info).
public struct AssetSource: Codable, Hashable, Sendable {
    public let device: String
    public let at: Int64
}

public struct Asset: Codable, Hashable, Sendable, Identifiable {
    public let id: UInt32
    /// photo, video or live
    public let kind: String?
    /// present, trashed or missing
    public let status: String?
    /// Local wall-clock seconds.
    public let taken_at: Int64?
    /// Minutes east of UTC, when the file says.
    public let tz_offset: Int?
    /// exif, filename, mtime (mtime = undated)…
    public let taken_src: String?
    public let width: Int?
    public let height: Int?
    public let orientation: Int?
    public let duration_ms: Int?
    public let mime: String?
    public let make: String?
    public let model: String?
    public let lens: String?
    public let fnumber: Double?
    /// Exposure time in seconds (0.008 = 1/125 s).
    public let exposure: Double?
    public let iso: Int?
    public let focal: Double?
    public let lat: Double?
    public let lon: Double?
    public let alt: Double?
    public let place: Place?
    /// The owner's own caption, written into the file.
    public let description: String?
    /// What the description model sees (English, in the catalogue only).
    public let caption: String?
    public let video_codec: String?
    public let favorite: Bool?
    public let archived: Bool?
    public let key: String?
    public let live_video_id: UInt32?
    public let live_video_codec: String?
    public let trashed_at: Int64?
    public let thumbs_ok: Bool?
    /// The RAW file stacked under this photo.
    public let raw_id: UInt32?
    public let edited: Bool?
    /// An ID document, a card…: kept off Home, Memories and share links.
    public let `private`: Bool?
    /// auto or owner
    public let private_by: String?
    public let private_reason: String?
    /// The text Photos read in the picture.
    public let text: String?
    /// The text can be selected on the photo itself (`GET /api/asset/{id}/lines`).
    public let lines: Bool?
    public let faces: [AssetFace]?
    public let files: [AssetFile]?
    public let trash_files: [AssetFile]?
    public let albums: [AlbumRef]?
    /// Backed up from a phone: which one, and when (nil for everything else).
    public let backup: AssetSource?

    public var isVideo: Bool { kind == "video" }
    public var isLive: Bool { kind == "live" }
    public var isTrashed: Bool { status == "trashed" }
    public var isPrivate: Bool { self.private == true }
    public var isUndated: Bool { taken_src == "mtime" }
    public var mainFile: AssetFile? { files?.first { $0.role == "main" } ?? files?.first ?? trash_files?.first }
    public var fileName: String? { mainFile?.path.split(separator: "/").last.map(String.init) }
    public var folder: String? {
        guard let p = mainFile?.path, let i = p.lastIndex(of: "/") else { return nil }
        return String(p[..<i])
    }
    public var takenDate: Date? { taken_at.map { Date(timeIntervalSince1970: TimeInterval($0)) } }
    public var camera: String? {
        guard let model, !model.isEmpty else { return nil }
        if let make, !make.isEmpty, !model.lowercased().hasPrefix(make.lowercased()) { return "\(make) \(model)" }
        return model
    }
    /// "1/125 s", "2 s".
    public var shutter: String? {
        guard let exposure, exposure > 0 else { return nil }
        if exposure < 1 { return "1/\(Int((1 / exposure).rounded())) s" }
        return exposure == exposure.rounded() ? "\(Int(exposure)) s" : String(format: "%.1f s", exposure)
    }
    public var exif: String? {
        var parts: [String] = []
        if let focal { parts.append(t("ios.photos.exif.focal", "{mm} mm", ["mm": Int(focal.rounded())])) }
        if let fnumber { parts.append(String(format: "ƒ/%.1f", fnumber)) }
        if let shutter { parts.append(shutter) }
        if let iso { parts.append("ISO \(iso)") }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }
}

/// `POST /api/assets/brief`: what the list view shows per row.
public struct AssetBrief: Codable, Hashable, Sendable {
    public let name: String
    public let folder: String
    public let size: Int64?
    public let place: String?
    public let camera: String?
    /// the owner's description (not the model's caption)
    public let caption: String?
}

/// `GET /api/asset/{id}/lines`: where each line of text sits on the photo (Live Text).
public struct AssetLines: Codable, Hashable, Sendable {
    public let lines: [TextLine]
}

public struct TextLine: Codable, Hashable, Sendable {
    /// the text, words separated by single spaces
    public let t: String
    /// 8 numbers: corners in reading order (top-left, top-right, bottom-right, bottom-left) as x, y
    /// fractions of the picture
    public let q: [Double]
    /// each word's (start, end) along the line, fractions of its width, left to right on the picture
    public let w: [[Double]]?
    /// 1 = right to left (Arabic)
    public let r: Int?

    public var isRightToLeft: Bool { r == 1 }
    public var words: [String] { t.split(separator: " ").map(String.init) }
    /// The four corners as (x, y) fractions, or nil when the line has no usable quad.
    public var corners: [(x: Double, y: Double)]? {
        guard q.count == 8 else { return nil }
        return (0..<4).map { (q[2 * $0], q[2 * $0 + 1]) }
    }
}

// MARK: near-duplicates

/// `GET /api/similar`: groups of near-duplicates, best shot first in each; `extra` counts the
/// photos beyond each group's first.
public struct SimilarGroups: Codable, Hashable, Sendable {
    public let groups: [SimilarGroup]
    public let extra: Int?
}

public struct SimilarGroup: Codable, Hashable, Sendable, Identifiable {
    public let taken: Int64
    public let photos: [SimilarPhoto]
    public var id: UInt32 { photos.first?.id ?? 0 }
    public var best: SimilarPhoto? { photos.first }
}

public struct SimilarPhoto: Codable, Hashable, Sendable, Identifiable {
    public let id: UInt32
    public let key: String
    public let w: Int?
    public let h: Int?
    /// 0…1
    public let sharp: Double?
    public let favorite: Bool?
}

// MARK: editing

/// The non-destructive edit Photos renders into the file (apps/photos/server/src/edit.rs `Edit`).
/// Sliders are -1…1; missing fields decode to the server's defaults.
public struct PhotoEdit: Codable, Hashable, Sendable {
    /// normalised crop of the straightened image: [x, y, w, h] in 0…1
    public var crop: [Double]?
    /// quarter turns clockwise
    public var turns: Int
    /// small rotation in degrees (-45…45)
    public var straighten: Double
    public var exposure: Double
    public var contrast: Double
    public var highlights: Double
    public var shadows: Double
    public var warmth: Double
    public var saturation: Double
    public var auto: Bool
    /// mirror left to right (after the quarter turns)
    public var flip: Bool
    public var brilliance: Double
    public var brightness: Double
    public var blacks: Double
    public var vibrance: Double
    public var tint: Double
    public var vignette: Double
    /// a named look (`PhotoEdit.filters`) under the adjustments, at `filter_amount` (0…1)
    public var filter: String?
    public var filter_amount: Double

    public static let filters = ["vivid", "vivid-warm", "vivid-cool", "dramatic", "dramatic-warm", "dramatic-cool", "mono", "silvertone", "noir"]

    public init(crop: [Double]? = nil, turns: Int = 0, straighten: Double = 0, exposure: Double = 0, contrast: Double = 0, highlights: Double = 0,
                shadows: Double = 0, warmth: Double = 0, saturation: Double = 0, auto: Bool = false, flip: Bool = false, brilliance: Double = 0,
                brightness: Double = 0, blacks: Double = 0, vibrance: Double = 0, tint: Double = 0, vignette: Double = 0, filter: String? = nil,
                filter_amount: Double = 1) {
        self.crop = crop; self.turns = turns; self.straighten = straighten; self.exposure = exposure; self.contrast = contrast
        self.highlights = highlights; self.shadows = shadows; self.warmth = warmth; self.saturation = saturation; self.auto = auto
        self.flip = flip; self.brilliance = brilliance; self.brightness = brightness; self.blacks = blacks; self.vibrance = vibrance
        self.tint = tint; self.vignette = vignette; self.filter = filter; self.filter_amount = filter_amount
    }

    enum CodingKeys: String, CodingKey {
        case crop, turns, straighten, exposure, contrast, highlights, shadows, warmth, saturation, auto, flip
        case brilliance, brightness, blacks, vibrance, tint, vignette, filter, filter_amount
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        func d(_ k: CodingKeys) -> Double { (try? c.decodeIfPresent(Double.self, forKey: k)) ?? 0 }
        crop = try? c.decodeIfPresent([Double].self, forKey: .crop)
        turns = (try? c.decodeIfPresent(Int.self, forKey: .turns)) ?? 0
        straighten = d(.straighten); exposure = d(.exposure); contrast = d(.contrast); highlights = d(.highlights)
        shadows = d(.shadows); warmth = d(.warmth); saturation = d(.saturation)
        auto = (try? c.decodeIfPresent(Bool.self, forKey: .auto)) ?? false
        flip = (try? c.decodeIfPresent(Bool.self, forKey: .flip)) ?? false
        brilliance = d(.brilliance); brightness = d(.brightness); blacks = d(.blacks); vibrance = d(.vibrance)
        tint = d(.tint); vignette = d(.vignette)
        filter = try? c.decodeIfPresent(String.self, forKey: .filter)
        filter_amount = (try? c.decodeIfPresent(Double.self, forKey: .filter_amount)) ?? 1
    }

    /// No change at all (saving it is pointless; revert instead).
    public var isIdentity: Bool { self == PhotoEdit() }
}

/// `GET /api/asset/{id}/edit`: the saved edit, or null when the photo is untouched.
public struct EditState: Codable, Hashable, Sendable {
    public let edit: PhotoEdit?
}

// MARK: file operations

/// The answer of every action that changes files (trash, restore, move, meta, rename, sorter file,
/// empty trash, flags): how many changed, and the `batch` to undo it with (`POST /api/ops/undo`).
/// Each route fills its own count key.
public struct BatchResult: Codable, Hashable, Sendable {
    public let batch: String?
    public let trashed: Int?
    public let restored: Int?
    public let moved: Int?
    public let changed: Int?
    public let deleted: Int?
    /// rename: the file's new path
    public let path: String?

    /// Whichever count this route answers with.
    public var count: Int { trashed ?? restored ?? moved ?? changed ?? deleted ?? 0 }
}

/// `GET /api/ops`: the latest 60 batches of file operations, newest first.
public struct FileOp: Codable, Hashable, Sendable, Identifiable {
    public let batch: String
    /// trash, restore, move, meta, rename, edit, purge…
    public let kind: String
    public let files: Int
    public let at: Int64
    public let done: Int
    public let failed: Int
    public let undone: Int
    public let src: String?
    public let dst: String?
    public var id: String { batch }
    public var isUndone: Bool { undone > 0 && undone >= done }
}

// MARK: folders

public struct FolderEntry: Codable, Hashable, Sendable, Identifiable {
    public let name: String
    public let path: String
    /// photos in this folder and below
    public let count: Int?
    /// newest photo's taken_at (0 for an empty folder)
    public let latest: Int64?
    /// thumbnail key of the newest photo
    public let cover: String?
    public var id: String { path }
}

/// `GET /api/folders?path=`: the children of `path` ("" = library root); `count` is the photos
/// directly in `path`.
public struct FolderList: Codable, Hashable, Sendable {
    public let path: String
    public let count: Int?
    public let folders: [FolderEntry]
}

// MARK: search

public struct SearchChip: Codable, Hashable, Sendable {
    /// person, place, when or kind
    public let kind: String
    public let label: String
    /// the words of the question it came from
    public let source: String?
    // What a `when` or `kind` chip is, for the phone to word in its own language (older servers send
    // only `label`, the English text, which is the fallback).
    /// when: today, yesterday, this_week, last_week, this_month, last_month, year, years, month, season;
    /// kind: video, favorite, screenshot, live
    public var code: String? = nil
    public var year: Int? = nil
    public var year_to: Int? = nil
    /// 1...12
    public var month: Int? = nil
    /// summer, winter, spring, autumn
    public var season: String? = nil
}

extension SearchChip {
    /// The chip's words in the person's language: dates by Foundation, the rest by `t()`; the server's
    /// English `label` when it sent no `code`.
    public var displayLabel: String {
        func monthText(_ m: Int, _ y: Int?) -> String {
            var cal = Calendar(identifier: .gregorian); cal.timeZone = TimeZone(identifier: "UTC")!
            guard let d = cal.date(from: DateComponents(year: y ?? 2000, month: m, day: 1)) else { return label }
            let f = DateFormatter(); f.timeZone = cal.timeZone; f.locale = I18n.locale
            f.setLocalizedDateFormatFromTemplate(y == nil ? "LLLL" : "LLLL y")
            return f.string(from: d)
        }
        switch (kind, code) {
        case ("kind", "video"?): return t("ios.photos.chip.kind_video", "Videos")
        case ("kind", "favorite"?): return t("ios.photos.chip.kind_favorite", "Favorites")
        case ("kind", "screenshot"?): return t("ios.photos.chip.kind_screenshot", "Screenshots")
        case ("kind", "live"?): return t("ios.photos.chip.kind_live", "Live Photos")
        case ("when", "today"?): return t("ios.photos.chip.when_today", "Today")
        case ("when", "yesterday"?): return t("ios.photos.chip.when_yesterday", "Yesterday")
        case ("when", "this_week"?): return t("ios.photos.chip.when_this_week", "This week")
        case ("when", "last_week"?): return t("ios.photos.chip.when_last_week", "Last week")
        case ("when", "this_month"?): return t("ios.photos.chip.when_this_month", "This month")
        case ("when", "last_month"?): return t("ios.photos.chip.when_last_month", "Last month")
        case ("when", "year"?): if let y = year { return String(y) }
        case ("when", "years"?): if let y = year, let z = year_to { return "\(y)–\(z)" }
        case ("when", "month"?): if let m = month { return monthText(m, year) }
        case ("when", "season"?):
            if let s = season {
                if let y = year {
                    return t("ios.photos.chip.when_season_year", "{season, select, summer {Summer} winter {Winter} spring {Spring} other {Autumn}} {year}", ["season": s, "year": String(y)])
                }
                return t("ios.photos.chip.when_season", "{season, select, summer {Summer} winter {Winter} spring {Spring} other {Autumn}}", ["season": s])
            }
        default: break
        }
        return label
    }
}

/// How a search was read, from its response headers.
public struct SearchInfo: Hashable, Sendable {
    public var count: Int?
    /// en, fr or ar
    public var lang: String?
    /// the English the image model searched with, for a French or Arabic question
    public var translated: String?
    /// people, places, dates and kinds read from the question
    public var chips: [SearchChip]
    /// what is left for the image model
    public var rest: String?

    public init(count: Int? = nil, lang: String? = nil, translated: String? = nil, chips: [SearchChip] = [], rest: String? = nil) {
        self.count = count; self.lang = lang; self.translated = translated; self.chips = chips; self.rest = rest
    }

    /// Reads `x-search-count`, `x-search-lang`, `x-search-translated` (percent-encoded) and
    /// `x-search-read` (percent-encoded JSON `{chips, rest}`).
    public init(header: (String) -> String?) {
        self.init(count: header("x-search-count").flatMap { Int($0) }, lang: header("x-search-lang"),
                  translated: header("x-search-translated")?.removingPercentEncoding)
        if let read = header("x-search-read")?.removingPercentEncoding?.data(using: .utf8) {
            struct Read: Decodable { let chips: [SearchChip]?; let rest: String? }
            if let r = try? JSONDecoder().decode(Read.self, from: read) {
                chips = r.chips ?? []
                rest = r.rest
            }
        }
    }
}

extension String {
    var nilIfEmpty: String? { isEmpty ? nil : self }
}

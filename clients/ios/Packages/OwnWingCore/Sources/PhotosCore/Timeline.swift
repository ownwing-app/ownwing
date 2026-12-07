import Foundation

/// One photo in a timeline, from Photos' binary index (32 bytes each, little-endian; see
/// apps/photos/server/src/api.rs `write_record` and packages/contracts/photos/README.md).
public struct TimelineItem: Hashable, Sendable, Identifiable {
    public let id: UInt32
    /// Thumbnail key; `/t/<keyHex>/<size>`.
    public let key: UInt64
    /// Local wall-clock seconds when taken (not UTC). Day = taken / 86400.
    public let taken: Int64
    public let width: UInt16
    public let height: UInt16
    public let duration: UInt16
    public let flags: UInt8
    public let flags2: UInt8
    /// Average colour 0xRRGGBB, for placeholders.
    public let color: UInt32

    public var keyHex: String { String(format: "%016llx", key) }
    public var isVideo: Bool { flags & 1 != 0 }
    public var isLive: Bool { flags & 2 != 0 }
    public var isFavorite: Bool { flags & 4 != 0 }
    public var isArchived: Bool { flags & 8 != 0 }
    public var isTrashed: Bool { flags & 16 != 0 }
    public var hasThumb: Bool { flags & 32 == 0 }
    public var isUndated: Bool { flags & 64 != 0 }
    public var hasRaw: Bool { flags & 128 != 0 }
    public var isScreenshot: Bool { flags2 & 1 != 0 }
    public var isPrivate: Bool { flags2 & 2 != 0 }

    public var aspect: Double { height == 0 ? 1 : max(0.3, min(3.5, Double(width) / Double(height))) }
    public var day: Int64 { taken >= 0 ? taken / 86400 : (taken - 86399) / 86400 }
    /// Wall-clock date in UTC terms (the value already is local time).
    public var takenDate: Date { Date(timeIntervalSince1970: TimeInterval(taken)) }

    public init(id: UInt32, key: UInt64, taken: Int64, width: UInt16, height: UInt16, duration: UInt16, flags: UInt8, flags2: UInt8, color: UInt32) {
        self.id = id; self.key = key; self.taken = taken; self.width = width; self.height = height
        self.duration = duration; self.flags = flags; self.flags2 = flags2; self.color = color
    }
}

public extension TimelineItem {
    /// One photo's record built from its details (`GET /api/asset/{id}`) the way the server writes it
    /// (`api.rs` `write_record`), so the viewer can open that photo on its own: a hit on Home opens it
    /// by its id, without waiting for a list that holds it. The details carry no average colour: grey,
    /// the server's own default.
    init(asset a: Asset) {
        var (w, h) = (a.width ?? 0, a.height ?? 0)
        if w <= 0 || h <= 0 { (w, h) = (4, 3) }
        while w > 65535 || h > 65535 { w /= 2; h /= 2 }
        var flags: UInt8 = 0
        if a.kind == "video" { flags |= 1 }
        if a.kind == "live" { flags |= 2 }
        if a.favorite == true { flags |= 4 }
        if a.archived == true { flags |= 8 }
        if a.status == "trashed" { flags |= 16 }
        if a.thumbs_ok == false { flags |= 32 }
        if a.taken_src == "mtime" { flags |= 64 }
        if a.raw_id != nil { flags |= 128 }
        let folder = a.folder ?? ""
        let graphic = ["Screenshots", "Memes", "Documents"].contains { folder.hasPrefix($0) }
        self.init(id: a.id, key: UInt64(a.key ?? "", radix: 16) ?? 0, taken: a.taken_at ?? 0,
                  width: UInt16(w), height: UInt16(h), duration: UInt16(clamping: max(0, (a.duration_ms ?? 0) / 1000)),
                  flags: flags, flags2: (graphic ? 1 : 0) | (a.isPrivate ? 2 : 0), color: 0x808080)
    }
}

public enum TimelineParser {
    public static let recordSize = 32

    public static func parse(_ data: Data) -> [TimelineItem] {
        let n = data.count / recordSize
        guard n > 0 else { return [] }
        var out: [TimelineItem] = []
        out.reserveCapacity(n)
        data.withUnsafeBytes { (raw: UnsafeRawBufferPointer) in
            for i in 0..<n {
                let o = i * recordSize
                func u16(_ at: Int) -> UInt16 { UInt16(littleEndian: raw.loadUnaligned(fromByteOffset: o + at, as: UInt16.self)) }
                func u32(_ at: Int) -> UInt32 { UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: o + at, as: UInt32.self)) }
                func u64(_ at: Int) -> UInt64 { UInt64(littleEndian: raw.loadUnaligned(fromByteOffset: o + at, as: UInt64.self)) }
                out.append(TimelineItem(
                    id: u32(0), key: u64(4), taken: Int64(bitPattern: u64(12)),
                    width: u16(20), height: u16(22), duration: u16(24),
                    flags: raw[o + 26], flags2: raw[o + 27], color: u32(28)))
            }
        }
        return out
    }

    /// The inverse, for tests and previews.
    public static func encode(_ items: [TimelineItem]) -> Data {
        var d = Data(capacity: items.count * recordSize)
        func put<T: FixedWidthInteger>(_ v: T) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
        for it in items {
            put(it.id); put(it.key); put(it.taken); put(it.width); put(it.height); put(it.duration)
            d.append(it.flags); d.append(it.flags2); put(it.color)
        }
        return d
    }
}

/// A day of photos, newest first, as the library grid shows it.
public struct TimelineDay: Hashable, Sendable, Identifiable {
    public let day: Int64
    public var items: [TimelineItem]
    public var id: Int64 { day }
    public var date: Date { Date(timeIntervalSince1970: TimeInterval(day * 86400)) }
    public var isUndated: Bool { items.first?.isUndated ?? false }

    /// Groups a newest-first timeline into days, keeping undated photos in one group at the end.
    public static func group(_ items: [TimelineItem]) -> [TimelineDay] {
        var days: [TimelineDay] = []
        var undated: [TimelineItem] = []
        for it in items {
            if it.isUndated { undated.append(it); continue }
            if let last = days.last, last.day == it.day { days[days.count - 1].items.append(it) }
            else { days.append(TimelineDay(day: it.day, items: [it])) }
        }
        if !undated.isEmpty { days.append(TimelineDay(day: Int64.min / 86400, items: undated)) }
        return days
    }
}

/// What a timeline request asks for (`/api/timeline?view=…`).
public enum TimelineQuery: Hashable, Sendable {
    case library, favorites, archive, videos, live, trash, pets
    /// photos Photos or the owner marked private (ID documents, cards…)
    case `private`
    /// files the last scan could not find
    case missing
    case person(Int64), album(Int64), folder(String), similar(UInt32), range(from: Int64, to: Int64)
    /// photos inside a box: south, north, west, east (degrees)
    case bbox(s: Double, n: Double, w: Double, e: Double)
    /// the library of a space: your own, the family's (ids carry `FamilyID.bit`), or both
    case space(LibrarySpace)
    /// a shared album's photos (`GET /api/shared-albums/{id}/timeline`)
    case sharedAlbum(Int64)

    public var query: [URLQueryItem] {
        func view(_ v: String) -> URLQueryItem { .init(name: "view", value: v) }
        switch self {
        case .library: return [view("library")]
        case .favorites: return [view("favorites")]
        case .archive: return [view("archive")]
        case .videos: return [view("videos")]
        case .live: return [view("live")]
        case .trash: return [view("trash")]
        case .pets: return [view("pets")]
        case .private: return [view("private")]
        case .missing: return [view("missing")]
        case .person(let id): return [view("person"), .init(name: "person", value: String(id))]
        case .album(let id): return [view("album"), .init(name: "album", value: String(id))]
        case .folder(let p): return [view("folder"), .init(name: "folder", value: p)]
        case .similar(let id): return [view("similar"), .init(name: "id", value: String(id))]
        case .range(let from, let to): return [view("range"), .init(name: "from", value: String(from)), .init(name: "to", value: String(to))]
        case .bbox(let s, let n, let w, let e):
            return [view("bbox"), .init(name: "s", value: String(s)), .init(name: "n", value: String(n)), .init(name: "w", value: String(w)), .init(name: "e", value: String(e))]
        case .space(let s): return s == .personal ? [view("library")] : [view("library"), .init(name: "space", value: s.rawValue)]
        case .sharedAlbum(let id): return [.init(name: "shared", value: String(id))]
        }
    }
}

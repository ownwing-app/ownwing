import Foundation
import OwnWingCore

// People, albums, memories, the home page and the map (packages/contracts/photos/).

// MARK: people

/// `GET /api/people` (people with 3+ photos or a name) and `GET /api/people/{id}`.
public struct Person: Codable, Hashable, Sendable, Identifiable {
    public let id: Int64
    public let name: String?
    public let hidden: Bool?
    public let count: Int?
    /// Face id for `/api/face/{face}`.
    public let face: Int64?

    public var displayName: String { (name?.isEmpty == false ? name : nil) ?? t("ios.photos.unnamed", "Unnamed") }

    public init(id: Int64, name: String?, hidden: Bool? = false, count: Int? = nil, face: Int64? = nil) {
        self.id = id; self.name = name; self.hidden = hidden; self.count = count; self.face = face
    }
}

/// `GET /api/people/suggestions`: pairs that are probably the same person (at most 8).
public struct PeopleSuggestions: Codable, Hashable, Sendable {
    public let pairs: [Pair]

    public struct Pair: Codable, Hashable, Sendable {
        public let a: Person
        public let b: Person
        /// face similarity, 0.42…0.55
        public let sim: Double
    }
}

/// `GET /api/people/{id}/maybe`: unassigned faces close to this person (at most 60).
public struct MaybeFaces: Codable, Hashable, Sendable {
    public let faces: [Candidate]

    public struct Candidate: Codable, Hashable, Sendable, Identifiable {
        public let face: Int64
        public let asset: UInt32
        public let sim: Double
        public var id: Int64 { face }
    }
}

/// `POST /api/faces/{id}/assign`: who the face now belongs to (nil = nobody).
public struct FaceAssignment: Codable, Hashable, Sendable {
    public let person_id: Int64?
}

// MARK: albums

/// `GET /api/albums` (list) and `GET /api/albums/{id}` (detail: id, name, description, cover_asset_id).
public struct Album: Codable, Hashable, Sendable, Identifiable {
    public let id: Int64
    public let name: String
    public let description: String?
    public let count: Int?
    /// taken_at of the oldest and newest photo
    public let from: Int64?
    public let to: Int64?
    /// thumbnail key of the cover (the chosen one, else the newest photo)
    public let cover: String?
    /// cover's average colour, 0xRRGGBB
    public let color: UInt32?
    /// detail only: the photo chosen as cover
    public let cover_asset_id: UInt32?

    /// Older name for `cover`.
    public var cover_key: String? { cover }
}

/// `POST /api/albums`, `POST /api/shares`: the new row's id (and a share's token).
public struct Created: Codable, Hashable, Sendable {
    public let id: Int64
    public let token: String?
}

/// `POST|DELETE /api/albums/{id}/assets`.
public struct AlbumChange: Codable, Hashable, Sendable {
    public let added: Int?
    public let removed: Int?
}

// MARK: memories

public struct MemoryCover: Codable, Hashable, Sendable {
    public let key: String
    public let color: UInt32?
    public let id: UInt32?

    public init(key: String, color: UInt32? = nil, id: UInt32? = nil) { self.key = key; self.color = color; self.id = id }
}

/// One memory card. `kind` is on_this_day, trip, theme (moments), person, season or year; the extra
/// fields belong to some kinds only.
public struct Memory: Codable, Hashable, Sendable, Identifiable {
    public let kind: String
    public let id: String
    /// "" for a person with no name yet
    public let title: String
    public let count: Int?
    public let from: Int64?
    public let to: Int64?
    public let covers: [MemoryCover]?
    /// on_this_day
    public let place: String?
    public let years_ago: Int?
    /// person
    public let person: Int64?
    public let face: Int64?
    /// theme: the image-model query that finds its photos (`/api/search?q=`)
    public let query: String?
    /// trip
    public let days: Int?
    public let country: String?
    /// season: Winter, Spring, Summer or Autumn
    public let season: String?
    /// year: how many places it went to
    public let places: Int?

    enum CodingKeys: String, CodingKey { case kind, id, title, count, from, to, covers, place, years_ago, person, face, query, days, country, season, places }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        kind = try c.decode(String.self, forKey: .kind)
        // ids are strings for most kinds and numbers for some
        if let s = try? c.decode(String.self, forKey: .id) { id = s }
        else if let n = try? c.decode(Int64.self, forKey: .id) { id = String(n) }
        else { id = UUID().uuidString }
        title = (try? c.decode(String.self, forKey: .title)) ?? ""
        count = try? c.decode(Int.self, forKey: .count)
        from = try? c.decode(Int64.self, forKey: .from)
        to = try? c.decode(Int64.self, forKey: .to)
        covers = try? c.decode([MemoryCover].self, forKey: .covers)
        place = try? c.decode(String.self, forKey: .place)
        years_ago = try? c.decode(Int.self, forKey: .years_ago)
        person = try? c.decode(Int64.self, forKey: .person)
        face = try? c.decode(Int64.self, forKey: .face)
        query = try? c.decode(String.self, forKey: .query)
        days = try? c.decode(Int.self, forKey: .days)
        country = try? c.decode(String.self, forKey: .country)
        season = try? c.decode(String.self, forKey: .season)
        places = try? c.decode(Int.self, forKey: .places)
    }

    /// A memory made on the phone (a day from Home's Recently).
    public init(kind: String, id: String, title: String, count: Int? = nil, from: Int64? = nil, to: Int64? = nil, covers: [MemoryCover]? = nil, place: String? = nil) {
        self.kind = kind; self.id = id; self.title = title; self.count = count; self.from = from; self.to = to
        self.covers = covers; self.place = place; years_ago = nil; person = nil; face = nil; query = nil
        days = nil; country = nil; season = nil; places = nil
    }

    /// What the card opens.
    public var timeline: TimelineQuery? {
        if kind == "person", let person { return .person(person) }
        if let from, let to { return .range(from: from, to: to) }
        return nil
    }
}

public struct MemoryShelf: Codable, Hashable, Sendable, Identifiable {
    /// on_this_day, trips, moments, people, seasons, years
    public let id: String
    public let title: String
    public let memories: [Memory]
}

/// `GET /api/memories/feed`.
public struct MemoryFeed: Codable, Hashable, Sendable {
    public let featured: [Memory]?
    public let shelves: [MemoryShelf]

    enum CodingKeys: String, CodingKey { case featured, shelves }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        // `featured` is one memory (or null); a list is accepted too
        if let list = try? c.decode([Memory].self, forKey: .featured) { featured = list }
        else if let one = try? c.decode(Memory.self, forKey: .featured) { featured = [one] }
        else { featured = nil }
        shelves = (try? c.decode([MemoryShelf].self, forKey: .shelves)) ?? []
    }
}

/// `GET /api/memories`: the older "on this day" list, one card per earlier year with 3+ photos.
public struct OnThisDay: Codable, Hashable, Sendable, Identifiable {
    public let kind: String
    public let year: Int
    public let years_ago: Int
    public let count: Int
    public let place: String?
    /// thumbnail key
    public let cover: String
    public let color: UInt32?
    public let from: Int64
    public let to: Int64
    /// up to 60 photos, best first
    public let ids: [UInt32]?
    public var id: Int { year }
}

// MARK: home

/// `GET /api/home`: the home page's pieces.
public struct HomeFeed: Codable, Hashable, Sendable {
    /// photos for the moving backdrop (favourites first, then the best of each stretch of time)
    public let marquee: [MemoryCover]
    /// the last six days with photos, newest first
    public let recent_days: [Day]
    public let categories: Categories
    /// places photographed most (8+ photos), with the box around them for the map
    public let places: [PlaceCard]
    /// the people cards of the Memories feed (kind "person"), at most 10
    public let people: [Memory]

    public struct Day: Codable, Hashable, Sendable {
        public let from: Int64
        public let to: Int64
        public let count: Int
        public let place: String?
        public let covers: [MemoryCover]
        public var timeline: TimelineQuery { .range(from: from, to: to) }
    }

    public struct Category: Codable, Hashable, Sendable {
        public let count: Int
        public let covers: [MemoryCover]
    }

    public struct Categories: Codable, Hashable, Sendable {
        public let recent: Category?
        public let favorites: Category?
        public let videos: Category?
        public let live: Category?
    }

    public struct PlaceCard: Codable, Hashable, Sendable {
        public let name: String
        public let country: String?
        public let count: Int
        /// south, north, west, east
        public let s: Double
        public let n: Double
        public let w: Double
        public let e: Double
        public let covers: [MemoryCover]
        public var timeline: TimelineQuery { .bbox(s: s, n: n, w: w, e: e) }
    }
}

// MARK: map

/// `GET /api/map`: every located photo, sent as `[id, lat, lon, "thumbkey", taken]` arrays.
public struct MapPoint: Codable, Hashable, Sendable, Identifiable {
    public let id: UInt32
    public let lat: Double
    public let lon: Double
    public let key: String
    /// local wall-clock seconds
    public let taken: Int64

    public init(id: UInt32, lat: Double, lon: Double, key: String, taken: Int64) {
        self.id = id; self.lat = lat; self.lon = lon; self.key = key; self.taken = taken
    }

    public init(from decoder: Decoder) throws {
        var c = try decoder.unkeyedContainer()
        id = try c.decode(UInt32.self)
        lat = try c.decode(Double.self)
        lon = try c.decode(Double.self)
        key = try c.decode(String.self)
        taken = try c.decode(Int64.self)
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.unkeyedContainer()
        try c.encode(id); try c.encode(lat); try c.encode(lon); try c.encode(key); try c.encode(taken)
    }
}

/// Photo pins for the Places map: only the points in view (plus a margin), gathered on a grid a
/// sixth of the visible span wide, at most `maxPins` (the biggest), newest photo on top. Pure, so
/// it runs off the main thread and is tested on Linux.
public struct MapCluster: Hashable, Sendable, Identifiable {
    public let id: String
    public let lat: Double
    public let lon: Double
    public let cover: MapPoint
    public let count: Int
    public let s: Double, n: Double, w: Double, e: Double

    public static func compute(_ points: [MapPoint], centerLat: Double, centerLon: Double, spanLat: Double, spanLon: Double, maxPins: Int = 80) -> [MapCluster] {
        guard !points.isEmpty else { return [] }
        let latD = max(spanLat, 0.002), lonD = max(spanLon, 0.002)
        // a margin of half a screen each way so pins don't pop in at the edges
        let s = centerLat - latD, n = centerLat + latD
        let w = centerLon - lonD, e = centerLon + lonD
        let wholeWorld = lonD >= 180
        let cellLat = max(latD / 6, 0.0005), cellLon = max(lonD / 5, 0.0005)
        struct Acc { var sumLat: Double; var sumLon: Double; var cover: MapPoint; var count: Int; var s: Double; var n: Double; var w: Double; var e: Double }
        var cells: [Int64: Acc] = [:]
        for p in points {
            if !wholeWorld && (p.lat < s || p.lat > n || p.lon < w || p.lon > e) { continue }
            let k = Int64(floor(p.lat / cellLat)) &* 1_000_003 &+ Int64(floor(p.lon / cellLon))
            if var c = cells[k] {
                c.sumLat += p.lat; c.sumLon += p.lon; c.count += 1
                if p.taken > c.cover.taken { c.cover = p }
                c.s = min(c.s, p.lat); c.n = max(c.n, p.lat); c.w = min(c.w, p.lon); c.e = max(c.e, p.lon)
                cells[k] = c
            } else {
                cells[k] = Acc(sumLat: p.lat, sumLon: p.lon, cover: p, count: 1, s: p.lat, n: p.lat, w: p.lon, e: p.lon)
            }
        }
        return cells.map { k, c in
            MapCluster(id: "\(k)", lat: c.sumLat / Double(c.count), lon: c.sumLon / Double(c.count), cover: c.cover, count: c.count, s: c.s, n: c.n, w: c.w, e: c.e)
        }
        .sorted { $0.count > $1.count }
        .prefix(maxPins)
        .sorted { $0.count < $1.count }
    }
}

import XCTest
@testable import PhotosCore

final class PhotosTests: XCTestCase {
    func item(_ id: UInt32, taken: Int64, flags: UInt8 = 0) -> TimelineItem {
        TimelineItem(id: id, key: 0x00ab12cd34ef5678 &+ UInt64(id), taken: taken, width: 4032, height: 3024, duration: 0, flags: flags, flags2: 0, color: 0x808080)
    }

    func testBinaryRoundTrip() {
        let items = [item(1, taken: 1_700_000_000, flags: 4 | 2), item(2, taken: -86_400 * 3)]
        let data = TimelineParser.encode(items)
        XCTAssertEqual(data.count, 64)
        let parsed = TimelineParser.parse(data)
        XCTAssertEqual(parsed, items)
        XCTAssertTrue(parsed[0].isFavorite && parsed[0].isLive && !parsed[0].isVideo)
        XCTAssertEqual(parsed[0].keyHex, "00ab12cd34ef5679")
    }

    func testRecordLayoutMatchesServer() {
        // byte offsets from apps/photos/server/src/api.rs write_record
        var d = Data(count: 32)
        d[0] = 7                                  // id = 7
        d[4] = 0xff                               // key low byte
        d.replaceSubrange(12..<20, with: withUnsafeBytes(of: Int64(86_400 * 2 + 5).littleEndian, Array.init))
        d[20] = 0x10; d[21] = 0x00                // width 16
        d[22] = 0x09                              // height 9
        d[26] = 1                                 // video
        d[27] = 2                                 // private
        let it = TimelineParser.parse(d)[0]
        XCTAssertEqual(it.id, 7)
        XCTAssertEqual(it.key, 0xff)
        XCTAssertEqual(it.day, 2)
        XCTAssertEqual(it.width, 16)
        XCTAssertEqual(it.height, 9)
        XCTAssertTrue(it.isVideo && it.isPrivate)
    }

    func testGroupingKeepsUndatedLast() {
        let days = TimelineDay.group([item(1, taken: 86_400 * 10 + 50), item(2, taken: 86_400 * 10 + 10), item(3, taken: 0, flags: 64), item(4, taken: 86_400 * 9)])
        XCTAssertEqual(days.map(\.items.count), [2, 1, 1])
        XCTAssertTrue(days.last!.isUndated)
    }

    /// A photo opened by its id (a hit on Home): its record from its details, as the server writes it.
    func testRecordFromAsset() throws {
        let asset = try JSONDecoder().decode(Asset.self, from: Fixtures.data("photos", "asset.json"))
        let r = TimelineItem(asset: asset)
        XCTAssertEqual(r.id, asset.id)
        XCTAssertEqual(r.keyHex, "00ab12cd34ef5678")
        XCTAssertEqual(r.taken, 1755195725)
        XCTAssertEqual(r.width, 4032)
        XCTAssertEqual(r.height, 3024)
        XCTAssertEqual(r.duration, 0)
        XCTAssertTrue(r.isLive)
        XCTAssertTrue(r.isFavorite)
        XCTAssertFalse(r.isVideo || r.isArchived || r.isTrashed || r.isUndated || r.hasRaw || r.isScreenshot || r.isPrivate)
        XCTAssertTrue(r.hasThumb)
        let bare = TimelineItem(asset: try JSONDecoder().decode(Asset.self, from: Data(#"{"id": 9, "kind": "video", "duration_ms": 61500, "status": "trashed", "thumbs_ok": false, "taken_src": "mtime", "width": 0, "files": [{"path": "Screenshots/a.png", "role": "main"}]}"#.utf8)))
        XCTAssertEqual(bare.key, 0)
        XCTAssertEqual([bare.width, bare.height], [4, 3], "no size: the server's 4:3")
        XCTAssertEqual(bare.duration, 61)
        XCTAssertTrue(bare.isVideo && bare.isTrashed && bare.isUndated && bare.isScreenshot)
        XCTAssertFalse(bare.hasThumb)
    }

    func testJSONContracts() throws {
        let asset = try JSONDecoder().decode(Asset.self, from: Fixtures.data("photos", "asset.json"))
        XCTAssertEqual(asset.camera, "Apple iPhone 12 Pro")
        XCTAssertEqual(asset.place?.label, "Montréal, Quebec")
        XCTAssertEqual(asset.fileName, "IMG_0420.HEIC")
        XCTAssertNotNil(asset.exif)
        let people = try JSONDecoder().decode([Person].self, from: Fixtures.data("photos", "people.json"))
        XCTAssertEqual(people[1].displayName, "Unnamed")
        let feed = try JSONDecoder().decode(MemoryFeed.self, from: Fixtures.data("photos", "memories_feed.json"))
        XCTAssertEqual(feed.featured?.count, 1)
        XCTAssertEqual(feed.shelves.count, 6)
        XCTAssertEqual(feed.shelves[3].memories[0].id, "person-1")
        XCTAssertEqual(feed.shelves[3].memories[0].title, "")
    }

    func testViewQueries() {
        XCTAssertEqual(TimelineQuery.person(5).query.map(\.value), ["person", "5"])
        XCTAssertEqual(TimelineQuery.library.query.first?.value, "library")
    }
}

final class MapClusterTests: XCTestCase {
    func testOnlyVisiblePointsAndCapped() {
        var pts: [MapPoint] = []
        for i in 0..<5000 { pts.append(MapPoint(id: UInt32(i), lat: 45.5 + Double(i % 100) * 0.001, lon: -73.6 + Double(i / 100) * 0.001, key: "k\(i)", taken: Int64(i))) }
        pts.append(MapPoint(id: 99999, lat: 48.85, lon: 2.35, key: "paris", taken: 1))
        let near = MapCluster.compute(pts, centerLat: 45.55, centerLon: -73.575, spanLat: 0.2, spanLon: 0.2, maxPins: 40)
        XCTAssertLessThanOrEqual(near.count, 40)
        XCTAssertFalse(near.contains { $0.cover.key == "paris" }, "off-screen points stay out")
        let world = MapCluster.compute(pts, centerLat: 0, centerLon: 0, spanLat: 170, spanLon: 360)
        XCTAssertEqual(world.reduce(0) { $0 + $1.count }, pts.count, "the whole world keeps every point")
        XCTAssertEqual(world.first { $0.cover.key == "paris" }?.count, 1)
    }
}

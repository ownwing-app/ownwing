import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

/// Photos' REST API (apps/photos/server/src/api.rs), every route the server has; the route table is in
/// packages/contracts/photos/README.md. Sign-in is OwnWing ID: an OwnWing token becomes Photos' own session cookie,
/// `photos_session`, valid 400 days. Actions marked "changes files" reach the owner's real files on
/// the NAS and answer a `batch` that `undo(batch:)` reverses.
public struct PhotosAPI: Sendable {
    public static let cookie = "photos_session"
    public let client: APIClient
    public init(client: APIClient) { self.client = client }

    private struct IDs: Encodable { let ids: [UInt32] }

    // MARK: session

    /// `GET /api/session`
    public func session() async throws -> PhotosSession {
        try await client.get("/api/session")
    }

    /// `POST /api/auth/phone {token, deviceName?}`: an OwnWing token (aud "photos") → Photos' own session cookie.
    /// `deviceName` names the session (signed-in devices are listed in OwnWing ID).
    public func signIn(ownwingToken: String, deviceName: String? = nil) async throws {
        struct Body: Encodable { let token: String; let deviceName: String? }
        let (_, http) = try await client.raw("POST", "/api/auth/phone", body: try JSONEncoder().encode(Body(token: ownwingToken, deviceName: deviceName)))
        guard let token = APIClient.cookies(from: http)[PhotosAPI.cookie] else {
            throw APIError.server(status: http.statusCode, message: t("ios.photos.api.no_session", "Photos didn't start a session."))
        }
        await client.setCredential(.cookies([PhotosAPI.cookie: token]))
    }

    /// `POST /api/logout`
    public func signOut() async {
        _ = try? await client.raw("POST", "/api/logout", body: Data("{}".utf8))
        await client.setCredential(nil)
    }

    // MARK: status & live updates

    /// `GET /api/status`
    public func status() async throws -> PhotosStatus { try await client.get("/api/status") }

    /// `GET /api/events` (Server-Sent Events): the library's generation each time it changes, the
    /// current one first. Ends when the connection drops (subscribe again; the first value then
    /// tells whether anything changed meanwhile) and throws `APIError.unauthorized` on a 401.
    public func events() async -> AsyncThrowingStream<Int, Error> {
        var req = URLRequest(url: await client.url("/api/events"))
        req.setValue("text/event-stream", forHTTPHeaderField: "Accept")
        req.setValue("no-cache", forHTTPHeaderField: "Cache-Control")
        for (k, v) in await client.authHeaders() { req.setValue(v, forHTTPHeaderField: k) }
        let request = req
        return AsyncThrowingStream { continuation in
            let task = EventStreamTask(continuation: continuation)
            continuation.onTermination = { _ in task.cancel() }
            task.start(request)
        }
    }

    // MARK: timelines

    /// `GET /api/timeline?view=…`: the whole view in one binary answer. Pass the last ETag to get
    /// nil (304) when nothing changed.
    public func timeline(_ view: TimelineQuery, etag: String? = nil) async throws -> (items: [TimelineItem], etag: String?)? {
        if case .sharedAlbum(let id) = view {
            let (data, _) = try await client.raw("GET", "/api/shared-albums/\(id)/timeline")
            return (TimelineParser.parse(data), nil)
        }
        let (data, http) = try await client.raw("GET", "/api/timeline", query: view.query, headers: etag.map { ["If-None-Match": $0] } ?? [:])
        if http.statusCode == 304 { return nil }
        return (TimelineParser.parse(data), http.value(forHTTPHeaderField: "ETag"))
    }

    /// `GET /api/search?q=…[&sort=date]`: best matches first (or newest first), as timeline records,
    /// with how the question was read.
    public func search(_ q: String, sortByDate: Bool = false) async throws -> (items: [TimelineItem], info: SearchInfo) {
        var query: [URLQueryItem] = [.init(name: "q", value: q)]
        if sortByDate { query.append(.init(name: "sort", value: "date")) }
        let (data, http) = try await client.raw("GET", "/api/search", query: query)
        return (TimelineParser.parse(data), SearchInfo(header: { http.value(forHTTPHeaderField: $0) }))
    }

    /// `POST /api/thumbhashes {ids}` (up to 2000): each photo's ThumbHash bytes, for placeholders.
    /// Photos without one are left out.
    public func thumbhashes(_ ids: [UInt32]) async throws -> [UInt32: Data] {
        let raw: [String: String] = try await client.send("POST", "/api/thumbhashes", json: IDs(ids: ids))
        return raw.reduce(into: [:]) { acc, kv in
            if let id = UInt32(kv.key), let d = Data(base64Encoded: kv.value) { acc[id] = d }
        }
    }

    /// `POST /api/assets/brief {ids}` (up to 1000): name, folder, size, place, camera, caption per photo.
    public func briefs(_ ids: [UInt32]) async throws -> [UInt32: AssetBrief] {
        let raw: [String: AssetBrief] = try await client.send("POST", "/api/assets/brief", json: IDs(ids: ids))
        return raw.reduce(into: [:]) { acc, kv in if let id = UInt32(kv.key) { acc[id] = kv.value } }
    }

    /// `GET /api/daylabels`: the main place of each day (day = taken / 86400).
    public func dayLabels() async throws -> [Int64: String] {
        let raw: [String: String] = try await client.get("/api/daylabels")
        return raw.reduce(into: [:]) { acc, kv in if let d = Int64(kv.key) { acc[d] = kv.value } }
    }

    /// `GET /api/home`: backdrop photos, recent days, categories, places, people.
    public func home() async throws -> HomeFeed { try await client.get("/api/home") }

    // MARK: one photo

    /// `GET /api/asset/{id}`
    public func asset(_ id: UInt32) async throws -> Asset { try await client.get("/api/asset/\(id)") }

    /// `GET /api/asset/{id}/lines`: where the text sits on the photo (empty when not read yet).
    public func lines(_ id: UInt32) async throws -> [TextLine] {
        let r: AssetLines = try await client.get("/api/asset/\(id)/lines")
        return r.lines
    }

    // MARK: near-duplicates

    /// `GET /api/similar`
    public func similarGroups() async throws -> SimilarGroups { try await client.get("/api/similar") }

    /// Resolves a group the way the web's Similar page does: the photos not kept go to the trash
    /// (changes files). Nil when there is nothing to trash. Keeping a whole group is only remembered
    /// on the device (the web keeps it in local storage too).
    @discardableResult
    public func resolveSimilar(_ group: SimilarGroup, keep: Set<UInt32>) async throws -> BatchResult? {
        let drop = group.photos.map(\.id).filter { !keep.contains($0) }
        guard !drop.isEmpty, drop.count < group.photos.count else { return nil }
        return try await trash(drop)
    }

    // MARK: flags (catalogue only)

    /// `POST /api/assets/flags {ids, favorite?, archived?, private?}` → `changed`.
    @discardableResult
    public func setFlags(_ change: FlagsChange) async throws -> BatchResult {
        try await client.send("POST", "/api/assets/flags", json: change)
    }

    @discardableResult
    public func setFavorite(_ ids: [UInt32], _ on: Bool) async throws -> BatchResult { try await setFlags(FlagsChange(ids: ids, favorite: on)) }
    @discardableResult
    public func setArchived(_ ids: [UInt32], _ on: Bool) async throws -> BatchResult { try await setFlags(FlagsChange(ids: ids, archived: on)) }
    @discardableResult
    public func setPrivate(_ ids: [UInt32], _ on: Bool) async throws -> BatchResult { try await setFlags(FlagsChange(ids: ids, private: on)) }

    // MARK: trash (changes files)

    /// `POST /api/assets/trash {ids}`: into Photos' trash (kept `trash_days`, restorable) → `trashed`, `batch`.
    @discardableResult
    public func trash(_ ids: [UInt32]) async throws -> BatchResult {
        try await client.send("POST", "/api/assets/trash", json: IDs(ids: ids))
    }

    /// `POST /api/assets/restore {ids}` → `restored`, `batch`.
    @discardableResult
    public func restore(_ ids: [UInt32]) async throws -> BatchResult {
        try await client.send("POST", "/api/assets/restore", json: IDs(ids: ids))
    }

    /// `POST /api/trash/empty`: deletes everything in the trash for good → `deleted`.
    @discardableResult
    public func emptyTrash() async throws -> BatchResult {
        try await client.send("POST", "/api/trash/empty")
    }

    // MARK: files and metadata (changes files)

    /// `POST /api/assets/move {ids, folder}` → `moved`, `batch`.
    @discardableResult
    public func move(_ ids: [UInt32], to folder: String) async throws -> BatchResult {
        struct Body: Encodable { let ids: [UInt32]; let folder: String }
        return try await client.send("POST", "/api/assets/move", json: Body(ids: ids, folder: folder))
    }

    /// `POST /api/assets/meta {ids, …change}`: date, time zone, shift, location, caption, rotation,
    /// written into the files → `changed`, `batch`.
    @discardableResult
    public func changeMeta(_ ids: [UInt32], _ change: MetaChange) async throws -> BatchResult {
        try await client.send("POST", "/api/assets/meta", json: MetaBody(ids: ids, change: change))
    }

    /// Rotation by quarter turns (negative = counter-clockwise), through `changeMeta`.
    @discardableResult
    public func rotate(_ id: UInt32, quarterTurns: Int) async throws -> BatchResult {
        try await changeMeta([id], .rotate(quarterTurns: quarterTurns))
    }

    /// `POST /api/asset/{id}/rename {name}`: the new file name with its extension → `path`, `batch`.
    @discardableResult
    public func rename(_ id: UInt32, to name: String) async throws -> BatchResult {
        struct Body: Encodable { let name: String }
        return try await client.send("POST", "/api/asset/\(id)/rename", json: Body(name: name))
    }

    // MARK: edits (changes files; the original is kept and Revert puts it back)

    /// `GET /api/asset/{id}/edit`: the saved edit, nil when untouched.
    public func edit(_ id: UInt32) async throws -> PhotoEdit? {
        let r: EditState = try await client.get("/api/asset/\(id)/edit")
        return r.edit
    }

    /// `POST /api/asset/{id}/edit`: renders the edit into the file; answers its path.
    @discardableResult
    public func saveEdit(_ id: UInt32, _ edit: PhotoEdit) async throws -> String? {
        struct R: Decodable { let path: String? }
        let r: R = try await client.send("POST", "/api/asset/\(id)/edit", json: edit)
        return r.path
    }

    /// `POST /api/asset/{id}/revert`: back to the original.
    public func revertEdit(_ id: UInt32) async throws {
        let _: Empty = try await client.send("POST", "/api/asset/\(id)/revert")
    }

    /// `POST /api/asset/{id}/edit/preview[?small=1]`: a JPEG of the edit (crop not applied; the
    /// editor shows it), 2560 px or 360 px for the filter strip. No side effects.
    public func previewEdit(_ id: UInt32, _ edit: PhotoEdit, small: Bool = false) async throws -> Data {
        let (data, _) = try await client.raw("POST", "/api/asset/\(id)/edit/preview", query: small ? [.init(name: "small", value: "1")] : [],
                                             body: try JSONEncoder().encode(edit), headers: ["Accept": "image/jpeg"])
        return data
    }

    // MARK: undo

    /// `GET /api/ops`: the latest 60 batches of file operations, newest first.
    public func ops() async throws -> [FileOp] { try await client.get("/api/ops") }

    /// `POST /api/ops/undo {batch}`: reverses a batch; answers how many files went back.
    @discardableResult
    public func undo(batch: String) async throws -> Int {
        struct Body: Encodable { let batch: String }
        struct R: Decodable { let undone: Int? }
        let r: R = try await client.send("POST", "/api/ops/undo", json: Body(batch: batch))
        return r.undone ?? 0
    }

    // MARK: folders

    /// `GET /api/folders?path=` ("" = the library's top level).
    public func folders(_ path: String = "") async throws -> FolderList { try await client.get("/api/folders", query: [.init(name: "path", value: path)]) }

    /// `POST /api/folders {path}`: makes the folder (and its parents) on disk; answers the clean path.
    @discardableResult
    public func createFolder(_ path: String) async throws -> String {
        struct Body: Encodable { let path: String }
        struct R: Decodable { let path: String }
        let r: R = try await client.send("POST", "/api/folders", json: Body(path: path))
        return r.path
    }

    // MARK: albums

    /// `GET /api/albums`, newest photos first.
    public func albums() async throws -> [Album] { try await client.get("/api/albums") }

    /// `GET /api/albums/{id}`: id, name, description, cover_asset_id.
    public func album(_ id: Int64) async throws -> Album { try await client.get("/api/albums/\(id)") }

    /// `POST /api/albums {name, description?, ids?}` → the new album's id.
    public func createAlbum(name: String, description: String? = nil, ids: [UInt32]? = nil) async throws -> Int64 {
        let r: Created = try await client.send("POST", "/api/albums", json: AlbumEdit(name: name, description: description, ids: ids))
        return r.id
    }

    /// `PATCH /api/albums/{id} {name?, description?, cover_asset_id?}`
    public func updateAlbum(_ id: Int64, _ change: AlbumEdit) async throws {
        let _: Empty = try await client.send("PATCH", "/api/albums/\(id)", json: change)
    }

    /// `DELETE /api/albums/{id}` (the photos stay).
    public func deleteAlbum(_ id: Int64) async throws {
        let _: Empty = try await client.send("DELETE", "/api/albums/\(id)")
    }

    /// `POST /api/albums/{id}/assets {ids}` → how many were new to it.
    @discardableResult
    public func addToAlbum(_ id: Int64, _ ids: [UInt32]) async throws -> Int {
        let r: AlbumChange = try await client.send("POST", "/api/albums/\(id)/assets", json: IDs(ids: ids))
        return r.added ?? 0
    }

    /// `DELETE /api/albums/{id}/assets {ids}` → how many left it.
    @discardableResult
    public func removeFromAlbum(_ id: Int64, _ ids: [UInt32]) async throws -> Int {
        let r: AlbumChange = try await client.send("DELETE", "/api/albums/\(id)/assets", json: IDs(ids: ids))
        return r.removed ?? 0
    }

    // MARK: people

    /// `GET /api/people`: hidden ones included (filter on `hidden`).
    public func people() async throws -> [Person] { try await client.get("/api/people") }

    /// `GET /api/people/{id}`
    public func person(_ id: Int64) async throws -> Person { try await client.get("/api/people/\(id)") }

    /// `PATCH /api/people/{id} {name?, hidden?, cover_face_id?}`
    public func updatePerson(_ id: Int64, _ change: PersonEdit) async throws {
        let _: Empty = try await client.send("PATCH", "/api/people/\(id)", json: change)
    }

    public func renamePerson(_ id: Int64, name: String) async throws { try await updatePerson(id, PersonEdit(name: name)) }
    public func setPersonHidden(_ id: Int64, _ hidden: Bool) async throws { try await updatePerson(id, PersonEdit(hidden: hidden)) }
    public func setPersonCover(_ id: Int64, face: Int64) async throws { try await updatePerson(id, PersonEdit(cover_face_id: face)) }

    /// `POST /api/people/merge {ids, into}`: the others' faces join `into`, and they are removed.
    public func mergePeople(_ ids: [Int64], into: Int64) async throws {
        struct Body: Encodable { let ids: [Int64]; let into: Int64 }
        let _: Empty = try await client.send("POST", "/api/people/merge", json: Body(ids: ids, into: into))
    }

    /// `GET /api/people/suggestions`: "same person?" pairs.
    public func peopleSuggestions() async throws -> PeopleSuggestions { try await client.get("/api/people/suggestions") }

    /// `POST /api/people/not-same {a, b}`: remembered; the pair is not suggested again.
    public func notSamePerson(_ a: Int64, _ b: Int64) async throws {
        struct Body: Encodable { let a: Int64; let b: Int64 }
        let _: Empty = try await client.send("POST", "/api/people/not-same", json: Body(a: a, b: b))
    }

    /// `GET /api/people/{id}/maybe`: unassigned faces that might be this person.
    public func maybeFaces(_ person: Int64) async throws -> [MaybeFaces.Candidate] {
        let r: MaybeFaces = try await client.get("/api/people/\(person)/maybe")
        return r.faces
    }

    /// `POST /api/faces/{id}/assign {person_id}`: gives the face to a person (nil = nobody). Answers
    /// the face's person now.
    @discardableResult
    public func assignFace(_ face: Int64, to person: Int64?) async throws -> Int64? {
        let r: FaceAssignment = try await client.send("POST", "/api/faces/\(face)/assign", json: FaceAssignBody(person_id: person))
        return r.person_id
    }

    /// `POST /api/faces/{id}/assign {name}`: a new person with this name, from this face.
    @discardableResult
    public func assignFace(_ face: Int64, newPersonNamed name: String) async throws -> Int64? {
        struct Body: Encodable { let name: String }
        let r: FaceAssignment = try await client.send("POST", "/api/faces/\(face)/assign", json: Body(name: name))
        return r.person_id
    }

    /// `POST /api/faces/{id}/not {person_id}`: "not this person", remembered for suggestions.
    public func faceIsNot(_ face: Int64, person: Int64) async throws {
        struct Body: Encodable { let person_id: Int64 }
        let _: Empty = try await client.send("POST", "/api/faces/\(face)/not", json: Body(person_id: person))
    }

    // MARK: map

    /// `GET /api/map`: every located photo (not archived).
    public func mapPoints() async throws -> [MapPoint] { try await client.get("/api/map") }

    // MARK: memories

    /// `GET /api/memories/feed`: featured card and shelves.
    public func memories() async throws -> MemoryFeed { try await client.get("/api/memories/feed") }

    /// `GET /api/memories`: the older "on this day" list.
    public func onThisDay() async throws -> [OnThisDay] { try await client.get("/api/memories") }

    // MARK: the Desk (sorter)

    /// `GET /api/sorter`
    public func sorter() async throws -> SorterStatus { try await client.get("/api/sorter") }

    /// `POST /api/sorter {mode}`: shadow, active or off.
    public func setSorterMode(_ mode: String) async throws {
        struct Body: Encodable { let mode: String }
        let _: Empty = try await client.send("POST", "/api/sorter", json: Body(mode: mode))
    }

    /// `POST /api/sorter/plan {ids? | folder?}`: a dry run, nothing moves.
    public func sorterPlan(_ request: SorterPlanRequest) async throws -> [SorterPlanItem] {
        try await client.send("POST", "/api/sorter/plan", json: request)
    }

    /// `POST /api/sorter/file {ids, category?}` (changes files) → `moved`, `batch`.
    @discardableResult
    public func fileSorted(_ request: SorterFileRequest) async throws -> BatchResult {
        try await client.send("POST", "/api/sorter/file", json: request)
    }

    /// `GET /api/sorter/review`: the To review queue.
    public func sorterReview() async throws -> SorterReview { try await client.get("/api/sorter/review") }

    // MARK: share links

    /// `GET /api/shares`, newest first.
    public func shares() async throws -> [Share] { try await client.get("/api/shares") }

    /// `POST /api/shares` → id and token (the link is `<base>/s/<token>` on the web app).
    public func createShare(_ request: ShareRequest) async throws -> Created {
        try await client.send("POST", "/api/shares", json: request)
    }

    /// `DELETE /api/shares/{id}`
    public func deleteShare(_ id: Int64) async throws {
        let _: Empty = try await client.send("DELETE", "/api/shares/\(id)")
    }

    /// `GET /api/public/{token}` (no sign-in needed): title, downloads, locked.
    public func publicShare(_ token: String) async throws -> PublicShareInfo {
        try await client.get("/api/public/\(Self.segment(token))")
    }

    /// `GET /api/public/{token}/timeline`: a share's photos (never private ones).
    public func publicTimeline(_ token: String) async throws -> [TimelineItem] {
        let (data, _) = try await client.raw("GET", "/api/public/\(Self.segment(token))/timeline")
        return TimelineParser.parse(data)
    }

    // MARK: settings

    /// `GET /api/settings`
    public func settings() async throws -> PhotosSettings { try await client.get("/api/settings") }

    /// `POST /api/settings {trash_days?, nightly_hour?}`
    public func updateSettings(_ change: SettingsChange) async throws {
        let _: Empty = try await client.send("POST", "/api/settings", json: change)
    }

    /// `POST /api/settings/rescan`: a full scan in the background (watch `events()`).
    public func rescan() async throws {
        let _: Empty = try await client.send("POST", "/api/settings/rescan")
    }

    // MARK: media URLs (send `client.authHeaders()` with them)

    public enum ThumbSize: String, Sendable, CaseIterable { case small = "s", medium = "m", large = "l", preview = "p" }

    /// Paths, for building URLs without an actor hop (`APIClient.join(base, path, query)`).
    public enum Paths {
        public static func thumb(_ key: String, _ size: ThumbSize) -> String { "/t/\(key)/\(size.rawValue)" }
        public static func full(_ id: UInt32) -> String { "/api/full/\(id)" }
        public static func original(_ id: UInt32) -> String { "/api/original/\(id)" }
        public static func video(_ id: UInt32) -> String { "/api/video/\(id)" }
        public static func face(_ id: Int64) -> String { "/api/face/\(id)" }
        /// the self-hosted basemap (pmtiles, glyphs, sprites)
        public static func mapFile(_ path: String) -> String { "/map/" + path.split(separator: "/").map { PhotosAPI.segment(String($0)) }.joined(separator: "/") }
        public static func publicThumb(_ token: String, _ key: String, _ size: ThumbSize) -> String { "/api/public/\(segment(token))/t/\(key)/\(size.rawValue)" }
        public static func publicFull(_ token: String, _ id: UInt32) -> String { "/api/public/\(segment(token))/full/\(id)" }
        public static func publicVideo(_ token: String, _ id: UInt32) -> String { "/api/public/\(segment(token))/video/\(id)" }
        public static func publicOriginal(_ token: String, _ id: UInt32) -> String { "/api/public/\(segment(token))/original/\(id)" }
        static func segment(_ s: String) -> String { PhotosAPI.segment(s) }
    }

    /// `/t/{key}/{s|m|l|p}`: 16-hex thumbnail key (`TimelineItem.keyHex`, `Asset.key`).
    public func thumbURL(_ key: String, _ size: ThumbSize) async -> URL { await client.url(Paths.thumb(key, size)) }
    /// `/api/full/{id}`: full resolution (the original when the format allows, else a JPEG).
    public func fullURL(_ id: UInt32) async -> URL { await client.url(Paths.full(id)) }
    /// `/api/original/{id}`: the file itself.
    public func originalURL(_ id: UInt32) async -> URL { await client.url(Paths.original(id)) }
    /// `/api/video/{id}?hevc=1|0`. iOS plays HEVC natively, so the original stream is the default.
    /// A 202 `{preparing: true}` with Retry-After means a proxy is being made (see `prepareVideo`).
    public func videoURL(_ id: UInt32, hevc: Bool = true) async -> URL { await client.url(Paths.video(id), query: [.init(name: "hevc", value: hevc ? "1" : "0")]) }
    /// `/api/face/{id}`: a 256 px square WebP crop.
    public func faceURL(_ id: Int64) async -> URL { await client.url(Paths.face(id)) }
    /// `/map/{path}`
    public func mapFileURL(_ path: String) async -> URL { await client.url(Paths.mapFile(path)) }

    public func publicThumbURL(_ token: String, _ key: String, _ size: ThumbSize) async -> URL { await client.url(Paths.publicThumb(token, key, size)) }
    public func publicFullURL(_ token: String, _ id: UInt32) async -> URL { await client.url(Paths.publicFull(token, id)) }
    public func publicVideoURL(_ token: String, _ id: UInt32, hevc: Bool = true) async -> URL { await client.url(Paths.publicVideo(token, id), query: [.init(name: "hevc", value: hevc ? "1" : "0")]) }
    public func publicOriginalURL(_ token: String, _ id: UInt32) async -> URL { await client.url(Paths.publicOriginal(token, id)) }

    /// Asks for the first bytes of a video: false while the server prepares a playable copy (202;
    /// ask again after a few seconds), true when `videoURL` will play now.
    public func prepareVideo(_ id: UInt32, hevc: Bool = true) async throws -> Bool {
        let (_, http) = try await client.raw("GET", Paths.video(id), query: [.init(name: "hevc", value: hevc ? "1" : "0")], headers: ["Range": "bytes=0-1"])
        return http.statusCode != 202
    }

    /// A path segment with everything but unreserved characters percent-encoded.
    static func segment(_ s: String) -> String {
        var allowed = CharacterSet.alphanumerics
        allowed.insert(charactersIn: "-._~")
        return s.addingPercentEncoding(withAllowedCharacters: allowed) ?? s
    }
}

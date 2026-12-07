import SwiftUI
import Observation
import OwnWingCore
import PhotosCore

/// Everything Photos' screens share: the API, auth headers for images, the live generation (the
/// server's change counter, followed over SSE), cached timelines, day labels, file names for the
/// List view, and the actions that change files, each with the web's toast and Undo.
@MainActor @Observable
public final class PhotosModel {
    public let api: PhotosAPI
    public private(set) var headers: [String: String] = [:]
    public private(set) var baseURL: URL?
    public private(set) var status: PhotosStatus?
    /// Bumped when the library changes (here or anywhere else): screens reload on it.
    public private(set) var generation = 0
    public private(set) var dayLabels: [Int64: String] = [:]
    public private(set) var brief: [UInt32: AssetBrief] = [:]
    /// The library list (also how Home notices a signed-out session).
    public private(set) var library: Loadable<[TimelineItem]> = .idle
    /// The memories feed (Home's hub card shows today's).
    public private(set) var memories: Loadable<MemoryFeed> = .idle
    /// Who is signed in, and what living together they take part in (shared albums, the family library).
    public private(set) var session: PhotosSession?
    var sharing: Bool { session?.sharing == true }
    var inFamily: Bool { session?.family == true }
    var me: String? { session?.user?.sub }
    /// While a shared album is open: its photos' media come from its own routes.
    var sharedAlbum: Int64?
    /// A page to open when Photos opens (the hub's search hit or memory), pushed once on More's stack.
    public var link: PhotosRoute?
    /// A photo to open in the viewer when Photos opens (a hit on Home), by its id; closing it goes
    /// back to Home.
    public var foundPhoto: UInt32?
    let toaster = Toaster()

    private var timelines: [String: (etag: String?, items: [TimelineItem])] = [:]
    private var briefWanted = Set<UInt32>()
    private var briefTask: Task<Void, Never>?
    private var started = false

    public init(api: PhotosAPI) { self.api = api }

    // MARK: lifecycle

    func prepare() async {
        if headers.isEmpty { headers = await api.client.authHeaders() }
        if baseURL == nil { baseURL = await api.client.baseURL }
    }

    /// Status, day labels, and the live stream of changes (reconnects with a growing pause).
    func start() async {
        await prepare()
        guard !started else { return }
        started = true
        session = try? await api.session()
        async let s: Void = refreshStatus()
        async let d: Void = loadDayLabels()
        async let td: Void = loadTrashDays()
        _ = await (s, d, td)
        var pause = 1.0
        while !Task.isCancelled {
            do {
                for try await g in await api.events() {
                    pause = 1
                    if g != status?.generation {
                        try? await Task.sleep(for: .milliseconds(400)) // the web's debounce
                        changed()
                        await refreshStatus()
                    }
                }
            } catch let e as APIError where e.isUnauthorized {
                library.fail(e)
                return
            } catch {}
            try? await Task.sleep(for: .seconds(pause))
            pause = min(pause * 2, 30)
        }
    }

    /// Something changed: drop the cached lists so visible screens reload.
    func changed() {
        timelines.removeAll()
        brief.removeAll()
        generation &+= 1
    }

    public func refreshStatus() async {
        if let s = try? await api.status() { status = s }
    }

    func loadDayLabels() async {
        if let d = try? await api.dayLabels() { dayLabels = d }
    }

    /// How long the library's trash keeps files, for the Trash page's note and the confirmations
    /// (the web reads it once after sign-in too).
    func loadTrashDays() async {
        if let s = try? await api.settings() { UserDefaults.standard.set(s.trash_days, forKey: PhotosPrefs.trashDaysKey) }
    }

    // MARK: lists

    /// A timeline, reusing the cached copy when the server says it hasn't changed (ETag).
    func timeline(_ q: TimelineQuery, force: Bool = false) async throws -> [TimelineItem] {
        await prepare()
        let key = q.query.map { "\($0.name)=\($0.value ?? "")" }.joined(separator: "&")
        let cached = force ? nil : timelines[key]
        do {
            let items: [TimelineItem]
            if let fresh = try await api.timeline(q, etag: cached?.etag) {
                timelines[key] = (fresh.etag, fresh.items)
                items = fresh.items
            } else {
                items = cached?.items ?? []
            }
            if q == .library { library.finish(items) }
            return items
        } catch {
            if q == .library { library.fail(error) }
            throw error
        }
    }

    public func loadMemories() async {
        await prepare()
        if memories.value == nil { memories.start() }
        do { memories.finish(try await api.memories()) } catch { memories.fail(error) }
    }

    /// The List view's names and folders, fetched in batches as rows appear.
    func loadBrief(_ id: UInt32) async {
        guard brief[id] == nil else { return }
        briefWanted.insert(id)
        briefTask?.cancel()
        briefTask = Task {
            try? await Task.sleep(for: .milliseconds(80))
            guard !Task.isCancelled else { return }
            let ids = Array(briefWanted.prefix(1000))
            briefWanted.subtract(ids)
            if let got = try? await api.briefs(ids) { brief.merge(got) { $1 } }
        }
    }

    // MARK: URLs (built locally: no actor hop while scrolling)

    func url(_ path: String, _ query: [URLQueryItem] = []) -> URL? { baseURL.map { APIClient.join($0, path, query) } }
    func thumb(_ key: String, _ size: PhotosAPI.ThumbSize) -> URL? { url(sharedAlbum.map { PhotosAPI.Paths.sharedThumb($0, key, size) } ?? PhotosAPI.Paths.thumb(key, size)) }
    func face(_ id: Int64) -> URL? { url(PhotosAPI.Paths.face(id)) }
    func preview(_ item: TimelineItem) -> URL? { thumb(item.keyHex, .preview) }
    func full(_ id: UInt32) -> URL? { url(sharedAlbum.map { PhotosAPI.Paths.sharedFull($0, id) } ?? PhotosAPI.Paths.full(id)) }
    func original(_ id: UInt32) -> URL? { url(sharedAlbum.map { PhotosAPI.Paths.sharedOriginal($0, id) } ?? PhotosAPI.Paths.original(id)) }
    func video(_ id: UInt32) -> URL? { url(PhotosAPI.Paths.video(id), [URLQueryItem(name: "hevc", value: "1")]) }

    // MARK: actions (the web's actions.tsx: same calls, same words, same Undo)

    /// Runs a change, refreshes the lists, and toasts `text` with Undo when the server made a batch.
    @discardableResult
    func act(_ text: @escaping (BatchResult) -> String, undoable: Bool = true, _ work: () async throws -> BatchResult) async -> Bool {
        do {
            let r = try await work()
            changed()
            await refreshStatus()
            if undoable, let batch = r.batch {
                toaster.show(text(r)) { [weak self] in
                    guard let self else { return }
                    _ = try? await self.api.undo(batch: batch)
                    self.changed()
                    await self.refreshStatus()
                }
            } else {
                toaster.show(text(r))
            }
            return true
        } catch {
            toaster.error(Loadable<Int>.apiError(error).localizedDescription)
            return false
        }
    }

    static func photos(_ n: Int) -> String { PhotosFormat.count(n, "photo") }

    func favorite(_ ids: [UInt32], _ on: Bool) async {
        await act({ _ in on ? t("ios.photos.toast.fav_added", "Added to Favorites") : t("ios.photos.toast.fav_removed", "Removed from Favorites") }, undoable: false) { try await api.setFavorite(ids, on) }
    }

    func archive(_ ids: [UInt32], _ on: Bool) async {
        await act({ r in on ? t("ios.photos.toast.archived", "{photos} archived", ["photos": Self.photos(max(r.count, ids.count))]) : t("ios.photos.toast.unarchived", "{photos} back in the library", ["photos": Self.photos(max(r.count, ids.count))]) }) { try await api.setArchived(ids, on) }
    }

    func setPrivate(_ ids: [UInt32], _ on: Bool) async {
        await act({ r in on ? t("ios.photos.toast.private", "{photos} marked private: kept off Home, Memories and share links", ["photos": Self.photos(max(r.count, ids.count))]) : t("ios.photos.toast.not_private", "{photos} no longer private", ["photos": Self.photos(max(r.count, ids.count))]) }) { try await api.setPrivate(ids, on) }
    }

    func trash(_ ids: [UInt32]) async -> Bool {
        await act({ r in t("ios.photos.toast.trashed", "{photos} moved to the trash", ["photos": Self.photos(max(r.count, ids.count))]) }) { try await api.trash(ids) }
    }

    func restore(_ ids: [UInt32]) async {
        await act({ r in ids.count == 1 ? t("ios.photos.toast.restored_one", "Restored to its folder") : t("ios.photos.toast.restored", "{photos} restored to their folders", ["photos": Self.photos(max(r.count, ids.count))]) }) { try await api.restore(ids) }
    }

    func emptyTrash() async {
        await act({ r in t("ios.photos.toast.deleted", "{photos} deleted for good", ["photos": Self.photos(r.count)]) }, undoable: false) { try await api.emptyTrash() }
    }

    func move(_ ids: [UInt32], to folder: String) async {
        let name = folder.split(separator: "/").last.map(String.init) ?? folder
        await act({ r in t("ios.photos.toast.moved", "{photos} moved to {folder}", ["photos": Self.photos(max(r.count, ids.count)), "folder": name]) }) { try await api.move(ids, to: folder) }
    }

    func rotate(_ id: UInt32) async {
        await act({ _ in t("ios.photos.toast.rotated", "Rotated (written into the file)") }) { try await api.rotate(id, quarterTurns: -1) }
    }

    func changeMeta(_ ids: [UInt32], _ change: MetaChange, _ text: String) async -> Bool {
        await act({ _ in text }) { try await api.changeMeta(ids, change) }
    }

    func rename(_ id: UInt32, to name: String) async -> Bool {
        await act({ _ in t("ios.photos.toast.renamed", "Renamed to {name}", ["name": name]) }) { try await api.rename(id, to: name) }
    }

    func addToAlbum(_ album: Album, _ ids: [UInt32]) async {
        do {
            _ = try await api.addToAlbum(album.id, ids)
            changed()
            toaster.show(t("ios.photos.toast.added_to_album", "Added to {album}", ["album": album.name]))
        } catch { toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }

    /// Adds copies of the photos to a shared album you own or contribute to (spaces.rs).
    func addToShared(_ album: SharedAlbum, _ ids: [UInt32]) async -> Bool {
        do {
            let n = try await api.addToShared(album.id, ids)
            changed()
            toaster.show(t("ios.photos.shared.added_to", "{count, plural, one {# photo added to {name}} other {# photos added to {name}}}", ["count": n, "name": album.name]))
            return true
        } catch {
            toaster.error(Loadable<Int>.apiError(error).localizedDescription)
            return false
        }
    }

    /// Moves photos into the family library or back into your own (the files move).
    func moveFamily(_ ids: [UInt32], to space: LibrarySpace) async -> Bool {
        do {
            let n = try await api.moveFamily(ids, to: space)
            changed()
            toaster.show(space == .family
                ? t("ios.photos.family.moved_in", "{count, plural, one {# photo moved to the family library} other {# photos moved to the family library}}", ["count": n])
                : t("ios.photos.family.moved_out", "{count, plural, one {# photo moved to your library} other {# photos moved to your library}}", ["count": n]))
            return true
        } catch {
            toaster.error(Loadable<Int>.apiError(error).localizedDescription)
            return false
        }
    }

    func createAlbum(_ name: String, with ids: [UInt32]) async -> Int64? {
        do {
            let id = try await api.createAlbum(name: name, ids: ids.isEmpty ? nil : ids)
            changed()
            toaster.show(t("ios.photos.toast.album_created", "Album “{name}” created", ["name": name]))
            return id
        } catch {
            toaster.error(Loadable<Int>.apiError(error).localizedDescription)
            return nil
        }
    }

    func fileAs(_ ids: [UInt32], _ category: String) async {
        await act({ r in t("ios.photos.toast.filed", "{photos} filed", ["photos": Self.photos(max(r.count, ids.count))]) }) { try await api.fileSorted(SorterFileRequest(ids: ids, category: category)) }
    }
}

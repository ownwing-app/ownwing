import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import NotesCore

/// The tabs, the web's places: Notes (folders, pinned, tags), Recent, Shared, Trash, and search.
public enum NotesTab: String, Hashable, Sendable {
    case notes, recent, shared, trash, search
}

/// A list of notes: one of the server's views, a folder, or a tag.
public enum NotesPlace: Hashable, Sendable {
    case view(NotesView)
    case folder(id: String, name: String)
    case tag(String)

    var title: String {
        switch self {
        case .view(let v): v.title
        case .folder(_, let name): name
        case .tag(let t): "#\(t)"
        }
    }
}

extension NotesView {
    var title: String {
        switch self {
        case .all: t("ios.notes.view.all", "All notes")
        case .pinned: t("ios.notes.view.pinned", "Pinned")
        case .recent: t("ios.notes.view.recent", "Recent")
        case .trash: t("ios.notes.view.trash", "Trash")
        case .shared: t("ios.notes.view.shared", "Shared with you")
        case .locked: t("ios.notes.view.locked", "Locked")
        }
    }

    var symbol: String {
        switch self {
        case .all: "note.text"
        case .pinned: "pin"
        case .recent: "clock"
        case .trash: "trash"
        case .shared: "person.2"
        case .locked: "lock"
        }
    }
}

/// Every screen a Notes navigation stack can push.
public enum NotesRoute: Hashable, Sendable {
    case list(NotesPlace)
    case note(String)
    case settings
}

/// Sheets over Notes (one at a time, from the root).
enum NotesSheet: Identifiable {
    case newFolder(parent: String?)
    case renameFolder(NotesFolder)
    case move(NotesSummary)
    case share(kind: NotesAPI.ShareKind, id: String, title: String)
    case versions(noteID: String)
    case quickNote
    case files([URL])

    var id: String {
        switch self {
        case .newFolder(let p): "new-\(p ?? "top")"
        case .renameFolder(let f): "rename-\(f.id)"
        case .move(let n): "move-\(n.id)"
        case .share(let k, let id, _): "share-\(k.rawValue)-\(id)"
        case .versions(let id): "versions-\(id)"
        case .quickNote: "quick"
        case .files(let u): "files-\(u.map(\.lastPathComponent))"
        }
    }
}

/// Notes' state on the phone: the person, their folders, the lists seen (shown at once, then
/// asked again), the outbox of edits made offline, and the actions, as on the web.
@MainActor @Observable
public final class NotesModel {
    public let api: NotesAPI
    let outbox: NotesOutbox
    public internal(set) var me: Loadable<NotesMe> = .idle
    var folders: Loadable<[NotesFolder]> = .idle
    var tags: [NotesTag] = []
    var lists: [NotesPlace: Loadable<[NotesSummary]>] = [:]
    /// Authorization for pictures (attachments) and downloads.
    var headers: [String: String] = [:]
    var baseURL: URL?

    var tab: NotesTab = .notes
    /// where Search was opened from: closing it goes back there
    private var beforeSearch: NotesTab = .notes
    func openSearch() { if tab != .search { beforeSearch = tab }; tab = .search }
    func closeSearch() { tab = beforeSearch }
    var notesPath: [NotesRoute] = []
    var recentPath: [NotesRoute] = []
    var sharedPath: [NotesRoute] = []
    var trashPath: [NotesRoute] = []
    var searchPath: [NotesRoute] = []
    var sheet: NotesSheet?
    var toast: String?
    /// edits waiting for the server (offline)
    var pendingCount = 0
    var offline = false
    /// a note made on the phone got its server id: local id → server id (open editors follow it)
    var renamed: [String: String] = [:]

    public init(api: NotesAPI, outbox: NotesOutbox = .standard()) {
        self.api = api
        self.outbox = outbox
    }

    /// A note Home found (`FoundTarget.note`, the web's `/note/<id>`): open, on the Notes tab; closing
    /// it goes back to Home (`homeReturn`).
    public func open(note id: String) {
        sheet = nil
        tab = .notes
        notesPath = [.note(id)]
        homeReturn.open(depth: 1)
    }

    /// The item Home opened here, which goes back to Home when it closes (the Notes tab's depth);
    /// another tab lets it go.
    public var homeReturn = HomeReturn()

    /// The main screen answered 401: Notes' own session ended (OwnWing reconnects it).
    public var unauthorized: Bool { me.error?.isUnauthorized ?? false }

    func start() async {
        if headers.isEmpty { headers = await api.client.authHeaders() }
        if baseURL == nil { baseURL = await api.client.baseURL }
        async let m: Void = loadMe()
        async let f: Void = loadFolders()
        async let s = flush()
        _ = await (m, f, s)
        await loadTags()
    }

    func loadMe() async {
        me.start()
        do { me.finish(try await api.me()) } catch { me.fail(error) }
    }

    func loadFolders() async {
        folders.start()
        do { folders.finish(try await api.folders()) } catch { folders.fail(error) }
    }

    func loadTags() async {
        tags = (try? await api.tags()) ?? tags
    }

    func list(_ p: NotesPlace) -> Loadable<[NotesSummary]> { lists[p] ?? .idle }

    func load(_ p: NotesPlace) async {
        var l = lists[p] ?? .idle
        l.start()
        lists[p] = l
        do {
            let notes: [NotesSummary]
            switch p {
            case .view(let v): notes = try await api.notes(view: v)
            case .folder(let id, _): notes = try await api.notes(view: .all, folder: id)
            case .tag(let t): notes = try await api.notes(view: .all, tag: t)
            }
            lists[p] = .loaded(notes)
            offline = false
        } catch {
            var l = lists[p] ?? .idle
            l.fail(error)
            lists[p] = l
        }
    }

    /// Every list seen, again (after a change, a pull to refresh).
    func refresh() async {
        await withTaskGroup(of: Void.self) { g in
            for p in lists.keys { g.addTask { await self.load(p) } }
            g.addTask { await self.loadFolders() }
            g.addTask { await self.loadTags() }
        }
    }

    /// The subfolders of a folder (nil: the top), yours and shared.
    func subfolders(of parent: String?) -> [NotesFolder] {
        (folders.value ?? []).filter { $0.parent == parent }.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    func attachmentURL(_ id: String) -> URL? {
        baseURL.map { APIClient.join($0, "/api/attachments/\(id)", []) }
    }

    func say(_ text: String) {
        toast = text
        Task { try? await Task.sleep(for: .seconds(3)); if toast == text { toast = nil } }
    }

    func fail(_ error: Error) {
        say(Loadable<Int>.apiError(error).localizedDescription)
    }

    // MARK: the outbox

    /// Sends the edits made on the phone; answers what the server merged, by the id the phone used.
    @discardableResult
    func flush() async -> [String: NotesNote] {
        let r = await outbox.flush(api)
        var out: [String: NotesNote] = [:]
        for s in r.saved {
            out[s.phoneID] = s.note
            if s.phoneID != s.note.id { renamed[s.phoneID] = s.note.id }
        }
        for f in r.refused { say(t("ios.notes.outbox.refused", "A change couldn't be saved: {reason}", ["reason": f.message])) }
        offline = r.offline
        pendingCount = await outbox.count
        if !r.saved.isEmpty { Task { await refresh() } }
        return out
    }

    /// Keeps a note's blocks for the server and sends them now if it can.
    func save(_ noteID: String, base: [NotesBlock]?, blocks: [NotesBlock]) async -> NotesNote? {
        await outbox.enqueue(noteID: noteID, base: base, blocks: blocks)
        let done = await flush()
        return done[noteID]
    }

    // MARK: notes

    /// A new note in `folder`, opened in `path`'s stack. Offline, it is made on the phone and sent later.
    func newNote(in folder: String?, blocks: [NotesBlock] = []) async -> String {
        do {
            let n = try await api.create(folder: folder, blocks: blocks)
            Task { await refresh() }
            return n.id
        } catch {
            let id = await outbox.enqueueNew(blocks: blocks, folder: folder)
            pendingCount = await outbox.count
            offline = true
            return id
        }
    }

    func setPinned(_ n: NotesSummary, _ on: Bool) async {
        do { _ = try await api.change(n.id, pinned: on); Haptics.selection(); await refresh() } catch { fail(error) }
    }

    func move(_ n: NotesSummary, to folder: String?) async {
        do { _ = try await api.change(n.id, folder: .some(folder)); await refresh() } catch { fail(error) }
    }

    func trash(_ n: NotesSummary) async {
        do {
            try await api.trash(n.id)
            say(t("ios.notes.trashed", "Moved to the trash"))
            await refresh()
        } catch { fail(error) }
    }

    func restore(_ n: NotesSummary) async {
        do { try await api.restore(n.id); await refresh() } catch { fail(error) }
    }

    func purge(_ n: NotesSummary) async {
        do { try await api.purge(n.id); await refresh() } catch { fail(error) }
    }

    func emptyTrash() async {
        do { _ = try await api.emptyTrash(); await refresh() } catch { fail(error) }
    }

    /// Locking needs nothing; unlocking (taking the lock off) needs this session unlocked first.
    func setLocked(_ id: String, _ on: Bool) async -> Bool {
        do {
            if !on { try await unlockSession() }
            _ = try await api.change(id, locked: on)
            await refresh()
            return true
        } catch is CancellationError {
            return false
        } catch {
            fail(error)
            return false
        }
    }

    /// Face ID (OwnWing's step-up for "notes"), then the server opens locked notes to this
    /// session for a while. Not encryption: the server can read every note.
    func unlockSession() async throws {
        let token = try await OwnWingStepUp.token(for: .notes, reason: t("ios.notes.lock.reason", "Open your locked notes"))
        try await api.unlock(stepUpToken: token)
    }

    // MARK: folders

    func createFolder(_ name: String, parent: String?) async {
        do { _ = try await api.createFolder(name: name, parent: parent); await loadFolders() } catch { fail(error) }
    }

    func rename(_ f: NotesFolder, _ name: String) async {
        do { _ = try await api.renameFolder(f.id, name: name); await loadFolders() } catch { fail(error) }
    }

    func delete(_ f: NotesFolder) async {
        do {
            try await api.deleteFolder(f.id)
            say(t("ios.notes.folder_trashed", "The folder's notes are in the trash"))
            await refresh()
        } catch { fail(error) }
    }

    /// A quick note from the hub: its text as paragraphs, at the top.
    public func quickNote(_ text: String) async {
        let blocks = NotesRules.blocks(fromText: text)
        guard !blocks.isEmpty else { return }
        _ = await newNote(in: nil, blocks: blocks)
        await load(.view(.recent))
    }
}

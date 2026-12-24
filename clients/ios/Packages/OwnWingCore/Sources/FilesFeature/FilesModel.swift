import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import FilesCore

/// The tabs, the web's places (shell.tsx): My Drive, Recent, Starred, Trash, and search.
public enum FilesTab: String, Hashable, Sendable {
    // five on the phone, as the web's main places: the Trash opens from My Drive and Settings (a pushed `.trash`)
    case drive, shared, recent, starred, search
}

/// Every screen an Files navigation stack can push.
public enum FilesRoute: Hashable, Sendable {
    case folder(id: Int, name: String)
    case settings
    /// the Vault (P3): locked until Face ID
    case vault
    /// a shared folder (`id` nil: the shared item itself) or the family space (`key` "family")
    case shared(key: String, id: Int?, name: String)
    case links
    /// the trash, pushed from My Drive's menu or Settings › Trash (not a tab)
    case trash
    /// P4: Ask your files, Tidy up (My Drive's menu, the web's sidebar places), Settings › Search & AI
    case ask
    case tidy
    case aiSettings
}

/// Sheets and dialogs over Files (one at a time, presented by `FilesActionsHost`).
enum FilesSheet: Identifiable {
    case newFolder(parent: Int, name: String)
    case rename(FilesNode)
    case move([FilesNode], copy: Bool)
    case info(FilesNode)
    case decorate(FilesNode)
    case share([URL])
    /// the share sheet (people, the family, links); `family`: an item of the family space (links only)
    case sharing(FilesNode, family: Bool)
    case activity(Int, key: String?, name: String)
    /// a scanned PDF waiting for a name and a folder (`start`: where Scan was chosen)
    case scanned(URL, start: Int)

    var id: String {
        switch self {
        case .newFolder(let p, _): "new-\(p)"
        case .rename(let n): "rename-\(n.id)"
        case .move(let ns, let c): "move-\(c)-\(ns.map(\.id))"
        case .info(let n): "info-\(n.id)"
        case .decorate(let n): "decorate-\(n.id)"
        case .share(let u): "share-\(u.map(\.lastPathComponent))"
        case .sharing(let n, let f): "sharing-\(f)-\(n.id)"
        case .activity(let id, let k, _): "activity-\(k ?? "")-\(id)"
        case .scanned(let u, _): "scanned-\(u.lastPathComponent)"
        }
    }
}

/// The open viewer: the files of the list it was opened from, and which one is shown.
struct FilesViewerState: Identifiable {
    let id = UUID()
    var items: [FilesNode]
    var index: Int
}

/// Files' state on the phone: the person's drive, the folders seen (shown at once, then checked
/// again), the lists, the uploads, and every change done at once on screen with Undo, like the web.
@MainActor @Observable
public final class FilesModel {
    /// The item Home opened here (a folder, a file over it), which goes back to Home when it closes;
    /// another tab lets it go.
    public var homeReturn = HomeReturn()
    public let api: FilesAPI
    public internal(set) var me: Loadable<FilesMe> = .idle
    var folders: [Int: Loadable<FilesListing>] = [:]
    var recent: Loadable<[FilesNode]> = .idle
    var starred: Loadable<[FilesNode]> = .idle
    var trash: Loadable<[FilesNode]> = .idle
    /// Authorization for images, videos and downloads.
    var headers: [String: String] = [:]
    /// the server's address (Settings › About)
    var serverHost: String?
    let toaster = FilesToaster()
    let uploads = FilesUploads()

    var tab: FilesTab = .drive
    /// where Search was opened from: closing it goes back there
    private var beforeSearch: FilesTab = .drive
    func openSearch() { if tab != .search { beforeSearch = tab }; tab = .search }
    func closeSearch() { tab = beforeSearch }
    /// My Drive's stack (Show in folder puts a folder's parents here)
    var drivePath: [FilesRoute] = []
    var sheet: FilesSheet?
    /// what is shared with this person changed (the event stream): shared screens load again
    var sharedTick = 0
    var viewer: FilesViewerState?
    /// "Empty trash?" and "Delete for good?"
    var confirm: FilesConfirm?
    /// Upload from Photos / Files, into this folder
    var picking: (source: PickSource, folder: Int, name: String)?
    /// the document scanner is open, started from this folder
    var scanning: (folder: Int, name: String)?

    enum PickSource { case photos, files, folders }

    static let lists: [ReferenceWritableKeyPath<FilesModel, Loadable<[FilesNode]>>] = [\.recent, \.starred, \.trash]

    /// The main screen answered 401: Files' own session ended (OwnWing reconnects it).
    public var unauthorized: Bool { me.error?.isUnauthorized ?? false }

    public init(api: FilesAPI) {
        self.api = api
        uploads.model = self
    }

    // MARK: loading

    /// Who, how much room, My Drive; then the server's changes as they happen.
    func start() async {
        headers = await api.client.authHeaders()
        serverHost = await api.client.baseURL.host
        async let m: Void = loadMe()
        async let d: Void = load(1)
        _ = await (m, d)
    }

    func loadMe() async {
        me.start()
        do { me.finish(try await api.me()) } catch { me.fail(error) }
    }

    func listing(_ id: Int) -> Loadable<FilesListing> { folders[id] ?? .idle }

    func load(_ id: Int) async {
        var l = folders[id] ?? .idle
        l.start()
        folders[id] = l
        do {
            let fresh = try await api.children(id == 1 ? nil : id)
            folders[id] = .loaded(fresh)
        } catch {
            var f = folders[id] ?? .idle
            f.fail(error)
            folders[id] = f
        }
    }

    func loadRecent() async { await fill(\.recent) { try await self.api.recent() } }
    func loadStarred() async { await fill(\.starred) { try await self.api.starred() } }
    func loadTrash() async { await fill(\.trash) { try await self.api.trash() } }

    private func fill(_ key: ReferenceWritableKeyPath<FilesModel, Loadable<[FilesNode]>>, _ get: () async throws -> [FilesNode]) async {
        self[keyPath: key].start()
        do { self[keyPath: key].finish(try await get()) } catch { self[keyPath: key].fail(error) }
    }

    /// The lists shown again after a change (a folder's own list is patched or fetched by its caller).
    func refreshLists() async {
        await withTaskGroup(of: Void.self) { g in
            if recent.value != nil { g.addTask { await self.loadRecent() } }
            if starred.value != nil { g.addTask { await self.loadStarred() } }
            if trash.value != nil { g.addTask { await self.loadTrash() } }
            g.addTask { await self.loadMe() }
        }
    }

    func refresh(folders ids: [Int]) async {
        await withTaskGroup(of: Void.self) { g in
            for id in Set(ids) where folders[id] != nil { g.addTask { await self.load(id) } }
        }
    }

    /// The server's live changes (`/api/events`): the folders that changed anywhere (the web, the
    /// NAS itself) are fetched again. Reconnects until the app closes.
    func listen() async {
        var wait: Double = 1
        while !Task.isCancelled {
            do {
                var req = URLRequest(url: await api.client.url("/api/events"))
                for (k, v) in await api.client.authHeaders() { req.setValue(v, forHTTPHeaderField: k) }
                req.setValue("text/event-stream", forHTTPHeaderField: "Accept")
                req.timeoutInterval = 3600
                let (bytes, response) = try await URLSession.shared.bytes(for: req)
                guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw URLError(.badServerResponse) }
                wait = 1
                for try await line in bytes.lines {
                    guard line.hasPrefix("data:"), let data = line.dropFirst(5).trimmingCharacters(in: .whitespaces).data(using: .utf8),
                          let e = try? JSONDecoder().decode(FilesEvent.self, from: data) else { continue }
                    if e.type == "shared" {
                        // a grant came or went: a new stream follows the new shared folders
                        sharedTick += 1
                        break
                    } else if e.shared != nil {
                        sharedTick += 1
                    } else if e.type == "hello" {
                        sharedTick += 1
                        Task { await FilesProviderHost.signalChange() }
                        await refresh(folders: Array(folders.keys))
                    } else if e.type == "changed" {
                        let ids = e.folders ?? []
                        Task { await FilesProviderHost.signalChange() }
                        await refresh(folders: ids.filter { $0 > 0 })
                        await refreshLists()
                    }
                }
            } catch {
                if Task.isCancelled { return }
            }
            try? await Task.sleep(for: .seconds(wait))
            wait = min(wait * 2, 30)
        }
    }

    // MARK: changing things on screen

    /// Applies a change to an item wherever it is shown.
    func patch(_ id: Int, _ change: (inout FilesNode) -> Void) {
        for (fid, l) in folders {
            guard var listing = l.value, let i = listing.items.firstIndex(where: { $0.id == id }) else { continue }
            change(&listing.items[i])
            folders[fid] = .loaded(listing)
        }
        for key in Self.lists {
            guard var items = self[keyPath: key].value, let i = items.firstIndex(where: { $0.id == id }) else { continue }
            change(&items[i])
            self[keyPath: key] = .loaded(items)
        }
        if var v = viewer, let i = v.items.firstIndex(where: { $0.id == id }) {
            change(&v.items[i])
            viewer = v
        }
    }

    /// Takes items off every list on screen (trashed, moved away).
    func drop(_ ids: Set<Int>, from folder: Int? = nil) {
        for (fid, l) in folders where folder == nil || fid == folder {
            guard var listing = l.value, listing.items.contains(where: { ids.contains($0.id) }) else { continue }
            listing.items.removeAll { ids.contains($0.id) }
            listing.total = listing.items.count
            folders[fid] = .loaded(listing)
        }
        for key in Self.lists {
            guard var items = self[keyPath: key].value, items.contains(where: { ids.contains($0.id) }) else { continue }
            items.removeAll { ids.contains($0.id) }
            self[keyPath: key] = .loaded(items)
        }
        if var v = viewer, v.items.contains(where: { ids.contains($0.id) }) {
            v.items.removeAll { ids.contains($0.id) }
            v.index = min(v.index, v.items.count - 1)
            viewer = v.items.isEmpty ? nil : v
        }
    }

    func folderName(_ id: Int) -> String {
        id == 1 ? t("ios.files.tab.drive", "My Drive") : (folders[id]?.value?.folder.name ?? t("ios.files.the_folder", "the folder"))
    }

    func label(_ nodes: [FilesNode]) -> String {
        nodes.count == 1 ? t("ios.files.quoted", "“{name}”", ["name": nodes[0].name]) : FilesFormat.items(nodes.count)
    }

    /// The first refusal of a fixed item (read-only, or an app's own folder), said as a toast.
    func refuseFixed(_ nodes: [FilesNode]) -> Bool {
        guard let f = nodes.first(where: FilesRules.fixed) else { return false }
        toaster.show(
            f.readonly ? t("ios.files.refuse.managed", "This folder is managed by its app: open and download its files here, change them in the app.")
                : f.app == "photos" ? t("ios.files.refuse.photos", "{name} is the Photos library: what's inside can change, the folder keeps its name and place.", ["name": f.name])
                : t("ios.files.refuse.app", "{name} belongs to its app: what's inside can change, the folder keeps its name and place.", ["name": f.name]))
        return true
    }

    // MARK: actions (each one on screen first, then the NAS; a refusal puts it back and says why)

    func open(_ node: FilesNode, in list: [FilesNode], push: (FilesRoute) -> Void) {
        if node.vault {
            push(.vault)
        } else if node.folder {
            push(.folder(id: node.id, name: node.name))
        } else {
            let files = list.filter { !$0.folder }
            viewer = FilesViewerState(items: files, index: max(0, files.firstIndex(of: node) ?? 0))
            Task { await api.opened(node.id) }
        }
    }

    func createFolder(in parent: Int, name: String) async -> FilesNode? {
        do {
            let n = try await api.mkdir(in: parent, name: FilesRules.clean(name))
            await load(parent)
            Haptics.success()
            return n
        } catch {
            toaster.error(error)
            return nil
        }
    }

    func rename(_ node: FilesNode, to name: String) async -> Bool {
        let old = node.name
        let new = FilesRules.clean(name)
        guard new != old else { return true }
        if refuseFixed([node]) { return false }
        patch(node.id) { $0.name = new }
        do {
            let n = try await api.change(node.id, name: new)
            patch(node.id) { $0.name = n.name }
            toaster.show(t("ios.files.toast.renamed", "Renamed to “{name}”", ["name": n.name])) { [weak self] in
                guard let self else { return }
                if (try? await self.api.change(node.id, name: old)) != nil { self.patch(node.id) { $0.name = old } }
            }
            return true
        } catch {
            patch(node.id) { $0.name = old }
            toaster.error(error)
            return false
        }
    }

    func star(_ nodes: [FilesNode], _ on: Bool) async {
        for n in nodes { patch(n.id) { $0.starred = on } }
        do {
            for n in nodes { _ = try await api.change(n.id, starred: on) }
            Haptics.selection()
            if starred.value != nil { await loadStarred() }
        } catch {
            for n in nodes { patch(n.id) { $0.starred = n.starred } }
            toaster.error(error)
        }
    }

    func decorate(_ node: FilesNode, color: String?? = nil, emoji: String?? = nil) async {
        patch(node.id) { n in
            if let color { n.color = color }
            if let emoji { n.emoji = emoji }
        }
        do { _ = try await api.change(node.id, color: color, emoji: emoji) } catch {
            patch(node.id) { $0.color = node.color; $0.emoji = node.emoji }
            toaster.error(error)
        }
    }

    func moveToTrash(_ nodes: [FilesNode]) async {
        guard !nodes.isEmpty, !refuseFixed(nodes) else { return }
        let ids = nodes.map(\.id)
        drop(Set(ids))
        do {
            try await api.trash(ids)
            Haptics.thud()
            toaster.show(t("ios.files.toast.trashed", "Moved {what} to the trash", ["what": label(nodes)])) { [weak self] in await self?.restore(nodes, quiet: true) }
            await refreshLists()
        } catch {
            await refresh(folders: nodes.map { $0.parent ?? 1 })
            toaster.error(error)
        }
    }

    func restore(_ nodes: [FilesNode], quiet: Bool = false) async {
        drop(Set(nodes.map(\.id)))
        do {
            let back = try await api.restore(nodes.map(\.id))
            await refresh(folders: back.map { $0.parent ?? 1 })
            await refreshLists()
            if !quiet {
                toaster.show(back.count == 1 ? t("ios.files.toast.restored_one", "Restored “{name}” to {folder}", ["name": back[0].name, "folder": folderName(back[0].parent ?? 1)]) : t("ios.files.toast.restored_many", "Restored {what}", ["what": FilesFormat.items(back.count)]))
            }
        } catch {
            await refreshLists()
            toaster.error(error)
        }
    }

    func purge(_ nodes: [FilesNode]) async {
        drop(Set(nodes.map(\.id)))
        do {
            for n in nodes { try await api.purge(n.id) }
            toaster.show(t("ios.files.toast.purged", "Deleted {what} for good", ["what": label(nodes)]))
        } catch { toaster.error(error) }
        await refreshLists()
    }

    func emptyTrash() async {
        do {
            let n = try await api.emptyTrash()
            trash = .loaded([])
            toaster.show(t("ios.files.toast.purged", "Deleted {what} for good", ["what": FilesFormat.items(n)]))
        } catch { toaster.error(error) }
        await refreshLists()
    }

    /// Moves items, and offers to move each back where it was.
    func move(_ nodes: [FilesNode], to parent: Int) async {
        let moving = nodes.filter { $0.parent != parent && $0.id != parent }
        guard !moving.isEmpty, !refuseFixed(moving) else { return }
        let from = Dictionary(grouping: moving) { $0.parent ?? 1 }
        for (f, ns) in from { drop(Set(ns.map(\.id)), from: f) }
        do {
            let r = try await api.move(moving.map(\.id), to: parent)
            await refresh(folders: [parent] + Array(from.keys))
            await refreshLists()
            let renamed = zip(r, moving).filter { $0.0.name != $0.1.name }.count
            toaster.show(renamed > 0 ? t("ios.files.toast.moved_kept", "Moved {what} to {folder} (a name was taken: kept both)", ["what": label(moving), "folder": folderName(parent)]) : t("ios.files.toast.moved", "Moved {what} to {folder}", ["what": label(moving), "folder": folderName(parent)])) { [weak self] in
                guard let self else { return }
                for (f, ns) in from { _ = try? await self.api.move(ns.map(\.id), to: f) }
                await self.refresh(folders: [parent] + Array(from.keys))
            }
        } catch {
            await refresh(folders: [parent] + Array(from.keys))
            toaster.error(error)
        }
    }

    func copy(_ nodes: [FilesNode], to parent: Int) async {
        do {
            _ = try await api.copy(nodes.map(\.id), to: parent)
            await refresh(folders: [parent])
            toaster.show(t("ios.files.toast.copied", "Copied {what} to {folder}", ["what": label(nodes), "folder": folderName(parent)]))
        } catch { toaster.error(error) }
    }

    /// Downloads into this phone's caches, then the share sheet (Save to Files is in it). Files come
    /// as themselves; a folder, or a choice with a folder in it, comes as one ZIP, as on the web.
    func share(_ nodes: [FilesNode]) async {
        guard !nodes.isEmpty else { return }
        let zip = nodes.contains(where: \.folder)
        toaster.show(t("ios.files.toast.getting", "{zip, select, yes {Getting {what} as a ZIP…} other {Getting {what}…}}", ["zip": zip ? "yes" : "no", "what": label(nodes)]))
        do {
            var urls: [URL] = []
            if zip {
                let name = nodes.count == 1 ? "\(nodes[0].name).zip" : t("ios.files.zip_name", "Files {n, plural, one {# item} other {# items}}.zip", ["n": nodes.count])
                let folder = FileManager.default.temporaryDirectory.appendingPathComponent("files/zip-\(UUID().uuidString)", isDirectory: true)
                urls.append(try await api.downloadZip(nodes.map(\.id), as: name, into: folder))
            } else {
                for n in nodes { urls.append(try await download(n)) }
            }
            toaster.dismiss()
            sheet = .share(urls)
        } catch { toaster.error(error) }
    }

    /// A file on this phone (cached by its version), for previews and sharing.
    func download(_ node: FilesNode) async throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("files/\(node.id)-\(node.ver)", isDirectory: true)
        let local = folder.appendingPathComponent(FilesRules.safeFileName(node.name))
        if FileManager.default.fileExists(atPath: local.path) { return local }
        return try await api.download(node, into: folder)
    }

    /// Shows an item in My Drive: its folders, as if tapped one by one.
    func showInDrive(_ node: FilesNode) async {
        guard let parent = node.parent else { return }
        viewer = nil
        do {
            let d = try await api.details(parent)
            var chain = d.path.filter { $0.id != 1 }.map { FilesRoute.folder(id: $0.id, name: $0.name) }
            if parent != 1 { chain.append(.folder(id: d.node.id, name: d.node.name)) }
            drivePath = chain
            tab = .drive
        } catch { toaster.error(error) }
    }

    // MARK: confirmations

    func askEmptyTrash() {
        let n = trash.value?.count ?? 0
        confirm = FilesConfirm(title: t("ios.files.confirm.empty_title", "Empty the trash?"), message: t("ios.files.confirm.empty_message", "{n, plural, one {# item leaves} other {# items leave}} your server for good. This can't be undone.", ["n": n]), action: t("ios.files.confirm.empty_action", "Empty trash")) { [weak self] in
            await self?.emptyTrash()
        }
    }

    func askPurge(_ nodes: [FilesNode]) {
        confirm = FilesConfirm(title: nodes.count == 1 ? t("ios.files.confirm.purge_one", "Delete “{name}” for good?", ["name": nodes[0].name]) : t("ios.files.confirm.purge_many", "Delete {what} for good?", ["what": FilesFormat.items(nodes.count)]),
                              message: t("ios.files.confirm.purge_message", "They leave your server now. This can't be undone."), action: t("ios.files.confirm.purge_action", "Delete for good")) { [weak self] in
            await self?.purge(nodes)
        }
    }
}

struct FilesConfirm: Identifiable {
    let id = UUID()
    let title: String
    let message: String
    let action: String
    let run: @MainActor () async -> Void
}

/// Toasts with Undo, like the web's: every change offers Undo for seven seconds.
@MainActor @Observable
final class FilesToaster {
    struct Toast: Identifiable, Equatable {
        let id = UUID()
        var text: String
        var isError = false
        var undo: (@MainActor () async -> Void)?
        static func == (a: Toast, b: Toast) -> Bool { a.id == b.id && a.text == b.text }
    }

    private(set) var current: Toast?
    private var dismissTask: Task<Void, Never>?

    func show(_ text: String, undo: (@MainActor () async -> Void)? = nil) {
        present(Toast(text: text, undo: undo), seconds: undo == nil ? 3 : 7)
    }

    func error(_ e: Error) {
        present(Toast(text: Loadable<Int>.apiError(e).localizedDescription, isError: true), seconds: 5)
        Haptics.error()
    }

    private func present(_ toast: Toast, seconds: Double) {
        dismissTask?.cancel()
        current = toast
        dismissTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(seconds))
            guard !Task.isCancelled else { return }
            self?.current = nil
        }
    }

    func dismiss() { dismissTask?.cancel(); current = nil }

    func runUndo() {
        guard let undo = current?.undo else { return }
        dismiss()
        Task {
            await undo()
            self.show(t("ios.files.undone", "Undone"))
        }
    }
}

import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// Files, full screen inside Home: the web's main places in the floating bar (My Drive, Shared, Recent,
/// Starred; the Trash opens from My Drive's menu and Settings, the Vault from its folder in My Drive and
/// Settings, Family and Links from Shared) with New beside it, search in the top row, the way back to OwnWing
/// top left, the account menu top right (the same in every module). Light or dark is the app's (`ownwing.appearance`).
public struct FilesApp: View {
    @State private var model: FilesModel
    @State private var sharedPath: [FilesRoute] = []
    @State private var recentPath: [FilesRoute] = []
    @State private var starredPath: [FilesRoute] = []
    @State private var searchPath: [FilesRoute] = []
    /// Opened from OwnWing's Settings › Apps › Files › Files Settings: straight to Settings.
    @Environment(\.moduleEntry) private var entry
    @Environment(\.goHome) private var goHome

    public init(model: FilesModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        @Bindable var model = model
        TabView(selection: $model.tab) {
            Tab(t("ios.files.tab.drive", "My Drive"), systemImage: "externaldrive", value: FilesTab.drive) {
                FilesStack(path: $model.drivePath, root: .drive) { FolderScreen(id: 1, name: t("ios.files.tab.drive", "My Drive"), root: true) }.roomTab()
            }
            Tab(t("ios.files.tab.shared", "Shared"), systemImage: "person.2", value: FilesTab.shared) {
                FilesStack(path: $sharedPath, root: .other) { SharedScreen() }.roomTab()
            }
            Tab(t("ios.files.tab.recent", "Recent"), systemImage: "clock", value: FilesTab.recent) {
                FilesStack(path: $recentPath, root: .other) { NodeListScreen(kind: .recent) }.roomTab()
            }
            Tab(t("ios.files.tab.starred", "Starred"), systemImage: "star", value: FilesTab.starred) {
                FilesStack(path: $starredPath, root: .other) { NodeListScreen(kind: .starred) }.roomTab()
            }
            Tab(t("ios.files.search.title", "Search"), systemImage: "magnifyingglass", value: FilesTab.search) {
                FilesStack(path: $searchPath, root: .other) { SearchScreen() }.roomTab()
            }
        }
        .modifier(UploadAccessory())
        .roomBar([
            RoomPlace(FilesTab.drive, t("ios.files.tab.drive", "My Drive"), symbol: "folder"),
            RoomPlace(FilesTab.shared, t("ios.files.tab.shared", "Shared"), symbol: "person.2"),
            RoomPlace(FilesTab.recent, t("ios.files.tab.recent", "Recent"), symbol: "clock"),
            RoomPlace(FilesTab.starred, t("ios.files.tab.starred", "Starred"), symbol: "star"),
        ], selection: $model.tab) {
            let here = folderHere
            NewMenu(folder: here, name: model.folderName(here), readonly: model.listing(here).value?.folder.readonly ?? false)
        }
        .ownwingSensory(.selection, trigger: model.tab)
        // opened at a folder or a file from Home: closing it goes back to Home; another tab lets it go
        .onChange(of: model.homeDepth, initial: true) { _, d in if model.homeReturn.moved(to: d) { goHome?.callAsFunction() } }
        .onChange(of: model.tab) { model.homeReturn.clear() }
        .modifier(FilesActionsHost(inViewer: false))
        .modifier(FilesPickers())
        .modifier(FilesToastHost(toaster: model.toaster, lift: 92))
        .fullScreenCover(item: $model.viewer) { _ in FilesViewer().environment(model) }
        .sheet(isPresented: Bindable(model.uploads).showList) { UploadList().environment(model) }
        .room(.files)
        .environment(model)
        .task {
            if entry == .settings { model.tab = .drive; model.drivePath = [.settings] }
            #if DEBUG
            if !FilesModel.devRouted, let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("files/") {
                FilesModel.devRouted = true
                model.applyDevRoute(String(r.dropFirst("files/".count)))
            }
            #endif
            await model.start()
        }
        .task { await model.listen() }
    }

    /// The folder New adds to: the one on screen, else My Drive.
    var folderHere: Int {
        if model.tab == .drive, case .folder(let id, _)? = model.drivePath.last { return id }
        return 1
    }
}

/// A navigation stack for a tab: folder crumbs jump in it, the account menu's Settings pushes onto it.
struct FilesStack<Content: View>: View {
    enum Root { case drive, other }
    @Binding var path: [FilesRoute]
    let root: Root
    @ViewBuilder let content: Content

    var body: some View {
        NavigationStack(path: $path) {
            content
                .roomStack()
                .navigationDestination(for: FilesRoute.self) { r in
                    Group {
                        switch r {
                        case .folder(let id, let name): FolderScreen(id: id, name: name, root: false)
                        case .settings: FilesSettingsScreen()
                        case .vault: VaultScreen()
                        case .shared(let key, let id, let name): SharedFolderScreen(key: key, id: id, name: name)
                        case .links: LinksScreen()
                        case .trash: NodeListScreen(kind: .trash, root: false)
                        case .ask: AskScreen()
                        case .tidy: TidyScreen()
                        case .aiSettings: AISettingsScreen()
                        }
                    }
                    .roomPage()
                }
        }
        .reportsModuleDepth(path.count)
        .environment(\.filesPush) { path.append($0) }
        .environment(\.filesGoToFolder) { crumb in
            if crumb.id == 1, root == .drive { path = []; return }
            if let i = path.firstIndex(of: .folder(id: crumb.id, name: crumb.name)) ?? path.firstIndex(where: { if case .folder(let id, _) = $0 { id == crumb.id } else { false } }) {
                path = Array(path.prefix(through: i))
            } else {
                path.append(.folder(id: crumb.id, name: crumb.name))
            }
        }
    }
}

extension View {
    /// A tab's root page: back to OwnWing (top left) and the account menu (top right, always last,
    /// after the page's own buttons in `trailing`). Pushed pages keep the system's back button.
    func filesChrome<T: View>(root: Bool = true, @ViewBuilder trailing: () -> T = { EmptyView() }) -> some View {
        modifier(FilesChrome(root: root, trailing: trailing()))
    }
}

struct FilesChrome<T: View>: ViewModifier {
    let root: Bool
    let trailing: T
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push

    func body(content: Content) -> some View {
        let searching = model.tab == .search
        content.toolbar {
            if root {
                RoomTool(.topBarLeading) {
                    if searching {
                        Button { model.closeSearch() } label: { Image(systemName: "chevron.backward").frame(width: 44, height: 44) }
                            .accessibilityLabel(t("ios.files.search.close", "Close search"))
                    } else { OwnWingHubButton(.files) }
                }
            }
            RoomTool {
                HStack(spacing: 14) {
                    if root, !searching {
                        Button { model.openSearch() } label: { Image(systemName: "magnifyingglass").frame(minWidth: 30, minHeight: 44) }
                            .accessibilityLabel(t("ios.files.search.title", "Search"))
                    }
                    trailing
                    if root { ModuleAccountMenu { push?(.settings) } }
                }
            }
        }
    }
}

/// Sheets and confirmations, presented from a stable host (the root, or the viewer while it is open:
/// a sheet can't show over a full-screen cover from under it).
struct FilesActionsHost: ViewModifier {
    let inViewer: Bool
    @Environment(FilesModel.self) private var model

    func body(content: Content) -> some View {
        let mine = (model.viewer != nil) == inViewer
        content
            .sheet(item: Binding(get: { mine ? model.sheet : nil }, set: { if mine { model.sheet = $0 } })) { s in
                Group {
                    switch s {
                    case .newFolder(let parent, let name): NameSheet(mode: .newFolder(parent: parent, name: name))
                    case .rename(let n): NameSheet(mode: .rename(n))
                    case .move(let ns, let copy): MovePicker(nodes: ns, copy: copy)
                    case .info(let n): InfoSheet(node: n)
                    case .decorate(let n): DecorateSheet(node: n)
                    case .share(let urls): ShareSheet(items: urls).ignoresSafeArea()
                    case .sharing(let n, let family): SharingSheet(node: n, family: family)
                    case .activity(let id, let key, let name): ActivitySheet(id: id, key: key, name: name)
                    case .scanned(let pdf, let start): ScanSaveSheet(pdf: pdf, start: start)
                    }
                }
                .environment(model)
            }
            .fullScreenCover(isPresented: Binding(get: { mine && model.scanning != nil }, set: { if !$0, mine { model.scanning = nil } })) {
                FilesDocumentScanner { pages in
                    let from = model.scanning?.folder ?? 1
                    model.scanning = nil
                    guard !pages.isEmpty else { return }
                    // the sheet comes once the scanner has left
                    Task { @MainActor in
                        try? await Task.sleep(for: .milliseconds(600))
                        do { model.sheet = .scanned(try FilesScan.pdf(from: pages, named: FilesProviderRules.scanName()), start: from) } catch { model.toaster.error(error) }
                    }
                }
                .ignoresSafeArea()
            }
            .confirmationDialog(model.confirm?.title ?? "", isPresented: Binding(get: { mine && model.confirm != nil }, set: { if !$0, mine { model.confirm = nil } }), titleVisibility: .visible) {
                if let c = model.confirm {
                    Button(c.action, role: .destructive) { Task { await c.run() } }
                }
            } message: {
                Text(model.confirm?.message ?? "")
            }
    }
}

/// The toasts: above the floating bar, Undo on the right.
struct FilesToastHost: ViewModifier {
    let toaster: FilesToaster
    var lift: CGFloat = 92
    func body(content: Content) -> some View {
        content.overlay(alignment: .bottom) {
            if let toast = toaster.current {
                ToastBar(toast.text, symbol: toast.isError ? "exclamationmark.circle.fill" : nil) {
                    if toast.undo != nil { Button(t("ios.files.undo", "Undo")) { toaster.runUndo() }.buttonStyle(ToastButtonStyle()) }
                }
                .padding(.horizontal, 14).padding(.bottom, lift)
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .onTapGesture { toaster.dismiss() }
                .id(toast.id)
            }
        }
        .animation(.spring(duration: 0.35), value: toaster.current)
    }
}

/// UIKit's share sheet (Save to Files is in it): SwiftUI's ShareLink can't wait for a download.
struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }
    func updateUIViewController(_ vc: UIActivityViewController, context: Context) {}
}

#if DEBUG
extension FilesModel {
    /// once per launch
    static var devRouted = false
    /// the page that opens in select mode (files/select…), read by that page
    static var devSelect: String?
    /// the search filters to set (files/search-…), read by the search page
    static var devSearch: String?

    /// OWNWING_DEV_ROUTE=files/<route> (simulator screenshots); `tools/scripts/agent/routes.sh` lists every route
    /// this matcher takes, read from the code below.
    func applyDevRoute(_ r: String) {
        UserDefaults.standard.set(r.hasSuffix("grid") ? "grid" : "list", forKey: "files.view")
        switch r {
        case "select", "select-grid": FilesModel.devSelect = "drive"
        case "select-trash": drivePath = [.trash]; FilesModel.devSelect = "trash"
        case "search-starred", "search-week", "search-select", "search-meaning":
            FilesModel.devSearch = String(r.dropFirst(7))
            if r == "search-select" { FilesModel.devSelect = "search" }
            tab = .search
        case "shared": tab = .shared
        case "sharing":
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(1.5))
                if let n = listing(1).value?.items.first { sheet = .sharing(n, family: false) }
            }
        case "recent": tab = .recent
        case "starred": tab = .starred
        case "trash": drivePath = [.trash]
        case "search": tab = .search
        case "settings": drivePath = [.settings]
        case "ask": drivePath = [.ask]
        case "tidy": drivePath = [.tidy]
        case "ai-settings": drivePath = [.settings, .aiSettings]
        case "vault": drivePath = [.vault]
        case let s where s.hasPrefix("folder-"):
            if let id = Int(s.dropFirst(7)) { drivePath = [.folder(id: id, name: "Folder")] }
        case let s where s.hasPrefix("app-"):
            // files/app-Photos: a top-level folder by its name
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(1.2))
                if let f = listing(1).value?.items.first(where: { $0.name == String(s.dropFirst(4)) }) { drivePath = [.folder(id: f.id, name: f.name)] }
            }
        case "viewer", "viewer-pdf", "info", "new", "move", "menu":
            Task { @MainActor in
                if r.hasPrefix("viewer") { await loadRecent() }
                try? await Task.sleep(for: .seconds(1.5))
                let anyNode = listing(1).value?.items.first
                switch r {
                case "viewer", "viewer-pdf":
                    let files = (recent.value ?? []).filter { !$0.folder }
                    let want: FilesKind = r == "viewer" ? .image : .pdf
                    if let i = files.firstIndex(where: { $0.kind == want }) { viewer = FilesViewerState(items: files, index: i) }
                case "info": if let n = anyNode { sheet = .info(n) }
                case "new": sheet = .newFolder(parent: 1, name: "My Drive")
                case "move": if let n = anyNode { sheet = .move([n], copy: false) }
                default: break
                }
            }
        default: break
        }
    }
}
#endif

import SwiftUI
import OwnWingCore
import OwnWingUI
import NotesCore

/// Notes, full screen inside OwnWing: the web's places in the floating bar (Notes, Recent, Shared, Trash)
/// with New note beside it, search in the top row, the way back to OwnWing top left, the account menu
/// top right (the same in every module).
public struct NotesApp: View {
    @State private var model: NotesModel
    @Environment(\.moduleEntry) private var entry
    @Environment(\.goHome) private var goHome

    public init(model: NotesModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        @Bindable var model = model
        TabView(selection: $model.tab) {
            Tab(t("ios.notes.tab.notes", "Notes"), systemImage: "note.text", value: NotesTab.notes) {
                NotesStack(path: $model.notesPath) { NotesHomeScreen() }.roomTab()
            }
            Tab(t("ios.notes.tab.recent", "Recent"), systemImage: "clock", value: NotesTab.recent) {
                NotesStack(path: $model.recentPath) { NoteListScreen(place: .view(.recent), root: true) }.roomTab()
            }
            Tab(t("ios.notes.tab.shared", "Shared"), systemImage: "person.2", value: NotesTab.shared) {
                NotesStack(path: $model.sharedPath) { NoteListScreen(place: .view(.shared), root: true) }.roomTab()
            }
            Tab(t("ios.notes.tab.trash", "Trash"), systemImage: "trash", value: NotesTab.trash) {
                NotesStack(path: $model.trashPath) { NoteListScreen(place: .view(.trash), root: true) }.roomTab()
            }
            Tab(t("ios.notes.search", "Search"), systemImage: "magnifyingglass", value: NotesTab.search) {
                NotesStack(path: $model.searchPath) { NotesSearchScreen() }.roomTab()
            }
        }
        .roomBar([
            RoomPlace(NotesTab.notes, t("ios.notes.tab.notes", "Notes"), symbol: "folder"),
            RoomPlace(NotesTab.recent, t("ios.notes.tab.recent", "Recent"), symbol: "clock"),
            RoomPlace(NotesTab.shared, t("ios.notes.tab.shared", "Shared"), symbol: "person.2"),
            RoomPlace(NotesTab.trash, t("ios.notes.tab.trash", "Trash"), symbol: "trash"),
        ], selection: $model.tab) {
            RoomMain(t("ios.notes.new_note", "New note"), symbol: "square.and.pencil") { Task { await model.write() } }
        }
        .ownwingSensory(.selection, trigger: model.tab)
        // opened at a note from Home: closing it goes back to Home; another tab lets it go
        .onChange(of: model.notesPath.count, initial: true) { _, d in if model.homeReturn.moved(to: d) { goHome?.callAsFunction() } }
        .onChange(of: model.tab) { model.homeReturn.clear() }
        .modifier(NotesSheetsHost())
        .modifier(NotesToastHost())
        .room(.notes)
        .environment(model)
        .task {
            if entry == .settings { model.tab = .notes; model.notesPath = [.settings] }
            #if DEBUG
            if !NotesModel.devRouted, let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("notes/") {
                NotesModel.devRouted = true
                model.applyDevRoute(String(r.dropFirst("notes/".count)))
            }
            #endif
            await model.start()
        }
    }
}

/// A navigation stack for a tab: every list, note and Settings push onto it.
struct NotesStack<Content: View>: View {
    @Binding var path: [NotesRoute]
    @ViewBuilder let content: Content

    var body: some View {
        NavigationStack(path: $path) {
            content
                .roomStack()
                .navigationDestination(for: NotesRoute.self) { r in
                    Group {
                        switch r {
                        case .list(let p): NoteListScreen(place: p, root: false)
                        case .note(let id): NoteEditorScreen(noteID: id)
                        case .settings: NotesSettingsScreen()
                        }
                    }
                    .roomPage()
                }
        }
        .reportsModuleDepth(path.count)
        .environment(\.notesPush) { path.append($0) }
    }
}

private struct NotesPushKey: EnvironmentKey { static let defaultValue: ((NotesRoute) -> Void)? = nil }
extension EnvironmentValues {
    /// Pushes onto the current tab's stack.
    var notesPush: ((NotesRoute) -> Void)? {
        get { self[NotesPushKey.self] }
        set { self[NotesPushKey.self] = newValue }
    }
}

extension View {
    /// A tab's root page: back to OwnWing (top left) and the account menu (top right, after the
    /// page's own buttons). Pushed pages keep the system's back button.
    func notesChrome<T: View>(root: Bool = true, @ViewBuilder trailing: () -> T = { EmptyView() }) -> some View {
        modifier(NotesChrome(root: root, trailing: trailing()))
    }
}

struct NotesChrome<T: View>: ViewModifier {
    let root: Bool
    let trailing: T
    @Environment(NotesModel.self) private var model
    @Environment(\.notesPush) private var push

    func body(content: Content) -> some View {
        let searching = model.tab == .search
        content.toolbar {
            if root {
                RoomTool(.topBarLeading) {
                    if searching {
                        Button { model.closeSearch() } label: { Image(systemName: "chevron.backward").frame(width: 44, height: 44) }
                            .accessibilityLabel(t("ios.notes.search.close", "Close search"))
                    } else { OwnWingHubButton(.notes) }
                }
            }
            RoomTool {
                HStack(spacing: 14) {
                    if root, !searching {
                        Button { model.openSearch() } label: { Image(systemName: "magnifyingglass").frame(minWidth: 30, minHeight: 44) }
                            .accessibilityLabel(t("ios.notes.search", "Search"))
                    }
                    trailing
                    if root { ModuleAccountMenu { push?(.settings) } }
                }
            }
        }
    }
}

/// The sheets, presented from the root (a stable host).
struct NotesSheetsHost: ViewModifier {
    @Environment(NotesModel.self) private var model

    func body(content: Content) -> some View {
        @Bindable var model = model
        content.sheet(item: $model.sheet) { s in
            Group {
                switch s {
                case .newFolder(let parent): FolderNameSheet(folder: nil, parent: parent)
                case .renameFolder(let f): FolderNameSheet(folder: f, parent: f.parent)
                case .move(let n): MoveSheet(note: n)
                case .share(let kind, let id, let title): NotesShareSheet(kind: kind, id: id, title: title)
                case .versions(let id): VersionsSheet(noteID: id)
                case .quickNote: QuickNoteSheet()
                case .files(let urls): NotesActivitySheet(items: urls).ignoresSafeArea()
                }
            }
            .environment(model)
        }
    }
}

/// The toasts, above the floating bar.
struct NotesToastHost: ViewModifier {
    @Environment(NotesModel.self) private var model
    func body(content: Content) -> some View {
        content.overlay(alignment: .bottom) {
            if let text = model.toast {
                ToastBar(text) { EmptyView() }
                    .padding(.horizontal, 14).padding(.bottom, 92)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                    .onTapGesture { model.toast = nil }
            }
        }
        .animation(.spring(duration: 0.35), value: model.toast)
    }
}

/// UIKit's share sheet (Save to Files is in it), for an exported note.
struct NotesActivitySheet: UIViewControllerRepresentable {
    let items: [Any]
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }
    func updateUIViewController(_ vc: UIActivityViewController, context: Context) {}
}

extension NotesModel {
    /// New note, from the main button: in the folder on screen, opened at once on the tab it was asked from
    /// (made on the phone when offline). In Search, Shared and the Trash it opens on the Notes tab.
    func write() async {
        let onRecent = tab == .recent
        let path = onRecent ? recentPath : tab == .notes ? notesPath : []
        var folder: String?
        if case .list(.folder(let id, _))? = path.last { folder = id }
        let id = await newNote(in: folder)
        if onRecent { recentPath.append(.note(id)) } else {
            if tab != .notes { tab = .notes; notesPath = [] }
            notesPath.append(.note(id))
        }
    }
}

#if DEBUG
extension NotesModel {
    /// once per launch
    static var devRouted = false
    /// the "typing" route: the open note takes focus, so the keyboard and its format bar show
    static var devFocus = false

    /// OWNWING_DEV_ROUTE=notes/<route> (simulator screenshots); `tools/scripts/agent/routes.sh` lists
    /// every route this matcher takes.
    func applyDevRoute(_ r: String) {
        switch r {
        case "home": tab = .notes; notesPath = []
        case "recent": tab = .recent
        case "shared": tab = .shared
        case "trash": tab = .trash
        case "search": tab = .search
        case "settings": notesPath = [.settings]
        case "all": notesPath = [.list(.view(.all))]
        case "pinned": notesPath = [.list(.view(.pinned))]
        case "locked": notesPath = [.list(.view(.locked))]
        case "tag": notesPath = [.list(.tag("baking"))]
        case "folder", "newfolder", "move":
            Task { @MainActor in
                await loadFolders()
                guard let f = subfolders(of: nil).first(where: { $0.owner == nil }) else { return }
                if r == "folder" { notesPath = [.list(.folder(id: f.id, name: f.name))] }
                if r == "newfolder" { sheet = .newFolder(parent: nil) }
                if r == "move" {
                    await load(.view(.all))
                    if let n = list(.view(.all)).value?.first { sheet = .move(n) }
                }
            }
        case "locked-note":
            Task { @MainActor in
                await load(.view(.locked))
                if let n = list(.view(.locked)).value?.first { notesPath = [.note(n.id)] }
            }
        case "typing":
            Self.devFocus = true
            Task { @MainActor in
                await load(.view(.all))
                guard let n = list(.view(.all)).value?.first(where: { !$0.locked && $0.title == "Weekly menu" }) else { return }
                notesPath = [.note(n.id)]
            }
        case "quick": sheet = .quickNote
        case let s where s.hasPrefix("note-"): notesPath = [.note(String(s.dropFirst(5)))]
        case "sample":
            // a made-up note, opened (made on the phone when the dev server isn't there)
            Task { @MainActor in
                let blocks: [NotesBlock] = [
                    NotesBlock(.heading, runs: [NotesRun("Lemon tart")], level: 1),
                    NotesBlock(.paragraph, runs: [NotesRun("Preheat the oven to "), NotesRun("180°C", bold: true), NotesRun(". #baking")]),
                    NotesBlock(.check, runs: [NotesRun("Lemons")], indent: 0, checked: true),
                    NotesBlock(.check, runs: [NotesRun("Butter", color: "#E5484D")], indent: 0, checked: false),
                    NotesBlock(.ordered, runs: [NotesRun("Blind-bake the crust")], indent: 0),
                    NotesBlock(.ordered, runs: [NotesRun("Pour the curd")], indent: 0),
                    NotesBlock(.quote, runs: [NotesRun("Don't open the oven.")]),
                    NotesBlock(.code, language: "", text: "180°C · 25 min"),
                    NotesBlock(.divider),
                    NotesBlock(.table, rows: [["Ingredient", "Grams"], ["Flour", "250"], ["Sugar", "120"]]),
                ]
                let id = await newNote(in: nil, blocks: blocks)
                notesPath = [.note(id)]
            }
        case "first", "versions", "share":
            // the first note of All notes, opened (and its history or share sheet)
            Task { @MainActor in
                await load(.view(.all))
                guard let n = list(.view(.all)).value?.first(where: { !$0.locked }) else { return }
                notesPath = [.note(n.id)]
                try? await Task.sleep(for: .seconds(1.2))
                if r == "versions" { sheet = .versions(noteID: n.id) }
                if r == "share" { sheet = .share(kind: .note, id: n.id, title: n.title) }
            }
        default: break
        }
    }
}
#endif

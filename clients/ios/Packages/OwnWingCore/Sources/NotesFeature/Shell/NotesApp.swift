import SwiftUI
import OwnWingCore
import OwnWingUI
import NotesCore

/// Notes, full screen inside OwnWing: the web's places as tabs (Notes, Recent, Shared, Trash, and
/// search), the way back to OwnWing top left, the account menu top right (the same in every
/// module), orange as the one accent.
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
                NotesStack(path: $model.notesPath) { NotesHomeScreen() }
            }
            Tab(t("ios.notes.tab.recent", "Recent"), systemImage: "clock", value: NotesTab.recent) {
                NotesStack(path: $model.recentPath) { NoteListScreen(place: .view(.recent), root: true) }
            }
            Tab(t("ios.notes.tab.shared", "Shared"), systemImage: "person.2", value: NotesTab.shared) {
                NotesStack(path: $model.sharedPath) { NoteListScreen(place: .view(.shared), root: true) }
            }
            Tab(t("ios.notes.tab.trash", "Trash"), systemImage: "trash", value: NotesTab.trash) {
                NotesStack(path: $model.trashPath) { NoteListScreen(place: .view(.trash), root: true) }
            }
            Tab(value: NotesTab.search, role: .search) {
                NotesStack(path: $model.searchPath) { NotesSearchScreen() }
            }
        }
        .tabBarMinimizeBehavior(.onScrollDown)
        .ownwingSensory(.selection, trigger: model.tab)
        // opened at a note from Home: closing it goes back to Home; another tab lets it go
        .onChange(of: model.notesPath.count, initial: true) { _, d in if model.homeReturn.moved(to: d) { goHome?.callAsFunction() } }
        .onChange(of: model.tab) { model.homeReturn.clear() }
        .modifier(NotesSheetsHost())
        .modifier(NotesToastHost())
        .tint(NotesTokens.primary)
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
                .navigationDestination(for: NotesRoute.self) { r in
                    switch r {
                    case .list(let p): NoteListScreen(place: p, root: false)
                    case .note(let id): NoteEditorScreen(noteID: id)
                    case .settings: NotesSettingsScreen()
                    }
                }
        }
        .reportsModuleDepth(path.count)
        .environment(\.notesPush) { path.append($0) }
    }
}

private struct NotesPushKey: EnvironmentKey { static let defaultValue: ((NotesRoute) -> Void)? = nil }
private struct NotesCloseNoteKey: EnvironmentKey { static let defaultValue: (() -> Void)? = nil }
extension EnvironmentValues {
    /// Closes the open note where it shows beside its list (the Mac); a pushed note is dismissed instead.
    var notesCloseNote: (() -> Void)? {
        get { self[NotesCloseNoteKey.self] }
        set { self[NotesCloseNoteKey.self] = newValue }
    }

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
    @Environment(\.notesPush) private var push

    func body(content: Content) -> some View {
        content.toolbar {
            if root { ToolbarItem(placement: .topBarLeading) { OwnWingHubButton() } }
            #if os(macOS)
            // on the Mac the account menu first, the page's own action (New note) last, at the trailing end
            if root {
                ToolbarItem(placement: .topBarTrailing) {
                    ModuleAccountMenu(tint: NotesTokens.accentText) { push?(.settings) }
                }
                .sharedBackgroundVisibility(.hidden)
                ToolbarSpacer(.fixed, placement: .topBarTrailing)
            }
            ToolbarItemGroup(placement: .topBarTrailing) { trailing }
            #else
            ToolbarItemGroup(placement: .topBarTrailing) { trailing }
            #endif
            if root, !Platform.isMac {
                ToolbarSpacer(.fixed, placement: .topBarTrailing)
                ToolbarItem(placement: .topBarTrailing) {
                    ModuleAccountMenu(tint: NotesTokens.accentText) { push?(.settings) }
                }
                .sharedBackgroundVisibility(.hidden)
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
            // a Mac sheet: a grouped form at a Mac sheet's size (the share sheet sizes itself)
            .macSheet(width: 480, height: { switch s { case .newFolder, .renameFolder: 160; case .files: 200; default: 480 } }())
            .environment(model)
        }
    }
}

/// The toasts: a glass capsule above the tab bar.
struct NotesToastHost: ViewModifier {
    @Environment(NotesModel.self) private var model
    func body(content: Content) -> some View {
        content.overlay(alignment: .bottom) {
            if let text = model.toast {
                Text(text).font(.subheadline.weight(.medium)).lineLimit(3)
                    .padding(.horizontal, 18).padding(.vertical, 14)
                    .glassEffect(.regular, in: Capsule())
                    .padding(.horizontal, 16).padding(.bottom, 92)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                    .onTapGesture { model.toast = nil }
            }
        }
        .animation(.spring(duration: 0.35), value: model.toast)
    }
}

#if os(iOS)
/// UIKit's share sheet (Save to Files is in it), for an exported note.
struct NotesActivitySheet: UIViewControllerRepresentable {
    let items: [Any]
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }
    func updateUIViewController(_ vc: UIActivityViewController, context: Context) {}
}
#else
/// The Mac's share for an exported note: the files, shared by the system's share menu.
struct NotesActivitySheet: View {
    let items: [Any]
    @Environment(\.dismiss) private var dismiss
    private var urls: [URL] { items.compactMap { $0 as? URL } }
    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            ForEach(urls, id: \.self) { url in
                HStack(spacing: 10) {
                    Image(systemName: "doc").foregroundStyle(.secondary)
                    Text(url.lastPathComponent).lineLimit(1).truncationMode(.middle)
                    Spacer(minLength: 12)
                    ShareLink(item: url) { Image(systemName: "square.and.arrow.up") }
                        .buttonStyle(.borderless)
                }
            }
            HStack {
                Spacer()
                Button(t("ios.notes.cancel", "Cancel")) { dismiss() }.keyboardShortcut(.cancelAction)
            }
        }
        .padding(20)
        .frame(minWidth: 360)
    }
}
#endif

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

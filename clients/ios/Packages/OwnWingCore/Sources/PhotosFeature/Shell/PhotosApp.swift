import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// The Photos tabs, the same as the web's (apps/photos/web/src/shell.tsx TABS, then More). iOS shows
/// five tabs at most, so search has no tab of its own: Home's search field and the toolbar's
/// magnifying glass (the web's search pill and round search button) open it.
public enum PhotosTab: String, Hashable, CaseIterable, Sendable {
    case home, library, memories, people, more
}

/// Every screen a Photos navigation stack can push.
public enum PhotosRoute: Hashable, Sendable {
    case person(Person)
    case album(Album)
    case albums
    /// a shared album (Together: spaces.rs)
    case sharedAlbum(SharedAlbum)
    case folder(path: String, name: String)
    case memory(Memory)
    case collection(PhotosCollection)
    case places
    case desk
    case people
    case similar
    /// "More like this": the photos that look like this one
    case moreLike(UInt32)
    case settings
    /// Photos › Backup: this iPhone's camera roll to the NAS
    case backup
    /// Photos › Backup › Needs a look
    case backupIssues
    case search(String)
}

/// The photo views the More tab lists (the web's COLLECTIONS plus Live and Pets).
public enum PhotosCollection: String, Hashable, CaseIterable, Identifiable, Sendable {
    case favorites, videos, live, archive, `private`, pets, trash
    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .favorites: return t("ios.photos.favorites", "Favorites")
        case .videos: return t("ios.photos.videos", "Videos")
        case .live: return t("ios.photos.live_photos", "Live Photos")
        case .archive: return t("ios.photos.archive", "Archive")
        case .private: return t("ios.photos.private", "Private")
        case .pets: return t("ios.photos.pets", "Pets")
        case .trash: return t("ios.photos.trash", "Trash")
        }
    }

    public var symbol: String {
        switch self {
        case .favorites: return "heart"
        case .videos: return "film"
        case .live: return "livephoto"
        case .archive: return "archivebox"
        case .private: return "lock"
        case .pets: return "pawprint"
        case .trash: return "trash"
        }
    }

    /// The web's page notes (apps/photos/web/src/App.tsx); the trash's names how long it keeps files.
    public func note(trashDays: Int) -> String? {
        switch self {
        case .favorites: return nil
        case .videos: return nil
        case .live: return t("ios.photos.note.live", "Photos with their few seconds of motion. Touch and hold one to play it.")
        case .archive: return t("ios.photos.note.archive", "Archived photos stay in their folders and in search, but out of the library.")
        case .private: return t("ios.photos.note.private", "ID documents, cards and other private photos. They stay out of the library, memories and search.")
        case .pets: return t("ios.photos.note.pets", "Cats and dogs, as the image model sees them.")
        case .trash: return t("ios.photos.note.trash", "{n, plural, one {Files here are kept off the share in Backups/Photos app and deleted for good after # day. Restore puts them back in their folder.} other {Files here are kept off the share in Backups/Photos app and deleted for good after # days. Restore puts them back in their folder.}}", ["n": trashDays])
        }
    }

    public var emptyText: String {
        switch self {
        case .favorites: return t("ios.photos.empty.favorites", "Tap the heart on a photo to keep it here.")
        case .trash: return t("ios.photos.empty.trash", "The trash is empty.")
        default: return t("ios.photos.empty.default", "Nothing here yet.")
        }
    }

    var query: TimelineQuery {
        switch self {
        case .favorites: return .favorites
        case .videos: return .videos
        case .live: return .live
        case .archive: return .archive
        case .private: return .private
        case .pets: return .pets
        case .trash: return .trash
        }
    }
}

/// Photos, full screen inside Home: its places in the floating bar, the way back to the hub, the account menu
/// (the same in every module) and the room painted in the person's colour. Light or dark is the app's (`ownwing.appearance`),
/// motion the app's Animations (`ownwing.motion`) or the system's.
public struct PhotosApp: View {
    @State private var model: PhotosModel
    @State private var tab: PhotosTab
    @State private var morePath: [PhotosRoute] = []
    @AppStorage(PhotosPrefs.accentKey) private var accentRaw = PhotosAccent.pink.rawValue
    @AppStorage(PhotosPrefs.motionKey) private var motionRaw = "full"
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion

    public init(model: PhotosModel) {
        _model = State(initialValue: model)
        let start = UserDefaults.standard.string(forKey: PhotosPrefs.startKey) == "library" ? PhotosTab.library : .home
        var initial = start
        #if DEBUG
        if let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("photos/") {
            let first = String(r.dropFirst(6).split(separator: "/").first ?? "")
            initial = PhotosTab(rawValue: first) ?? (first.isEmpty ? initial : .more)
            let parts = r.dropFirst(6).split(separator: "/").map(String.init)
            if initial == .more, parts.count > 2, parts[1] == "folders" {
                // photos/more/folders/<path>: the folders down to it, as if tapped one by one
                _morePath = State(initialValue: FolderPath(parts.dropFirst(2).joined(separator: "/")).segments.map { PhotosRoute.folder($0.path) })
            } else if initial == .more, let name = parts.last, let route = PhotosRoute.dev(name) { _morePath = State(initialValue: [route]) }
        }
        #endif
        _tab = State(initialValue: initial)
    }

    /// Opened from OwnWing's Settings › Apps › Photos › Photos Settings: straight to Settings.
    @Environment(\.moduleEntry) private var entry

    var style: PhotosStyle {
        PhotosStyle(accent: PhotosAccent(rawValue: accentRaw) ?? .pink, reducedMotion: motionRaw == "reduced" || systemReduceMotion)
    }

    public var body: some View {
        TabView(selection: $tab) {
            Tab(t("ios.photos.home", "Home"), systemImage: "house", value: PhotosTab.home) { stack { PhotosHomeScreen() }.roomTab() }
            Tab(t("ios.photos.library", "Library"), systemImage: "photo.on.rectangle", value: PhotosTab.library) { stack { LibraryScreen() }.roomTab() }
            Tab(t("ios.photos.memories", "Memories"), systemImage: "memories", value: PhotosTab.memories) { stack { MemoriesScreen() }.roomTab() }
            Tab(t("ios.photos.people", "People"), systemImage: "person.crop.circle", value: PhotosTab.people) { stack { PeopleScreen() }.roomTab() }
            Tab(t("ios.photos.more", "More"), systemImage: "ellipsis.circle", value: PhotosTab.more) {
                NavigationStack(path: $morePath) { MoreScreen().photosChrome().roomStack().photosDestinations() }
                    .reportsModuleDepth(morePath.count)
                    .photosFolderJumps($morePath)
                    .photosPushes($morePath)
                    .roomTab()
            }
        }
        .roomBar([
            RoomPlace(PhotosTab.home, t("ios.photos.home", "Home"), symbol: "house"),
            RoomPlace(PhotosTab.library, t("ios.photos.library", "Library"), symbol: "photo.on.rectangle"),
            RoomPlace(PhotosTab.memories, t("ios.photos.memories", "Memories"), symbol: "memories"),
            RoomPlace(PhotosTab.people, t("ios.photos.people", "People"), symbol: "person.2"),
            RoomPlace(PhotosTab.more, t("ios.photos.more", "More"), symbol: "ellipsis"),
        ], selection: $tab)
        .ownwingSensory(.selection, trigger: tab)
        .photosActions()
        .photosViewerHost(found: model)
        .photosFreeUpHost()
        .modifier(ToastHost(toaster: model.toaster))
        .room(style.room)
        .environment(model)
        .environment(\.photos, style)
        .task { await model.start() }
        .task {
            if entry == .settings { tab = .more; morePath = [.settings] }
            // opened from the hub at a page (a search hit, a memory)
            if let r = model.link { model.link = nil; tab = .more; morePath = [r] }
        }
        .task {
            FreeUpSpace.shared.refreshEstimate()
            #if DEBUG
            if ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasSuffix("/freeup") == true {
                try? await Task.sleep(for: .milliseconds(600))
                FreeUpSpace.shared.open()
            }
            #endif
        }
    }

    @ViewBuilder func stack<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        PhotosStack { content().photosChrome().roomStack() }
    }
}

extension PhotosRoute {
    #if DEBUG
    /// OWNWING_DEV_ROUTE=photos/more/<name> opens a More page directly (screenshots);
    /// photos/more/folders/<path> opens a folder with its parents under it.
    static func dev(_ name: String) -> PhotosRoute? {
        switch name {
        case "people": return .people
        case "places": return .places
        case "albums": return .albums
        case "folders": return .folder(path: "", name: t("ios.photos.folders", "Folders"))
        case "desk": return .desk
        case "similar": return .similar
        case "settings": return .settings
        case "backup", "freeup", "backup-deleted": return .backup
        case "backup-issues": return .backupIssues
        case "search": return .search("")
        case let n where n.hasPrefix("search-"): return .search(String(n.dropFirst(7)).replacingOccurrences(of: "_", with: " "))
        default: return PhotosCollection(rawValue: name).map { .collection($0) }
        }
    }
    #endif
}

extension View {
    /// The header every Photos root page has: the logo (back to Home's hub) and the account menu.
    func photosChrome() -> some View { modifier(PhotosChrome()) }

    /// Where every `PhotosRoute` goes.
    func photosDestinations() -> some View {
        navigationDestination(for: PhotosRoute.self) { route in
            Group {
                switch route {
                case .person(let p): PersonScreen(person: p)
                case .album(let a): AlbumScreen(album: a)
                case .albums: AlbumsScreen()
                case .sharedAlbum(let a): SharedAlbumScreen(album: a)
                case .folder(let path, let name): FoldersScreen(path: path, name: name)
                case .memory(let m): MemoryScreen(memory: m)
                case .collection(let c): CollectionScreen(collection: c)
                case .places: PlacesScreen()
                case .desk: DeskScreen()
                case .people: PeopleScreen()
                case .similar: SimilarScreen()
                case .moreLike(let id): PhotoListScreen(query: .similar(id), title: t("ios.photos.more_like_this", "More like this"), flat: true) { PageHead(t("ios.photos.more_like_this", "More like this"), note: t("ios.photos.photos_that_look_like", "Photos that look like this one, the closest first.")) }
                case .settings: PhotosSettingsScreen()
                case .backup: BackupScreen()
                case .backupIssues: BackupIssuesScreen(backup: .shared)
                case .search(let q): SearchScreen(initial: q)
                }
            }
            .roomPage()
        }
    }
}

/// The header of every Photos root page: back to OwnWing (top left); search and the account menu
/// (top right). The account menu is every module's own (OwnWingUI `ModuleAccountMenu`): your name,
/// Photos' Backup, Settings, Your OwnWing account, All apps, Sign out; the backup ring circles it.
struct PhotosChrome: ViewModifier {
    @Environment(\.photos) private var style
    @Environment(\.photosPush) private var push

    /// Photos' Backup in the account menu: the iPhone's own.
    static func accountExtras(_ push: ((PhotosRoute) -> Void)?) -> [(title: String, symbol: String, action: () -> Void)] {
        [(title: t("ios.photos.backup", "Backup"), symbol: "arrow.up.circle", action: { push?(.backup) })]
    }

    func body(content: Content) -> some View {
        content.toolbar {
            RoomTool(.topBarLeading) { OwnWingHubButton(AppMark.Kind(id: "photos", color: style.room.colors.piece, drawing: AppMark.Kind.photos.drawing)) }
            RoomTool {
                HStack(spacing: 14) {
                    Button { push?(.search("")) } label: { Image(systemName: "magnifyingglass").frame(minWidth: 30, minHeight: 44) }
                        .accessibilityLabel(t("ios.photos.search", "Search"))
                    ModuleAccountMenu(extra: Self.accountExtras(push)) { push?(.settings) }
                        .overlay(alignment: .trailing) { BackupAvatarRing() }
                }
            }
        }
        .environment(\.photosRoot, true)
    }
}

private struct PhotosPushKey: EnvironmentKey {
    static let defaultValue: ((PhotosRoute) -> Void)? = nil
}

private struct PhotosRootKey: EnvironmentKey { static let defaultValue = false }

extension EnvironmentValues {
    /// The first page of a place, under its large title.
    var photosRoot: Bool {
        get { self[PhotosRootKey.self] }
        set { self[PhotosRootKey.self] = newValue }
    }
    /// Set by each Photos navigation stack: pushes a page onto it (the toolbar's search and the
    /// account menu's Backup and Settings).
    var photosPush: ((PhotosRoute) -> Void)? {
        get { self[PhotosPushKey.self] }
        set { self[PhotosPushKey.self] = newValue }
    }
}

extension View {
    /// Lets the toolbar and the account menu push pages onto the stack whose `path` this is.
    func photosPushes(_ path: Binding<[PhotosRoute]>) -> some View {
        environment(\.photosPush) { route in path.wrappedValue.append(route) }
    }
}

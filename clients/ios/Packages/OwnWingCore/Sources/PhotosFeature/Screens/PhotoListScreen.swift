import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

extension TimelineQuery {
    /// What the page says when it has no photos.
    var emptyBird: Drawing {
        switch self {
        case .favorites: .noHeart
        case .videos, .live: .noVideos
        case .trash: .trashEmpty
        case .pets: .noPets
        case .private: .locked
        case .archive, .folder: .folderEmpty
        case .person: .noFaces
        case .album, .sharedAlbum: .noAlbums
        case .similar: .nothingFound
        case .range: .noMemories
        case .missing: .allSorted
        case .library, .space, .bbox: .noPhotos
        }
    }
}

/// Any list of photos (the web's PhotoList): a head, the count and the view switcher, the grid,
/// selection with its action bar, and the viewer. Library, collections, people, albums, folders,
/// memories and search results are all this.
struct PhotoListScreen<Head: View>: View {
    let query: TimelineQuery
    var title: String?
    var emptyText = t("ios.photos.empty.default", "Nothing here yet.")
    var trash = false
    var flat = false
    var showViewBar = true
    /// the Desk's To review grid: the selection bar offers File as…
    var fileAs = false
    /// opens a photo somewhere other than the viewer (the Desk opens the review deck)
    var onOpen: ((UInt32) -> Void)? = nil
    /// Library: the floating Free up space button (hidden while selecting)
    var freeUp = false
    /// a shared album you only look at: no selection, no actions
    var readonly = false
    @ViewBuilder var head: Head

    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @AppStorage(PhotosPrefs.densityKey) private var viewRaw = GridView.stories.rawValue
    @State private var items: Loadable<[TimelineItem]> = .idle
    @State private var selection = Set<UInt32>()
    @State private var selecting = false
    @Environment(PhotosViewerHost.self) private var viewerHost
    @Environment(PhotosActions.self) private var actions
    @State private var position = ScrollPosition(edge: .top)
    @State private var scroll = ScrollState()
    @State private var gridLayout: GridLayout?
    @State private var gridTop: CGFloat = 0
    @State private var lastScroll = Date.distantPast
    @State private var now = Date()
    @Namespace private var zoom

    var albumID: Int64? { if case .album(let id) = query { return id } else { return nil } }

    var gridView: Binding<GridView> {
        Binding(get: { flat ? .flat : GridView(rawValue: viewRaw) ?? .stories }, set: { viewRaw = $0.rawValue })
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                head
                if let list = items.value {
                    if showViewBar && !flat { ViewBar(count: list.count, view: gridView) }
                    if list.isEmpty {
                        PhotosEmpty(bird: fileAs ? .allSorted : query.emptyBird, text: emptyText)
                    } else {
                        PhotoGrid(items: list, view: gridView, dayLabels: model.dayLabels, selection: $selection, selecting: readonly ? .constant(false) : $selecting, zoom: zoom,
                                  onLayout: { gridLayout = $0 }) { i in
                            if let onOpen { onOpen(list[i].id) } else { viewerHost.open(list, i, zoom: zoom) }
                        }
                        .padding(.horizontal, gridView.wrappedValue == .list ? 0 : Metrics.gutter)
                        .onGeometryChange(for: CGFloat.self) { $0.frame(in: .scrollView).minY } action: { gridTop = $0 }
                    }
                } else if let e = items.error {
                    ErrorBanner(e) { Task { await load() } }.padding(.horizontal, Metrics.gutter)
                } else {
                    VStack(spacing: 3) { ForEach(0..<4, id: \.self) { _ in Skeleton(height: 148, radius: Metrics.photoRadius) } }.padding(.horizontal, Metrics.gutter)
                }
            }
            .padding(.bottom, selecting ? 140 : 100)
        }
        .scrollPosition($position)
        .onScrollGeometryChange(for: ScrollState.self) { g in
            ScrollState(offset: g.contentOffset.y + g.contentInsets.top, content: g.contentSize.height,
                        container: g.containerSize.height - g.contentInsets.top - g.contentInsets.bottom, top: g.contentInsets.top)
        } action: { _, new in
            scroll = new
            lastScroll = Date()
        }
        .scrollIndicators(.hidden)
        .overlay(alignment: .trailing) {
            if scroll.content > scroll.container * 3, let list = items.value, !list.isEmpty {
                TimelineView(.periodic(from: .now, by: 0.5)) { ctx in
                    TimelineScrubber(fraction: scroll.fraction, label: scrubLabel(list), active: ctx.date.timeIntervalSince(lastScroll) < 1.6) { f in
                        position.scrollTo(y: f * scroll.maxOffset)
                    }
                }
                .padding(.top, 8).padding(.bottom, selecting ? 150 : 90)
            }
        }
        .names(page: title ?? "")
        .photosPage()
        .toolbar {
            if selecting {
                RoomTool {
                    Button(t("ios.photos.done", "Done")) { withAnimation(style.spring) { selecting = false; selection.removeAll() } }.typeface(.label)
                }
            }
        }
        .overlay(alignment: .bottom) {
            if freeUp && !selecting { FreeUpButton().padding(.bottom, 10) }
        }
        .safeAreaInset(edge: .bottom) {
            if selecting {
                SelectionBar(items: items.value ?? [], trash: trash, fileAs: fileAs, albumID: albumID, selection: $selection, selecting: $selecting)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .hidesRoomBar(selecting)
        .task(id: model.generation) { await load() }
        .refreshable { await load(force: true) }
    }

    /// The month at the top of the screen (the section the grid shows there).
    func scrubLabel(_ list: [TimelineItem]) -> String? {
        guard let layout = gridLayout, layout.group != .none, !layout.sections.isEmpty else { return nil }
        // gridTop is the grid's top in the scroll view's visible frame; the screen's top sits below the bar
        let y = -gridTop + scroll.top + 20
        let sec = layout.sections.last { $0.y <= y } ?? layout.sections[0]
        guard sec.key != -1, list.indices.contains(sec.start) else { return t("ios.photos.no_date", "No date") }
        return PhotosFormat.monthLine(list[sec.start].taken)
    }

    func load(force: Bool = false) async {
        if items.value == nil { items.start() }
        do { items.finish(try await model.timeline(query, force: force)) } catch { items.fail(error) }
        #if DEBUG
        devAction()
        #endif
    }

    #if DEBUG
    /// OWNWING_DEV_ROUTE=photos/library/<viewer|viewer-info|viewer-edit|select|select-album|select-family> (screenshots), once.
    func devAction() {
        guard !DevOnce.listDone, query == .library, let list = items.value, list.count > 3,
              let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("photos/library/") else { return }
        DevOnce.listDone = true
        if r.hasSuffix("/select") || r.hasSuffix("/select-album") || r.hasSuffix("/select-family") {
            selecting = true
            selection = Set(list.prefix(3).map(\.id))
            // the dev library has no family and no shared albums: show these two sheets with demo ones
            if r.hasSuffix("/select-album") { actions.open(.album(Array(selection))) }
            if r.hasSuffix("/select-family") { actions.moveFamily(Array(selection), to: .family) }
        } else if r.contains("/viewer") {
            viewerHost.open(list, 1, zoom: nil)
        }
    }
    #endif
}

#if DEBUG
@MainActor enum DevOnce {
    static var listDone = false
    /// the shared albums the Add to an album sheet shows on the dev library (no shared albums there)
    static let sharedAlbums: [SharedAlbum] = (try? JSONDecoder().decode(SharedAlbumList.self, from: Data(#"{"albums":[{"id":1,"name":"Summer at the lake","owner":{"sub":"a","name":"Alice"},"role":"editor","count":48,"cover":null,"color":null,"from":null,"to":null,"updated_at":0},{"id":2,"name":"Family trip","owner":{"sub":"me","name":"Me"},"role":"owner","count":132,"cover":null,"color":null,"from":null,"to":null,"updated_at":0}]}"#.utf8)).albums) ?? []
}
#endif

/// "N items" and the four views (+ − for Grid and Squares), like the web's view bar.
struct ViewBar: View {
    let count: Int
    @Binding var view: GridView
    @Environment(\.photos) private var style

    var body: some View {
        HStack(spacing: 10) {
            Text(PhotosFormat.count(count, "item")).font(PhotosType.meta).foregroundStyle(Brand.ink2)
            Spacer()
            if view.family == .grid || view.family == .squares {
                HStack(spacing: 0) {
                    Button { withAnimation(style.spring) { view = view.smaller } } label: { Image(systemName: "minus").frame(width: 34, height: 34) }
                        .disabled(view.smaller == view)
                    Button { withAnimation(style.spring) { view = view.bigger } } label: { Image(systemName: "plus").frame(width: 34, height: 34) }
                        .disabled(view.bigger == view)
                }
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(Palette.label)
                .background(Brand.well, in: Capsule())
            }
            HStack(spacing: 2) {
                ForEach(GridView.Family.allCases) { f in
                    Button {
                        withAnimation(style.spring) { view = defaultView(f) }
                    } label: {
                        Image(systemName: f.symbol)
                            .font(.system(size: 14, weight: .semibold))
                            .frame(width: 40, height: 34)
                            .foregroundStyle(view.family == f ? style.room.on : Brand.ink2)
                            .background { if view.family == f { Capsule().fill(style.room.paint) } }
                    }
                    .accessibilityLabel(t("ios.photos.view_label", "{label}: {note}", ["label": f.label, "note": f.note]))
                }
            }
            .padding(3)
            .background(Brand.well, in: Capsule())
        }
        .padding(.horizontal, Metrics.gutter)
        .buttonStyle(.plain)
    }

    func defaultView(_ f: GridView.Family) -> GridView {
        switch f {
        case .stories: return .stories
        case .grid: return view.family == .grid ? view : .gridM
        case .squares: return view.family == .squares ? view : .squaresM
        case .list: return .list
        }
    }
}

/// Where a photo list is scrolled to (for the fast-scroll handle).
struct ScrollState: Equatable {
    var offset: CGFloat = 0
    var content: CGFloat = 0
    var container: CGFloat = 1
    var top: CGFloat = 0
    var maxOffset: CGFloat { max(1, content - container) }
    var fraction: CGFloat { min(max(0, offset / maxOffset), 1) }
}

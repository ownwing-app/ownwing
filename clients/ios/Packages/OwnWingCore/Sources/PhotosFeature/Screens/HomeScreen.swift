import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Photos' Home (apps/photos/web/src/pages/Home.tsx): the drifting backdrop with the greeting and
/// search, then Recently, For you, Browse, People and Places you have been.
struct PhotosHomeScreen: View {
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @State private var feed: Loadable<HomeFeed> = .idle
    @State private var folders: FolderList?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 30) {
                HomeHero(marquee: feed.value?.marquee ?? [])
                BackupHomePill()
                if let f = feed.value {
                    if !f.recent_days.isEmpty { recently(f.recent_days) }
                    if let m = model.memories.value { forYou(m) }
                    browse(f)
                    if !f.people.isEmpty { peopleRow(f.people) }
                    if !f.places.isEmpty { placesRow(f.places) }
                } else if let e = feed.error {
                    ErrorBanner(e) { Task { await load() } }.padding(.horizontal, Metrics.gutter)
                }
            }
            .padding(.bottom, 110)
        }
        .scrollIndicators(.hidden)
        .overlay(alignment: .bottom) { FreeUpButton().padding(.bottom, 10) }
        .photosPage()
        .task(id: model.generation) { await load() }
        .refreshable { await load() }
    }

    func load() async {
        if feed.value == nil { feed.start() }
        do {
            async let h = model.api.home()
            async let fo = model.api.folders("")
            await model.loadMemories()
            feed.finish(try await h)
            folders = try? await fo
        } catch { feed.fail(error) }
    }

    // MARK: sections

    func recently(_ days: [HomeFeed.Day]) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHead(t("ios.photos.recently", "Recently")) { NavigationLink(t("ios.photos.library_link", "Library →")) { LibraryScreen() } }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 12) {
                    ForEach(days.prefix(4), id: \.from) { d in
                        NavigationLink(value: PhotosRoute.memory(dayMemory(d))) {
                            VStack(alignment: .leading, spacing: 8) {
                                CoverMosaic(covers: Array(d.covers.prefix(3)))
                                    .frame(width: 230, height: 170)
                                Text(PhotosFormat.dateline(d.from)).font(.system(size: Metrics.type(15), weight: .semibold)).foregroundStyle(PhotosTokens.ink).lineLimit(1)
                                Text([d.place, PhotosFormat.count(d.count, "photo")].compactMap { $0 }.joined(separator: " · ")).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3).lineLimit(1)
                            }
                            .frame(width: 230, alignment: .leading)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, Metrics.gutter)
            }
        }
    }

    func dayMemory(_ d: HomeFeed.Day) -> Memory {
        Memory(kind: "day", id: "day-\(d.from)", title: PhotosFormat.dateline(d.from), count: d.count, from: d.from, to: d.to, covers: d.covers, place: d.place)
    }

    func forYou(_ m: MemoryFeed) -> some View {
        // three of each: this day in other years, trips, moments
        let all: [Memory] = m.shelves.flatMap(\.memories)
        var picks: [Memory] = []
        for kind in ["on_this_day", "trip", "theme"] {
            picks.append(contentsOf: all.filter { $0.kind == kind }.prefix(3))
        }
        return Group {
            if !picks.isEmpty {
                VStack(alignment: .leading, spacing: 12) {
                    SectionHead(t("ios.photos.for_you", "For you"))
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 12) {
                            ForEach(Array(picks)) { mem in MemoryCard(memory: mem) }
                        }
                        .padding(.horizontal, Metrics.gutter)
                    }
                }
            }
        }
    }

    func browse(_ f: HomeFeed) -> some View {
        var tiles: [BrowseTile] = []
        if let r = f.categories.recent { tiles.append(BrowseTile(title: t("ios.photos.recent", "Recent"), note: t("ios.photos.this_month", "{n} this month", ["n": r.count]), symbol: "clock", covers: r.covers, route: .collection(.favorites), recent: true)) }
        let fav = f.categories.favorites
        tiles.append(BrowseTile(title: t("ios.photos.favorites", "Favorites"), note: (fav?.count ?? 0) == 0 ? t("ios.photos.tap_a_heart", "Tap a heart to start") : PhotosFormat.count(fav!.count, "photo"), symbol: "heart.fill", covers: fav?.covers ?? [], route: .collection(.favorites)))
        if let v = f.categories.videos { tiles.append(BrowseTile(title: t("ios.photos.videos", "Videos"), note: PhotosFormat.count(v.count, "video"), symbol: "film", covers: v.covers, route: .collection(.videos))) }
        if let l = f.categories.live { tiles.append(BrowseTile(title: t("ios.photos.live_photos", "Live Photos"), note: PhotosFormat.count(l.count, "photo"), symbol: "livephoto", covers: l.covers, route: .collection(.live))) }
        let sorted: [(String, String)] = [("Camera", t("ios.photos.cat.camera", "Camera")), ("Screenshots", t("ios.photos.cat.screenshots", "Screenshots")), ("Documents & receipts", t("ios.photos.cat.documents", "Documents & receipts")), ("Memes & graphics", t("ios.photos.cat.memes", "Memes & graphics"))]
        for (name, shown) in sorted {
            if let fo = folders?.folders.first(where: { $0.name == name }) {
                tiles.append(BrowseTile(title: shown, note: PhotosFormat.count(fo.count ?? 0, "item"), symbol: "folder", covers: fo.cover.map { [MemoryCover(key: $0, color: nil, id: nil)] } ?? [], route: .folder(path: fo.path, name: fo.name)))
            }
        }
        tiles.append(BrowseTile(title: t("ios.photos.people", "People"), note: t("ios.photos.n_faces", "{n}+ faces", ["n": f.people.count]), symbol: "person.crop.circle", covers: [], route: .people, faces: f.people.compactMap(\.face)))
        tiles.append(BrowseTile(title: t("ios.photos.places", "Places"), note: t("ios.photos.n_places", "{n}+ places", ["n": f.places.count]), symbol: "map", covers: f.places.first?.covers ?? [], route: .places))
        tiles.append(BrowseTile(title: t("ios.photos.all_folders", "All folders"), note: PhotosFormat.count(folders?.folders.count ?? 0, "folder"), symbol: "folder.fill", covers: [], route: .folder(path: "", name: t("ios.photos.folders", "Folders"))))
        return VStack(alignment: .leading, spacing: 12) {
            SectionHead(t("ios.photos.browse", "Browse"))
            LazyVGrid(columns: AppleDevice.isMac ? [GridItem(.adaptive(minimum: 200), spacing: Metrics.gap)] : [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)], spacing: AppleDevice.isMac ? Metrics.gap : 10) {
                ForEach(tiles) { t in BrowseTileView(tile: t) }
            }
            .padding(.horizontal, Metrics.gutter)
        }
    }

    func peopleRow(_ people: [Memory]) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHead(t("ios.photos.people", "People")) { NavigationLink(t("ios.photos.see_all", "See all")) { PeopleScreen() } }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 14) {
                    ForEach(people) { p in
                        NavigationLink(value: PhotosRoute.person(Person(id: p.person ?? 0, name: p.title == "Add a name" ? nil : p.title, hidden: false, count: p.count, face: p.face))) {
                            VStack(spacing: 6) {
                                FaceCircle(face: p.face, size: 76)
                                Text(p.title == "Add a name" ? t("ios.photos.add_a_name", "Add a name") : p.title).font(.system(size: Metrics.type(13), weight: .medium)).foregroundStyle(PhotosTokens.ink).lineLimit(1).frame(width: 84)
                            }
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, Metrics.gutter)
            }
        }
    }

    func placesRow(_ places: [HomeFeed.PlaceCard]) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHead(t("ios.photos.places_you_have_been", "Places you have been")) { NavigationLink(t("ios.photos.map", "Map")) { PlacesScreen() } }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 12) {
                    ForEach(places, id: \.name) { p in
                        NavigationLink {
                            PhotoListScreen(query: p.timeline, title: p.name) { PageHead(p.name, note: [p.country, PhotosFormat.count(p.count, "photo")].compactMap { $0 }.joined(separator: " · ")) }
                        } label: {
                            VStack(alignment: .leading, spacing: 6) {
                                CoverMosaic(covers: Array(p.covers.prefix(1))).frame(width: 150, height: 150)
                                Text(p.name).font(.system(size: Metrics.type(14), weight: .semibold)).foregroundStyle(PhotosTokens.ink).lineLimit(1)
                                Text(PhotosFormat.count(p.count, "photo")).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
                            }
                            .frame(width: 150, alignment: .leading)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, Metrics.gutter)
            }
        }
    }
}

// MARK: hero

/// Three rows of photos drifting in opposite directions at −6°, veiled, with the greeting and the
/// search field on top (90 / 108 / 126 s loops; still under Reduce Motion).
struct HomeHero: View {
    let marquee: [MemoryCover]
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @State private var idea = 0
    @State private var query = ""
    @State private var searching: String?
    static let ideas = ["sunset at the beach", "neige à Montréal", "un gâteau d'anniversaire", "مسجد", "my cat", "receipts", "couscous", "friends at night", "mountains"]
    static let quick = [t("ios.photos.chip.sunsets", "Sunsets"), t("ios.photos.chip.snow", "Snow"), t("ios.photos.chip.food", "Food"), t("ios.photos.chip.night", "Night"), t("ios.photos.chip.selfies", "Selfies"), t("ios.photos.chip.documents", "Documents")]

    var body: some View {
        // the words set the size; the drifting photos sit behind and never widen the hero
        VStack(spacing: 14) {
            Text(PhotosFormat.greeting())
                .font(PhotosType.greeting).tracking(-1.6)
                .foregroundStyle(PhotosTokens.ink)
                // a greeting that wraps ("Good / afternoon") centres each line, as the web's does
                .multilineTextAlignment(.center)
            Text(t("ios.photos.today_line", "{date} · {photos} and videos", ["date": Date().formatted(.dateTime.weekday(.wide).month(.wide).day().locale(I18n.locale)), "photos": PhotosFormat.count((model.status?.photos ?? 0) + (model.status?.videos ?? 0), "photo")]))
                .font(.system(size: Metrics.type(14), weight: .medium)).foregroundStyle(PhotosTokens.ink2)
                .multilineTextAlignment(.center)
            searchField
            FlowChips(chips: Self.quick) { q in searching = q }
        }
        .padding(.horizontal, 18)
        .padding(.vertical, AppleDevice.isMac ? 32 : 40)
        .frame(maxWidth: .infinity, minHeight: AppleDevice.isMac ? 300 : 440)
        .background {
            ZStack {
                if marquee.count >= 6 {
                    TimelineView(.animation(minimumInterval: 1 / 30, paused: style.reducedMotion)) { ctx in
                        let t = ctx.date.timeIntervalSinceReferenceDate
                        VStack(spacing: 10) {
                            ForEach(0..<3, id: \.self) { row in
                                DriftRow(covers: rowCovers(row), period: [90, 108, 126][row], reverse: row == 1, time: style.reducedMotion ? 0 : t)
                            }
                        }
                        .rotationEffect(.degrees(-6))
                        .scaleEffect(1.25)
                    }
                    .allowsHitTesting(false)
                }
                // the veil keeps the words readable over any photo
                RadialGradient(colors: [PhotosTokens.shell.opacity(0.92), PhotosTokens.shell.opacity(0.55)], center: .center, startRadius: 40, endRadius: 360)
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: AppleDevice.isMac ? 16 : 30, style: .continuous))
        .padding(.horizontal, AppleDevice.isMac ? Metrics.gutter : 10)
        .padding(.top, AppleDevice.isMac ? 12 : 0)
        .task(id: style.reducedMotion) {
            guard !style.reducedMotion else { return }
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(3.2))
                withAnimation(.easeOut(duration: 0.5)) { idea = (idea + 1) % Self.ideas.count }
            }
        }
        .navigationDestination(item: $searching) { q in SearchScreen(initial: q) }
    }

    var searchField: some View {
        HStack(spacing: 10) {
            Image(systemName: "magnifyingglass").foregroundStyle(PhotosTokens.ink3)
            ZStack(alignment: .leading) {
                if query.isEmpty {
                    Text(t("ios.photos.search_for", "Search for “{idea}”", ["idea": Self.ideas[idea]]))
                        .foregroundStyle(PhotosTokens.ink3)
                        .lineLimit(1)
                        .id(idea)
                        .transition(.asymmetric(insertion: .opacity.combined(with: .offset(y: 8)), removal: .opacity))
                        .allowsHitTesting(false)
                }
                TextField("", text: $query).submitLabel(.search).onSubmit { if !query.isEmpty { searching = query } }
            }
            Button {
                if !query.isEmpty { searching = query }
            } label: {
                Image(systemName: "arrow.forward").font(.system(size: Metrics.type(14), weight: .bold))
                    .frame(width: AppleDevice.isMac ? 24 : 36, height: AppleDevice.isMac ? 24 : 36)
                    .foregroundStyle(PhotosTokens.primaryInk)
                    .background(PhotosTokens.primary, in: Circle())
            }
            .opacity(query.isEmpty ? 0.35 : 1)
        }
        .font(AppleDevice.isMac ? .body : .system(size: 16))
        .textFieldStyle(.plain)
        .padding(.leading, AppleDevice.isMac ? 12 : 16).padding(.trailing, AppleDevice.isMac ? 5 : 6)
        .frame(height: AppleDevice.isMac ? 34 : 52)
        .glassEffect(.regular.interactive(), in: Capsule())
        .frame(maxWidth: AppleDevice.isMac ? 560 : .infinity)
    }

    func rowCovers(_ row: Int) -> [MemoryCover] {
        let per = max(1, marquee.count / 3)
        let slice = Array(marquee.dropFirst(row * per).prefix(per))
        return slice + slice // seamless loop
    }
}

struct DriftRow: View {
    let covers: [MemoryCover]
    let period: Double
    let reverse: Bool
    let time: TimeInterval
    @Environment(PhotosModel.self) private var model

    var body: some View {
        let tileW: CGFloat = 132, gap: CGFloat = 10
        let total = CGFloat(covers.count / 2) * (tileW + gap)
        let phase = CGFloat((time.truncatingRemainder(dividingBy: period)) / period) * total
        HStack(spacing: gap) {
            ForEach(Array(covers.enumerated()), id: \.offset) { _, c in
                RemoteImage(model.thumb(c.key, .medium), headers: model.headers, maxPixel: 400, placeholder: Color(hex: c.color ?? 0x888888))
                    .frame(width: tileW, height: 98)
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            }
        }
        .offset(x: reverse ? phase - total : -phase)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Chips that wrap onto as many lines as they need.
struct FlowChips: View {
    let chips: [String]
    let tap: (String) -> Void
    var body: some View {
        FlowLayout(spacing: 8) {
            ForEach(chips, id: \.self) { c in PhotosChip(text: c) { tap(c) } }
        }
    }
}

struct FlowLayout: Layout {
    var spacing: CGFloat = 8
    /// centre each row (Home's chips) or start it at the left (Search)
    var center = true
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(proposal.width ?? 320, subviews)
        return CGSize(width: proposal.width ?? 320, height: rows.last.map { $0.y + $0.h } ?? 0)
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let rows = arrange(bounds.width, subviews)
        for row in rows {
            let used = row.items.reduce(0) { $0 + $1.1.width } + spacing * CGFloat(row.items.count - 1)
            var x = bounds.minX + (center ? (bounds.width - used) / 2 : 0)
            for (i, s) in row.items {
                subviews[i].place(at: CGPoint(x: x, y: bounds.minY + row.y), proposal: ProposedViewSize(s))
                x += s.width + spacing
            }
        }
    }
    private func arrange(_ width: CGFloat, _ subviews: Subviews) -> [(items: [(Int, CGSize)], y: CGFloat, h: CGFloat)] {
        var rows: [(items: [(Int, CGSize)], y: CGFloat, h: CGFloat)] = []
        var cur: [(Int, CGSize)] = [], x: CGFloat = 0, y: CGFloat = 0, h: CGFloat = 0
        for (i, sv) in subviews.enumerated() {
            let s = sv.sizeThatFits(.unspecified)
            if x + s.width > width, !cur.isEmpty {
                rows.append((cur, y, h)); y += h + spacing; cur = []; x = 0; h = 0
            }
            cur.append((i, s)); x += s.width + spacing; h = max(h, s.height)
        }
        if !cur.isEmpty { rows.append((cur, y, h)) }
        return rows
    }
}

// MARK: shared bits

/// One to three covers as a mosaic (memory and day cards).
struct CoverMosaic: View {
    let covers: [MemoryCover]
    @Environment(PhotosModel.self) private var model
    var body: some View {
        GeometryReader { g in
            let c = covers
            HStack(spacing: 3) {
                if let first = c.first { cell(first) }
                if c.count > 1 {
                    VStack(spacing: 3) { ForEach(c.dropFirst().prefix(2), id: \.key) { cell($0) } }
                        .frame(width: g.size.width * 0.38)
                }
            }
        }
        .background(PhotosTokens.tileEmpty)
        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
    }
    func cell(_ c: MemoryCover) -> some View {
        RemoteImage(model.thumb(c.key, .large), headers: model.headers, maxPixel: 720, placeholder: Color(hex: c.color ?? 0x999999))
    }
}

struct FaceCircle: View {
    let face: Int64?
    var size: CGFloat = 64
    @Environment(PhotosModel.self) private var model
    var body: some View {
        RemoteImage(face.flatMap { model.face($0) }, headers: model.headers, maxPixel: 256, placeholder: PhotosTokens.tileEmpty)
            .frame(width: size, height: size)
            .clipShape(Circle())
    }
}

struct BrowseTile: Identifiable {
    let title: String
    let note: String
    let symbol: String
    let covers: [MemoryCover]
    let route: PhotosRoute
    var recent = false
    var faces: [Int64] = []
    var id: String { title }
}

struct BrowseTileView: View {
    let tile: BrowseTile
    @Environment(PhotosModel.self) private var model
    var body: some View {
        NavigationLink {
            switch (tile.recent, tile.route) {
            case (true, _): PhotoListScreen(query: .library, title: t("ios.photos.recent", "Recent")) { PageHead(t("ios.photos.recent", "Recent"), note: tile.note) }
            case (_, .people): PeopleScreen()
            default: RouteView(route: tile.route)
            }
        } label: {
            ZStack(alignment: .bottomLeading) {
                Group {
                    if let face = tile.faces.first { RemoteImage(model.face(face), headers: model.headers, maxPixel: 400, placeholder: PhotosTokens.tileEmpty) }
                    else if let c = tile.covers.first { RemoteImage(model.thumb(c.key, .large), headers: model.headers, maxPixel: 600, placeholder: Color(hex: c.color ?? 0x999999)) }
                    else { PhotosTokens.surface2 }
                }
                .frame(height: 132)
                LinearGradient(colors: [.clear, .black.opacity(0.55)], startPoint: .center, endPoint: .bottom)
                VStack(alignment: .leading, spacing: 2) {
                    Image(systemName: tile.symbol).font(.system(size: Metrics.type(13), weight: .semibold))
                        .frame(width: 28, height: 28).foregroundStyle(PhotosTokens.Dark.bg)  // dark on the white disc in both appearances
                        .background(.white, in: Circle())
                        .padding(.bottom, 6)
                    Text(tile.title).font(.system(size: Metrics.type(15), weight: .semibold)).lineLimit(1)
                    Text(tile.note).font(.system(size: Metrics.type(12))).opacity(0.85).lineLimit(1)
                }
                .foregroundStyle(.white)
                .padding(12)
            }
            .frame(height: 132)
            .clipShape(RoundedRectangle(cornerRadius: AppleDevice.isMac ? Metrics.cardRadius : 20, style: .continuous))
        }
        .buttonStyle(.plain)
    }
}

/// A route rendered outside a NavigationLink(value:) (used where a closure destination is easier).
struct RouteView: View {
    let route: PhotosRoute
    var body: some View {
        switch route {
        case .collection(let c): CollectionScreen(collection: c)
        case .folder(let p, let n): FoldersScreen(path: p, name: n)
        case .places: PlacesScreen()
        case .albums: AlbumsScreen()
        default: EmptyView()
        }
    }
}

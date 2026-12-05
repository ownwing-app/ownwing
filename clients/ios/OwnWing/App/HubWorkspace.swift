import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore
import PhotosFeature
import FilesCore
import FilesFeature

// The hub across the apps (packages/contracts/workspace/README.md): one search field that asks every
// signed-in module with its own session, and the cards above the apps (Today, Quick note, Recent
// files, a Photos memory). Apps are found by their id in this person's list at run time (Calendar,
// Reminders and Notes are whatever module this build holds for "calendar", "reminders", "notes"),
// so an app that isn't there simply has no card and no results.

// MARK: - Search

/// What the hub's search field found: each signed-in module's `/api/search`, asked in parallel a
/// moment after the typing stops, shown as each answers. A module answering 404 has no search and
/// is left out; one that fails is named under the results.
@MainActor @Observable
final class HubSearch {
    var text = ""
    private(set) var groups: [SearchGroup] = []
    /// Each app's request headers, for its thumbnails (its own session).
    private(set) var headers: [String: [String: String]] = [:]
    /// The apps that couldn't search just now (their names).
    private(set) var failed: [String] = []
    private(set) var searching = false
    private var task: Task<Void, Never>?

    /// Something typed: the results replace the hub's cards.
    var active: Bool { WorkspaceSearch.query(text) != nil }

    func changed(_ app: AppModel) {
        task?.cancel()
        guard let q = WorkspaceSearch.query(text) else {
            groups = []; failed = []; searching = false
            return
        }
        searching = true
        task = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(280))
            guard !Task.isCancelled else { return }
            await self?.run(q, app)
        }
    }

    func clear() {
        task?.cancel()
        text = ""
        groups = []; failed = []; searching = false
    }

    private struct Answer: Sendable {
        let module: ModuleID
        let base: URL
        let hits: SearchHits
        let headers: [String: String]
    }

    private func run(_ q: String, _ app: AppModel) async {
        let modules = app.modules.filter { app.connected.contains($0) }
        let order = modules.map(\.rawValue)
        var answers: [(app: String, base: URL, hits: SearchHits)] = []
        var failed: [String] = []
        #if DEBUG
        // dev-sim.sh passes the contract's samples: the results without any server
        if app.devMode, let samples = DevFixture.decode("OWNWING_DEV_SEARCH", [SearchHits].self) {
            answers = samples.map { (app: $0.app, base: URL(string: "https://\($0.app).example.com")!, hits: $0) }
            groups = WorkspaceSearch.groups(answers, order: order)
            searching = false
            return
        }
        #endif
        await withTaskGroup(of: (ModuleID, Answer?, Bool).self) { g in
            for m in modules {
                let client = app.client(m)
                g.addTask {
                    do {
                        let hits = try await client.get("/api/search", query: [URLQueryItem(name: "q", value: q), URLQueryItem(name: "limit", value: String(WorkspaceSearch.limit))], as: SearchHits.self)
                        return (m, Answer(module: m, base: await client.baseURL, hits: hits, headers: await client.authHeaders()), false)
                    } catch let e as APIError {
                        // no search in this app: nothing to say
                        if case .server(let status, _) = e, [404, 405].contains(status) { return (m, nil, false) }
                        return (m, nil, true)
                    } catch {
                        return (m, nil, true)
                    }
                }
            }
            for await (m, answer, failure) in g {
                guard !Task.isCancelled else { return }
                if let a = answer {
                    answers.append((app: m.rawValue, base: a.base, hits: a.hits))
                    headers[m.rawValue] = a.headers
                    groups = WorkspaceSearch.groups(answers, order: order)
                }
                if failure { failed.append(m.title) }
            }
        }
        guard !Task.isCancelled else { return }
        groups = WorkspaceSearch.groups(answers, order: order)
        self.failed = failed.sorted()
        searching = false
    }
}

/// The hub's search field, in the shell's shape (a rounded field on the grouped background).
struct HubSearchField: View {
    @Bindable var search: HubSearch
    @Environment(AppModel.self) private var app
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").font(.system(size: 16, weight: .medium)).foregroundStyle(Palette.label2)
            TextField(t("ios.app.hub.search.prompt", "Search your apps"), text: $search.text)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.search)
                .focused($focused)
                .accessibilityIdentifier("hub.search")
            if !search.text.isEmpty {
                Button { search.clear(); focused = false } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(Palette.label3)
                }
                .accessibilityLabel(t("ios.app.hub.search.clear", "Clear search"))
            }
        }
        .font(.system(size: 17))
        .padding(.horizontal, 12)
        .frame(height: 40)
        .background(Palette.card, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .onChange(of: search.text) { _, _ in search.changed(app) }
    }
}

/// The results, one group per app with its mark; a tap opens the app (at the item, where it can).
struct HubSearchResults: View {
    let search: HubSearch
    let open: (ModuleID, SearchGroup.Hit) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            if search.groups.isEmpty {
                HStack(spacing: 8) {
                    if search.searching { ProgressView() }
                    Text(search.searching ? t("ios.app.hub.search.searching", "Searching your apps…") : t("ios.app.hub.search.none", "No results for “{query}”", ["query": search.text.trimmingCharacters(in: .whitespaces)]))
                        .foregroundStyle(Palette.label2)
                }
                .font(.system(size: 15, weight: .medium))
                .frame(maxWidth: .infinity)
                .padding(.vertical, 24)
            }
            ForEach(search.groups) { g in
                let m = ModuleID(appID: g.app)
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        if let m { AppMark(m.mark, size: 22) }
                        Text(m?.title ?? g.app).font(.system(size: 13, weight: .semibold)).foregroundStyle(Palette.label2)
                    }
                    .padding(.leading, 4)
                    VStack(spacing: 0) {
                        ForEach(Array(g.items.enumerated()), id: \.element.id) { i, hit in
                            if i > 0 { Divider().padding(.leading, 64) }
                            Button { if let m { open(m, hit) } } label: { SearchHitRow(hit: hit, headers: search.headers[g.app] ?? [:]) }
                                .buttonStyle(.plain)
                                .accessibilityIdentifier("hub.search.\(g.app).\(hit.id)")
                        }
                    }
                    .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
                }
            }
            if !search.failed.isEmpty {
                Label(t("ios.app.hub.search.failed", "Couldn''t search {apps}", ["apps": search.failed.formatted(.list(type: .and).locale(I18n.locale))]), systemImage: "exclamationmark.triangle")
                    .font(.footnote).foregroundStyle(Palette.label2)
                    .padding(.leading, 4)
            }
        }
    }
}

struct SearchHitRow: View {
    let hit: SearchGroup.Hit
    let headers: [String: String]

    var body: some View {
        HStack(spacing: 12) {
            Group {
                if let thumb = hit.thumb {
                    RemoteImage(thumb, headers: headers, maxPixel: 120, placeholder: Palette.card2)
                } else {
                    Image(systemName: WorkspaceGlyph.symbol(hit.hit.kind)).font(.system(size: 18, weight: .medium))
                        .foregroundStyle(Palette.accentText)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .background(Palette.accentSoft)
                }
            }
            .frame(width: 40, height: 40)
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                Text(hit.hit.title).font(.body.weight(.medium)).foregroundStyle(Palette.label).lineLimit(1)
                if let s = hit.hit.subtitle, !s.isEmpty {
                    Text(s).font(.footnote).foregroundStyle(Palette.label2).lineLimit(1)
                }
            }
            Spacer(minLength: 8)
            if let d = hit.hit.when {
                Text(Format.shortDay(d)).font(.caption).foregroundStyle(Palette.label2)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

/// An SF Symbol for a hit's or a line's kind (the word each app chooses).
enum WorkspaceGlyph {
    static func symbol(_ kind: String) -> String {
        switch kind {
        case "folder": "folder.fill"
        case "pdf": "doc.richtext"
        case "image", "photo": "photo"
        case "video": "film"
        case "audio": "waveform"
        case "event": "calendar"
        case "reminder": "checklist"
        case "note": "note.text"
        case "contact": "person.crop.circle"
        case "archive": "doc.zipper"
        default: "doc"
        }
    }

    static func symbol(_ kind: FilesKind) -> String {
        switch kind {
        case .folder: "folder.fill"
        case .image: "photo"
        case .video: "film"
        case .audio: "waveform"
        case .pdf: "doc.richtext"
        case .sheet: "tablecells"
        case .slides: "rectangle.on.rectangle"
        case .text, .doc: "doc.text"
        case .code: "chevron.left.forwardslash.chevron.right"
        case .archive: "doc.zipper"
        case .other: "doc"
        }
    }
}

extension AppModel {
    /// The module for an app id when this person has it (nil: not here, or not theirs).
    func module(appID: String) -> ModuleID? {
        ModuleID(appID: appID).flatMap { modules.contains($0) ? $0 : nil }
    }

    /// Opens a search hit's module, at the item where the module can be told where to go
    /// (Files: a folder, or a file over its folder; Photos: the search that found it).
    func open(_ m: ModuleID, hit: SearchGroup.Hit) {
        let h = hit.hit
        if m == .files {
            files.openLink(h.url, folderName: h.kind == "folder" ? h.title : (h.subtitle ?? ""))
        } else if m == .photos, let q = WorkspaceSearch.route(h.url).query["q"], !q.isEmpty {
            photos.link = .search(q)
        }
        open(m)
    }
}

// MARK: - Cards above the apps

/// Today, Quick note, Recent files and a Photos memory. Each loads and fails on its own, and hides
/// itself when its app isn't there or has nothing to show.
struct HubCards: View {
    /// Bumped by the hub's pull to refresh.
    let reload: Int
    @Environment(AppModel.self) private var app
    @State private var today: [TodayLine] = []
    @State private var recent: [FilesNode] = []

    var body: some View {
        VStack(spacing: 12) {
            if !today.isEmpty {
                TodayCard(lines: today) { line in if let m = ModuleID(appID: line.app) { app.open(m) } }
            }
            if let notes = app.module(appID: "notes") {
                QuickNoteCard(module: notes)
            }
            if !recent.isEmpty, app.connected.contains(.files) {
                RecentFilesCard(nodes: recent)
            }
            if app.connected.contains(.photos), let m = memory {
                MemoryCard(memory: m.memory, cover: m.cover)
            }
        }
        .task(id: Key(connected: app.connected, reload: reload)) { await load() }
    }

    struct Key: Equatable { let connected: Set<ModuleID>; let reload: Int }

    /// The first memory with a cover (Photos' feed, already loaded for its own hub card).
    var memory: (memory: Memory, cover: URL?)? {
        guard let feed = app.photos.memories.value else { return nil }
        let all = (feed.featured ?? []) + feed.shelves.flatMap(\.memories)
        guard let m = all.first(where: { $0.covers?.isEmpty == false }), let key = m.covers?.first?.key else { return nil }
        return (m, app.photos.baseURL.flatMap { WorkspaceSearch.resolve(PhotosAPI.Paths.thumb(key, .large), against: $0) })
    }

    func load() async {
        async let t: [TodayLine] = loadToday()
        async let r: [FilesNode] = loadRecent()
        (today, recent) = await (t, r)
    }

    func loadToday() async -> [TodayLine] {
        #if DEBUG
        if app.devMode, let feed = DevFixture.decode("OWNWING_DEV_TODAY", TodayFeed.self) {
            // the sample's day, an hour before its first line
            let first = feed.items.compactMap(\.time).min() ?? 0
            return HubToday.lines([feed], now: Date(timeIntervalSince1970: first / 1000))
        }
        #endif
        let modules = HubToday.apps.compactMap { app.module(appID: $0) }.filter { app.connected.contains($0) }
        guard !modules.isEmpty else { return [] }
        let clients = modules.map { ($0, app.client($0)) }
        let feeds = await withTaskGroup(of: TodayFeed?.self) { g in
            for (m, c) in clients {
                g.addTask {
                    guard let f = try? await c.get("/api/today", query: [URLQueryItem(name: "days", value: "1")], as: TodayFeed.self) else { return nil }
                    return TodayFeed(app: m.rawValue, items: f.items)
                }
            }
            var out: [TodayFeed] = []
            for await f in g { if let f { out.append(f) } }
            return out
        }
        return HubToday.lines(feeds.sorted { $0.app < $1.app })
    }

    func loadRecent() async -> [FilesNode] {
        guard app.connected.contains(.files) else { return [] }
        return Array(((try? await app.files.api.recent()) ?? []).prefix(4))
    }
}

/// The frame every hub card above the apps shares: a small header (the app's mark, a title), then
/// the card's own rows, on the grouped card colour.
struct HubCardFrame<Content: View>: View {
    let title: String
    let mark: AppMark.Kind?
    var symbol: String? = nil
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                if let mark { AppMark(mark, size: 22) } else if let symbol {
                    Image(systemName: symbol).font(.system(size: 13, weight: .semibold)).foregroundStyle(.white)
                        .frame(width: 22, height: 22).background(Palette.accent, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                }
                Text(title).font(.system(size: 13, weight: .semibold)).foregroundStyle(Palette.label2)
                Spacer()
            }
            content
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
    }
}

/// The next events and the reminders due, from Calendar and Reminders.
struct TodayCard: View {
    let lines: [TodayLine]
    let open: (TodayLine) -> Void

    var body: some View {
        HubCardFrame(title: t("ios.app.hub.today", "Today"), mark: nil, symbol: "calendar") {
            VStack(spacing: 10) {
                ForEach(lines) { line in
                    Button { open(line) } label: { row(line) }.buttonStyle(.plain)
                }
            }
        }
        .accessibilityIdentifier("hub.today")
    }

    func row(_ line: TodayLine) -> some View {
        let i = line.item
        return HStack(spacing: 10) {
            if i.isReminder {
                Image(systemName: "circle").font(.system(size: 15, weight: .medium))
                    .foregroundStyle(i.color.flatMap(Color.init(css:))?.accentText ?? Palette.accentText)
            } else {
                Capsule().fill(i.color.flatMap(Color.init(css:)) ?? Palette.accent).frame(width: 4, height: 30)
            }
            VStack(alignment: .leading, spacing: 1) {
                Text(i.title).font(.subheadline.weight(.medium)).foregroundStyle(Palette.label).lineLimit(1)
                if let s = i.subtitle, !s.isEmpty { Text(s).font(.caption).foregroundStyle(Palette.label2).lineLimit(1) }
            }
            Spacer(minLength: 8)
            Text(when(line)).font(.caption.weight(line.overdue ? .semibold : .regular)).monospacedDigit()
                .foregroundStyle(line.overdue ? Palette.danger : Palette.label2)
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    func when(_ line: TodayLine) -> String {
        let i = line.item
        if line.overdue { return t("ios.app.hub.today.overdue", "Overdue") }
        if i.isAllDay { return t("ios.app.hub.today.all_day", "All day") }
        guard let ms = i.time else { return t("ios.app.hub.today.today", "Today") }
        return Date(timeIntervalSince1970: ms / 1000).formatted(Date.FormatStyle(date: .omitted, time: .shortened).locale(I18n.locale))
    }
}

/// A note in a few taps: opens Notes. `OwnWingModule` has no "new note" entry (a module opens at
/// its main screen or its own settings, `ModuleEntry`), so the button hands over to Notes' own main
/// screen, where its New button is; when the module protocol gains such an entry, this is the
/// place to pass it.
struct QuickNoteCard: View {
    let module: ModuleID
    @Environment(AppModel.self) private var app

    var body: some View {
        Button { Haptics.tap(); app.open(module) } label: {
            Label(t("ios.app.hub.quick_note", "Quick note"), systemImage: "plus")
                .font(.system(size: 15, weight: .semibold))
        }
        .buttonStyle(.borderedProminent)
        .buttonBorderShape(.capsule)
        .controlSize(.regular)
        .tint(Color(red: 0xBF / 255, green: 0x4E / 255, blue: 0x0A / 255))
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityIdentifier("hub.quicknote")
    }
}

/// The last four files touched in Files; a tap opens the file over its folder.
struct RecentFilesCard: View {
    let nodes: [FilesNode]
    @Environment(AppModel.self) private var app

    var body: some View {
        HubCardFrame(title: t("ios.app.hub.recent_files", "Recent files"), mark: ModuleID.files.mark) {
            VStack(spacing: 10) {
                ForEach(nodes) { n in
                    Button { open(n) } label: {
                        HStack(spacing: 10) {
                            Image(systemName: WorkspaceGlyph.symbol(n.kind)).font(.system(size: 15, weight: .medium))
                                .foregroundStyle(Palette.accentText)
                                .frame(width: 30, height: 30)
                                .background(Palette.accentSoft, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                            Text(n.name).font(.subheadline.weight(.medium)).foregroundStyle(Palette.label).lineLimit(1)
                            Spacer(minLength: 8)
                            Text(Format.relative(Date(timeIntervalSince1970: Double(n.openedAt ?? n.mtime) / 1000))).font(.caption).foregroundStyle(Palette.label2)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .accessibilityIdentifier("hub.recent")
    }

    func open(_ n: FilesNode) {
        if n.folder {
            app.files.openLink("/drive/\(n.id)", folderName: n.name)
        } else {
            app.files.openLink("/drive/\(n.parent ?? 1)?open=\(n.id)", folderName: "")
        }
        app.open(.files)
    }
}

/// A memory from Photos with its cover; a tap opens it in Photos.
struct MemoryCard: View {
    let memory: Memory
    let cover: URL?
    @Environment(AppModel.self) private var app

    var body: some View {
        Button { app.photos.link = .memory(memory); app.open(.photos) } label: {
            HStack(spacing: 14) {
                RemoteImage(cover, headers: app.photos.headers, maxPixel: 300, placeholder: memory.covers?.first?.color.map { Color(hex: $0) } ?? Palette.card2)
                    .frame(width: 76, height: 76)
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        AppMark(ModuleID.photos.mark, size: 18)
                        Text(t("ios.app.hub.memory", "A memory")).font(.system(size: 13, weight: .semibold)).foregroundStyle(Palette.label2)
                    }
                    Text(memory.title.isEmpty ? t("ios.app.hub.memory.untitled", "Your photos") : memory.title)
                        .font(.headline).foregroundStyle(Palette.label).lineLimit(2)
                    if let line = detail { Text(line).font(.footnote).foregroundStyle(Palette.label2).lineLimit(1) }
                }
                Spacer(minLength: 0)
            }
            .padding(12)
            .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
        }
        .buttonStyle(CardPress())
        .accessibilityIdentifier("hub.memory")
    }

    var detail: String? {
        let parts = [memory.place, memory.count.map { t("ios.app.hub.memory.count", "{n, plural, one {# photo} other {# photos}}", ["n": $0]) }].compactMap { $0 }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }
}

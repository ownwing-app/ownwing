import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesFeature
import PhotosFeature
import NotesFeature
import CalendarFeature
import RemindersFeature
import ContactsFeature

// Home's search and Today: both asked of OwnWing
// ID with this phone's access token (`GET /api/search`, `GET /api/hub`), which asks each of the
// person's apps. What they find opens in the app's module when this person has it, else in Safari.

// MARK: - Search

/// What Home's search field found: OwnWing's `/api/search`, a moment after the typing stops.
@MainActor @Observable
final class HubSearch {
    var text = ""
    private(set) var answer: OwnWingID.SearchAnswer?
    /// The query `answer` is for, and when it came (its rows arrive from then).
    private(set) var answered = ""
    private(set) var answeredAt = Date.distantPast
    private(set) var searching = false
    /// Where the thumbnails are (OwnWing), and the headers that read them.
    private(set) var base: URL?
    private(set) var headers: [String: String] = [:]
    /// The names of the apps that couldn't be searched just now.
    private(set) var unavailable: [String] = []
    private var task: Task<Void, Never>?

    /// At least 2 characters typed: the results take the sheet.
    var active: Bool { WorkspaceSearch.query(text) != nil }

    func changed(_ app: AppModel) {
        task?.cancel()
        guard let q = WorkspaceSearch.query(text) else {
            answer = nil; answered = ""; unavailable = []; searching = false
            return
        }
        searching = true
        task = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(WorkspaceSearch.debounceMilliseconds))
            guard !Task.isCancelled else { return }
            await self?.run(q, app)
        }
    }

    func clear() {
        task?.cancel()
        text = ""
        answer = nil; answered = ""; unavailable = []; searching = false
    }

    private func run(_ q: String, _ app: AppModel) async {
        let id = app.ownwingID
        if base == nil { base = await id.baseURL }
        var result: OwnWingID.SearchAnswer?
        #if DEBUG
        // dev-sim.sh passes the contract's sample: the results without any server
        if app.devMode { result = DevFixture.data("OWNWING_DEV_SEARCH", OwnWingID.SearchAnswer.self) }
        #endif
        var failed = false
        if result == nil {
            do { result = try await id.search(q) } catch { failed = true }
            headers = await id.authHeaders()
        }
        guard !Task.isCancelled else { return }
        answer = result
        answered = q
        answeredAt = Date()
        // OwnWing didn't answer: none of the apps were searched
        let ids = failed ? app.modules.map(\.rawValue) : result?.unavailable ?? []
        unavailable = ids.map(app.appName)
        searching = false
    }
}

/// Home's search on the paint: a magnifier, a clear button once something is typed.
struct HubSearchField: View {
    @Bindable var search: HubSearch
    @Environment(AppModel.self) private var app
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: "magnifyingglass").font(.system(size: 18, weight: .medium)).foregroundStyle(Palette.label2)
            TextField(text: $search.text, prompt: Text(t("ios.app.hub.search.prompt", "Search your apps")).foregroundStyle(Brand.ink3)) { Text(t("ios.app.hub.search.prompt", "Search your apps")) }
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.search)
                .focused($focused)
                .accessibilityIdentifier("hub.search")
            if !search.text.isEmpty {
                Button { search.clear(); focused = false } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(Palette.label3).frame(minWidth: 44, minHeight: 44)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t("ios.app.hub.search.clear", "Clear search"))
            }
        }
        .font(.body).foregroundStyle(Brand.ink).tint(Brand.blueText)
        .padding(.leading, 18).padding(.trailing, search.text.isEmpty ? 18 : 6)
        .frame(minHeight: 50)
        .background(Brand.surface, in: Capsule())
        .onChange(of: search.text) { _, _ in search.changed(app) }
    }
}

/// The results: one group per app, headed by its mark and name; a tap opens the hit. The callback
/// gets the app's id, the hit's address, the app's address, its title, subtitle and kind.
struct HubSearchResults: View {
    let search: HubSearch
    let open: (String, String, String?, String, String?, String) -> Void
    @Environment(AppModel.self) private var app
    /// The rows of the latest answer have all arrived: the timeline stops.
    @State private var settled = true

    var body: some View {
        // each answer's rows arrive 30 ms apart
        TimelineView(.animation(paused: settled)) { clock in
            list.environment(\.hubArrivalMs, settled ? .infinity : clock.date.timeIntervalSince(search.answeredAt) * 1000)
        }
        .task(id: search.answeredAt) {
            guard search.answeredAt != .distantPast else { return }
            settled = false
            try? await Task.sleep(for: .milliseconds(300 + 30 * rowCount + 100))
            settled = true
        }
    }

    var rowCount: Int { (search.answer?.groups ?? []).reduce(0) { $0 + $1.items.count } }

    var list: some View {
        let groups = search.answer?.groups ?? []
        // where each group's rows start in the whole list
        let starts = groups.indices.map { i in groups[..<i].reduce(0) { $0 + $1.items.count } }
        return VStack(alignment: .leading, spacing: HubLayout.groupGap) {
            if groups.isEmpty {
                if search.searching || search.answered.isEmpty {
                    HStack(spacing: 10) {
                        ProgressView()
                        Text(t("ios.app.hub.search.busy", "Searching…"))
                    }
                    .foregroundStyle(Brand.ink2).frame(minHeight: 44)
                } else {
                    Text(t("ios.app.hub.search.none", "No results for “{query}”", ["query": search.answered]))
                        .foregroundStyle(Brand.ink2).frame(minHeight: 44)
                }
            }
            ForEach(Array(groups.enumerated()), id: \.element.id) { gi, g in
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        AppMark(app.homeMark(g.app, name: g.name), size: 22)
                        Text(verbatim: g.name).typeface(.label).foregroundStyle(Brand.ink2)
                    }
                    .accessibilityElement(children: .combine).accessibilityAddTraits(.isHeader)
                    .arrive(30 * Double(starts[gi]), 300, rise: 10)
                    HubRows(g.items, inset: HubHitRow.textInset) { hit in
                        Button { open(g.app, hit.url, g.url, hit.title, hit.subtitle, hit.kind) } label: {
                            HubHitRow(hit: hit, mark: app.homeMark(g.app, name: g.name), thumb: search.base.flatMap { WorkspaceSearch.resolve(hit.thumb, against: $0) }, headers: search.headers)
                        }
                        .buttonStyle(.plain)
                        .arrive(30 * Double(starts[gi] + (g.items.firstIndex(of: hit) ?? 0)), 300, rise: 10)
                        .accessibilityIdentifier("hub.search.\(g.app).\(hit.id)")
                    }
                }
            }
            if !search.unavailable.isEmpty {
                Text(t("ios.app.hub.search.unavailable", "Not searched: {apps}", ["apps": search.unavailable.formatted(.list(type: .and).locale(I18n.locale))]))
                    .font(.footnote).foregroundStyle(Palette.label2)
            }
        }
    }
}

/// A group's rows on the sheet, hairlines between (inset to the text).
struct HubRows<Item: Identifiable, Row: View>: View {
    let items: [Item]
    let inset: CGFloat
    let row: (Item) -> Row

    init(_ items: [Item], inset: CGFloat = 48, @ViewBuilder row: @escaping (Item) -> Row) {
        self.items = items; self.inset = inset; self.row = row
    }

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.element.id) { i, item in
                if i > 0 { Rectangle().fill(Palette.separator).frame(height: 1).padding(.leading, inset) }
                row(item)
            }
        }
    }
}

/// A hit: its thumbnail (36, radius 8) or its app's mark, the title, the subtitle.
struct HubHitRow: View {
    let hit: SearchHit
    let mark: AppMark.Kind
    let thumb: URL?
    let headers: [String: String]

    static let thumbSize: CGFloat = 36
    static let gap: CGFloat = 12
    /// where the hairlines between rows start: at the text
    static let textInset: CGFloat = 48

    var body: some View {
        HStack(spacing: Self.gap) {
            // the mark until the thumbnail has come (and when it doesn't)
            AppMark(mark, size: Self.thumbSize)
                .overlay {
                    if let thumb {
                        RemoteImage(thumb, headers: headers, maxPixel: 108, placeholder: .clear)
                            .clipShape(RoundedRectangle(cornerRadius: Metrics.photoRadius))
                    }
                }
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: hit.title).font(.body).foregroundStyle(Palette.label).lineLimit(1)
                if let s = hit.subtitle, !s.isEmpty {
                    Text(verbatim: s).font(.footnote).foregroundStyle(Palette.label2).lineLimit(1)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 8)
        .frame(minHeight: 52)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Today

/// Today on Home: OwnWing's `/api/hub`, already in time order.
@MainActor @Observable
final class HubToday {
    private(set) var items: [TodayItem] = []
    /// The time Overdue is measured against (`HubClock`).
    private(set) var now = Date()

    func load(_ app: AppModel) async {
        #if DEBUG
        // dev-sim.sh passes the contract's sample
        if app.devMode, let hub = DevFixture.data("OWNWING_DEV_HUB", OwnWingID.HubAnswer.self) {
            now = HubClock.now()
            items = hub.today
            return
        }
        #endif
        guard let hub = try? await app.ownwingID.hub() else { return }
        now = HubClock.now()
        items = hub.today
    }
}

/// Today: Next, a card in its app's colour with the time large at the end; under it the rest of the day, four lines
/// at most.
struct HubTodayList: View {
    let items: [TodayItem]
    let now: Date
    let open: (TodayItem) -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dynamicTypeSize) private var type

    static let lines = 4

    /// The first event of the day, else the first reminder due. OwnWing's Today already holds only
    /// what is still to come, so the first event in it is the next one (as on the web and Android).
    var next: TodayItem? { items.first { !$0.isReminder } ?? items.first }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(t("ios.app.hub.today", "Today")).typeface(.number(20)).foregroundStyle(Brand.ink)
                .accessibilityAddTraits(.isHeader)
            if let next {
                let rest = items.filter { $0 != next }
                VStack(alignment: .leading, spacing: 8) {
                    nextCard(next)
                    if !rest.isEmpty {
                        VStack(spacing: 0) { ForEach(rest.prefix(Self.lines)) { row($0) } }
                    }
                    if rest.count > Self.lines {
                        Text(t("ios.app.hub.more_today", "{n, plural, one {# more today} other {# more today}}", ["n": rest.count - Self.lines]))
                            .font(.subheadline).foregroundStyle(Brand.ink3)
                    }
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("hub.today")
    }

    func nextCard(_ i: TodayItem) -> some View {
        // large text: the time under the words
        let line = type.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 6)) : AnyLayout(HStackLayout(spacing: 12))
        return Button { open(i) } label: {
            line {
                VStack(alignment: .leading, spacing: 2) {
                    Text(t("ios.app.hub.next", "Next")).font(.subheadline)
                    Text(verbatim: i.title).font(.body.weight(.semibold)).lineLimit(type.isAccessibilitySize ? 2 : 1)
                    if let s = i.subtitle, !s.isEmpty { Text(verbatim: s).font(.subheadline).lineLimit(1) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Text(label(i.when(now: now))).typeface(.number(30)).monospacedDigit()
                    .lineLimit(1).minimumScaleFactor(0.6).layoutPriority(1)
            }
            .foregroundStyle(Brand.night)
            .padding(.horizontal, 16).padding(.vertical, 14)
            .background(Color(hex: app.homeMark(i.app, name: app.appName(i.app)).color), in: RoundedRectangle(cornerRadius: Metrics.cardRadius))
            .contentShape(RoundedRectangle(cornerRadius: Metrics.cardRadius))
        }
        .buttonStyle(CardPress())
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("hub.today.next")
    }

    func row(_ i: TodayItem) -> some View {
        let time = Text(label(i.when(now: now))).font(.subheadline).monospacedDigit().foregroundStyle(Brand.ink2)
        return Button { open(i) } label: {
            HStack(spacing: 12) {
                AppMark(app.homeMark(i.app, name: app.appName(i.app)), size: 36)
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: i.title).font(.body.weight(.semibold)).foregroundStyle(Brand.ink).lineLimit(type.isAccessibilitySize ? 2 : 1)
                    if let s = i.subtitle, !s.isEmpty { Text(verbatim: s).font(.footnote).foregroundStyle(Brand.ink3).lineLimit(1) }
                    if type.isAccessibilitySize { time }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if !type.isAccessibilitySize { time }
            }
            .frame(minHeight: 60)
            .contentShape(Rectangle())
        }
        .buttonStyle(CardPress())
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("hub.today.\(i.app).\(i.id)")
    }

    func label(_ w: TodayItem.When) -> String {
        switch w {
        case .overdue: t("ios.app.hub.today.overdue", "Overdue")
        case .allDay: t("ios.app.hub.today.all_day", "All day")
        case .today: t("ios.app.hub.today.today", "Today")
        case .at(let d): d.formatted(Date.FormatStyle(date: .omitted, time: .shortened).locale(I18n.locale))
        }
    }
}

// MARK: - Opening what Home found

extension AppModel {
    /// The module for an app id when this person has it (nil: not here, or not theirs).
    func module(appID: String) -> ModuleID? {
        ModuleID(appID: appID).flatMap { modules.contains($0) ? $0 : nil }
    }

    /// An app's name: its module's, else what OwnWing calls it, else its id.
    func appName(_ id: String) -> String {
        ModuleID(appID: id)?.title ?? directory.first { $0.id == id }?.name ?? id
    }

    /// An app's logo: drawn when this iPhone has its module, else its own from `/api/apps` (`mark`), else its first letter.
    func homeMark(_ id: String, name: String) -> AppMark.Kind {
        if let m = ModuleID(appID: id), adaptive[m] == nil { return m.mark }
        let entry = directory.first { $0.id == id }
        return .monogram(id: id, name: name, color: entry?.color.flatMap(UInt32.init(css:)), picture: entry?.mark.flatMap(URL.init(string:)))
    }

    /// Opens a search hit or a Today line of app `appID`: in its module when this person has it, at
    /// the item (`WorkspaceSearch.target`, read from the path of `url` on the app's address: `origin`,
    /// else the module's); otherwise `url` in Safari. Photos: the photo in the viewer (by its id);
    /// Files: the folder, the file over it; Notes: the note; Calendar: the event's day, the event
    /// open; Reminders: its list, its details open; Contacts: the card. Closing that item goes back
    /// to Home (each model's `homeReturn`; Photos' viewer). The same as Android's Home.
    func openFound(app appID: String, url: String, origin: String?, title: String, subtitle: String?, kind: String, openURL: OpenURLAction) {
        guard let m = module(appID: appID) else {
            if let u = URL(string: url), u.scheme == "https" || u.scheme == "http" { openURL(u) }
            return
        }
        let path = WorkspaceSearch.path(url, origin: origin ?? ServerSettings.url(for: m)?.absoluteString)
        switch WorkspaceSearch.target(m, path: path, kind: kind, title: title, subtitle: subtitle) {
        case .photo(let q, let photo)?:
            if let photo { photos.foundPhoto = photo } else { photos.link = .search(q) }
        case .drive(let folder, let file, let name)?: files.open(folder: folder, file: file, folderName: name)
        case .note(let id)?: (extensions[.notes] as? NotesModule)?.model.open(note: id)
        case .event(let id)?: calendar.open(event: id)
        case .reminder(let id)?: reminders.open(reminder: id)
        case .contact(let id)?: contacts.open(contact: id)
        case nil: break
        }
        Haptics.tap()
        open(m)
    }
}

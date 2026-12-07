import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesFeature
import PhotosFeature
import NotesFeature
import CalendarFeature
import RemindersFeature
import ContactsFeature

// Home's search and Today (`.claude/skills/ownwing-design/references/home.md`): both asked of OwnWing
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

    /// At least 2 characters typed: the results replace what is under the field.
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

/// Home's search: a full pill, 48 high, a magnifier, a clear button once something is typed.
struct HubSearchField: View {
    @Bindable var search: HubSearch
    @Environment(AppModel.self) private var app
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").font(.system(size: Metrics.type(16), weight: .medium)).foregroundStyle(Palette.label2)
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
                .buttonStyle(.plain)
                .accessibilityLabel(t("ios.app.hub.search.clear", "Clear search"))
            }
        }
        .font(.system(size: Metrics.type(17)))
        .padding(.horizontal, 18)
        .frame(height: 48)
        .background(Palette.card, in: Capsule())
        .overlay(Capsule().strokeBorder(Palette.separator, lineWidth: 0.5))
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
        // each answer's rows arrive 30 ms apart (home.md § Arriving)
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
                Text(search.searching || search.answered.isEmpty ? t("ios.app.hub.search.busy", "Searching…") : t("ios.app.hub.search.none", "No results for “{query}”", ["query": search.answered]))
                    .font(.subheadline).foregroundStyle(Palette.label2)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 24)
            }
            ForEach(Array(groups.enumerated()), id: \.element.id) { gi, g in
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        HomeMark(source: app.homeMark(g.app, name: g.name), size: HubLayout.mac ? 16 : 20)
                        Text(verbatim: g.name).font(HubLayout.mac ? .subheadline.weight(.semibold) : .footnote.weight(.semibold)).foregroundStyle(Palette.label2)
                    }
                    .padding(.horizontal, 4)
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
                    .padding(.horizontal, 4)
            }
        }
    }
}

/// The grouped list's rows: inset, on the card colour, rounded, hairlines between (inset to the text).
struct HubRows<Item: Identifiable, Row: View>: View {
    let items: [Item]
    let inset: CGFloat
    let row: (Item) -> Row

    init(_ items: [Item], inset: CGFloat = 64, @ViewBuilder row: @escaping (Item) -> Row) {
        self.items = items; self.inset = inset; self.row = row
    }

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.element.id) { i, item in
                if i > 0 { Rectangle().fill(Palette.separator).frame(height: 0.5).padding(.leading, inset) }
                row(item)
            }
        }
        .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
        .clipShape(RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
    }
}

/// A hit: its thumbnail (36, radius 8) or its app's mark, the title, the subtitle. On the Mac a Mac list's two-line
/// row: a 28 pt thumbnail, 13 pt title, 11 pt line, 40 high, 10 inside.
struct HubHitRow: View {
    let hit: SearchHit
    let mark: HomeMark.Source
    let thumb: URL?
    let headers: [String: String]

    static let mac = AppleDevice.isMac
    static let thumbSize: CGFloat = mac ? 28 : 36
    static let inside: CGFloat = mac ? 10 : 16
    static let gap: CGFloat = mac ? 8 : 12
    /// where the hairlines between rows start: at the text
    static let textInset: CGFloat = mac ? inside + thumbSize + gap : 64

    var body: some View {
        HStack(spacing: Self.gap) {
            // the mark until the thumbnail has come (and when it doesn't)
            HomeMark(source: mark, size: Self.thumbSize)
                .overlay {
                    if let thumb {
                        RemoteImage(thumb, headers: headers, maxPixel: 108, placeholder: .clear)
                            .clipShape(RoundedRectangle(cornerRadius: Self.mac ? 6 : 8, style: .continuous))
                    }
                }
            VStack(alignment: .leading, spacing: Self.mac ? 1 : 2) {
                Text(verbatim: hit.title).font(.body).foregroundStyle(Palette.label).lineLimit(1)
                if let s = hit.subtitle, !s.isEmpty {
                    Text(verbatim: s).font(Self.mac ? .subheadline : .footnote).foregroundStyle(Palette.label2).lineLimit(1)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, Self.inside)
        .padding(.vertical, Self.mac ? 6 : 8)
        .frame(minHeight: Self.mac ? 40 : 52)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Today

/// Today on Home: OwnWing's `/api/hub`, at most 5 lines, already in time order.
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
            items = Array(hub.today.prefix(5))
            return
        }
        #endif
        guard let hub = try? await app.ownwingID.hub() else { return }
        now = HubClock.now()
        items = Array(hub.today.prefix(5))
    }
}

/// Today as a bento (home.md § 5): Next in the accent on the left, two rows tall (alone, across both
/// columns); on the right the Calendar and Reminders counts, each only when it has something.
struct HubTodayBento: View {
    let items: [TodayItem]
    let now: Date
    let open: (TodayItem) -> Void
    let openApp: (String) -> Void
    @Environment(AppModel.self) private var app

    /// The first event of the day, else the first reminder due. OwnWing's Today already holds only
    /// what is still to come, so the first event in it is the next one (as on the web and Android).
    var next: TodayItem? {
        items.first { !$0.isReminder } ?? items.first(where: \.isReminder)
    }

    var body: some View {
        let events = items.filter { !$0.isReminder }.count
        let reminders = items.filter(\.isReminder).count
        // the counts, in the order they arrive: Calendar, then Reminders (after Next)
        let counts = [("calendar", events), ("reminders", reminders)].filter { $0.1 > 0 }
        VStack(alignment: .leading, spacing: 12) {
            HubSectionHead(text: t("ios.app.hub.today", "Today"))
                .arrive(540, 300, rise: 0)
            if let next {
                HStack(alignment: .top, spacing: HubLayout.cardGap) {
                    nextCard(next, tall: !counts.isEmpty)
                        .arrive(610, 520, rise: 18, from: 0.96)
                    if !counts.isEmpty {
                        VStack(spacing: HubLayout.cardGap) {
                            ForEach(Array(counts.enumerated()), id: \.element.0) { i, c in
                                countCard(c.0, c.1, delay: 680 + 70 * Double(i))
                                    .arrive(680 + 70 * Double(i), 520, rise: 18, from: 0.96)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .top)
                    }
                }
            }
        }
        .accessibilityIdentifier("hub.today")
    }

    func nextCard(_ i: TodayItem, tall: Bool) -> some View {
        Button { open(i) } label: {
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .top) {
                    Text(t("ios.app.hub.next", "Next")).font(.system(size: HubLayout.small, weight: .semibold)).foregroundStyle(.white.opacity(0.8))
                    Spacer(minLength: 8)
                    HomeMark(source: app.homeMark(i.app, name: app.appName(i.app)), size: HubLayout.mac ? 16 : 20)
                        .frame(width: HubLayout.mac ? 26 : 32, height: HubLayout.mac ? 26 : 32)
                        .background(.white.opacity(0.2), in: Circle())
                }
                Spacer(minLength: 8)
                Text(label(i.when(now: now))).font(.system(size: Metrics.type(34), weight: .bold)).tracking(-0.6).monospacedDigit()
                    .lineLimit(1).minimumScaleFactor(0.6)
                Text(verbatim: i.title).font(.system(size: HubLayout.cardTitle, weight: .semibold)).lineLimit(1)
                    .padding(.top, 2)
                if let s = i.subtitle, !s.isEmpty {
                    Text(verbatim: s).font(.system(size: HubLayout.small)).foregroundStyle(.white.opacity(0.8)).lineLimit(1)
                        .padding(.top, 1)
                }
            }
            .foregroundStyle(.white)
            .padding(14)
            .frame(maxWidth: .infinity, minHeight: height(tall), maxHeight: height(tall), alignment: .leading)
            .background(Palette.accent, in: RoundedRectangle(cornerRadius: HubLayout.cardRadius, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: HubLayout.cardRadius, style: .continuous))
        }
        .buttonStyle(CardPress())
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("hub.today.next")
    }

    /// a short card's height, or the tall one's: two short ones and the gap between them
    func height(_ tall: Bool) -> CGFloat { tall ? 2 * HubLayout.todayHeight + HubLayout.cardGap : HubLayout.todayHeight }

    func countCard(_ id: String, _ n: Int, delay: Double) -> some View {
        Button { openApp(id) } label: {
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .top) {
                    Text(verbatim: app.appName(id)).font(.system(size: HubLayout.small, weight: .semibold)).foregroundStyle(Palette.label2).lineLimit(1)
                    Spacer(minLength: 8)
                    HomeMark(source: app.homeMark(id, name: app.appName(id)), size: HubLayout.mac ? 22 : 28)
                }
                Spacer(minLength: 0)
                CountUp(value: n, delay: delay)
                    .font(.system(size: Metrics.type(34), weight: .bold)).tracking(-0.6).monospacedDigit()
                    .foregroundStyle(Palette.label)
                    .lineLimit(1)
                Text(id == "calendar" ? t("ios.app.hub.events_today", "{n, plural, one {event today} other {events today}}", ["n": n]) : t("ios.app.hub.reminders_due", "{n, plural, one {reminder due} other {reminders due}}", ["n": n]))
                    .font(.system(size: HubLayout.small)).foregroundStyle(Palette.label2).lineLimit(1)
            }
            .padding(14)
            .frame(maxWidth: .infinity, minHeight: HubLayout.todayHeight, maxHeight: HubLayout.todayHeight, alignment: .leading)
            .background(Palette.card, in: RoundedRectangle(cornerRadius: HubLayout.cardRadius, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: HubLayout.cardRadius, style: .continuous))
        }
        .buttonStyle(CardPress())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(app.appName(id)), \(n) \(id == "calendar" ? t("ios.app.hub.events_today", "{n, plural, one {event today} other {events today}}", ["n": n]) : t("ios.app.hub.reminders_due", "{n, plural, one {reminder due} other {reminders due}}", ["n": n]))")
        .accessibilityIdentifier("hub.today.\(id)")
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

    /// An app's mark on Home: OwnWing's own apps (and a compiled module's) drawn, an extension's
    /// own from `/api/apps` (`mark`), else its first letter on its launcher colour.
    func homeMark(_ id: String, name: String) -> HomeMark.Source {
        let entry = directory.first { $0.id == id }
        if let m = ModuleID(appID: id), adaptive[m] == nil, OwnWingID.isCoreApp(id) || entry?.mark == nil { return .drawn(m.mark) }
        let color = entry?.color.flatMap(Color.init(css:)) ?? Color(hex: 0x636366)
        if let u = entry?.mark.flatMap(URL.init(string:)) { return .image(u, color: color, name: name) }
        return .letter(color: color, name: name)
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

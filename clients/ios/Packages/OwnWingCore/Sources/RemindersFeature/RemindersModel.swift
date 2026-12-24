import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import RemindersCore

/// A list screen's source: one of your lists, or a smart list.
public enum ReminderSource: Hashable, Sendable {
    case list(String)
    case smart(SmartList)

    var key: String {
        switch self {
        case .list(let id): "list:\(id)"
        case .smart(let s): "smart:\(s.rawValue)"
        }
    }
}

/// Screens a Reminders navigation stack pushes.
/// The floating bar's places: three of the smart lists, then every list.
enum RemindersPlace: Hashable {
    case smart(SmartList), lists
}

public enum RemindersRoute: Hashable {
    case source(ReminderSource)
    case settings
}

enum RemindersSheet: Identifiable {
    case detail(Reminder)
    case newList
    case editList(CalCalendar)
    case share(CalCalendar)

    var id: String {
        switch self {
        case .detail(let r): "detail-\(r.id)"
        case .newList: "new-list"
        case .editList(let c): "edit-\(c.id)"
        case .share(let c): "share-\(c.id)"
        }
    }
}

/// Reminders' state on the phone: the lists, the counts, each open list's reminders; every change
/// shown at once, then saved, with Undo where the web has one.
@MainActor @Observable
public final class RemindersModel {
    public let api: CalendarAPI
    public internal(set) var me: Loadable<CalMe> = .idle
    var calendars: Loadable<[CalCalendar]> = .idle
    public internal(set) var counts: Loadable<CalCounts> = .idle
    var lists: [String: Loadable<[Reminder]>] = [:]
    var people: [CalPerson] = []
    var path: [RemindersRoute] = []
    /// the place open in the floating bar
    var place: RemindersPlace = .smart(.today)
    /// each tap on New asks the list on screen for its empty row
    private(set) var asksNew = 0

    /// New: a reminder in the list on screen (or in Today), a list on the lists' own page.
    func new() {
        if path.isEmpty, place == .lists { sheet = .newList; return }
        if case .source? = path.last {} else { path = [] }
        asksNew += 1
    }

    /// What was completed since midnight and the Today list no longer holds.
    var doneToday: [Reminder] {
        ReminderRules.doneToday(completed: reminders(.smart(.completed)).value ?? [], today: reminders(.smart(.today)).value ?? [])
    }
    var sheet: RemindersSheet?
    var toast: String?
    var toastIsError = false
    var undo: (() async -> Void)?

    public init(api: CalendarAPI) { self.api = api }

    // MARK: loading

    func start() async {
        async let m: Void = loadMe()
        async let c: Void = loadLists()
        async let n: Void = loadCounts()
        _ = await (m, c, n)
        await loadPeople()
    }

    func loadMe() async {
        me.start()
        do { me.finish(try await api.me()) } catch { me.fail(error) }
    }

    func loadLists() async {
        calendars.start()
        do { calendars.finish(try await api.calendars()) } catch { calendars.fail(error) }
    }

    func loadCounts() async {
        counts.start()
        do { counts.finish(try await api.reminderCounts()) } catch { counts.fail(error) }
    }

    func loadPeople() async { people = (try? await api.people()) ?? people }

    func reminders(_ s: ReminderSource) -> Loadable<[Reminder]> { lists[s.key] ?? .idle }

    func load(_ s: ReminderSource) async {
        var l = lists[s.key] ?? .idle
        l.start()
        lists[s.key] = l
        do {
            let r: [Reminder]
            switch s {
            case .list(let id): r = try await api.reminders(list: id)
            case .smart(let sm): r = try await api.reminders(smart: sm)
            }
            lists[s.key] = .loaded(r)
        } catch {
            var f = lists[s.key] ?? .idle
            f.fail(error)
            lists[s.key] = f
        }
    }

    /// A reminder Home found (`FoundTarget.reminder`, the web's `/reminder/<id>`): its list, with its
    /// details open; closing them goes back to Home (`homeReturn`), as the list does when they couldn't open.
    public func open(reminder id: String) {
        let list = ReminderSource.list(CalIDs.parent(of: id))
        sheet = nil
        path = [.source(list)]
        homeReturn.open(depth: 2)
        Task { @MainActor in
            await load(list)
            if let r = reminders(list).value?.first(where: { $0.id == id }) {
                sheet = .detail(r)
            } else {
                homeReturn.open(depth: 1)
                _ = homeReturn.moved(to: homeDepth)
            }
        }
    }

    /// The item Home opened here, which goes back to Home when it closes.
    public var homeReturn = HomeReturn()
    /// How deep Reminders is for `homeReturn`: the pages pushed, and a reminder's details over them.
    var homeDepth: Int {
        if case .detail? = sheet { return path.count + 1 }
        return path.count
    }

    /// The open lists and the counts, after a change.
    func refresh() async {
        await withTaskGroup(of: Void.self) { g in
            for k in lists.keys {
                guard let s = source(forKey: k) else { continue }
                g.addTask { await self.load(s) }
            }
            g.addTask { await self.loadCounts() }
            g.addTask { await self.loadLists() }
        }
    }

    private func source(forKey k: String) -> ReminderSource? {
        if k.hasPrefix("list:") { return .list(String(k.dropFirst(5))) }
        if k.hasPrefix("smart:"), let s = SmartList(rawValue: String(k.dropFirst(6))) { return .smart(s) }
        return nil
    }

    // MARK: what's shown

    var allLists: [CalCalendar] { (calendars.value ?? []).filter { $0.kind == .reminders } }
    func list(_ id: String) -> CalCalendar? { allLists.first { $0.id == id } }
    func color(of list: String) -> Color { Color(css: self.list(list)?.color ?? "") ?? Color(css: PickedColors.fallback)! }
    var writableLists: [CalCalendar] { allLists.filter(\.writable) }

    func title(_ s: ReminderSource) -> String {
        switch s {
        case .list(let id): list(id)?.name ?? ""
        case .smart(let sm): sm.title
        }
    }

    // MARK: changes

    func say(_ text: String, error: Bool = false, undo: (() async -> Void)? = nil) {
        toast = text
        toastIsError = error
        self.undo = undo
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(4))
            if toast == text { toast = nil; self.undo = nil }
        }
    }

    func fail(_ e: Error) { say(Loadable<Int>.apiError(e).localizedDescription, error: true) }

    func runUndo() {
        guard let u = undo else { return }
        undo = nil
        toast = nil
        Task { await u(); await refresh() }
    }

    /// Changes a reminder on screen everywhere it shows, then saves it.
    private func patchLocal(_ id: String, _ change: (inout Reminder) -> Void) {
        for (k, l) in lists {
            guard var v = l.value, let i = v.firstIndex(where: { $0.id == id }) else { continue }
            change(&v[i])
            lists[k] = .loaded(v)
        }
    }

    /// Puts a list's reminders in the order of `ids`: on screen at once (open before done, the placed
    /// ones in their order, the rest as they were), then saved.
    func reorder(_ ids: [String]) async {
        let place = Dictionary(uniqueKeysWithValues: ids.enumerated().map { ($0.element, $0.offset + 1) })
        for (k, l) in lists {
            guard var v = l.value else { continue }
            for i in v.indices { if let p = place[v[i].id] { v[i].order = p } }
            // sorted() isn't stable: keep each reminder's old index as the last tie-break
            let sorted = v.enumerated().sorted { a, b in
                if a.element.completed != b.element.completed { return !a.element.completed }
                let (x, y) = (a.element.order ?? .max, b.element.order ?? .max)
                return x != y ? x < y : a.offset < b.offset
            }
            lists[k] = .loaded(sorted.map(\.element))
        }
        do { try await api.reorderReminders(ids: ids) } catch { fail(error); await refresh() }
    }

    func setCompleted(_ r: Reminder, _ done: Bool) async {
        patchLocal(r.id) { $0.completed = done; $0.completedAt = done ? Int64(Date().timeIntervalSince1970 * 1000) : nil }
        do {
            _ = try await api.updateReminder(r, ReminderPatch(completed: done))
            if done {
                say(t("ios.reminders.toast.completed", "Completed “{title}”", ["title": r.title]), undo: r.repeats ? nil : { [weak self] in
                    guard let self else { return }
                    _ = try? await self.api.updateReminder(r, ReminderPatch(completed: false))
                })
            }
            // let the circle fill before the row leaves the list
            try? await Task.sleep(for: .milliseconds(600))
            await refresh()
        } catch { fail(error); await refresh() }
    }

    func update(_ r: Reminder, _ p: ReminderPatch, local: (inout Reminder) -> Void = { _ in }) async {
        patchLocal(r.id, local)
        do {
            _ = try await api.updateReminder(r, p)
            await refresh()
        } catch { fail(error); await refresh() }
    }

    @discardableResult
    func add(_ title: String, to list: String, _ more: ReminderPatch = ReminderPatch()) async -> Reminder? {
        let clean = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return nil }
        do {
            let r = try await api.createReminder(list: list, title: clean, more)
            await refresh()
            return r
        } catch { fail(error); return nil }
    }

    func delete(_ r: Reminder) async {
        for (k, l) in lists { if let v = l.value { lists[k] = .loaded(v.filter { $0.id != r.id && $0.parent != r.uid }) } }
        do {
            try await api.deleteReminder(r)
            say(t("ios.reminders.toast.deleted", "Deleted “{title}”", ["title": r.title]), undo: { [weak self] in
                guard let self else { return }
                _ = try? await self.api.createReminder(list: r.list, title: r.title, ReminderPatch(
                    notes: r.notes, due: .some(r.due), allDay: r.allDay, priority: r.priority, flagged: r.flagged,
                    parent: .some(r.parent), assignee: .some(r.assignee?.sub), rrule: .some(r.rrule), url: r.url))
            })
            await refresh()
        } catch { fail(error); await refresh() }
    }

    /// Where a new reminder goes from a smart list: the first list of yours.
    var defaultList: String? { CalGroups.defaultTarget(calendars.value ?? [], kind: .reminders)?.id }

    func createList(name: String, color: String, icon: String?, family: Bool) async {
        do {
            let c = try await api.createCalendar(name: name, color: color, kind: .reminders, icon: RemIcons.wire(icon), family: family)
            await loadLists()
            path.append(.source(.list(c.id)))
        } catch { fail(error) }
    }

    func editList(_ c: CalCalendar, name: String, color: String, icon: String?) async {
        do { _ = try await api.updateCalendar(c.id, name: name, color: color, icon: .some(RemIcons.wire(icon))); await loadLists() } catch { fail(error) }
    }

    func deleteList(_ c: CalCalendar) async {
        do {
            try await api.deleteCalendar(c.id)
            if case .source(.list(c.id))? = path.last { path.removeLast() }
            lists[ReminderSource.list(c.id).key] = nil
            await refresh()
        } catch { fail(error) }
    }

    /// The main screen answered 401: the session ended (OwnWing reconnects it).
    public var unauthorized: Bool { me.error?.isUnauthorized ?? false }
}

enum RemIcons {
    /// a list's symbol choices (SF Symbols; the web's names map to them)
    static let icons: [String] = ["list.bullet", "cart", "house", "briefcase", "book", "gift", "heart", "star", "leaf", "airplane", "graduationcap", "fork.knife"]

    /// A list's `icon` (the web's name, or an SF Symbol) as an SF Symbol.
    static func symbol(_ icon: String?) -> String {
        switch icon ?? "" {
        case "", "list": "list.bullet"
        case "home": "house"
        case "work": "briefcase"
        case let s: s
        }
    }

    /// An SF Symbol back as the name the web keeps for it.
    static func wire(_ symbol: String?) -> String? {
        guard let symbol else { return nil }
        switch symbol {
        case "list.bullet": return "list"
        case "house": return "home"
        case "briefcase": return "work"
        default: return symbol
        }
    }
}

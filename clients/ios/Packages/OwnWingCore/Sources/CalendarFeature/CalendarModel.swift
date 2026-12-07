import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import CalendarCore
import RemindersCore

/// The calendar's views, the web's switcher (Month, Week, Day, List).
public enum CalViewMode: String, CaseIterable, Hashable, Sendable {
    case month, week, day, list

    var label: String {
        switch self {
        case .month: t("ios.calendar.view.month", "Month")
        case .week: t("ios.calendar.view.week", "Week")
        case .day: t("ios.calendar.view.day", "Day")
        case .list: t("ios.calendar.view.list", "List")
        }
    }
}

/// Screens a Calendar navigation stack pushes.
public enum CalendarRoute: Hashable {
    case event(CalEvent)
    case invitations
    case settings
    case search
}

/// Sheets over Calendar (one at a time).
enum CalendarSheet: Identifiable {
    case editor(CalEventDraft, CalEvent?)
    case calendars
    case share(CalCalendar)
    case newCalendar
    case subscribe

    var id: String {
        switch self {
        case .editor(_, let e): "editor-\(e?.key ?? "new")"
        case .calendars: "calendars"
        case .share(let c): "share-\(c.id)"
        case .newCalendar: "new"
        case .subscribe: "subscribe"
        }
    }
}

/// Calendar's state on the phone: the person, the calendars, the events of the range on screen
/// (kept per range, so paging back is instant), invitations; every change shown at once, then
/// saved, like the web.
@MainActor @Observable
public final class CalendarModel {
    public let api: CalendarAPI
    public internal(set) var me: Loadable<CalMe> = .idle
    var calendars: Loadable<[CalCalendar]> = .idle
    var people: [CalPerson] = []
    /// events by the range asked (`from|to`)
    var ranges: [String: Loadable<[CalEvent]>] = [:]
    var invitations: Loadable<[CalEvent]> = .idle
    /// the hub card's: the next week
    public internal(set) var upcoming: Loadable<[CalEvent]> = .idle
    /// Reminders due today or before, shown in the day view (`?smart=today`).
    var todayReminders: [Reminder] = []
    var settings = CalSettings()
    var countries: [CalCountries.Country] = []

    var mode: CalViewMode = .month
    /// the day the views are around
    var focus = Date()
    var path: [CalendarRoute] = []
    var sheet: CalendarSheet?
    /// "This event / All events" for a change to a repeating one
    var scopeQuestion: ScopeQuestion?
    var toast: String?
    var toastIsError = false

    struct ScopeQuestion: Identifiable {
        let id = UUID()
        let title: String
        let destructive: Bool
        let run: (CalScope) async -> Void
    }

    public init(api: CalendarAPI) { self.api = api }

    /// The phone's calendar, weeks from the person's first day.
    var cal: Calendar { CalLayout.calendar(weekStart: settings.weekStart) }

    // MARK: loading

    func start() async {
        async let m: Void = loadMe()
        async let c: Void = loadCalendars()
        _ = await (m, c)
        await loadVisible()
        async let i: Void = loadInvitations()
        async let p: Void = loadPeople()
        _ = await (i, p)
    }

    func loadMe() async {
        me.start()
        do {
            let m = try await api.me()
            me.finish(m)
            settings = m.settings
        } catch { me.fail(error) }
    }

    func loadCalendars() async {
        calendars.start()
        do { calendars.finish(try await api.calendars()) } catch { calendars.fail(error) }
    }

    func loadPeople() async { people = (try? await api.people()) ?? people }

    func loadInvitations() async {
        invitations.start()
        do { invitations.finish(try await api.invitations()) } catch { invitations.fail(error) }
    }

    func loadCountries() async {
        if countries.isEmpty { countries = (try? await api.countries()) ?? [] }
    }

    /// The range the current view shows.
    var visibleRange: Range<Date> {
        switch mode {
        case .month: CalLayout.range(ofMonth: focus, calendar: cal)
        case .week: CalLayout.range(from: CalLayout.startOfWeek(focus, calendar: cal), days: 7, calendar: cal)
        case .day: CalLayout.range(from: focus, days: 1, calendar: cal)
        case .list: CalLayout.range(from: focus, days: 31, calendar: cal)
        }
    }

    static func key(_ r: Range<Date>) -> String { "\(CalDates.moment(r.lowerBound))|\(CalDates.moment(r.upperBound))" }

    func events(in r: Range<Date>) -> Loadable<[CalEvent]> { ranges[Self.key(r)] ?? .idle }

    func load(_ r: Range<Date>) async {
        let k = Self.key(r)
        var l = ranges[k] ?? .idle
        l.start()
        ranges[k] = l
        do {
            ranges[k] = .loaded(try await api.events(r))
        } catch {
            var f = ranges[k] ?? .idle
            f.fail(error)
            ranges[k] = f
        }
    }

    func loadVisible() async {
        await load(visibleRange)
        if mode == .day { await loadTodayReminders() }
    }

    func loadTodayReminders() async {
        todayReminders = (try? await api.reminders(smart: .today)) ?? []
    }

    func loadUpcoming() async {
        upcoming.start()
        do {
            let r = CalLayout.range(from: Date(), days: 7)
            let list = try await api.events(r)
            let hidden = Set((calendars.value ?? []).filter(\.hidden).map(\.id))
            upcoming.finish(CalLayout.sorted(list.filter { !hidden.contains($0.calendar) && $0.endDate() > Date() }))
        } catch { upcoming.fail(error) }
    }

    /// Everything shown again after a change.
    func refresh() async {
        // other ranges load again when shown
        ranges = ranges.filter { $0.key == Self.key(visibleRange) }
        async let c: Void = loadCalendars()
        async let v: Void = loadVisible()
        async let i: Void = loadInvitations()
        _ = await (c, v, i)
    }

    // MARK: what's shown

    var calendarList: [CalCalendar] { calendars.value ?? [] }

    func calendar(_ id: String) -> CalCalendar? { calendarList.first { $0.id == id } }

    func color(_ e: CalEvent) -> Color { color(of: e.calendar) }
    func color(of calendar: String) -> Color { Color(css: self.calendar(calendar)?.color ?? "") ?? Palette.ink3 }

    /// The events of a range, without those of hidden calendars.
    func visible(_ list: [CalEvent]) -> [CalEvent] {
        let hidden = Set(calendarList.filter(\.hidden).map(\.id))
        return list.filter { !hidden.contains($0.calendar) }
    }

    var shown: [CalEvent] { visible(events(in: visibleRange).value ?? []) }

    func events(on day: Date) -> [CalEvent] { CalLayout.events(on: day, in: shown, calendar: cal) }

    /// Calendars a new event can go in.
    var writableCalendars: [CalCalendar] { calendarList.filter { $0.kind == .events && $0.writable } }

    // MARK: moving around

    func goToday() {
        focus = Date()
        Task { await loadVisible() }
    }

    /// The previous or next month, week, day or month of the list.
    func step(_ n: Int) {
        let c = cal
        switch mode {
        case .month: focus = c.date(byAdding: .month, value: n, to: CalLayout.startOfMonth(focus, calendar: c)) ?? focus
        case .week: focus = c.date(byAdding: .day, value: 7 * n, to: focus) ?? focus
        case .day: focus = c.date(byAdding: .day, value: n, to: focus) ?? focus
        case .list: focus = c.date(byAdding: .day, value: 31 * n, to: focus) ?? focus
        }
        Task { await loadVisible() }
    }

    func setMode(_ m: CalViewMode) {
        mode = m
        Task { await loadVisible() }
    }

    func openDay(_ d: Date) {
        focus = d
        setMode(.day)
    }

    /// An event Home found (`FoundTarget.event`, the web's `/event/<id>`): its day, with the event
    /// open; closing it goes back to Home (`homeReturn`).
    public func open(event id: String) {
        homeReturn.open(depth: 1)
        Task { @MainActor in
            do {
                let e = try await api.event(id)
                openDay(e.startDate(cal))
                path = [.event(e)]
            } catch { homeReturn.clear(); fail(error) }
        }
    }

    /// The item Home opened here, which goes back to Home when it closes (the stack's depth: `path`).
    public var homeReturn = HomeReturn()

    /// The title above the views: "December 2026", or the day.
    var title: String {
        let f = DateFormatter()
        f.locale = I18n.locale
        switch mode {
        case .month, .week, .list: f.setLocalizedDateFormatFromTemplate("MMMMy")
        case .day: f.setLocalizedDateFormatFromTemplate("EEEEdMMMM")
        }
        return f.string(from: focus)
    }

    // MARK: changes

    func say(_ text: String, error: Bool = false) {
        toast = text
        toastIsError = error
        let now = text
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(3))
            if toast == now { toast = nil }
        }
    }

    func fail(_ e: Error) { say(Loadable<Int>.apiError(e).localizedDescription, error: true) }

    func newEvent(at day: Date? = nil, allDay: Bool = false) {
        guard let target = CalGroups.defaultTarget(calendarList, kind: .events) else {
            say(t("ios.calendar.no_calendar", "Add a calendar first."), error: true)
            return
        }
        let c = cal
        let day = day ?? focus
        var start = day
        if !allDay {
            // today: the next whole hour; another day: 9:00
            if c.isDateInToday(day) {
                let h = min(23, c.component(.hour, from: Date()) + 1)
                start = c.date(bySettingHour: h, minute: 0, second: 0, of: Date()) ?? Date()
            } else {
                start = c.date(bySettingHour: 9, minute: 0, second: 0, of: day) ?? day
            }
        }
        sheet = .editor(.new(calendar: target.id, start: start, allDay: allDay, cal: c), nil)
    }

    func edit(_ e: CalEvent) { sheet = .editor(CalEventDraft(e, cal: cal), e) }

    /// Saves the editor: a new event, or a change (asking the scope of a repeating one first).
    func save(_ d: CalEventDraft, original: CalEvent?) async -> Bool {
        guard let e = original else {
            do {
                _ = try await api.createEvent(d)
                say(t("ios.calendar.toast.added", "Added “{title}”", ["title": d.title]))
                await refresh()
                return true
            } catch { fail(error); return false }
        }
        if e.occurrence != nil {
            scopeQuestion = ScopeQuestion(title: t("ios.calendar.scope.save_title", "Save a repeating event"), destructive: false) { [weak self] scope in
                guard let self else { return }
                if await self.update(e, d, scope: scope) { self.sheet = nil }
            }
            return false
        }
        return await update(e, d, scope: nil)
    }

    private func update(_ e: CalEvent, _ d: CalEventDraft, scope: CalScope?) async -> Bool {
        do {
            _ = try await api.updateEvent(e, d, scope: scope)
            say(t("ios.calendar.toast.saved", "Saved “{title}”", ["title": d.title]))
            await refresh()
            if case .event = path.last { path.removeLast() }
            return true
        } catch { fail(error); return false }
    }

    func delete(_ e: CalEvent) {
        let run: (CalScope?) async -> Void = { [weak self] scope in
            guard let self else { return }
            do {
                try await self.api.deleteEvent(e, scope: scope)
                self.say(t("ios.calendar.toast.deleted", "Deleted “{title}”", ["title": e.title]))
                if case .event = self.path.last { self.path.removeLast() }
                await self.refresh()
            } catch { self.fail(error) }
        }
        if e.occurrence != nil {
            scopeQuestion = ScopeQuestion(title: t("ios.calendar.scope.delete_title", "Delete a repeating event"), destructive: true) { await run($0) }
        } else {
            Task { await run(nil) }
        }
    }

    func answer(_ e: CalEvent, _ s: CalStatus) async {
        do {
            _ = try await api.answer(e, s)
            invitations = .loaded((invitations.value ?? []).filter { $0.id != e.id })
            await refresh()
        } catch { fail(error) }
    }

    func setHidden(_ c: CalCalendar, _ hidden: Bool) async {
        if var list = calendars.value, let i = list.firstIndex(where: { $0.id == c.id }) {
            list[i].hidden = hidden
            calendars = .loaded(list)
        }
        do { _ = try await api.updateCalendar(c.id, hidden: hidden) } catch { fail(error); await loadCalendars() }
    }

    func recolor(_ c: CalCalendar, _ hex: String) async {
        do { _ = try await api.updateCalendar(c.id, color: hex); await loadCalendars() } catch { fail(error) }
    }

    func rename(_ c: CalCalendar, _ name: String) async {
        do { _ = try await api.updateCalendar(c.id, name: name); await loadCalendars() } catch { fail(error) }
    }

    func deleteCalendar(_ c: CalCalendar) async {
        do { try await api.deleteCalendar(c.id); await refresh() } catch { fail(error) }
    }

    func saveSettings(holidays: String?? = nil, birthdays: Bool? = nil, weekStart: Int?? = nil) async {
        do {
            settings = try await api.saveSettings(holidays: holidays, birthdays: birthdays, weekStart: weekStart)
            await refresh()
        } catch { fail(error) }
    }

    /// The main screen answered 401: the session ended (OwnWing reconnects it).
    public var unauthorized: Bool { me.error?.isUnauthorized ?? false }
}

/// The colours a calendar or list can take (the web's swatches).
enum CalSwatches {
    static let all: [String] = ["#ff3b30", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff", "#0a84ff", "#5e5ce6", "#bf5af2", "#ff375f", "#a2845e", "#8e8e93"]
}

/// Calendar's red, the web's accent: its mark's, deepened so white text on it passes 4.5:1 (5.5:1).
enum CalTokens {
    static let accent = Color(hex: 0xC8282E)
    /// the accent as text or a glyph (4.5:1 in both modes; `AccentText`)
    static let accentText = Color(accentText: 0xC8282E)
    static let accentSoft = Color(light: 0xFDECEC, dark: 0x3A1616)
}

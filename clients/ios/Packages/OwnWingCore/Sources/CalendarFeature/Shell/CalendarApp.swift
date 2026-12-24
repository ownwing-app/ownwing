import SwiftUI
import OwnWingCore
import OwnWingUI
import CalendarCore

/// Calendar, full screen inside OwnWing: the web's views (Month, Week, Day, List) under one switcher; the
/// floating bar has the calendars and the invitations, with New event beside it; search, Today and the
/// account menu are in the top row, the way back to OwnWing at its start.
public struct CalendarApp: View {
    @State private var model: CalendarModel
    /// Opened from OwnWing's Settings › Apps › Calendar: straight to its settings.
    @Environment(\.moduleEntry) private var entry
    @Environment(\.goHome) private var goHome

    public init(model: CalendarModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        @Bindable var model = model
        NavigationStack(path: $model.path) {
            CalendarHome()
                .roomStack()
                .navigationDestination(for: CalendarRoute.self) { r in
                    Group {
                        switch r {
                        case .event(let e): EventDetail(event: e)
                        case .invitations: InvitationsScreen()
                        case .settings: CalendarSettingsScreen()
                        case .search: CalendarSearchScreen()
                        }
                    }
                    .roomPage()
                }
        }
        .roomBar([
            RoomPlace(CalendarPlace.calendar, t("ios.calendar.app", "Calendar"), symbol: "calendar"),
            RoomPlace(CalendarPlace.calendars, t("ios.calendar.calendars", "Calendars"), symbol: "list.bullet"),
            RoomPlace(CalendarPlace.invitations, t("ios.calendar.invitations", "Invitations"), symbol: "tray", badge: model.invitations.value?.count ?? 0),
        ], selection: Binding(get: { model.path.contains(.invitations) ? .invitations : .calendar }, set: { place in
            switch place {
            case .calendar: model.path = []
            case .calendars: model.sheet = .calendars
            case .invitations: model.path = [.invitations]
            }
        })) {
            RoomMain(t("ios.calendar.new_event", "New event")) { model.newEvent() }
        }
        .reportsModuleDepth(model.path.count)
        // opened at an item from Home: closing it goes back to Home
        .onChange(of: model.path.count, initial: true) { _, d in if model.homeReturn.moved(to: d) { goHome?.callAsFunction() } }
        .sheet(item: $model.sheet) { s in
            Group {
                switch s {
                case .editor(let d, let e): EventEditor(draft: d, original: e)
                case .calendars: CalendarsSheet()
                case .share(let c): ShareCalendarSheet(calendar: c)
                case .newCalendar: NewCalendarSheet()
                case .subscribe: SubscribeSheet()
                }
            }
            .environment(model)
        }
        // the editor asks from its own sheet; everything else from here
        .modifier(ScopeDialog(model: model, enabled: model.sheet == nil))
        .overlay(alignment: .bottom) { CalendarToast(text: model.toast, error: model.toastIsError) }
        .animation(OwnWingMotion.everyday, value: model.toast)
        .room(.calendar)
        .environment(model)
        .task {
            if entry == .settings { model.path = [.settings] }
            #if DEBUG
            if !CalendarModel.devRouted, let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("calendar/") {
                CalendarModel.devRouted = true
                model.applyDevRoute(String(r.dropFirst("calendar/".count)))
            }
            #endif
            await model.start()
        }
    }
}

private enum CalendarPlace: Hashable { case calendar, calendars, invitations }

/// The main screen: the month (or the day) as its title, the switcher with ‹ ›, then the view.
struct CalendarHome: View {
    @Environment(CalendarModel.self) private var model

    var body: some View {
        VStack(spacing: 0) {
            header
            Group {
                switch model.mode {
                case .month:
                    MonthView()
                case .week: CalTimeline(days: CalLayout.week(model.focus, calendar: model.cal))
                case .day: CalTimeline(days: [model.cal.startOfDay(for: model.focus)])
                case .list: AgendaView()
                }
            }
            .frame(maxHeight: .infinity)
        }
        .background(Palette.bg)
        .roomTitle(model.title, fixed: true)
        .toolbar {
            RoomTool(.topBarLeading) { OwnWingHubButton(.calendar) }
            RoomTool {
                HStack(spacing: 14) {
                    Button { model.path.append(.search) } label: { Image(systemName: "magnifyingglass").frame(minWidth: 30, minHeight: 44) }
                        .accessibilityLabel(t("ios.calendar.search", "Search"))
                    Button { model.goToday() } label: { Image(systemName: "\(Calendar.current.component(.day, from: Date())).calendar").frame(minWidth: 30, minHeight: 44) }
                        .accessibilityLabel(t("ios.calendar.today", "Today"))
                    ModuleAccountMenu(extra: [
                        (title: t("ios.calendar.calendars", "Calendars"), symbol: "calendar", action: { model.sheet = .calendars }),
                        (title: t("ios.calendar.invitations", "Invitations"), symbol: "envelope", action: { model.path.append(.invitations) }),
                    ]) { model.path.append(.settings) }
                }
            }
        }
        .refreshable { await model.refresh() }
    }

    var header: some View {
        VStack(spacing: 10) {
            HStack(spacing: 4) {
                SegmentedPicker(t("ios.calendar.view", "View"), selection: Binding(get: { model.mode }, set: { model.setMode($0) }),
                                options: CalViewMode.allCases.map { ($0, $0.label) })
                Button { model.step(-1) } label: { Image(systemName: "chevron.backward").frame(width: 36, height: 44) }
                    .accessibilityLabel(t("ios.calendar.previous", "Previous"))
                Button { model.step(1) } label: { Image(systemName: "chevron.forward").frame(width: 36, height: 44) }
                    .accessibilityLabel(t("ios.calendar.next", "Next"))
            }
            .font(.system(size: 16, weight: .semibold))
            .foregroundStyle(Brand.ink2)
            .buttonStyle(.plain)
            if let e = model.events(in: model.visibleRange).error ?? model.calendars.error {
                ErrorBanner(e) { Task { await model.refresh() } }
            }
        }
        .padding(.leading, 16).padding(.trailing, 8).padding(.top, 16).padding(.bottom, 8)
        .ownwingSensory(.selection, trigger: model.mode)
    }
}

/// "This event only / All events" for a change to a repeating event.
struct ScopeDialog: ViewModifier {
    let model: CalendarModel
    let enabled: Bool

    func body(content: Content) -> some View {
        content.confirmationDialog(model.scopeQuestion?.title ?? "", isPresented: Binding(get: { enabled && model.scopeQuestion != nil }, set: { if !$0, enabled { model.scopeQuestion = nil } }), titleVisibility: .visible) {
            if let q = model.scopeQuestion {
                Button(t("ios.calendar.scope.this", "This event only"), role: q.destructive ? .destructive : nil) { Task { await q.run(.this) } }
                Button(t("ios.calendar.scope.all", "All events"), role: q.destructive ? .destructive : nil) { Task { await q.run(.all) } }
            }
        }
    }
}

/// A short message above the bottom bar.
struct CalendarToast: View {
    let text: String?
    let error: Bool
    var body: some View {
        if let text {
            ToastBar(text, symbol: error ? "exclamationmark.circle.fill" : nil) { EmptyView() }
            .padding(.horizontal, 14).padding(.bottom, 92)
            .transition(.move(edge: .bottom).combined(with: .opacity))
        }
    }
}

/// Dates and times in the person's language.
enum CalFormat {
    static func string(_ d: Date, _ template: String) -> String {
        let f = DateFormatter()
        f.locale = I18n.locale
        f.setLocalizedDateFormatFromTemplate(template)
        return f.string(from: d)
    }
    static func time(_ d: Date) -> String { string(d, "jmm") }
    /// "10:00 – 11:00"
    static func range(_ s: Date, _ e: Date) -> String { t("ios.calendar.range", "{from} – {to}", ["from": time(s), "to": time(e)]) }
    static func day(_ d: Date) -> String { string(d, "EEEEdMMMM") }
    static func shortDay(_ d: Date) -> String { string(d, "EEEdMMM") }
    static func weekdayShort(_ d: Date) -> String { string(d, "EEEEE") }
    static func dayNumber(_ d: Date) -> String { string(d, "d") }

    /// "All day", "10:00 – 11:00", or across days.
    static func when(_ e: CalEvent, cal: Calendar) -> String {
        let s = e.startDate(cal), end = e.endDate(cal)
        if e.allDay {
            let last = cal.date(byAdding: .day, value: -1, to: end) ?? s
            if cal.isDate(last, inSameDayAs: s) || last < s { return t("ios.calendar.all_day", "All day") }
            return t("ios.calendar.range", "{from} – {to}", ["from": shortDay(s), "to": shortDay(last)])
        }
        if cal.isDate(s, inSameDayAs: end) || end == s {
            return t("ios.calendar.range", "{from} – {to}", ["from": time(s), "to": time(end)])
        }
        return t("ios.calendar.range", "{from} – {to}", ["from": "\(shortDay(s)) \(time(s))", "to": "\(shortDay(end)) \(time(end))"])
    }
}

#if DEBUG
extension CalendarModel {
    /// once per launch
    static var devRouted = false
    /// a drag shown in progress, for screenshots (`drag-create`, `drag-move`, `drag-resize`)
    static var devDrag: String?

    /// OWNWING_DEV_ROUTE=calendar/<route> (simulator screenshots); `tools/scripts/agent/routes.sh` lists
    /// every route this matcher takes.
    func applyDevRoute(_ r: String) {
        switch r {
        case "month": mode = .month
        case "week": mode = .week
        case "day": mode = .day
        case "list": mode = .list
        case "settings": path = [.settings]
        case "invitations": path = [.invitations]
        case "search": path = [.search]
        case "calendars": sheet = .calendars
        case "drag-create", "drag-move", "drag-resize":
            mode = .day
            Self.devDrag = String(r.dropFirst("drag-".count))
        case "freebusy":
            Self.devDrag = "freebusy"
            // a new event today at 14:00 with everyone else in the household invited
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(1.5))
                guard let target = CalGroups.defaultTarget(calendarList, kind: .events) else { return }
                let c = cal
                let start = c.date(bySettingHour: 14, minute: 0, second: 0, of: Date()) ?? Date()
                var d = CalEventDraft.new(calendar: target.id, start: start, cal: c)
                d.title = "Planning"
                d.attendees = people.map(\.sub).filter { $0 != me.value?.person.sub }
                sheet = .editor(d, nil)
            }
        case "new": Task { @MainActor in try? await Task.sleep(for: .seconds(1.2)); newEvent() }
        case "event", "edit":
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(1.5))
                guard let e = shown.first(where: { !$0.allDay }) ?? shown.first else { return }
                if r == "event" { path = [.event(e)] } else { edit(e) }
            }
        case "share":
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(1.2))
                if let c = calendarList.first(where: \.shareable) { sheet = .share(c) }
            }
        default: break
        }
    }
}
#endif

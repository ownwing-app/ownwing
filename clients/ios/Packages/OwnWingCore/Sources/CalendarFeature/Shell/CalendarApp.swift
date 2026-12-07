import SwiftUI
import OwnWingCore
import OwnWingUI
import CalendarCore

/// Calendar, full screen inside OwnWing: the web's views (Month, Week, Day, List) under one
/// switcher with Today, the calendars sheet, invitations, search and settings; the way back to
/// OwnWing top left, the account menu top right. Calendar's red is the one accent.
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
                .navigationDestination(for: CalendarRoute.self) { r in
                    switch r {
                    case .event(let e): EventDetail(event: e)
                    case .invitations: InvitationsScreen()
                    case .settings: CalendarSettingsScreen()
                    case .search: CalendarSearchScreen()
                    }
                }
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
            // a Mac sheet: a grouped form, the event's editor taller than the rest
            .macSheet(width: 520, height: { if case .editor = s { 640 } else { 480 } }())
            .environment(model)
        }
        // the editor asks from its own sheet; everything else from here
        .modifier(ScopeDialog(model: model, enabled: model.sheet == nil))
        .overlay(alignment: .bottom) { CalendarToast(text: model.toast, error: model.toastIsError) }
        .animation(.spring(duration: 0.35), value: model.toast)
        .tint(CalTokens.accentText)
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

/// The main screen: the switcher, the title with ‹ › and Today, then the view.
struct CalendarHome: View {
    @Environment(CalendarModel.self) private var model

    var body: some View {
        VStack(spacing: 0) {
            header
            Group {
                switch model.mode {
                case .month:
                    #if os(macOS)
                    MacMonthView()
                    #else
                    MonthView()
                    #endif
                case .week: CalTimeline(days: CalLayout.week(model.focus, calendar: model.cal))
                case .day: CalTimeline(days: [model.cal.startOfDay(for: model.focus)])
                case .list: AgendaView()
                }
            }
            .frame(maxHeight: .infinity)
        }
        .background(Palette.bg)
        .navigationTitle(t("ios.calendar.app", "Calendar"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarLeading) { OwnWingHubButton() }
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button { model.path.append(.search) } label: { Image(systemName: "magnifyingglass") }
                    .accessibilityLabel(t("ios.calendar.search", "Search"))
                #if os(iOS)
                Button { model.newEvent() } label: { Image(systemName: "plus") }
                    .accessibilityLabel(t("ios.calendar.new_event", "New event"))
                #endif
            }
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
            ToolbarItem(placement: .topBarTrailing) {
                ModuleAccountMenu(tint: CalTokens.accentText, extra: [
                    (title: t("ios.calendar.calendars", "Calendars"), symbol: "calendar", action: { model.sheet = .calendars }),
                    (title: t("ios.calendar.invitations", "Invitations"), symbol: "envelope", action: { model.path.append(.invitations) }),
                ]) { model.path.append(.settings) }
            }
            .sharedBackgroundVisibility(.hidden)
            #if os(macOS)
            // New event: the one prominent action, at the trailing end (macos.md § 4)
            ToolbarSpacer(.fixed, placement: .primaryAction)
            ToolbarItem(placement: .primaryAction) {
                Button { model.newEvent() } label: { Label(t("ios.calendar.new_event", "New event"), systemImage: "plus") }
                    .macPrimaryAction()
                    .help(t("ios.calendar.new_event", "New event"))
            }
            // Calendar on the Mac: the views as the toolbar's centre segmented control, ‹ Today › beside the actions
            ToolbarItem(placement: .principal) {
                SegmentedPicker(t("ios.calendar.view", "View"), selection: Binding(get: { model.mode }, set: { model.setMode($0) }),
                                options: CalViewMode.allCases.map { ($0, $0.label) })
                    .fixedSize()
            }
            ToolbarItem(placement: .navigation) {
                ControlGroup {
                    Button { model.step(-1) } label: { Label(t("ios.calendar.previous", "Previous"), systemImage: "chevron.left") }
                        .help(t("ios.calendar.previous", "Previous"))
                    Button(t("ios.calendar.today", "Today")) { model.goToday() }
                    Button { model.step(1) } label: { Label(t("ios.calendar.next", "Next"), systemImage: "chevron.right") }
                        .help(t("ios.calendar.next", "Next"))
                }
                .controlGroupStyle(.navigation)
            }
            #endif
            #if os(iOS)
            // on the Mac, Today is the toolbar's and Calendars and Invitations are in the account menu
            ToolbarItemGroup(placement: .bottomBar) {
                Button(t("ios.calendar.today", "Today")) { model.goToday() }
                Spacer()
                Button { model.sheet = .calendars } label: { Text(t("ios.calendar.calendars", "Calendars")) }
                Spacer()
                let pending = model.invitations.value?.count ?? 0
                Button { model.path.append(.invitations) } label: {
                    Text(pending > 0 ? t("ios.calendar.inbox_n", "Inbox ({n})", ["n": pending]) : t("ios.calendar.inbox", "Inbox"))
                }
            }
            #endif
        }
        .refreshable { await model.refresh() }
    }

    var header: some View {
        #if os(macOS)
        // the Mac's header: the month or the day as Calendar titles it, at the window's margin; the switcher and
        // ‹ Today › are the toolbar's
        VStack(alignment: .leading, spacing: 8) {
            Text(model.title).font(.title.weight(.bold)).foregroundStyle(Palette.ink).lineLimit(1)
            if let e = model.events(in: model.visibleRange).error ?? model.calendars.error {
                ErrorBanner(e) { Task { await model.refresh() } }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Metrics.gutter).padding(.top, 10).padding(.bottom, 6)
        #else
        phoneHeader
        #endif
    }

    var phoneHeader: some View {
        VStack(spacing: 10) {
            SegmentedPicker(t("ios.calendar.view", "View"), selection: Binding(get: { model.mode }, set: { model.setMode($0) }),
                            options: CalViewMode.allCases.map { ($0, $0.label) })
            HStack {
                Text(model.title).font(.title2.weight(.bold)).foregroundStyle(Palette.ink).lineLimit(1).minimumScaleFactor(0.7)
                Spacer()
                Button { model.step(-1) } label: { Image(systemName: "chevron.left").frame(width: 36, height: 36) }
                    .accessibilityLabel(t("ios.calendar.previous", "Previous"))
                Button { model.step(1) } label: { Image(systemName: "chevron.right").frame(width: 36, height: 36) }
                    .accessibilityLabel(t("ios.calendar.next", "Next"))
            }
            .font(.headline)
            if let e = model.events(in: model.visibleRange).error ?? model.calendars.error {
                ErrorBanner(e) { Task { await model.refresh() } }
            }
        }
        .padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 6)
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
            HStack(spacing: 10) {
                if error { Image(systemName: "exclamationmark.circle.fill").foregroundStyle(Palette.danger) }
                Text(text).font(.subheadline.weight(.medium)).lineLimit(3)
            }
            .padding(.horizontal, 18).padding(.vertical, 14)
            .glassEffect(.regular, in: Capsule())
            .padding(.horizontal, 16).padding(.bottom, 70)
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

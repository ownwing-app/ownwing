import SwiftUI
import OwnWingCore
import OwnWingUI
import RemindersCore
import CalendarFeature

/// Reminders, full screen inside OwnWing, Apple Reminders' layout: the smart lists as tiles
/// (Today, Scheduled, Flagged, Completed, All), then your lists in the web's groups; a list
/// screen with completion circles, inline add and indented subtasks; a detail sheet.
public struct RemindersApp: View {
    @State private var model: RemindersModel
    @Environment(\.moduleEntry) private var entry
    @Environment(\.goHome) private var goHome

    public init(model: RemindersModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        @Bindable var model = model
        NavigationStack(path: $model.path) {
            RemindersHome()
                .navigationDestination(for: RemindersRoute.self) { r in
                    switch r {
                    case .source(let s): ReminderListScreen(source: s)
                    case .settings: RemindersSettingsScreen()
                    }
                }
        }
        .reportsModuleDepth(model.path.count)
        // opened at an item from Home: closing it goes back to Home
        .onChange(of: model.homeDepth, initial: true) { _, d in if model.homeReturn.moved(to: d) { goHome?.callAsFunction() } }
        .sheet(item: $model.sheet) { s in
            Group {
                switch s {
                case .detail(let r): ReminderDetail(reminder: r)
                case .newList: ListEditor(list: nil)
                case .editList(let c): ListEditor(list: c)
                case .share(let c): GrantsSheet(api: model.api, calendar: c, accent: RemTokens.accent) { _ in Task { await model.loadLists() } }
                }
            }
            // a Mac sheet: a grouped form, a reminder's details taller than the rest
            .macSheet(width: 480, height: { if case .detail = s { 620 } else { 480 } }())
            .environment(model)
        }
        .overlay(alignment: .bottom) { RemindersToast(model: model) }
        .animation(.spring(duration: 0.35), value: model.toast)
        .tint(RemTokens.accentText)
        .environment(model)
        .task {
            if entry == .settings { model.path = [.settings] }
            #if DEBUG
            if !RemindersModel.devRouted, let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("reminders/") {
                RemindersModel.devRouted = true
                model.applyDevRoute(String(r.dropFirst("reminders/".count)))
            }
            #endif
            await model.start()
        }
    }
}

/// The smart-list tiles and the lists.
struct RemindersHome: View {
    @Environment(RemindersModel.self) private var model
    @State private var deleting: CalCalendar?

    var body: some View {
        RemindersHomeList {
            Section {
                LazyVGrid(columns: Self.tileColumns, spacing: AppleDevice.isMac ? 10 : 12) {
                    ForEach(SmartList.allCases) { s in tile(s) }
                }
                .listRowInsets(AppleDevice.isMac ? EdgeInsets(top: 4, leading: 0, bottom: 12, trailing: 0) : EdgeInsets())
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)
            }
            if let e = model.calendars.error ?? model.counts.error {
                Section { ErrorBanner(e) { Task { await model.refresh() } } }
            }
            ForEach(CalGroups.of(model.calendars.value ?? [], kind: .reminders), id: \.group) { g in
                if !g.calendars.isEmpty {
                    Section(Self.title(g.group)) {
                        ForEach(g.calendars) { c in row(c) }
                    }
                }
            }
        }
        .navigationTitle(t("ios.reminders.app", "Reminders"))
        .toolbar {
            ToolbarItem(placement: .topBarLeading) { OwnWingHubButton() }
            ToolbarItem(placement: .topBarTrailing) {
                ModuleAccountMenu(tint: RemTokens.accentText) { model.path.append(.settings) }
            }
            .sharedBackgroundVisibility(.hidden)
            ToolbarItem(placement: .bottomBar) {
                Button { model.sheet = .newList } label: { Label(t("ios.reminders.add_list", "Add List"), systemImage: Platform.isMac ? "plus" : "plus.circle.fill") }
                    .macPrimaryAction()
            }
        }
        .refreshable { await model.refresh() }
        .confirmationDialog(deleting.map { t("ios.reminders.delete_list_q", "Delete “{name}” and its reminders?", ["name": $0.name]) } ?? "",
                            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible) {
            if let c = deleting {
                Button(c.role == .owner ? t("ios.reminders.delete", "Delete") : t("ios.reminders.leave", "Leave"), role: .destructive) { Task { await model.deleteList(c) } }
            }
        }
    }

    static func title(_ g: CalGroups.Group) -> String {
        switch g {
        case .mine: t("ios.reminders.group.mine", "My lists")
        case .family: t("ios.reminders.group.family", "Family")
        case .shared: t("ios.reminders.group.shared", "Shared with me")
        case .subscriptions, .other: t("ios.reminders.group.other", "Other")
        }
    }

    /// Two tiles a row on the iPhone; on the Mac as many as fit, each at least 150 wide.
    static var tileColumns: [GridItem] {
        AppleDevice.isMac ? [GridItem(.adaptive(minimum: 150, maximum: 300), spacing: 10)]
            : [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)]
    }

    func tile(_ s: SmartList) -> some View {
        Button { model.path.append(.source(.smart(s))) } label: {
            #if os(macOS)
            // Reminders' tiles on the Mac: about 60 tall, a 22 pt glyph, a 13 pt title and a 20 pt count
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Image(systemName: s.symbol).font(.system(size: 11, weight: .bold)).foregroundStyle(.white)
                        .frame(width: 22, height: 22).background(Circle().fill(Color(hex: s.color)))
                    Spacer()
                    if s != .completed {
                        Text("\(model.counts.value.map(s.count(in:)) ?? 0)").font(.system(size: 20, weight: .bold, design: .rounded)).foregroundStyle(Palette.ink).monospacedDigit()
                    }
                }
                Text(s.title).font(.headline).foregroundStyle(Palette.ink2)
            }
            .padding(.horizontal, 10).padding(.vertical, 8)
            .frame(minHeight: 60)
            .background(Palette.card, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(Palette.line, lineWidth: 0.5))
            .contentShape(Rectangle())
            #else
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Image(systemName: s.symbol).font(.system(size: Metrics.type(16), weight: .bold)).foregroundStyle(.white)
                        .frame(width: 32, height: 32).background(Circle().fill(Color(hex: s.color)))
                    Spacer()
                    if s != .completed {
                        Text("\(model.counts.value.map(s.count(in:)) ?? 0)").font(.title2.weight(.bold)).foregroundStyle(Palette.ink).monospacedDigit()
                    }
                }
                Text(s.title).font(.subheadline.weight(.semibold)).foregroundStyle(Palette.ink2)
            }
            .padding(12)
            .background(Palette.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            #endif
        }
        .buttonStyle(.plain)
    }

    func row(_ c: CalCalendar) -> some View {
        Button { model.path.append(.source(.list(c.id))) } label: {
            HStack(spacing: AppleDevice.isMac ? 8 : 12) {
                // a source list's row on the Mac: a 20 pt glyph, 13 pt name, the count trailing (28 pt)
                Image(systemName: RemTokens.symbol(c.icon)).font(.system(size: AppleDevice.isMac ? 10 : 15, weight: .semibold)).foregroundStyle(.white)
                    .frame(width: AppleDevice.isMac ? 20 : 32, height: AppleDevice.isMac ? 20 : 32).background(Circle().fill(Color(css: c.color) ?? Palette.ink3))
                VStack(alignment: .leading, spacing: 1) {
                    Text(c.name).foregroundStyle(Palette.ink)
                    if c.role != .owner || c.family {
                        Text(c.family ? t("ios.reminders.family_list", "Everyone in the family") : c.owner.display).font(.caption).foregroundStyle(Palette.ink3)
                    }
                }
                Spacer()
                Text("\(model.counts.value?.lists[c.id] ?? c.count)").foregroundStyle(Palette.ink3).monospacedDigit()
            }
            .frame(minHeight: AppleDevice.isMac ? 24 : nil)
            .contentShape(Rectangle())
        }
        .macPlainRow()
        .contextMenu {
            if c.role == .owner {
                Button(t("ios.reminders.list_info", "Show List Info"), systemImage: "info.circle") { model.sheet = .editList(c) }
            }
            if c.shareable {
                Button(t("ios.reminders.share", "Share List"), systemImage: "person.2") { model.sheet = .share(c) }
            }
            if c.source == .local || (c.source == .family && c.role == .owner) {
                Button(c.role == .owner ? t("ios.reminders.delete", "Delete") : t("ios.reminders.leave", "Leave"), systemImage: "trash", role: .destructive) { deleting = c }
            }
        }
        .swipeActions {
            if c.source == .local {
                Button(c.role == .owner ? t("ios.reminders.delete", "Delete") : t("ios.reminders.leave", "Leave"), role: .destructive) { deleting = c }
            }
        }
    }
}

/// A list or smart list: the reminders, subtasks indented under their parent, completion
/// circles, chips for due, flag, priority and who it is for; an inline row to add one.
struct ReminderListScreen: View {
    let source: ReminderSource
    @Environment(RemindersModel.self) private var model
    @State private var newTitle = ""
    @State private var showCompleted = false
    #if os(iOS)
    @State private var editMode: EditMode = .inactive
    #endif
    @FocusState private var adding: Bool

    var body: some View {
        let all = model.reminders(source).value ?? []
        let shown: [Reminder] = {
            if case .smart(.completed) = source { return all }
            return ReminderRules.visible(all, showCompleted: showCompleted)
        }()
        let rows = ReminderRules.ordered(shown)
        let tint: Color = {
            switch source {
            case .list(let id): model.color(of: id)
            case .smart(let s): Color(hex: s.color)
            }
        }()
        List {
            if let e = model.reminders(source).error { ErrorBanner(e) { Task { await model.load(source) } } }
            ForEach(rows, id: \.reminder.id) { row in
                ReminderRow(reminder: row.reminder, depth: row.depth, showList: isSmart, tint: tint)
                    .moveDisabled(!canReorder || row.depth > 0)
            }
            .onMove { from, to in
                // a reminder moves with its subtasks, so a drop between two of them goes after them
                guard let f = from.first, let ids = ReminderRules.moved(shown, from: f, to: to) else { return }
                Task { await model.reorder(ids) }
            }
            if canAdd {
                HStack(spacing: 12) {
                    Image(systemName: "circle").font(.title3).foregroundStyle(Palette.ink3)
                    TextField(t("ios.reminders.new", "New Reminder"), text: $newTitle)
                        .focused($adding)
                        .submitLabel(.next)
                        .onSubmit {
                            let title = newTitle
                            newTitle = ""
                            adding = true
                            Task { await add(title) }
                        }
                }
            }
            if rows.isEmpty && !model.reminders(source).isLoading && !canAdd {
                Text(t("ios.reminders.empty", "No reminders")).foregroundStyle(Palette.ink3)
            }
        }
        #if os(macOS)
        // the Mac's list: full width at the window's margin
        .listStyle(.inset)
        #else
        .listStyle(.plain)
        #endif
        #if os(iOS)
        .environment(\.editMode, $editMode)
        #if DEBUG
        .onAppear { if RemindersModel.devEditing { editMode = .active } }
        #endif
        #endif
        .navigationTitle(model.title(source))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    if !isCompletedList {
                        Button(showCompleted ? t("ios.reminders.hide_completed", "Hide Completed") : t("ios.reminders.show_completed", "Show Completed"), systemImage: showCompleted ? "eye.slash" : "eye") { showCompleted.toggle() }
                    }
                    if case .list(let id) = source, let c = model.list(id) {
                        if c.role == .owner { Button(t("ios.reminders.list_info", "Show List Info"), systemImage: "info.circle") { model.sheet = .editList(c) } }
                        if c.shareable { Button(t("ios.reminders.share", "Share List"), systemImage: "person.2") { model.sheet = .share(c) } }
                    }
                } label: { Image(systemName: "ellipsis.circle") }
                #if os(macOS)
                .tint(.primary) // a Mac toolbar's symbols take the label colour
                #endif
            }
            #if os(iOS)
            if canReorder && rows.count > 1 {
                ToolbarItem(placement: .topBarTrailing) { EditButton() }
            }
            #endif
            if canAdd {
                ToolbarItem(placement: .bottomBar) {
                    Button { adding = true } label: { Label(t("ios.reminders.new", "New Reminder"), systemImage: Platform.isMac ? "plus" : "plus.circle.fill") }
                        .macPrimaryAction()
                }
            }
        }
        .refreshable { await model.load(source) }
        .task(id: source) { await model.load(source) }
    }

    /// A list you can write to (not a smart list: they follow their own rules): its rows can be dragged.
    var canReorder: Bool {
        if case .list(let id) = source { return model.list(id)?.writable ?? false }
        return false
    }

    var isSmart: Bool { if case .smart = source { return true } else { return false } }
    var isCompletedList: Bool { if case .smart(.completed) = source { return true } else { return false } }

    /// A list you can write to, or a smart list but Completed (into your first list).
    var canAdd: Bool {
        switch source {
        case .list(let id): model.list(id)?.writable ?? false
        case .smart(let s): s != .completed && model.defaultList != nil
        }
    }

    func add(_ title: String) async {
        switch source {
        case .list(let id): await model.add(title, to: id)
        case .smart(let s):
            guard let list = model.defaultList else { return }
            // added from Today or Scheduled: due today; from Flagged: flagged
            var more = ReminderPatch()
            if s == .today || s == .scheduled { more.due = .some(CalDates.day(Date())); more.allDay = true }
            if s == .flagged { more.flagged = true }
            await model.add(title, to: list, more)
        }
    }
}

/// One reminder: its circle, title, notes, chips; a tap opens it, a swipe flags or deletes.
struct ReminderRow: View {
    let reminder: Reminder
    let depth: Int
    let showList: Bool
    let tint: Color
    @Environment(RemindersModel.self) private var model
    @State private var done: Bool?

    var body: some View {
        let completed = done ?? reminder.completed
        HStack(alignment: .top, spacing: 12) {
            Button {
                done = !completed
                Task { await model.setCompleted(reminder, !completed) }
            } label: {
                Image(systemName: completed ? "largecircle.fill.circle" : "circle")
                    .font(.title3)
                    .foregroundStyle(completed ? tint : Palette.ink3)
            }
            .buttonStyle(.plain)
            .ownwingSensory(.success, trigger: done)
            .accessibilityLabel(completed ? t("ios.reminders.mark_open", "Mark as not completed") : t("ios.reminders.mark_done", "Mark as completed"))
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 4) {
                    let marks = ReminderRules.priorityMarks(reminder.priority)
                    if !marks.isEmpty { Text(marks).foregroundStyle(tint).fontWeight(.bold) }
                    Text(reminder.title).foregroundStyle(completed ? Palette.ink3 : Palette.ink)
                }
                if !reminder.notes.isEmpty {
                    Text(reminder.notes).font(.subheadline).foregroundStyle(Palette.ink3).lineLimit(2)
                }
                chips
            }
            Spacer(minLength: 0)
            if reminder.flagged { Image(systemName: "flag.fill").foregroundStyle(Color(hex: SmartList.flagged.color)) }
        }
        .padding(.leading, CGFloat(depth) * 28)
        .contentShape(Rectangle())
        .onTapGesture { model.sheet = .detail(reminder) }
        .swipeActions(edge: .trailing) {
            Button(t("ios.reminders.delete", "Delete"), role: .destructive) { Task { await model.delete(reminder) } }
            Button(reminder.flagged ? t("ios.reminders.unflag", "Unflag") : t("ios.reminders.flag", "Flag")) {
                Task { await model.update(reminder, ReminderPatch(flagged: !reminder.flagged)) { $0.flagged.toggle() } }
            }
            .tint(Color(hex: SmartList.flagged.color))
        }
    }

    @ViewBuilder var chips: some View {
        let due = RemFormat.due(reminder)
        let list = showList ? model.list(reminder.list) : nil
        if due != nil || reminder.repeats || reminder.assignee != nil || list != nil {
            HStack(spacing: 6) {
                if let due {
                    Text(due).foregroundStyle(ReminderRules.overdue(reminder) ? Palette.danger : Palette.ink3)
                }
                if reminder.repeats { Image(systemName: "repeat").foregroundStyle(Palette.ink3) }
                if let a = reminder.assignee {
                    Label(a.display, systemImage: "person.fill").foregroundStyle(Palette.ink3)
                }
                if let list { Text(list.name).foregroundStyle(Color(css: list.color) ?? Palette.ink3) }
            }
            .font(.caption)
        }
    }
}

/// Undo on the right, like the web's toasts.
struct RemindersToast: View {
    let model: RemindersModel
    var body: some View {
        if let text = model.toast {
            HStack(spacing: 12) {
                if model.toastIsError { Image(systemName: "exclamationmark.circle.fill").foregroundStyle(Palette.danger) }
                Text(text).font(.subheadline.weight(.medium)).lineLimit(3)
                if model.undo != nil {
                    Spacer(minLength: 8)
                    Button(t("ios.reminders.undo", "Undo")) { model.runUndo() }.font(.subheadline.weight(.bold))
                }
            }
            .padding(.horizontal, 18).padding(.vertical, 14)
            .glassEffect(.regular, in: Capsule())
            .padding(.horizontal, 16).padding(.bottom, 70)
            .transition(.move(edge: .bottom).combined(with: .opacity))
        }
    }
}

/// The home's list: the iPhone's inset grouped list; on the Mac a full-width list (Reminders' lists as a source
/// list's rows, section headers in small secondary type), never boxed groups.
struct RemindersHomeList<Content: View>: View {
    @ViewBuilder let content: Content
    var body: some View {
        #if os(macOS)
        List { content }.listStyle(.inset)
        #else
        GroupedList { content }
        #endif
    }
}

extension View {
    /// A row that is a button, drawn as the list's row on the Mac (no push-button look); the iPhone's stays.
    @ViewBuilder func macPlainRow() -> some View {
        #if os(macOS)
        buttonStyle(.plain)
        #else
        self
        #endif
    }
}

/// Due dates in the person's language: "Today", "Tomorrow", "12 Dec", with the time when there is one.
enum RemFormat {
    static func string(_ d: Date, _ template: String) -> String {
        let f = DateFormatter()
        f.locale = I18n.locale
        f.setLocalizedDateFormatFromTemplate(template)
        return f.string(from: d)
    }

    static func due(_ r: Reminder, calendar: Calendar = .current) -> String? {
        guard let d = r.dueDate(calendar) else { return nil }
        let day: String
        if calendar.isDateInToday(d) { day = t("ios.reminders.due.today", "Today") }
        else if calendar.isDateInTomorrow(d) { day = t("ios.reminders.due.tomorrow", "Tomorrow") }
        else if calendar.isDateInYesterday(d) { day = t("ios.reminders.due.yesterday", "Yesterday") }
        else { day = string(d, "EEEdMMM") }
        if r.dueIsDay { return day }
        return t("ios.reminders.due.day_time", "{day}, {time}", ["day": day, "time": string(d, "jmm")])
    }
}

#if DEBUG
extension RemindersModel {
    /// once per launch
    static var devRouted = false
    /// the list opens in edit mode (drag handles showing)
    static var devEditing = false

    /// OWNWING_DEV_ROUTE=reminders/<route> (simulator screenshots); `tools/scripts/agent/routes.sh`
    /// lists every route this matcher takes.
    func applyDevRoute(_ r: String) {
        switch r {
        case "today", "scheduled", "flagged", "completed", "all":
            if let s = SmartList(rawValue: r) { path = [.source(.smart(s))] }
        case "settings": path = [.settings]
        case "new-list": sheet = .newList
        case let s where s.hasPrefix("list-"):
            // reminders/list-alex/reminders: a list by its id (a "-edit" tail: with its rows' drag handles showing)
            let editing = s.hasSuffix("-edit")
            Self.devEditing = editing
            path = [.source(.list(String(s.dropFirst(5).dropLast(editing ? 5 : 0))))]
        case "detail", "share":
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(1.5))
                if r == "share" {
                    if let c = allLists.first(where: \.shareable) { sheet = .share(c) }
                    return
                }
                guard let id = defaultList else { return }
                path = [.source(.list(id))]
                await load(.list(id))
                if let first = reminders(.list(id)).value?.first { sheet = .detail(first) }
            }
        default: break
        }
    }
}
#endif

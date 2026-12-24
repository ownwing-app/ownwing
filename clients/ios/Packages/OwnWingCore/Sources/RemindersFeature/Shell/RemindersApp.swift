import SwiftUI
import OwnWingCore
import OwnWingUI
import RemindersCore
import CalendarFeature

/// Reminders, full screen inside OwnWing: Today, Scheduled, Flagged and your lists in the floating bar, with
/// New beside it; Today counts what is done on the wall; a list has completion circles, an empty row to
/// add to and indented subtasks; a reminder opens in a sheet.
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
            Group {
                switch model.place {
                case .smart(let s): ReminderListScreen(source: .smart(s), root: true).id(s)
                case .lists: RemindersHome()
                }
            }
                .roomStack()
                .navigationDestination(for: RemindersRoute.self) { r in
                    Group {
                        switch r {
                        case .source(let s): ReminderListScreen(source: s)
                        case .settings: RemindersSettingsScreen()
                        }
                    }
                    .roomPage()
                }
        }
        .roomBar([SmartList.today, .scheduled, .flagged].map { RoomPlace(RemindersPlace.smart($0), $0.title, symbol: $0.symbol) }
                 + [RoomPlace(RemindersPlace.lists, t("ios.reminders.lists", "Lists"), symbol: "list.bullet")],
                 selection: Binding(get: { model.place }, set: { model.path = []; model.place = $0 })) {
            RoomMain(model.path.isEmpty && model.place == .lists ? t("ios.reminders.add_list", "Add List") : t("ios.reminders.new", "New Reminder")) { model.new() }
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
                case .share(let c): GrantsSheet(api: model.api, calendar: c) { _ in Task { await model.loadLists() } }
                }
            }
            .environment(model)
        }
        .overlay(alignment: .bottom) { RemindersToast(model: model) }
        .animation(OwnWingMotion.everyday, value: model.toast)
        .room(.reminders)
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
        GroupedList {
            Section {
                LazyVGrid(columns: Self.tileColumns, spacing: 12) {
                    ForEach(SmartList.allCases) { s in tile(s) }
                }
                .listRowInsets(.sheet)
                .listRowSeparator(.hidden)
            }
            if let e = model.calendars.error ?? model.counts.error {
                Section { ErrorBanner(e) { Task { await model.refresh() } } }
            }
            ForEach(CalGroups.of(model.calendars.value ?? [], kind: .reminders), id: \.group) { g in
                if !g.calendars.isEmpty {
                    Section(head: Self.title(g.group)) {
                        ForEach(g.calendars) { c in row(c) }
                    }
                }
            }
        }
        .roomTitle(t("ios.reminders.lists", "Lists"))
        .toolbar {
            RoomTool(.topBarLeading) { OwnWingHubButton(.reminders) }
            RoomTool { ModuleAccountMenu { model.path.append(.settings) } }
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

    /// Two tiles a row.
    static var tileColumns: [GridItem] {
        [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)]
    }

    func tile(_ s: SmartList) -> some View {
        Button { model.path.append(.source(.smart(s))) } label: {
            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    Image(systemName: s.symbol).font(.system(size: 20, weight: .semibold)).foregroundStyle(ModuleStyle.reminders.text).frame(height: 28)
                    Spacer()
                    if s != .completed {
                        Text("\(model.counts.value.map(s.count(in:)) ?? 0)").typeface(.title).foregroundStyle(Palette.label).monospacedDigit()
                    }
                }
                Text(s.title).typeface(.label).foregroundStyle(Palette.label)
            }
            .padding(14)
            .background(ModuleStyle.reminders.soft, in: RoundedRectangle(cornerRadius: Metrics.cardRadius))
        }
        .buttonStyle(.plain)
    }

    func row(_ c: CalCalendar) -> some View {
        Button { model.path.append(.source(.list(c.id))) } label: {
            HStack(spacing: 12) {
                IconChip(RemIcons.symbol(c.icon), color: Color(css: c.color))
                VStack(alignment: .leading, spacing: 1) {
                    Text(c.name).font(.callout.weight(.semibold)).foregroundStyle(Palette.label)
                    if c.role != .owner || c.family {
                        Text(c.family ? t("ios.reminders.family_list", "Everyone in the family") : c.owner.display).font(.caption).foregroundStyle(Palette.label2)
                    }
                }
                Spacer()
                Text("\(model.counts.value?.lists[c.id] ?? c.count)").foregroundStyle(Palette.label2).monospacedDigit()
            }
            .contentShape(Rectangle())
        }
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
    /// a place of the floating bar: its large title, the way back to OwnWing and the account menu
    var root = false
    @Environment(RemindersModel.self) private var model
    @State private var newTitle = ""
    @State private var showCompleted = false
    @State private var editMode: EditMode = .inactive
    @FocusState private var adding: Bool

    var body: some View {
        let all = model.reminders(source).value ?? []
        let shown: [Reminder] = {
            if case .smart(.completed) = source { return all }
            return ReminderRules.visible(all, showCompleted: showCompleted)
        }()
        let rows = ReminderRules.ordered(shown)
        let look: ModuleStyle = if case .list(let id) = source { model.color(of: id).room } else { .reminders }
        let today = source == .smart(.today)
        // Today's progress counts what was completed today, which the list itself may no longer hold
        let done = today ? model.doneToday : [], total = all.count + done.count
        let finished = today && total > 0 && all.allSatisfy(\.completed)
        GroupedList {
            if let e = model.reminders(source).error { ErrorBanner(e) { Task { await model.load(source) } } }
            if finished {
                MessageView(.todayDone, title: t("ios.reminders.done.title", "That’s today done"),
                            message: t("ios.reminders.done.text", "{done} of {total}. Nothing left until tomorrow.", ["done": total, "total": total]),
                            action: (t("ios.reminders.done.tomorrow", "See tomorrow"), { model.path = []; model.place = .smart(.scheduled) }))
                    .listRowSeparator(.hidden)
            }
            ForEach(rows, id: \.reminder.id) { row in
                ReminderRow(reminder: row.reminder, depth: row.depth, showList: isSmart, look: look)
                    .moveDisabled(!canReorder || row.depth > 0)
            }
            .onMove { from, to in
                // a reminder moves with its subtasks, so a drop between two of them goes after them
                guard let f = from.first, let ids = ReminderRules.moved(shown, from: f, to: to) else { return }
                Task { await model.reorder(ids) }
            }
            // today's reminders already done, struck through under the open ones
            ForEach(done) { r in ReminderRow(reminder: r, depth: 0, showList: isSmart, look: look) }
            if canAdd {
                HStack(spacing: 12) {
                    Image(systemName: "circle").font(.system(size: 26, weight: .light)).foregroundStyle(Brand.edge)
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
                MessageView(source == .smart(.completed) ? .nothingTicked : .allSorted, title: t("ios.reminders.empty", "No reminders")).listRowInsets(.sheet).listRowSeparator(.hidden)
            }
        }
        .onChange(of: model.asksNew) { if canAdd { adding = true } }
        .environment(\.editMode, $editMode)
        #if DEBUG
        .onAppear { if RemindersModel.devEditing { editMode = .active } }
        #endif
        .roomTitle(model.title(source)) {
            if today, total > 0 {
                DayDone(done: done.count + all.filter(\.completed).count, total: total)
            } else if !isCompletedList, model.reminders(source).value != nil {
                Text(t("ios.reminders.open_count", "{n, plural, =0 {Nothing to do} one {# reminder} other {# reminders}}", ["n": all.filter { !$0.completed }.count])).typeface(.label)
            }
        }
        .toolbar {
            if root { RoomTool(.topBarLeading) { OwnWingHubButton(.reminders) } }
            RoomTool {
                HStack(spacing: 14) {
                    if canReorder && rows.count > 1 { EditButton().typeface(.label) }
                    Menu {
                        if !isCompletedList {
                            Button(showCompleted ? t("ios.reminders.hide_completed", "Hide Completed") : t("ios.reminders.show_completed", "Show Completed"), systemImage: showCompleted ? "eye.slash" : "eye") { showCompleted.toggle() }
                        }
                        if case .list(let id) = source, let c = model.list(id) {
                            if c.role == .owner { Button(t("ios.reminders.list_info", "Show List Info"), systemImage: "info.circle") { model.sheet = .editList(c) } }
                            if c.shareable { Button(t("ios.reminders.share", "Share List"), systemImage: "person.2") { model.sheet = .share(c) } }
                        }
                    } label: { Image(systemName: "ellipsis").frame(minWidth: 30, minHeight: 44) }
                        .accessibilityLabel(t("ios.reminders.more", "More"))
                    if root { ModuleAccountMenu { model.path.append(.settings) } }
                }
            }
        }
        .refreshable { await model.load(source) }
        .task(id: source) {
            await model.load(source)
            if source == .smart(.today) { await model.load(.smart(.completed)) }
        }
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

/// "3 of 7 done" under the title, a bar of the row filled for each.
struct DayDone: View {
    let done: Int
    let total: Int
    var body: some View {
        HStack(spacing: 14) {
            Text(t("ios.reminders.n_done", "{done} of {total} done", ["done": done, "total": total])).typeface(.label).fixedSize()
            if total <= 14 { Steps(done: done, total: total).frame(maxWidth: 220) } else { Meter(Double(done) / Double(total), track: Brand.surface).frame(maxWidth: 220) }
        }
        .accessibilityElement(children: .combine)
    }
}

/// One reminder: its circle, title, notes, chips; a tap opens it, a swipe flags or deletes.
struct ReminderRow: View {
    let reminder: Reminder
    let depth: Int
    let showList: Bool
    /// its list's colours
    let look: ModuleStyle
    @Environment(RemindersModel.self) private var model
    @State private var done: Bool?

    var body: some View {
        let completed = done ?? reminder.completed
        HStack(alignment: .top, spacing: 12) {
            Button {
                done = !completed
                Task { await model.setCompleted(reminder, !completed) }
            } label: {
                ReminderCircle(done: completed, look: look)
            }
            .buttonStyle(.plain)
            .ownwingSensory(.success, trigger: done)
            .accessibilityLabel(completed ? t("ios.reminders.mark_open", "Mark as not completed") : t("ios.reminders.mark_done", "Mark as completed"))
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 4) {
                    let marks = ReminderRules.priorityMarks(reminder.priority)
                    if !marks.isEmpty { Text(marks).foregroundStyle(look.text).fontWeight(.bold) }
                    Text(reminder.title).font(.callout.weight(.semibold)).strikethrough(completed).foregroundStyle(completed ? Palette.label2 : Palette.label)
                }
                if !reminder.notes.isEmpty {
                    Text(reminder.notes).font(.subheadline).foregroundStyle(Palette.label2).lineLimit(2)
                }
                chips
            }
            Spacer(minLength: 0)
            if reminder.flagged { Image(systemName: "flag.fill").foregroundStyle(Palette.label) }
        }
        .padding(.leading, CGFloat(depth) * 28)
        .contentShape(Rectangle())
        .onTapGesture { model.sheet = .detail(reminder) }
        .swipeActions(edge: .trailing) {
            Button(t("ios.reminders.delete", "Delete"), role: .destructive) { Task { await model.delete(reminder) } }
            Button(reminder.flagged ? t("ios.reminders.unflag", "Unflag") : t("ios.reminders.flag", "Flag")) {
                Task { await model.update(reminder, ReminderPatch(flagged: !reminder.flagged)) { $0.flagged.toggle() } }
            }
            .tint(ModuleStyle.reminders.text)
        }
    }

    @ViewBuilder var chips: some View {
        let due = RemFormat.due(reminder)
        let list = showList ? model.list(reminder.list) : nil
        if due != nil || reminder.repeats || reminder.assignee != nil || list != nil {
            HStack(spacing: 6) {
                if let due {
                    Text(due).foregroundStyle(ReminderRules.overdue(reminder) ? Palette.danger : Palette.label2)
                }
                if reminder.repeats { Image(systemName: "repeat").foregroundStyle(Palette.label2) }
                if let a = reminder.assignee {
                    Label(a.display, systemImage: "person.fill").foregroundStyle(Palette.label2)
                }
                if let list { Text(list.name).foregroundStyle(Palette.label2) }
            }
            .font(.footnote)
        }
    }
}

/// A reminder's circle: empty, or its list's paint with a check.
struct ReminderCircle: View {
    let done: Bool
    let look: ModuleStyle
    var body: some View {
        ZStack {
            if done {
                Circle().fill(look.paint)
                Image(systemName: "checkmark").font(.system(size: 12, weight: .bold)).foregroundStyle(look.on)
            } else {
                Circle().strokeBorder(Brand.edge, lineWidth: 2)
            }
        }
        .frame(width: 26, height: 26)
        .contentShape(Circle().inset(by: -9))
    }
}

/// Undo on the right, like the web's toasts.
struct RemindersToast: View {
    let model: RemindersModel
    var body: some View {
        if let text = model.toast {
            ToastBar(text, symbol: model.toastIsError ? "exclamationmark.circle.fill" : nil) {
                if model.undo != nil { Button(t("ios.reminders.undo", "Undo")) { model.runUndo() }.buttonStyle(ToastButtonStyle()) }
            }
            .padding(.horizontal, 14).padding(.bottom, 92)
            .transition(.move(edge: .bottom).combined(with: .opacity))
        }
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
            if let s = SmartList(rawValue: r) { if [.today, .scheduled, .flagged].contains(s) { place = .smart(s) } else { path = [.source(.smart(s))] } }
        case "lists": place = .lists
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

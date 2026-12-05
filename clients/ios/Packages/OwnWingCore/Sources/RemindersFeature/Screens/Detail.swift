import SwiftUI
import OwnWingCore
import OwnWingUI
import RemindersCore
import CalendarFeature

/// A reminder's details, the web's panel: title, notes, URL, due date and time, repeat, flag,
/// priority, who it is for, its list, its subtasks; Delete.
struct ReminderDetail: View {
    let reminder: Reminder
    @Environment(RemindersModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var title: String
    @State private var notes: String
    @State private var url: String
    @State private var hasDate: Bool
    @State private var hasTime: Bool
    @State private var due: Date
    @State private var repeatState: CalRepeatState
    @State private var flagged: Bool
    @State private var priority: Int
    @State private var assignee: String
    @State private var list: String
    @State private var subtasks: [Reminder] = []
    @State private var newSubtask = ""
    @State private var confirmDelete = false
    private let originalRepeat: CalRepeatState

    init(reminder r: Reminder) {
        reminder = r
        _title = State(initialValue: r.title)
        _notes = State(initialValue: r.notes)
        _url = State(initialValue: r.url)
        _hasDate = State(initialValue: r.due != nil)
        _hasTime = State(initialValue: r.due != nil && !r.dueIsDay)
        let d = r.dueDate() ?? Calendar.current.date(bySettingHour: 9, minute: 0, second: 0, of: Date()) ?? Date()
        _due = State(initialValue: d)
        let rs = CalRepeatState(r.repeat ?? r.rrule.flatMap(CalRepeat.init(rrule:)), start: d)
        _repeatState = State(initialValue: rs)
        originalRepeat = rs
        _flagged = State(initialValue: r.flagged)
        _priority = State(initialValue: r.priority)
        _assignee = State(initialValue: r.assignee?.sub ?? "")
        _list = State(initialValue: r.list)
    }

    var writable: Bool { model.list(reminder.list)?.writable ?? false }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(t("ios.reminders.detail.title", "Title"), text: $title)
                    TextField(t("ios.reminders.detail.notes", "Notes"), text: $notes, axis: .vertical).lineLimit(2...8)
                    TextField(t("ios.reminders.detail.url", "URL"), text: $url).keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                }
                Section {
                    Toggle(isOn: $hasDate.animation()) { Label(t("ios.reminders.detail.date", "Date"), systemImage: "calendar") }
                    if hasDate {
                        DatePicker(t("ios.reminders.detail.date", "Date"), selection: $due, displayedComponents: [.date]).datePickerStyle(.graphical)
                    }
                    Toggle(isOn: Binding(get: { hasTime }, set: { hasTime = $0; if $0 { hasDate = true } }).animation()) { Label(t("ios.reminders.detail.time", "Time"), systemImage: "clock") }
                    if hasTime {
                        DatePicker(t("ios.reminders.detail.time", "Time"), selection: $due, displayedComponents: [.hourAndMinute])
                    }
                    if hasDate {
                        RepeatEditor(state: $repeatState, start: due)
                    }
                }
                Section {
                    Toggle(isOn: $flagged) { Label(t("ios.reminders.detail.flag", "Flag"), systemImage: "flag.fill") }
                    Picker(selection: $priority) {
                        ForEach(ReminderRules.priorities, id: \.self) { p in Text(ReminderRules.priorityLabel(p)).tag(p) }
                    } label: { Label(t("ios.reminders.detail.priority", "Priority"), systemImage: "exclamationmark") }
                    Picker(selection: $assignee) {
                        Text(t("ios.reminders.detail.nobody", "Nobody")).tag("")
                        ForEach(model.people) { p in Text(p.display).tag(p.sub) }
                    } label: { Label(t("ios.reminders.detail.assignee", "Assigned to"), systemImage: "person") }
                    Picker(selection: $list) {
                        ForEach(model.writableLists) { c in Text(c.name).tag(c.id) }
                        if !model.writableLists.contains(where: { $0.id == list }), let c = model.list(list) { Text(c.name).tag(c.id) }
                    } label: { Label(t("ios.reminders.detail.list", "List"), systemImage: "list.bullet") }
                    .disabled(reminder.parent != nil)
                }
                if reminder.parent == nil {
                    Section(t("ios.reminders.detail.subtasks", "Subtasks")) {
                        ForEach(subtasks) { s in
                            HStack(spacing: 10) {
                                Button { Task { await model.setCompleted(s, !s.completed); await loadSubtasks() } } label: {
                                    Image(systemName: s.completed ? "largecircle.fill.circle" : "circle").foregroundStyle(s.completed ? RemTokens.accentText : Palette.ink3)
                                }
                                .buttonStyle(.plain)
                                Text(s.title).foregroundStyle(s.completed ? Palette.ink3 : Palette.ink)
                            }
                        }
                        .onDelete { idx in
                            let gone = idx.map { subtasks[$0] }
                            subtasks.remove(atOffsets: idx)
                            Task { for s in gone { await model.delete(s) } }
                        }
                        if writable {
                            TextField(t("ios.reminders.detail.add_subtask", "Add Subtask"), text: $newSubtask)
                                .onSubmit {
                                    let title = newSubtask
                                    newSubtask = ""
                                    Task {
                                        await model.add(title, to: reminder.list, ReminderPatch(parent: .some(reminder.uid)))
                                        await loadSubtasks()
                                    }
                                }
                        }
                    }
                }
                if writable {
                    Section {
                        Button(t("ios.reminders.detail.delete", "Delete Reminder"), role: .destructive) { confirmDelete = true }
                    }
                }
            }
            .disabled(!writable)
            .navigationTitle(t("ios.reminders.detail.heading", "Details"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.reminders.cancel", "Cancel")) { dismiss() } }
                if writable {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(t("ios.reminders.done", "Done")) {
                            let p = patch
                            Task { await model.update(reminder, p) }
                            dismiss()
                        }
                        .disabled(title.trimmingCharacters(in: .whitespaces).isEmpty)
                    }
                }
            }
            .confirmationDialog(t("ios.reminders.detail.delete_q", "Delete this reminder and its subtasks?"), isPresented: $confirmDelete, titleVisibility: .visible) {
                Button(t("ios.reminders.detail.delete", "Delete Reminder"), role: .destructive) {
                    Task { await model.delete(reminder) }
                    dismiss()
                }
            }
            .task { await loadSubtasks() }
        }
    }

    func loadSubtasks() async {
        let all = (try? await model.api.reminders(list: reminder.list)) ?? []
        subtasks = ReminderRules.subtasks(of: reminder, in: all)
    }

    /// Only what changed.
    var patch: ReminderPatch {
        var p = ReminderPatch()
        let r = reminder
        if title != r.title { p.title = title }
        if notes != r.notes { p.notes = notes }
        if url != r.url { p.url = url }
        let newDue: String? = hasDate ? ReminderRules.dueValue(due, withTime: hasTime) : nil
        if newDue != r.due { p.due = .some(newDue); p.allDay = hasDate && !hasTime }
        if repeatState != originalRepeat || (!hasDate && r.rrule != nil) {
            p.rrule = .some(hasDate ? repeatState.rrule : nil)
        }
        if flagged != r.flagged { p.flagged = flagged }
        if priority != r.priority { p.priority = priority }
        if assignee != (r.assignee?.sub ?? "") { p.assignee = .some(assignee.isEmpty ? nil : assignee) }
        if list != r.list { p.list = list }
        return p
    }
}

/// A new list, or a list's info: its name, colour and symbol; for a new one, yours or the family's.
struct ListEditor: View {
    let list: CalCalendar?
    @Environment(RemindersModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var name: String
    @State private var color: String
    @State private var icon: String
    @State private var family = false

    init(list: CalCalendar?) {
        self.list = list
        _name = State(initialValue: list?.name ?? "")
        _color = State(initialValue: list?.color ?? "#0a84ff")
        _icon = State(initialValue: RemTokens.symbol(list?.icon))
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    VStack(spacing: 14) {
                        Image(systemName: icon).font(.system(size: 34, weight: .semibold)).foregroundStyle(.white)
                            .frame(width: 76, height: 76).background(Circle().fill(Color(css: color) ?? RemTokens.accent))
                        TextField(t("ios.reminders.list.name", "List Name"), text: $name)
                            .multilineTextAlignment(.center).font(.title3.weight(.semibold))
                            .padding(10).background(Palette.card2, in: RoundedRectangle(cornerRadius: 10))
                    }
                    .frame(maxWidth: .infinity)
                }
                Section { SwatchPicker(color: $color) }
                Section {
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible()), count: 6), spacing: 12) {
                        ForEach(RemTokens.icons, id: \.self) { s in
                            Button { icon = s } label: {
                                Image(systemName: s).frame(width: 40, height: 40)
                                    .foregroundStyle(icon == s ? Color.white : Palette.ink2)
                                    .background(Circle().fill(icon == s ? (Color(css: color) ?? RemTokens.accent) : Palette.card2))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                if list == nil {
                    Toggle(t("ios.reminders.list.family", "For the whole family"), isOn: $family)
                }
            }
            .navigationTitle(list == nil ? t("ios.reminders.list.new", "New List") : t("ios.reminders.list_info", "Show List Info"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.reminders.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.reminders.done", "Done")) {
                        let n = name.trimmingCharacters(in: .whitespaces)
                        Task {
                            if let list { await model.editList(list, name: n, color: color, icon: icon) } else { await model.createList(name: n, color: color, icon: icon, family: family) }
                        }
                        dismiss()
                    }
                    .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
    }
}

/// Reminders' settings: You and Sign out like every module, and the address for the phone's own
/// apps (CalDAV), the web's page.
struct RemindersSettingsScreen: View {
    @Environment(RemindersModel.self) private var model

    var body: some View {
        List {
            Section { ModuleSettingsYou() }
            if let dav = model.me.value?.dav {
                Section {
                    LabeledContent(t("ios.reminders.settings.dav_url", "Server"), value: dav.url).textSelection(.enabled)
                    LabeledContent(t("ios.reminders.settings.dav_user", "User name"), value: dav.username).textSelection(.enabled)
                } header: {
                    Text(t("ios.reminders.settings.dav", "Other reminders apps"))
                } footer: {
                    Text(t("ios.reminders.settings.dav_note", "Add a CalDAV account with these and an app password from OwnWing ID."))
                }
            }
            Section { ModuleSettingsSignOut() }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(t("ios.reminders.settings.title", "Settings"))
        .task { if model.me.value == nil { await model.loadMe() } }
    }
}

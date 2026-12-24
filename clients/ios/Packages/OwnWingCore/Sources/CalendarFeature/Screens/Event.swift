import SwiftUI
import OwnWingCore
import OwnWingUI
import CalendarCore

/// An event: when, where, how it repeats, alerts, who is invited and their answers, notes; Edit
/// and Delete (asking "This event / All events" for a repeating one); Accept, Maybe, Decline when
/// you are invited.
struct EventDetail: View {
    let event: CalEvent
    @Environment(CalendarModel.self) private var model
    @State private var confirmDelete = false

    var body: some View {
        let cal = model.cal
        let calendar = model.calendar(event.calendar)
        GroupedList {
            Section {
                VStack(alignment: .leading, spacing: 6) {
                    Text(event.title.isEmpty ? t("ios.calendar.untitled", "New event") : event.title)
                        .typeface(.title).foregroundStyle(Palette.label)
                    if !event.location.isEmpty { Text(event.location).foregroundStyle(Brand.ink2) }
                    Text(CalFormat.day(event.startDate(cal))).foregroundStyle(Brand.ink2)
                    Text(CalFormat.when(event, cal: cal)).foregroundStyle(Brand.ink2)
                    if event.repeats {
                        Label(CalRepeatState(event.repeat ?? event.rrule.flatMap(CalRepeat.init(rrule:)), start: event.startDate(cal), calendar: cal).summary, systemImage: "repeat")
                            .font(.subheadline).foregroundStyle(Palette.label2)
                    }
                }
                .padding(.vertical, 4)
            }
            if let calendar {
                Section {
                    HStack {
                        Text(t("ios.calendar.event.calendar", "Calendar"))
                        Spacer()
                        Circle().fill(model.color(event)).frame(width: 10, height: 10)
                        Text(calendar.name).foregroundStyle(Palette.label2)
                    }
                    if !event.alerts.isEmpty {
                        HStack(alignment: .top) {
                            Text(t("ios.calendar.event.alerts", "Alerts"))
                            Spacer()
                            VStack(alignment: .trailing) {
                                ForEach(event.alerts, id: \.self) { a in Text(CalAlerts.label(a.before)).foregroundStyle(Palette.label2) }
                            }
                        }
                    }
                    if !event.busy {
                        HStack { Text(t("ios.calendar.event.show_as", "Show as")); Spacer(); Text(t("ios.calendar.event.free", "Free")).foregroundStyle(Palette.label2) }
                    }
                }
            }
            if event.myStatus != nil {
                Section(head: t("ios.calendar.event.your_answer", "Your answer")) {
                    AnswerButtons(event: event)
                }
            }
            if !event.attendees.isEmpty {
                Section(head: t("ios.calendar.event.invitees", "Invitees")) {
                    if let o = event.organizer {
                        HStack { Text(o.display); Spacer(); Text(t("ios.calendar.event.organizer", "Organizer")).foregroundStyle(Palette.label2) }
                    }
                    ForEach(event.attendees) { a in
                        HStack {
                            Text(a.name)
                            Spacer()
                            Text(Self.status(a.status)).foregroundStyle(a.status == .declined ? Palette.danger : Palette.label2)
                        }
                    }
                }
            }
            if !event.notes.isEmpty {
                Section(head: t("ios.calendar.event.notes", "Notes")) { Text(event.notes).textSelection(.enabled) }
            }
            if !event.url.isEmpty, let u = URL(string: event.url) {
                Section(head: t("ios.calendar.event.url", "URL")) { Link(event.url, destination: u) }
            }
            if !event.readonly && (calendar?.writable ?? false) {
                Section {
                    Button(t("ios.calendar.event.delete", "Delete Event"), role: .destructive) { confirmDelete = true }.foregroundStyle(Palette.danger)
                }
            }
        }
        .navigationTitle(t("ios.calendar.event.title", "Event"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if !event.readonly && (calendar?.writable ?? false) {
                RoomTool { Button(t("ios.calendar.edit", "Edit")) { model.edit(event) }.typeface(.label) }
            }
        }
        .confirmationDialog(t("ios.calendar.event.delete_q", "Delete this event?"), isPresented: $confirmDelete, titleVisibility: .visible) {
            Button(t("ios.calendar.event.delete", "Delete Event"), role: .destructive) { model.delete(event) }
        }
    }

    static func status(_ s: CalStatus) -> String {
        switch s {
        case .accepted: t("ios.calendar.status.accepted", "Going")
        case .declined: t("ios.calendar.status.declined", "Not going")
        case .tentative: t("ios.calendar.status.tentative", "Maybe")
        case .needsAction, .other: t("ios.calendar.status.waiting", "No answer yet")
        }
    }
}

/// Accept, Maybe, Decline (an invitation, and an event you're invited to).
struct AnswerButtons: View {
    let event: CalEvent
    @Environment(CalendarModel.self) private var model

    var body: some View {
        HStack(spacing: 8) {
            answer(.accepted, t("ios.calendar.answer.accept", "Accept"))
            answer(.tentative, t("ios.calendar.answer.maybe", "Maybe"))
            answer(.declined, t("ios.calendar.answer.decline", "Decline"))
        }
    }

    func answer(_ s: CalStatus, _ label: String) -> some View {
        Button { Task { await model.answer(event, s) } } label: {
            Text(label).frame(maxWidth: .infinity)
        }
        .buttonStyle(.room(event.myStatus == s ? .main : .quiet, wide: true, small: true))
        .accessibilityAddTraits(event.myStatus == s ? .isSelected : [])
    }
}

/// New event, or a change: title, location, all-day, start and end, repeat, alerts, calendar,
/// invitees, show as busy, URL, notes. A repeating one asks "This event / All events" on Save.
struct EventEditor: View {
    @State var draft: CalEventDraft
    let original: CalEvent?
    @Environment(CalendarModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var saving = false

    init(draft: CalEventDraft, original: CalEvent?) {
        _draft = State(initialValue: draft)
        self.original = original
    }

    var body: some View {
        NavigationStack {
            ScrollViewReader { proxy in
            GroupedList {
                Section {
                    TextField(t("ios.calendar.editor.title", "Title"), text: $draft.title)
                    TextField(t("ios.calendar.editor.location", "Location"), text: $draft.location)
                }
                Section {
                    Toggle(t("ios.calendar.editor.all_day", "All-day"), isOn: $draft.allDay)
                    DatePicker(t("ios.calendar.editor.starts", "Starts"), selection: $draft.start, displayedComponents: draft.allDay ? [.date] : [.date, .hourAndMinute])
                        .onChange(of: draft.start) { old, new in
                            // the end follows the start, keeping the length
                            draft.end = draft.end.addingTimeInterval(new.timeIntervalSince(old))
                        }
                    DatePicker(t("ios.calendar.editor.ends", "Ends"), selection: $draft.end, in: draft.start..., displayedComponents: draft.allDay ? [.date] : [.date, .hourAndMinute])
                }
                Section {
                    RepeatEditor(state: $draft.repeatState, start: draft.start)
                }
                Section {
                    AlertsEditor(alerts: $draft.alerts, allDay: draft.allDay)
                }
                Section {
                    Picker(t("ios.calendar.editor.calendar", "Calendar"), selection: $draft.calendar) {
                        ForEach(pickable) { c in
                            Label { Text(c.name) } icon: { Image(systemName: "circle.fill").foregroundStyle(Color(css: c.color) ?? Palette.label2) }.tag(c.id)
                        }
                    }
                    NavigationLink {
                        InviteesEditor(selected: $draft.attendees)
                    } label: {
                        HStack {
                            Text(t("ios.calendar.editor.invitees", "Invitees"))
                            Spacer()
                            Text(draft.attendees.isEmpty ? t("ios.calendar.editor.none", "None") : t("ios.calendar.editor.people_n", "{n, plural, one {# person} other {# people}}", ["n": draft.attendees.count]))
                                .foregroundStyle(Palette.label2)
                        }
                    }
                }
                if !draft.allDay && !draft.attendees.isEmpty {
                    Section(head: t("ios.calendar.freebusy.title", "When everyone is free")) {
                        FreeBusyRows(start: draft.start, end: draft.end, attendees: draft.attendees)
                    }
                    .id("freebusy")
                }
                Section {
                    Toggle(t("ios.calendar.editor.busy", "Show as busy"), isOn: $draft.busy)
                }
                Section {
                    TextField(t("ios.calendar.editor.url", "URL"), text: $draft.url).keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                    TextField(t("ios.calendar.editor.notes", "Notes"), text: $draft.notes, axis: .vertical).lineLimit(3...10)
                }
            }
            #if DEBUG
            .task {
                guard CalendarModel.devDrag == "freebusy" else { return }
                try? await Task.sleep(for: .seconds(1.2))
                proxy.scrollTo("freebusy", anchor: .center)
            }
            #endif
            }
            .navigationTitle(original == nil ? t("ios.calendar.editor.new", "New Event") : t("ios.calendar.editor.edit", "Edit Event"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.calendar.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(original == nil ? t("ios.calendar.add", "Add") : t("ios.calendar.save", "Save")) {
                        saving = true
                        Task {
                            if await model.save(draft, original: original) { dismiss() }
                            saving = false
                        }
                    }
                    .disabled(!draft.valid || saving)
                }
            }
            .modifier(ScopeDialog(model: model, enabled: true))
        }
    }

    /// Calendars it can go in (and the one it is in, even read-only, so the picker shows it).
    var pickable: [CalCalendar] {
        var list = model.writableCalendars
        if let c = model.calendar(draft.calendar), !list.contains(where: { $0.id == c.id }) { list.insert(c, at: 0) }
        return list
    }
}

/// Never, every day … custom; the days of a weekly rule; how it ends (Reminders' editor uses it too).
public struct RepeatEditor: View {
    @Binding var state: CalRepeatState
    let start: Date
    @Environment(\.room) private var room

    public init(state: Binding<CalRepeatState>, start: Date) {
        _state = state
        self.start = start
    }

    public var body: some View {
        Picker(t("ios.calendar.repeat.label", "Repeat"), selection: $state.kind) {
            ForEach(CalRepeatState.Kind.allCases, id: \.self) { k in Text(CalRepeatState.label(k)).tag(k) }
        }
        if state.kind == .custom {
            Stepper(value: $state.interval, in: 1...999) {
                Text(t("ios.calendar.repeat.every_n", "Every {n} {unit}", ["n": state.interval, "unit": CalRepeatState.unit(state.freq, state.interval)]))
            }
            Picker(t("ios.calendar.repeat.frequency", "Frequency"), selection: $state.freq) {
                ForEach(CalFreq.editable, id: \.self) { f in Text(CalRepeatState.unit(f, 2)).tag(f) }
            }
        }
        if state.showsDays {
            HStack(spacing: 6) {
                ForEach(Self.weekOrder, id: \.self) { code in
                    let on = state.byDay.contains(code)
                    Button { state.toggle(day: code) } label: {
                        Text(Self.dayLetter(code)).font(.footnote.weight(.semibold))
                            .frame(maxWidth: .infinity, minHeight: 32)
                            .foregroundStyle(on ? room.on : Palette.label)
                            .background(Circle().fill(on ? room.paint : Palette.card2))
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        if state.kind != .none {
            Picker(t("ios.calendar.repeat.end", "End Repeat"), selection: $state.end) {
                Text(t("ios.calendar.repeat.never", "Never")).tag(CalRepeatState.End.never)
                Text(t("ios.calendar.repeat.on_date", "On Date")).tag(CalRepeatState.End.on)
                Text(t("ios.calendar.repeat.after", "After")).tag(CalRepeatState.End.after)
            }
            if state.end == .on {
                DatePicker(t("ios.calendar.repeat.until", "Until"), selection: Binding(
                    get: { CalDates.day(state.until) ?? start },
                    set: { state.until = CalDates.day($0) }
                ), in: start..., displayedComponents: [.date])
            }
            if state.end == .after {
                Stepper(value: $state.count, in: 1...999) {
                    Text(t("ios.calendar.repeat.times", "{n, plural, one {# time} other {# times}}", ["n": state.count]))
                }
            }
        }
    }

    static var weekOrder: [String] {
        let first = Calendar.current.firstWeekday - 1
        return (0..<7).map { CalRepeatState.days[(first + $0) % 7] }
    }

    static func dayLetter(_ code: String) -> String {
        guard let i = CalRepeatState.days.firstIndex(of: code) else { return code }
        let symbols = { () -> [String] in
            let f = DateFormatter()
            f.locale = I18n.locale
            return f.veryShortStandaloneWeekdaySymbols ?? f.veryShortWeekdaySymbols
        }()
        return i < symbols.count ? symbols[i] : code
    }
}

/// Alerts: up to two, from the web's choices.
struct AlertsEditor: View {
    @Binding var alerts: [Int]
    let allDay: Bool

    var body: some View {
        ForEach(0..<min(2, alerts.count + 1), id: \.self) { i in
            Picker(i == 0 ? t("ios.calendar.alert.label", "Alert") : t("ios.calendar.alert.second", "Second Alert"), selection: Binding(
                get: { i < alerts.count ? alerts[i] : -1 },
                set: { v in
                    if v < 0 { if i < alerts.count { alerts.remove(at: i) } } else if i < alerts.count { alerts[i] = v } else { alerts.append(v) }
                }
            )) {
                Text(t("ios.calendar.alert.none", "None")).tag(-1)
                ForEach(allDay ? CalAlerts.allDayChoices : CalAlerts.choices, id: \.self) { s in Text(CalAlerts.label(s)).tag(s) }
            }
        }
    }
}

/// Who to invite: the people of the household who use Calendar (`/api/people`), with whether
/// each is free then.
struct InviteesEditor: View {
    @Binding var selected: [String]
    @Environment(CalendarModel.self) private var model

    var body: some View {
        GroupedList {
            let me = model.me.value?.person.sub
            ForEach(model.people.filter { $0.sub != me }) { p in
                Button {
                    if let i = selected.firstIndex(of: p.sub) { selected.remove(at: i) } else { selected.append(p.sub) }
                } label: {
                    HStack {
                        OwnWingAvatar(name: p.display, size: 32)
                        Text(p.display).foregroundStyle(Palette.label)
                        Spacer()
                        if selected.contains(p.sub) { Image(systemName: "checkmark").foregroundStyle(ModuleStyle.calendar.text) }
                    }
                }
            }
            if model.people.count <= 1 {
                Text(t("ios.calendar.invitees.empty", "No one else in your household uses Calendar yet.")).foregroundStyle(Palette.label2)
            }
        }
        .navigationTitle(t("ios.calendar.editor.invitees", "Invitees"))
        .navigationBarTitleDisplayMode(.inline)
        .task { await model.loadPeople() }
    }
}

/// Who is free when, under the invitees: a row for you and one for each person invited, over the
/// day of the event (07:00 to 22:00), busy stretches filled and the event's own time outlined,
/// "Busy then" or "Free" at the end (the web's `calendar/FreeBusy.tsx`, `GET /api/freebusy`; titles
/// never leave the server, only when each person is busy).
struct FreeBusyRows: View {
    let start: Date
    let end: Date
    let attendees: [String]
    @Environment(CalendarModel.self) private var model
    @State private var answer: [CalFreeBusy.Person] = []

    private var people: [CalPerson] {
        let me = model.me.value?.person
        let others = model.people.filter { p in p.sub != me?.sub && attendees.contains(p.sub) }
        return (me.map { [CalPerson(sub: $0.sub, username: $0.username, name: $0.name)] } ?? []) + others
    }

    /// reload when the day or the people change (not on every minute of the event)
    private var key: String { "\(CalDates.day(model.cal.startOfDay(for: start), calendar: model.cal))|\(people.map(\.sub).joined(separator: ","))" }

    var body: some View {
        let cal = model.cal
        let day = cal.startOfDay(for: start)
        VStack(spacing: 8) {
            HStack(spacing: 8) {
                Color.clear.frame(width: 24)
                GeometryReader { g in
                    ForEach([CalFreeBusyRow.from, 12, 18, CalFreeBusyRow.to], id: \.self) { h in
                        let f = Double(h - CalFreeBusyRow.from) / Double(CalFreeBusyRow.to - CalFreeBusyRow.from)
                        Text(String(format: "%02d:00", h)).font(.system(size: 9)).monospacedDigit().foregroundStyle(Palette.label2)
                            .fixedSize()
                            .position(x: min(max(g.size.width * f, 14), g.size.width - 14), y: 6)
                    }
                }
                .frame(height: 12)
                Color.clear.frame(width: 62)
            }
            ForEach(people) { p in
                let busy = answer.first { $0.sub == p.sub }?.busy ?? []
                let clash = CalFreeBusyRow.clashes(busy, start: start, end: end)
                HStack(spacing: 8) {
                    OwnWingAvatar(name: p.display, size: 24)
                    GeometryReader { g in
                        ZStack(alignment: .leading) {
                            RoundedRectangle(cornerRadius: 4).fill(Palette.card2)
                            ForEach(Array(busy.enumerated()), id: \.offset) { _, b in
                                if let bs = CalDates.moment(b.start), let be = CalDates.moment(b.end) {
                                    let r = CalFreeBusyRow.bar(start: bs, end: be, day: day, calendar: cal)
                                    RoundedRectangle(cornerRadius: 3).fill(Palette.label2.opacity(0.55))
                                        .frame(width: g.size.width * r.width).offset(x: g.size.width * r.offset)
                                }
                            }
                            let r = CalFreeBusyRow.bar(start: start, end: end, day: day, calendar: cal)
                            RoundedRectangle(cornerRadius: 3).stroke(ModuleStyle.calendar.paint, lineWidth: 1.5)
                                .frame(width: g.size.width * r.width).offset(x: g.size.width * r.offset)
                        }
                    }
                    .frame(height: 18)
                    Text(clash ? t("ios.calendar.freebusy.busy", "Busy then") : t("ios.calendar.freebusy.free", "Free"))
                        .font(.caption).foregroundStyle(clash ? Palette.danger : Palette.label2)
                        .frame(width: 62, alignment: .trailing)
                }
                .accessibilityElement(children: .combine)
                .accessibilityLabel("\(p.display), \(clash ? t("ios.calendar.freebusy.busy", "Busy then") : t("ios.calendar.freebusy.free", "Free"))")
            }
        }
        .padding(.vertical, 4)
        .task(id: key) {
            let subs = people.map(\.sub)
            guard !subs.isEmpty else { return }
            let day = cal.startOfDay(for: start)
            let to = cal.date(byAdding: .day, value: 1, to: day) ?? day.addingTimeInterval(86400)
            answer = (try? await model.api.freeBusy(day..<to, people: subs)) ?? answer
        }
    }

    private var cal: Calendar { model.cal }
}

import SwiftUI
import OwnWingCore
import OwnWingUI
import CalendarCore
import UniformTypeIdentifiers

/// The calendars, in the web's groups (My calendars, Family, Shared with me, Subscriptions,
/// Other): show or hide each, its colour, rename, share, delete or leave; new calendar, subscribe.
struct CalendarsSheet: View {
    @Environment(CalendarModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var renaming: CalCalendar?
    @State private var newName = ""
    @State private var deleting: CalCalendar?
    /// the calendar a picked .ics goes into / the one being exported
    @State private var importing: CalCalendar?
    @State private var exporting: ICSDocument?
    @State private var exportName = ""
    @State private var notice: String?

    var body: some View {
        NavigationStack {
            List {
                ForEach(CalGroups.of(model.calendarList, kind: .events), id: \.group) { g in
                    if !g.calendars.isEmpty {
                        Section(Self.title(g.group)) {
                            ForEach(g.calendars) { c in row(c) }
                        }
                    }
                }
            }
            .navigationTitle(t("ios.calendar.calendars", "Calendars"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(t("ios.calendar.done", "Done")) { dismiss() } }
                ToolbarItem(placement: .topBarLeading) {
                    Menu {
                        Button(t("ios.calendar.new_calendar", "New Calendar"), systemImage: "plus") { model.sheet = .newCalendar }
                        Button(t("ios.calendar.subscribe", "Add Subscription"), systemImage: "link") { model.sheet = .subscribe }
                    } label: { Image(systemName: "plus") }
                }
            }
            .fileImporter(isPresented: Binding(get: { importing != nil }, set: { if !$0 { importing = nil } }), allowedContentTypes: Self.icsTypes) { result in
                if let c = importing { Task { await importFile(result, into: c) } }
                importing = nil
            }
            .fileExporter(isPresented: Binding(get: { exporting != nil }, set: { if !$0 { exporting = nil } }), document: exporting, contentType: .calendarEvent, defaultFilename: exportName) { result in
                if case .failure(let e) = result { notice = Loadable<Int>.apiError(e).localizedDescription }
                exporting = nil
            }
            .alert(notice ?? "", isPresented: Binding(get: { notice != nil }, set: { if !$0 { notice = nil } })) {
                Button(t("ios.calendar.done", "Done"), role: .cancel) {}
            }
            .alert(t("ios.calendar.rename", "Rename"), isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
                TextField(t("ios.calendar.name", "Name"), text: $newName)
                Button(t("ios.calendar.cancel", "Cancel"), role: .cancel) {}
                Button(t("ios.calendar.save", "Save")) { if let c = renaming { Task { await model.rename(c, newName) } } }
            }
            .confirmationDialog(deleting.map { $0.isSubscription ? t("ios.calendar.unsubscribe_q", "Unsubscribe from “{name}”?", ["name": $0.name]) : $0.role == .owner ? t("ios.calendar.delete_q", "Delete “{name}” and its events?", ["name": $0.name]) : t("ios.calendar.leave_q", "Leave “{name}”?", ["name": $0.name]) } ?? "",
                                isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible) {
                if let c = deleting {
                    Button(c.isSubscription ? t("ios.calendar.unsubscribe", "Unsubscribe") : c.role == .owner ? t("ios.calendar.delete", "Delete") : t("ios.calendar.leave", "Leave"), role: .destructive) { Task { await model.deleteCalendar(c) } }
                }
            } message: {
                if deleting?.isSubscription == true { Text(t("ios.calendar.unsubscribe_body", "Its events leave your calendar. You can subscribe again with its address.")) }
            }
        }
    }

    static let icsTypes: [UTType] = [.calendarEvent, UTType(filenameExtension: "ics")].compactMap { $0 }

    /// Reads a picked .ics from Files and sends it to the calendar (`POST …/import`, as the web does).
    func importFile(_ result: Result<URL, Error>, into c: CalCalendar) async {
        do {
            let url = try result.get()
            let access = url.startAccessingSecurityScopedResource()
            defer { if access { url.stopAccessingSecurityScopedResource() } }
            let r = try await model.api.importICS(try Data(contentsOf: url), into: c.id)
            Haptics.success()
            notice = t("ios.calendar.imported", "{imported, plural, one {# event imported} other {# events imported}}{skipped, plural, =0 {} one {, # skipped} other {, # skipped}}", ["imported": r.imported, "skipped": r.skipped])
            await model.refresh()
        } catch { notice = Loadable<Int>.apiError(error).localizedDescription }
    }

    /// The whole calendar as one .ics, saved through Files.
    func export(_ c: CalCalendar) async {
        do {
            let data = try await model.api.export(c.id)
            exportName = c.name
            exporting = ICSDocument(data: data)
        } catch { notice = Loadable<Int>.apiError(error).localizedDescription }
    }

    static func title(_ g: CalGroups.Group) -> String {
        switch g {
        case .mine: t("ios.calendar.group.mine", "My calendars")
        case .family: t("ios.calendar.group.family", "Family")
        case .shared: t("ios.calendar.group.shared", "Shared with me")
        case .subscriptions: t("ios.calendar.group.subscriptions", "Subscriptions")
        case .other: t("ios.calendar.group.other", "Other")
        }
    }

    func row(_ c: CalCalendar) -> some View {
        HStack(spacing: 12) {
            Button { Task { await model.setHidden(c, !c.hidden) } } label: {
                Image(systemName: c.hidden ? "circle" : "checkmark.circle.fill")
                    .font(.title3)
                    .foregroundStyle(Color(css: c.color) ?? Palette.ink3)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(c.hidden ? t("ios.calendar.show", "Show") : t("ios.calendar.hide", "Hide"))
            VStack(alignment: .leading, spacing: 2) {
                Text(c.name).foregroundStyle(Palette.ink)
                if c.role != .owner || c.family {
                    Text(c.family ? t("ios.calendar.family_owner", "Everyone in the family") : c.owner.display).font(.caption).foregroundStyle(Palette.ink3)
                } else if !c.grants.isEmpty {
                    Text(t("ios.calendar.shared_n", "{n, plural, one {Shared with # person} other {Shared with # people}}", ["n": c.grants.count])).font(.caption).foregroundStyle(Palette.ink3)
                }
            }
            Spacer()
            Menu {
                if c.role == .owner && (c.source == .local || c.source == .subscription) {
                    Button(t("ios.calendar.rename", "Rename"), systemImage: "pencil") { newName = c.name; renaming = c }
                    Menu(t("ios.calendar.color", "Colour")) {
                        ForEach(CalSwatches.all, id: \.self) { hex in
                            Button { Task { await model.recolor(c, hex) } } label: {
                                Label { Text(hex) } icon: { Image(systemName: "circle.fill").foregroundStyle(Color(css: hex) ?? .gray) }
                            }
                        }
                    }
                }
                if c.shareable {
                    Button(t("ios.calendar.share", "Share"), systemImage: "person.2") { model.sheet = .share(c) }
                }
                if c.source == .local || c.source == .family || c.isSubscription {
                    Button(t("ios.calendar.export", "Export (.ics)"), systemImage: "square.and.arrow.up") { Task { await export(c) } }
                }
                if (c.source == .local || c.source == .family) && c.writable && c.kind == .events {
                    Button(t("ios.calendar.import", "Import a file…"), systemImage: "square.and.arrow.down") { importing = c }
                }
                if c.isSubscription {
                    Button(t("ios.calendar.refresh", "Refresh"), systemImage: "arrow.clockwise") {
                        Task { do { _ = try await model.api.refresh(c.id); await model.refresh() } catch { model.fail(error) } }
                    }
                }
                if c.source == .local || c.source == .subscription || (c.source == .family && c.role == .owner) {
                    Button(c.role == .owner ? t("ios.calendar.delete", "Delete") : t("ios.calendar.leave", "Leave"), systemImage: "trash", role: .destructive) { deleting = c }
                }
            } label: {
                Image(systemName: "ellipsis.circle").foregroundStyle(Palette.ink3)
            }
        }
    }
}

/// A calendar as the file it is saved to (`text/calendar`).
struct ICSDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.calendarEvent] }
    var data: Data
    init(data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }
}

/// Share a calendar or list: each person in the household, or the whole family, as a viewer or
/// an editor (`PUT …/grants`, the owner only). Reminders' lists use it too.
public struct GrantsSheet: View {
    let api: CalendarAPI
    let calendar: CalCalendar
    let accent: Color
    let saved: (CalCalendar) -> Void
    @State private var grants: [CalGrant]
    @State private var people: [CalPerson] = []
    @State private var me: String?
    @State private var error: String?
    @State private var saving = false
    @Environment(\.dismiss) private var dismiss

    public init(api: CalendarAPI, calendar: CalCalendar, accent: Color, saved: @escaping (CalCalendar) -> Void) {
        self.api = api; self.calendar = calendar; self.accent = accent; self.saved = saved
        _grants = State(initialValue: calendar.grants)
    }

    public var body: some View {
        NavigationStack {
            List {
                Section {
                    roleRow(name: t("ios.calendar.share.family", "Everyone in the family"), symbol: "house", grantee: .family)
                } footer: {
                    Text(t("ios.calendar.share.family_note", "Everyone in your household sees it, now and later."))
                }
                Section(t("ios.calendar.share.people", "People")) {
                    ForEach(people.filter { $0.sub != me && $0.sub != calendar.owner.sub }) { p in
                        roleRow(name: p.display, symbol: nil, grantee: .init(kind: "person", sub: p.sub), person: p)
                    }
                    if people.filter({ $0.sub != me && $0.sub != calendar.owner.sub }).isEmpty {
                        Text(t("ios.calendar.share.nobody", "No one else in your household has opened Calendar or Reminders yet.")).foregroundStyle(Palette.ink3)
                    }
                }
                if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
            }
            .navigationTitle(t("ios.calendar.share.title", "Share “{name}”", ["name": calendar.name]))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.calendar.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.calendar.save", "Save")) {
                        saving = true
                        Task {
                            do {
                                let c = try await api.setGrants(calendar.id, grants)
                                saved(c)
                                dismiss()
                            } catch { self.error = Loadable<Int>.apiError(error).localizedDescription }
                            saving = false
                        }
                    }
                    .disabled(saving || grants == calendar.grants)
                }
            }
            .tint(accent)
            .task {
                people = (try? await api.people()) ?? []
                me = try? await api.me().person.sub
            }
        }
    }

    func role(of g: CalGrant.Grantee) -> CalRole? { grants.first { $0.grantee == g }?.role }

    func set(_ g: CalGrant.Grantee, _ r: CalRole?) {
        grants.removeAll { $0.grantee == g }
        if let r { grants.append(CalGrant(grantee: g, role: r)) }
    }

    func roleRow(name: String, symbol: String?, grantee: CalGrant.Grantee, person: CalPerson? = nil) -> some View {
        HStack(spacing: 12) {
            if let person {
                OwnWingAvatar(name: person.display, seed: person.sub, size: 32)
            } else if let symbol {
                IconChip(symbol, color: accent)
            }
            Text(name)
            Spacer()
            Picker(name, selection: Binding(get: { role(of: grantee)?.rawValue ?? "" }, set: { set(grantee, CalRole(rawValue: $0)) })) {
                Text(t("ios.calendar.share.none", "Not shared")).tag("")
                Text(t("ios.calendar.share.viewer", "Can view")).tag(CalRole.viewer.rawValue)
                Text(t("ios.calendar.share.editor", "Can edit")).tag(CalRole.editor.rawValue)
            }
            .labelsHidden()
        }
    }
}

struct ShareCalendarSheet: View {
    let calendar: CalCalendar
    @Environment(CalendarModel.self) private var model
    var body: some View {
        GrantsSheet(api: model.api, calendar: calendar, accent: CalTokens.accent) { _ in Task { await model.loadCalendars() } }
    }
}

/// A new calendar: a name, a colour, yours or the family's.
struct NewCalendarSheet: View {
    @Environment(CalendarModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var color = CalSwatches.all[5]
    @State private var family = false

    var body: some View {
        NavigationStack {
            Form {
                TextField(t("ios.calendar.name", "Name"), text: $name)
                SwatchPicker(color: $color)
                Toggle(t("ios.calendar.new.family", "For the whole family"), isOn: $family)
            }
            .navigationTitle(t("ios.calendar.new_calendar", "New Calendar"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.calendar.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.calendar.add", "Add")) {
                        Task {
                            do {
                                _ = try await model.api.createCalendar(name: name.trimmingCharacters(in: .whitespaces), color: color, kind: .events, family: family)
                                await model.loadCalendars()
                                dismiss()
                            } catch { model.fail(error) }
                        }
                    }
                    .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
    }
}

/// The swatches as a row of circles.
public struct SwatchPicker: View {
    @Binding var color: String
    public init(color: Binding<String>) { _color = color }
    public var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 10) {
                ForEach(CalSwatches.all, id: \.self) { hex in
                    Button { color = hex } label: {
                        Circle().fill(Color(css: hex) ?? .gray).frame(width: 30, height: 30)
                            .overlay { if color == hex { Image(systemName: "checkmark").font(.caption.weight(.bold)).foregroundStyle(.white) } }
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(hex)
                }
            }
            .padding(.vertical, 4)
        }
    }
}

/// Subscribe to a calendar on the web (an .ics or webcal:// address).
struct SubscribeSheet: View {
    @Environment(CalendarModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var url = ""
    @State private var name = ""
    @State private var busy = false

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("webcal://…", text: $url).keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                    TextField(t("ios.calendar.name_optional", "Name (optional)"), text: $name)
                } footer: {
                    Text(t("ios.calendar.subscribe.note", "Calendar fetches it now and then; its events can't be changed here."))
                }
            }
            .navigationTitle(t("ios.calendar.subscribe", "Add Subscription"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.calendar.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.calendar.subscribe.go", "Subscribe")) {
                        busy = true
                        Task {
                            do {
                                _ = try await model.api.subscribe(url: url.trimmingCharacters(in: .whitespaces), name: name)
                                await model.refresh()
                                dismiss()
                            } catch { model.fail(error) }
                            busy = false
                        }
                    }
                    .disabled(busy || url.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
    }
}

/// Events you're invited to and haven't answered, each with Accept, Maybe, Decline.
struct InvitationsScreen: View {
    @Environment(CalendarModel.self) private var model

    var body: some View {
        List {
            let list = model.invitations.value ?? []
            if list.isEmpty && !model.invitations.isLoading {
                MessageView(symbol: "envelope.open", title: t("ios.calendar.invitations.empty", "No invitations"), message: t("ios.calendar.invitations.empty_note", "When someone invites you, it shows here."))
                    .listRowBackground(Color.clear)
            }
            ForEach(list, id: \.key) { e in
                Section {
                    Button { model.path.append(.event(e)) } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(e.title).font(.headline).foregroundStyle(Palette.ink)
                            Text("\(CalFormat.day(e.startDate(model.cal))) · \(CalFormat.when(e, cal: model.cal))").font(.subheadline).foregroundStyle(Palette.ink3)
                            if let o = e.organizer { Text(t("ios.calendar.invitations.from", "From {name}", ["name": o.display])).font(.subheadline).foregroundStyle(Palette.ink3) }
                        }
                    }
                    AnswerButtons(event: e)
                }
            }
            if let err = model.invitations.error { ErrorBanner(err) { Task { await model.loadInvitations() } } }
        }
        .navigationTitle(t("ios.calendar.invitations", "Invitations"))
        .refreshable { await model.loadInvitations() }
        .task { await model.loadInvitations() }
    }
}

/// Calendar's settings, the web's: the holidays shown, birthdays, the week's first day; the
/// calendar address for the phone's own apps (CalDAV); You and Sign out like every module.
struct CalendarSettingsScreen: View {
    @Environment(CalendarModel.self) private var model

    var body: some View {
        List {
            Section { ModuleSettingsYou() }
            Section {
                Picker(t("ios.calendar.settings.holidays", "Holidays"), selection: Binding(get: { model.settings.holidays ?? "" }, set: { v in Task { await model.saveSettings(holidays: .some(v.isEmpty ? nil : v)) } })) {
                    Text(t("ios.calendar.settings.none", "None")).tag("")
                    ForEach(model.countries) { c in Text(c.name).tag(c.code) }
                    if let h = model.settings.holidays, !model.countries.contains(where: { $0.code == h }) { Text(h).tag(h) }
                }
                Toggle(t("ios.calendar.settings.birthdays", "Birthdays"), isOn: Binding(get: { model.settings.birthdays }, set: { v in Task { await model.saveSettings(birthdays: v) } }))
                Picker(t("ios.calendar.settings.week_start", "Start week on"), selection: Binding(get: { model.settings.weekStart ?? -1 }, set: { v in Task { await model.saveSettings(weekStart: .some(v < 0 ? nil : v)) } })) {
                    Text(t("ios.calendar.settings.language_default", "Language default")).tag(-1)
                    ForEach(0..<7, id: \.self) { i in Text(Self.weekday(i)).tag(i) }
                }
            } footer: {
                Text(t("ios.calendar.settings.note", "The same settings as Calendar on the web."))
            }
            if let dav = model.me.value?.dav {
                Section {
                    LabeledContent(t("ios.calendar.settings.dav_url", "Server"), value: dav.url).textSelection(.enabled)
                    LabeledContent(t("ios.calendar.settings.dav_user", "User name"), value: dav.username).textSelection(.enabled)
                } header: {
                    Text(t("ios.calendar.settings.dav", "Other calendar apps"))
                } footer: {
                    Text(t("ios.calendar.settings.dav_note", "Add a CalDAV account with these and an app password from OwnWing ID."))
                }
            }
            Section { ModuleSettingsSignOut() }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(t("ios.calendar.settings.title", "Settings"))
        .task {
            await model.loadCountries()
            if model.me.value == nil { await model.loadMe() }
        }
    }

    static func weekday(_ i: Int) -> String {
        let f = DateFormatter()
        f.locale = I18n.locale
        let s = f.standaloneWeekdaySymbols ?? f.weekdaySymbols ?? []
        return i < s.count ? s[i] : String(i)
    }
}

/// Search events by title, place or notes (`/api/search` on Calendar's host).
struct CalendarSearchScreen: View {
    @Environment(CalendarModel.self) private var model
    @State private var query = ""
    @State private var results: Loadable<[CalSearch.Item]> = .idle

    var body: some View {
        List {
            ForEach(results.value ?? []) { it in
                Button { Task { await open(it) } } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(it.title).foregroundStyle(Palette.ink)
                        HStack(spacing: 6) {
                            if let d = it.date.flatMap({ CalDates.date($0) }) { Text(CalFormat.shortDay(d)) }
                            if !it.subtitle.isEmpty { Text(it.subtitle).lineLimit(1) }
                        }
                        .font(.subheadline).foregroundStyle(Palette.ink3)
                    }
                }
            }
            if !query.isEmpty, results.value?.isEmpty == true {
                Text(t("ios.calendar.search.none", "No events match “{q}”.", ["q": query])).foregroundStyle(Palette.ink3)
            }
            if let e = results.error { ErrorBanner(e) }
        }
        .navigationTitle(t("ios.calendar.search", "Search"))
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: t("ios.calendar.search.prompt", "Events"))
        .task(id: query) {
            let q = query.trimmingCharacters(in: .whitespaces)
            guard !q.isEmpty else { results = .idle; return }
            try? await Task.sleep(for: .milliseconds(250))
            if Task.isCancelled { return }
            results.start()
            do { results.finish(try await model.api.search(q).items) } catch { results.fail(error) }
        }
    }

    /// The event itself (the series' own answer; its occurrence when the date is known).
    func open(_ it: CalSearch.Item) async {
        do {
            let e = try await model.api.event(it.id)
            model.path.append(.event(e))
        } catch { model.fail(error) }
    }
}

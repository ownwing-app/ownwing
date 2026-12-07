import SwiftUI
import OwnWingCore
import OwnWingUI
import ContactsCore

/// The address books, in the web's groups (Mine, Family, Shared with me): show one, rename,
/// recolour, share, import into it, export it, delete or leave it; a new book.
struct BooksSheet: View {
    @Environment(ContactsModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var renaming: ConBook?
    @State private var newName = ""
    @State private var deleting: ConBook?

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Button { model.filter = .all; dismiss() } label: {
                        SettingLabel(t("ios.contacts.filter.all", "All Contacts")) { IconChip("person.crop.circle.fill", .blue) }
                    }
                }
                ForEach(ConLayout.bookGroups(model.bookList), id: \.group) { g in
                    if !g.books.isEmpty {
                        Section(Self.title(g.group)) { ForEach(g.books) { b in row(b) } }
                    }
                }
            }
            .navigationTitle(t("ios.contacts.books", "Address Books"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(t("ios.contacts.done", "Done")) { dismiss() } }
                ToolbarItem(placement: .topBarLeading) {
                    Button { model.sheet = .newBook } label: { Image(systemName: "plus") }.accessibilityLabel(t("ios.contacts.new_book", "New Address Book"))
                }
            }
            .alert(t("ios.contacts.rename", "Rename"), isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
                TextField(t("ios.contacts.name", "Name"), text: $newName)
                Button(t("ios.contacts.cancel", "Cancel"), role: .cancel) {}
                Button(t("ios.contacts.save", "Save")) { if let b = renaming { Task { await model.rename(b, newName) } } }
            }
            .confirmationDialog(deleting.map { $0.role == .owner ? t("ios.contacts.delete_book_q", "Delete “{name}” and its contacts?", ["name": $0.name]) : t("ios.contacts.leave_q", "Leave “{name}”?", ["name": $0.name]) } ?? "",
                                isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible) {
                if let b = deleting {
                    Button(b.role == .owner ? t("ios.contacts.delete_book", "Delete") : t("ios.contacts.leave", "Leave"), role: .destructive) { Task { await model.deleteBook(b) } }
                }
            }
        }
    }

    static func title(_ g: ConLayout.BookGroup) -> String {
        switch g {
        case .mine: t("ios.contacts.group.mine", "My address books")
        case .family: t("ios.contacts.group.family", "Family")
        case .shared: t("ios.contacts.group.shared", "Shared with me")
        }
    }

    func row(_ b: ConBook) -> some View {
        HStack(spacing: 12) {
            Button { model.filter = .book(b.id); dismiss() } label: {
                HStack(spacing: 12) {
                    Circle().fill(Color(css: b.color) ?? Palette.ink3).frame(width: 12, height: 12)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(b.name).foregroundStyle(Palette.ink)
                        if b.role != .owner || b.family {
                            Text(b.family ? t("ios.contacts.family_owner", "Everyone in the family") : b.owner.display).font(.caption).foregroundStyle(Palette.ink3)
                        } else if !b.grants.isEmpty {
                            Text(t("ios.contacts.shared_n", "{n, plural, one {Shared with # person} other {Shared with # people}}", ["n": b.grants.count])).font(.caption).foregroundStyle(Palette.ink3)
                        }
                    }
                    Spacer()
                    Text("\(b.count)").foregroundStyle(Palette.ink3)
                }
            }
            .buttonStyle(.plain)
            Menu {
                if b.role == .owner && !b.family {
                    Button(t("ios.contacts.rename", "Rename"), systemImage: "pencil") { newName = b.name; renaming = b }
                    Menu(t("ios.contacts.color", "Colour")) {
                        ForEach(ConSwatches.all, id: \.self) { hex in
                            Button { Task { await model.recolor(b, hex) } } label: {
                                Label { Text(hex) } icon: { Image(systemName: "circle.fill").foregroundStyle(Color(css: hex) ?? .gray) }
                            }
                        }
                    }
                }
                if b.shareable {
                    Button(t("ios.contacts.share_book", "Share"), systemImage: "person.2") { model.sheet = .shareBook(b) }
                }
                if b.writable {
                    Button(t("ios.contacts.import_into", "Import into this book"), systemImage: "square.and.arrow.down") {
                        dismiss()
                        model.startImport(into: b.id)
                    }
                }
                Button(t("ios.contacts.export_vcard", "Export as vCard"), systemImage: "square.and.arrow.up") { Task { await model.exportBook(b, csv: false) } }
                Button(t("ios.contacts.export_csv_item", "Export as CSV"), systemImage: "tablecells") { Task { await model.exportBook(b, csv: true) } }
                if !b.family {
                    Button(b.role == .owner ? t("ios.contacts.delete_book", "Delete") : t("ios.contacts.leave", "Leave"), systemImage: "trash", role: .destructive) { deleting = b }
                }
            } label: {
                Image(systemName: "ellipsis.circle").foregroundStyle(Palette.ink3)
            }
        }
    }
}

/// A new address book: a name, a colour, yours or the family's.
struct NewBookSheet: View {
    @Environment(ContactsModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var color = ConSwatches.all[3]
    @State private var family = false

    var body: some View {
        NavigationStack {
            Form {
                TextField(t("ios.contacts.name", "Name"), text: $name)
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 10) {
                        ForEach(ConSwatches.all, id: \.self) { hex in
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
                Toggle(t("ios.contacts.new.family", "For the whole family"), isOn: $family)
            }
            .navigationTitle(t("ios.contacts.new_book", "New Address Book"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.contacts.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.contacts.add", "Add")) {
                        Task {
                            do {
                                _ = try await model.api.createBook(name: name.trimmingCharacters(in: .whitespaces), color: color, family: family)
                                await model.loadBooks()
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

/// Share an address book: each person in the household, or the whole family, as a viewer or an
/// editor (`PUT …/grants`, the owner only).
struct ShareBookSheet: View {
    let book: ConBook
    @Environment(ContactsModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var grants: [ConGrant]
    @State private var people: [ConPerson] = []
    @State private var me: String?
    @State private var error: String?
    @State private var saving = false

    init(book: ConBook) {
        self.book = book
        _grants = State(initialValue: book.grants)
    }

    var others: [ConPerson] { people.filter { $0.sub != me && $0.sub != book.owner.sub } }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    roleRow(name: t("ios.contacts.share.family", "Everyone in the family"), symbol: "house", grantee: .family)
                } footer: {
                    Text(t("ios.contacts.share.family_note", "Everyone in your household sees it, now and later."))
                }
                Section(t("ios.contacts.share.people", "People")) {
                    ForEach(others) { p in roleRow(name: p.display, symbol: nil, grantee: .init(kind: "person", sub: p.sub), person: p) }
                    if others.isEmpty {
                        Text(t("ios.contacts.share.nobody", "No one else in your household has opened Contacts yet.")).foregroundStyle(Palette.ink3)
                    }
                }
                if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
            }
            .navigationTitle(t("ios.contacts.share.title", "Share “{name}”", ["name": book.name]))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.contacts.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.contacts.save", "Save")) {
                        saving = true
                        Task {
                            do {
                                _ = try await model.api.setGrants(book.id, grants)
                                await model.loadBooks()
                                dismiss()
                            } catch { self.error = Loadable<Int>.apiError(error).localizedDescription }
                            saving = false
                        }
                    }
                    .disabled(saving || grants == book.grants)
                }
            }
            .task {
                people = (try? await model.api.people()) ?? []
                me = try? await model.api.me().person.sub
            }
        }
    }

    func role(of g: ConGrant.Grantee) -> ConRole? { grants.first { $0.grantee == g }?.role }

    func set(_ g: ConGrant.Grantee, _ r: ConRole?) {
        grants.removeAll { $0.grantee == g }
        if let r { grants.append(ConGrant(grantee: g, role: r)) }
    }

    func roleRow(name: String, symbol: String?, grantee: ConGrant.Grantee, person: ConPerson? = nil) -> some View {
        HStack(spacing: 12) {
            if let person {
                OwnWingAvatar(name: person.display, seed: person.sub, size: 32)
            } else if let symbol {
                IconChip(symbol, color: ConTokens.accent)
            }
            Text(name)
            Spacer()
            Picker(name, selection: Binding(get: { role(of: grantee)?.rawValue ?? "" }, set: { set(grantee, ConRole(rawValue: $0)) })) {
                Text(t("ios.contacts.share.none", "Not shared")).tag("")
                Text(t("ios.contacts.share.viewer", "Can view")).tag(ConRole.viewer.rawValue)
                Text(t("ios.contacts.share.editor", "Can edit")).tag(ConRole.editor.rawValue)
            }
            .labelsHidden()
        }
    }
}

/// The groups (labels): open one, rename or delete it (its contacts stay), choose its members, a
/// new group.
struct GroupsScreen: View {
    @Environment(ContactsModel.self) private var model
    @State private var renaming: ConGroup?
    @State private var newName = ""
    @State private var creating = false
    @State private var deleting: ConGroup?

    var body: some View {
        List {
            ForEach(model.groups) { g in
                Button { model.filter = .group(g.name); model.path = [] } label: {
                    SettingLabel(g.name, value: "\(g.count)") { IconChip("person.2.fill", .indigo) }
                }
                .swipeActions {
                    Button(t("ios.contacts.delete_group", "Delete"), role: .destructive) { deleting = g }
                    Button(t("ios.contacts.rename", "Rename")) { newName = g.name; renaming = g }.tint(.orange)
                    Button(t("ios.contacts.members", "Members")) { model.sheet = .members(g.name) }.tint(.blue)
                }
            }
            if model.groups.isEmpty && !Platform.isMac {
                emptyGroups.listRowBackground(Color.clear)
            }
        }
        // the Mac's empty state sits in the middle of the content (brand.md § 11)
        .overlay { if model.groups.isEmpty && Platform.isMac { emptyGroups } }
        .navigationTitle(t("ios.contacts.groups", "Groups"))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { newName = ""; creating = true } label: { Image(systemName: "plus") }.accessibilityLabel(t("ios.contacts.new_group", "New group"))
            }
        }
        .alert(t("ios.contacts.rename", "Rename"), isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
            TextField(t("ios.contacts.name", "Name"), text: $newName)
            Button(t("ios.contacts.cancel", "Cancel"), role: .cancel) {}
            Button(t("ios.contacts.save", "Save")) {
                let n = newName.trimmingCharacters(in: .whitespaces)
                if let g = renaming, !n.isEmpty { Task { await model.renameGroup(g, to: n) } }
            }
        }
        .alert(t("ios.contacts.new_group", "New group"), isPresented: $creating) {
            TextField(t("ios.contacts.name", "Name"), text: $newName)
            Button(t("ios.contacts.cancel", "Cancel"), role: .cancel) {}
            Button(t("ios.contacts.next", "Next")) {
                let n = newName.trimmingCharacters(in: .whitespaces)
                if !n.isEmpty { model.sheet = .members(n) }
            }
        }
        .confirmationDialog(deleting.map { t("ios.contacts.delete_group_q", "Delete the group “{name}”? Its contacts stay.", ["name": $0.name]) } ?? "",
                            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible) {
            if let g = deleting { Button(t("ios.contacts.delete_group", "Delete"), role: .destructive) { Task { await model.deleteGroup(g) } } }
        }
        .task { await model.loadGroups() }
    }

    var emptyGroups: some View {
        MessageView(symbol: "person.2", title: t("ios.contacts.groups.empty", "No groups"), message: t("ios.contacts.groups.empty_note", "A group is a label you put on contacts, like Family or Work."))
    }
}

/// Who is in a group: every contact you can edit, with a check.
struct GroupMembersSheet: View {
    let group: String
    @Environment(ContactsModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var members: Set<String> = []
    @State private var initial: Set<String> = []
    @State private var loaded = false

    var candidates: [ConContact] { ConLayout.sorted(model.all.filter(\.writable), by: model.settings.sortBy) }

    var body: some View {
        NavigationStack {
            List(candidates) { c in
                Button {
                    if members.contains(c.id) { members.remove(c.id) } else { members.insert(c.id) }
                } label: {
                    HStack(spacing: 12) {
                        ContactAvatar(contact: c, size: 32)
                        Text(c.shownName).foregroundStyle(Palette.ink)
                        Spacer()
                        if members.contains(c.id) { Image(systemName: "checkmark").foregroundStyle(ConTokens.accentText) }
                    }
                }
            }
            .listStyle(.plain)
            .navigationTitle(group)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.contacts.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.contacts.save", "Save")) {
                        let add = members.subtracting(initial).sorted()
                        let remove = initial.subtracting(members).sorted()
                        Task {
                            await model.setMembers(group, add: add, remove: remove)
                            dismiss()
                        }
                    }
                    .disabled(members == initial)
                }
            }
            .task {
                guard !loaded else { return }
                loaded = true
                let ids = Set(model.all.filter { $0.groups.contains(group) }.map(\.id))
                members = ids
                initial = ids
            }
        }
    }
}

/// Contacts that look like the same person (the same name, email or phone), each group with a
/// Merge: the first card keeps every field of the others, which are deleted.
struct DuplicatesScreen: View {
    @Environment(ContactsModel.self) private var model
    @State private var merging: ConDuplicates.Group?

    var body: some View {
        List {
            let groups = model.duplicates.value ?? []
            if noDuplicates && !Platform.isMac {
                emptyDuplicates.listRowBackground(Color.clear)
            }
            ForEach(groups) { g in
                Section {
                    ForEach(g.contacts) { c in
                        Button { model.path.append(.contact(c.id)) } label: {
                            HStack(spacing: 12) {
                                ContactAvatar(contact: c, size: 36)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(c.shownName).foregroundStyle(Palette.ink)
                                    let line = (c.phones.first?.value ?? c.emails.first?.value) ?? c.subtitle
                                    if !line.isEmpty { Text(line).font(.caption).foregroundStyle(Palette.ink3) }
                                }
                            }
                        }
                    }
                    Button { merging = g } label: {
                        Label(t("ios.contacts.merge", "Merge {n} cards", ["n": g.contacts.count]), systemImage: "arrow.triangle.merge").foregroundStyle(ConTokens.accentText)
                    }
                } header: {
                    Text(Self.reason(g.reason))
                }
            }
            if let e = model.duplicates.error { ErrorBanner(e) { Task { await model.loadDuplicates() } } }
        }
        .measuresArrivingSections(empty: model.duplicates.value?.isEmpty ?? true)
        .overlay { if noDuplicates && Platform.isMac { emptyDuplicates } }
        .navigationTitle(t("ios.contacts.duplicates", "Duplicates"))
        .refreshable { await model.loadDuplicates() }
        .task { await model.loadDuplicates() }
        .confirmationDialog(t("ios.contacts.merge_q", "Merge these cards into one?"), isPresented: Binding(get: { merging != nil }, set: { if !$0 { merging = nil } }), titleVisibility: .visible) {
            if let g = merging { Button(t("ios.contacts.merge_go", "Merge"), role: .destructive) { Task { await model.merge(g) } } }
        } message: {
            Text(t("ios.contacts.merge_note", "The first card keeps every field of the others; the others are deleted."))
        }
    }

    var noDuplicates: Bool { (model.duplicates.value ?? []).isEmpty && !model.duplicates.isLoading }

    var emptyDuplicates: some View {
        MessageView(symbol: "checkmark.circle", title: t("ios.contacts.duplicates.none", "No duplicates"), message: t("ios.contacts.duplicates.none_note", "Contacts with the same name, email or phone show here."))
    }

    static func reason(_ r: String) -> String {
        switch r {
        case "email": t("ios.contacts.duplicates.email", "Same email")
        case "phone": t("ios.contacts.duplicates.phone", "Same phone")
        default: t("ios.contacts.duplicates.name", "Same name")
        }
    }
}

/// Link a contact to a person in Photos: their face becomes the contact's picture, and an unnamed
/// person in Photos takes the contact's name.
struct PhotosLinkSheet: View {
    let contact: ConContact
    @Environment(ContactsModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var people: Loadable<[ConPhotosPeople.Person]> = .idle
    @State private var usePhoto = true

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Toggle(t("ios.contacts.photos.use_photo", "Use their photo from Photos"), isOn: $usePhoto)
                        .padding(14).background(Palette.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    if let e = people.error { ErrorBanner(e) { Task { await load() } } }
                    let list = people.value ?? []
                    if list.isEmpty && !people.isLoading && people.error == nil {
                        MessageView(symbol: "person.crop.square", title: t("ios.contacts.photos.none", "No people in Photos yet"))
                    }
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 92), spacing: 14)], spacing: 14) {
                        ForEach(list) { p in
                            Button {
                                Task {
                                    await model.link(contact, to: p.id, usePhoto: usePhoto)
                                    dismiss()
                                }
                            } label: {
                                VStack(spacing: 6) {
                                    face(p).frame(width: 84, height: 84).clipShape(Circle())
                                        .overlay { if contact.photosPerson?.id == p.id { Circle().stroke(ConTokens.accent, lineWidth: 3) } }
                                    Text(p.name ?? t("ios.contacts.photos.unnamed_person", "Unnamed")).font(.caption).foregroundStyle(Palette.ink).lineLimit(1)
                                }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .padding(16)
            }
            .background(Palette.bg)
            .navigationTitle(t("ios.contacts.photos.title", "Person in Photos"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.contacts.cancel", "Cancel")) { dismiss() } }
                if contact.photosPerson != nil {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(t("ios.contacts.photos.unlink", "Unlink"), role: .destructive) {
                            Task {
                                await model.link(contact, to: nil, usePhoto: false)
                                dismiss()
                            }
                        }
                    }
                }
            }
            .task { await load() }
        }
    }

    @ViewBuilder func face(_ p: ConPhotosPeople.Person) -> some View {
        if let f = p.face, let url = model.faceURL(f) {
            RemoteImage(url, headers: model.headers, maxPixel: 260, contentMode: .fill, placeholder: Palette.card)
        } else {
            Palette.card
        }
    }

    func load() async {
        people.start()
        do {
            let r = try await model.api.photosPeople()
            people.finish(r.people)
        } catch { people.fail(error) }
    }
}

/// Contacts' settings: how the list is sorted and names are shown, the address for the phone's own
/// Contacts app (CardDAV); You and Sign out like every module.
struct ContactsSettingsScreen: View {
    @Environment(ContactsModel.self) private var model

    var body: some View {
        GroupedList {
            Section { ModuleSettingsYou() }
            Section {
                Picker(t("ios.contacts.settings.sort", "Sort by"), selection: Binding(get: { model.settings.sortBy }, set: { v in Task { await model.saveSettings(sortBy: v) } })) {
                    Text(t("ios.contacts.settings.first", "First name")).tag(ConSortBy.given)
                    Text(t("ios.contacts.settings.last", "Last name")).tag(ConSortBy.family)
                }
                Picker(t("ios.contacts.settings.display", "Display order"), selection: Binding(get: { model.settings.displayOrder }, set: { v in Task { await model.saveSettings(displayOrder: v) } })) {
                    Text(t("ios.contacts.settings.first_last", "First, Last")).tag(ConSortBy.given)
                    Text(t("ios.contacts.settings.last_first", "Last, First")).tag(ConSortBy.family)
                }
            } footer: {
                Text(t("ios.contacts.settings.note", "The same settings as Contacts on the web."))
            }
            if let dav = model.me.value?.dav {
                Section {
                    LabeledContent(t("ios.contacts.settings.dav_url", "Server"), value: dav.url).textSelection(.enabled)
                    LabeledContent(t("ios.contacts.settings.dav_user", "User name"), value: dav.username).textSelection(.enabled)
                } header: {
                    Text(t("ios.contacts.settings.dav", "Other contacts apps"))
                } footer: {
                    Text(t("ios.contacts.settings.dav_note", "Add a CardDAV account with these and an app password from OwnWing."))
                }
            }
            Section { ModuleSettingsSignOut() }
        }
        .navigationTitle(t("ios.contacts.settings.title", "Settings"))
        .task { if model.me.value == nil { await model.loadMe() } }
    }
}

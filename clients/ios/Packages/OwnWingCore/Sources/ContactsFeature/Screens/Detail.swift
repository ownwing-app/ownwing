import SwiftUI
import OwnWingCore
import OwnWingUI
import ContactsCore

/// A contact's card, as Apple's Contacts draws it: the picture and name on top, Message, Call and
/// Mail under them, then each field with its label above it; tapping a phone, an email, a web
/// address or an address opens the system's own app.
struct ContactDetail: View {
    let id: String
    @Environment(ContactsModel.self) private var model
    @Environment(\.openURL) private var openURL
    @Environment(\.openPhotosPerson) private var openPhotosPerson
    @State private var confirmDelete = false

    var body: some View {
        if let c = model.contact(id) {
            card(c)
        } else {
            MessageView(symbol: "person.crop.circle.badge.questionmark", title: t("ios.contacts.gone", "This contact isn't here any more."))
                .task { if model.contacts.value == nil { await model.loadContacts() } }
        }
    }

    func card(_ c: ConContact) -> some View {
        Group {
            #if os(macOS)
            macCard(c)
            #else
            phoneCard(c)
            #endif
        }
        #if DEBUG
        .task {
            // OWNWING_DEV_ROUTE=contacts/linked-open: tap "See their photos" once the card shows
            guard ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasSuffix("/linked-open") == true, let p = c.photosPerson else { return }
            try? await Task.sleep(for: .seconds(2))
            openPhotosPerson?(p.id, name: p.name)
        }
        #endif
        .navigationBarTitleDisplayMode(.inline)
        #if os(iOS)
        // on the Mac, Edit is the card's own button (Contacts' card), the toolbar keeping New contact last
        .toolbar {
            if c.writable {
                ToolbarItem(placement: .topBarTrailing) { Button(t("ios.contacts.edit", "Edit")) { model.edit(c) } }
            }
        }
        #endif
        .confirmationDialog(t("ios.contacts.delete_q", "Delete “{name}”?", ["name": c.shownName]), isPresented: $confirmDelete, titleVisibility: .visible) {
            Button(t("ios.contacts.delete", "Delete Contact"), role: .destructive) { Task { await model.delete(ContactsDeletion(c)) } }
        }
        .refreshable { await model.refresh() }
    }

    /// The iPhone's card: Apple's Contacts on the phone, every field in its own box.
    func phoneCard(_ c: ConContact) -> some View {
        GroupedList {
            Section {
                VStack(spacing: 8) {
                    ContactAvatar(contact: c, size: 96)
                    Text(c.shownName).font(.title2.weight(.bold)).foregroundStyle(Palette.ink).multilineTextAlignment(.center)
                    if !c.name.nickname.isEmpty && !c.isCompany { Text("“\(c.name.nickname)”").foregroundStyle(Palette.ink3) }
                    if !c.subtitle.isEmpty { Text(c.subtitle).foregroundStyle(Palette.ink2).multilineTextAlignment(.center) }
                    actions(c).padding(.top, 8)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 4)
            }
            .listRowBackground(Color.clear)

            if !c.phones.isEmpty {
                Section {
                    ForEach(Array(c.phones.enumerated()), id: \.offset) { _, p in
                        field(label: p.label, value: p.value) { open(phoneURL("tel", p.value)) }
                            .swipeActions { Button(t("ios.contacts.message", "Message"), systemImage: "message") { open(phoneURL("sms", p.value)) }.tint(.green) }
                    }
                }
            }
            if !c.emails.isEmpty {
                Section {
                    ForEach(Array(c.emails.enumerated()), id: \.offset) { _, e in
                        field(label: e.label, value: e.value) { open(URL(string: "mailto:\(e.value)")) }
                    }
                }
            }
            if !c.urls.isEmpty || !c.social.isEmpty {
                Section {
                    ForEach(Array(c.urls.enumerated()), id: \.offset) { _, u in
                        field(label: u.label, value: u.value) { open(webURL(u.value)) }
                    }
                    ForEach(Array(c.social.enumerated()), id: \.offset) { _, s in
                        field(label: s.label, value: s.value, tappable: false) {}
                    }
                }
            }
            if !c.addresses.isEmpty {
                Section {
                    ForEach(Array(c.addresses.enumerated()), id: \.offset) { _, a in
                        field(label: a.label, value: a.lines.joined(separator: "\n")) { open(mapURL(a)) }
                    }
                }
            }
            if c.birthdayDate != nil || !c.dates.isEmpty || !c.relations.isEmpty {
                Section {
                    if let b = c.birthdayDate {
                        field(label: t("ios.contacts.birthday", "birthday"), value: birthdayText(b), tappable: false) {}
                    }
                    ForEach(Array(c.dates.enumerated()), id: \.offset) { _, d in
                        field(label: d.label, value: d.date.map(ConFormat.date) ?? d.value, tappable: false) {}
                    }
                    ForEach(Array(c.relations.enumerated()), id: \.offset) { _, r in
                        field(label: r.label, value: r.name, tappable: false) {}
                    }
                }
            }
            if !c.notes.isEmpty {
                Section(t("ios.contacts.notes", "Notes")) { Text(c.notes).foregroundStyle(Palette.ink).textSelection(.enabled) }
            }
            if !c.groups.isEmpty {
                Section(t("ios.contacts.groups", "Groups")) {
                    ForEach(c.groups, id: \.self) { g in
                        Button { model.filter = .group(g); model.path = [] } label: { SettingLabel(g) { IconChip("person.2.fill", .indigo) } }
                    }
                }
            }
            Section {
                if c.writable {
                    Button {
                        Task { await model.setFavorite(c, !c.favorite) }
                    } label: {
                        Label(c.favorite ? t("ios.contacts.remove_favorite", "Remove from Favourites") : t("ios.contacts.add_favorite", "Add to Favourites"), systemImage: c.favorite ? "star.slash" : "star")
                    }
                    if model.photosAvailable {
                        Button { model.sheet = .photosLink(c) } label: {
                            if let p = c.photosPerson {
                                Label(t("ios.contacts.photos.linked", "Linked to {name} in Photos", ["name": p.name ?? t("ios.contacts.photos.unnamed", "a person")]), systemImage: "person.crop.square")
                            } else {
                                Label(t("ios.contacts.photos.link", "Link to a person in Photos"), systemImage: "person.crop.square")
                            }
                        }
                    }
                }
                if let p = c.photosPerson, let open = openPhotosPerson {
                    Button { open(p.id, name: p.name) } label: {
                        Label(t("ios.contacts.photos.open", "See their photos"), systemImage: "photo.on.rectangle")
                    }
                }
                Button { Task { await model.exportContact(c) } } label: { Label(t("ios.contacts.share", "Share Contact"), systemImage: "square.and.arrow.up") }
                if let b = model.book(c.book), model.bookList.count > 1 {
                    LabeledContent(t("ios.contacts.book", "Address Book")) {
                        HStack(spacing: 6) { Circle().fill(model.color(of: b.id)).frame(width: 8, height: 8); Text(b.name) }.foregroundStyle(Palette.ink3)
                    }
                }
            }
            if c.writable {
                Section {
                    Button(t("ios.contacts.delete", "Delete Contact"), role: .destructive) { confirmDelete = true }
                }
            }
        }
    }

    #if os(macOS)
    /// The Mac's card, as Contacts on the Mac draws it: the picture and the name beside it, Message, Call and Mail
    /// under the name, then each field as a row (its label in the leading column, in secondary, its value after it),
    /// the groups of fields a little apart; the card's actions at its end.
    func macCard(_ c: ConContact) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                HStack(alignment: .center, spacing: 16) {
                    ContactAvatar(contact: c, size: 72)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(c.shownName).font(.title.weight(.semibold)).foregroundStyle(Palette.ink).textSelection(.enabled)
                        if !c.name.nickname.isEmpty && !c.isCompany { Text("“\(c.name.nickname)”").foregroundStyle(Palette.ink3) }
                        if !c.subtitle.isEmpty { Text(c.subtitle).foregroundStyle(Palette.ink2) }
                        actions(c).padding(.top, 6)
                    }
                }
                Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: 12, verticalSpacing: 8) {
                    ForEach(Array(c.phones.enumerated()), id: \.offset) { _, p in macField(p.label, p.value) { open(phoneURL("tel", p.value)) } }
                    if !c.phones.isEmpty { macGap }
                    ForEach(Array(c.emails.enumerated()), id: \.offset) { _, e in macField(e.label, e.value) { open(URL(string: "mailto:\(e.value)")) } }
                    if !c.emails.isEmpty { macGap }
                    ForEach(Array(c.urls.enumerated()), id: \.offset) { _, u in macField(u.label, u.value) { open(webURL(u.value)) } }
                    ForEach(Array(c.social.enumerated()), id: \.offset) { _, s in macField(s.label, s.value, tappable: false) {} }
                    if !c.urls.isEmpty || !c.social.isEmpty { macGap }
                    ForEach(Array(c.addresses.enumerated()), id: \.offset) { _, a in macField(a.label, a.lines.joined(separator: "\n")) { open(mapURL(a)) } }
                    if !c.addresses.isEmpty { macGap }
                    if let b = c.birthdayDate { macField(t("ios.contacts.birthday", "birthday"), birthdayText(b), tappable: false) {} }
                    ForEach(Array(c.dates.enumerated()), id: \.offset) { _, d in macField(d.label, d.date.map(ConFormat.date) ?? d.value, tappable: false) {} }
                    ForEach(Array(c.relations.enumerated()), id: \.offset) { _, r in macField(r.label, r.name, tappable: false) {} }
                    if c.birthdayDate != nil || !c.dates.isEmpty || !c.relations.isEmpty { macGap }
                    if !c.notes.isEmpty { macField(t("ios.contacts.notes", "Notes"), c.notes, tappable: false) {} }
                    if !c.groups.isEmpty {
                        GridRow {
                            macLabel(t("ios.contacts.groups", "Groups"))
                            HStack(spacing: 10) {
                                ForEach(c.groups, id: \.self) { g in
                                    Button(g) { model.filter = .group(g); model.path = [] }
                                        .buttonStyle(.plain).foregroundStyle(ConTokens.accentText)
                                }
                            }
                        }
                    }
                    if let b = model.book(c.book), model.bookList.count > 1 {
                        GridRow {
                            macLabel(t("ios.contacts.book", "Address Book"))
                            HStack(spacing: 6) { Circle().fill(model.color(of: b.id)).frame(width: 8, height: 8); Text(b.name) }.foregroundStyle(Palette.ink2)
                        }
                    }
                }
                Divider()
                // the card's actions, as push buttons under it (Delete at the trailing end)
                HStack(spacing: 8) {
                    if c.writable {
                        Button(c.favorite ? t("ios.contacts.remove_favorite", "Remove from Favourites") : t("ios.contacts.add_favorite", "Add to Favourites"), systemImage: c.favorite ? "star.slash" : "star") {
                            Task { await model.setFavorite(c, !c.favorite) }
                        }
                        if model.photosAvailable {
                            Button { model.sheet = .photosLink(c) } label: {
                                if let p = c.photosPerson {
                                    Label(t("ios.contacts.photos.linked", "Linked to {name} in Photos", ["name": p.name ?? t("ios.contacts.photos.unnamed", "a person")]), systemImage: "person.crop.square")
                                } else {
                                    Label(t("ios.contacts.photos.link", "Link to a person in Photos"), systemImage: "person.crop.square")
                                }
                            }
                        }
                    }
                    if let p = c.photosPerson, let openPerson = openPhotosPerson {
                        Button(t("ios.contacts.photos.open", "See their photos"), systemImage: "photo.on.rectangle") { openPerson(p.id, name: p.name) }
                    }
                    Button(t("ios.contacts.share", "Share Contact"), systemImage: "square.and.arrow.up") { Task { await model.exportContact(c) } }
                    Spacer(minLength: 0)
                    if c.writable {
                        Button(t("ios.contacts.delete", "Delete Contact"), role: .destructive) { confirmDelete = true }
                        Button(t("ios.contacts.edit", "Edit")) { model.edit(c) }
                            .keyboardShortcut("e", modifiers: .command)
                    }
                }
                .buttonStyle(.bordered)
                .controlSize(.regular)
            }
            .padding(20)
            .frame(maxWidth: 720, alignment: .leading)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        // the window's own background, the list's beside it (Contacts' card)
    }

    /// A field's row: its label in the leading column (trailing-aligned, secondary), its value after it, in the
    /// accent when a click does something.
    func macField(_ label: String, _ value: String, tappable: Bool = true, action: @escaping () -> Void) -> some View {
        GridRow {
            macLabel(label.isEmpty ? "" : ConLabelText.title(label))
            Group {
                if tappable {
                    Button(action: action) { Text(value).multilineTextAlignment(.leading) }
                        .buttonStyle(.plain).foregroundStyle(ConTokens.accentText)
                } else {
                    Text(value).foregroundStyle(Palette.ink)
                }
            }
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    func macLabel(_ text: String) -> some View {
        Text(text).foregroundStyle(Palette.ink3).lineLimit(1)
            .frame(minWidth: 90, alignment: .trailing)
            .gridColumnAlignment(.trailing)
    }

    /// The space between two groups of fields.
    var macGap: some View { GridRow { Color.clear.frame(height: 4).gridCellColumns(2) } }
    #endif

    /// Message, Call, Mail, as round buttons (only what the card has).
    func actions(_ c: ConContact) -> some View {
        HStack(spacing: 12) {
            if let p = c.phones.first {
                ActionButton(symbol: "message.fill", title: t("ios.contacts.message", "Message")) { open(phoneURL("sms", p.value)) }
                ActionButton(symbol: "phone.fill", title: t("ios.contacts.call", "Call")) { open(phoneURL("tel", p.value)) }
            }
            if let e = c.emails.first {
                ActionButton(symbol: "envelope.fill", title: t("ios.contacts.mail", "Mail")) { open(URL(string: "mailto:\(e.value)")) }
            }
            if let a = c.addresses.first(where: { !$0.isEmpty }) {
                ActionButton(symbol: "map.fill", title: t("ios.contacts.map", "Map")) { open(mapURL(a)) }
            }
            if let u = c.urls.first {
                ActionButton(symbol: "safari.fill", title: t("ios.contacts.website", "Website")) { open(webURL(u.value)) }
            }
        }
    }

    /// A field: its label small above, its value in the accent when a tap does something.
    func field(label: String, value: String, tappable: Bool = true, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            VStack(alignment: .leading, spacing: 2) {
                if !label.isEmpty { Text(ConLabelText.title(label)).font(.caption).foregroundStyle(Palette.ink3) }
                Text(value).foregroundStyle(tappable ? ConTokens.accentText : Palette.ink).multilineTextAlignment(.leading)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!tappable)
        .textSelection(.enabled)
    }

    /// "May 17, 1990 (36 years)"; without the year, just the day.
    func birthdayText(_ b: ConDate) -> String {
        guard let age = b.age() else { return ConFormat.date(b) }
        let years = t("ios.contacts.age", "{n, plural, one {# year} other {# years}}", ["n": age])
        return "\(ConFormat.date(b)) (\(years))"
    }

    func open(_ url: URL?) { if let url { openURL(url) } }

    /// `tel:` and `sms:` take the digits (and a leading +).
    func phoneURL(_ scheme: String, _ number: String) -> URL? {
        let digits = number.filter { $0.isNumber || $0 == "+" }
        return URL(string: "\(scheme):\(digits)")
    }

    func webURL(_ s: String) -> URL? {
        let v = s.trimmingCharacters(in: .whitespaces)
        return URL(string: v.contains("://") ? v : "https://\(v)")
    }

    func mapURL(_ a: ConAddress) -> URL? {
        var c = URLComponents(string: "https://maps.apple.com/")
        c?.queryItems = [URLQueryItem(name: "q", value: a.lines.joined(separator: ", "))]
        return c?.url
    }
}

/// A round action under the name: a glyph over a short label.
struct ActionButton: View {
    let symbol: String
    let title: String
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            VStack(spacing: 4) {
                Image(systemName: symbol).font(.system(size: Metrics.type(18), weight: .semibold))
                Text(title).font(.caption2)
            }
            .foregroundStyle(ConTokens.accentText)
            .frame(width: AppleDevice.isMac ? 56 : 64, height: AppleDevice.isMac ? 40 : 56)
            .background(AppleDevice.isMac ? Palette.card2 : Palette.card, in: RoundedRectangle(cornerRadius: AppleDevice.isMac ? 8 : 14, style: .continuous))
        }
        .buttonStyle(.plain)
    }
}

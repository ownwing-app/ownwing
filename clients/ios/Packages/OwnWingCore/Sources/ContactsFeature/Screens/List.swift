import SwiftUI
import OwnWingCore
import OwnWingUI
import ContactsCore

/// A contact's picture, or their initials on a colour (a company: a building).
struct ContactAvatar: View {
    let contact: ConContact
    var size: CGFloat = 40
    /// the hub card has no environment: it passes the model
    var model: ContactsModel?
    @Environment(ContactsModel.self) private var env: ContactsModel?

    var body: some View {
        let m = model ?? env
        if let url = m?.photoURL(contact), let headers = m?.headers {
            RemoteImage(url, headers: headers, maxPixel: size * 3, contentMode: .fill, placeholder: OwnWingAvatar.tone(contact.uid))
                .frame(width: size, height: size)
                .clipShape(Circle())
                .accessibilityHidden(true)
        } else if contact.isCompany {
            Image(systemName: "building.2.fill")
                .font(.system(size: size * 0.42, weight: .semibold)).foregroundStyle(.white)
                .frame(width: size, height: size)
                .background(Color(hex: 0x8E8E93).gradient, in: Circle())
                .accessibilityHidden(true)
        } else {
            Text(contact.initials)
                .font(.system(size: size * 0.38, weight: .semibold)).foregroundStyle(.white)
                .frame(width: size, height: size)
                .background(OwnWingAvatar.tone(contact.uid).gradient, in: Circle())
                .accessibilityHidden(true)
        }
    }
}

/// The main screen: contacts in A–Z sections with an index on the right, search, and the filter
/// (everyone, favourites, a book, a group) in the bottom bar.
struct ContactsHome: View {
    @Environment(ContactsModel.self) private var model

    var body: some View {
        @Bindable var model = model
        let sections = model.sections
        ScrollViewReader { proxy in
            GroupedList {
                if let e = model.contacts.error { ErrorBanner(e) { Task { await model.refresh() } }.listRowBackground(Color.clear) }
                ForEach(sections) { s in
                    // the A–Z index scrolls to a letter by its id
                    letterSection(s).id(s.letter)
                }
                if sections.isEmpty && !model.contacts.isLoading {
                    MessageView(symbol: model.query.isEmpty ? "person.crop.circle" : "magnifyingglass",
                                title: model.query.isEmpty ? t("ios.contacts.empty", "No contacts") : t("ios.contacts.search.none", "No contacts match “{q}”.", ["q": model.query]),
                                message: model.query.isEmpty ? t("ios.contacts.empty_note", "Add one with +, or import a file from the menu.") : nil)
                        .listRowBackground(Color.clear)
                }
            }
            // the index sits in its own margin, never over a row's star
            .contentMargins(.trailing, showsIndex ? 24 : 0, for: .scrollContent)
            .overlay(alignment: .trailing) {
                if showsIndex {
                    SectionIndex(letters: sections.map(\.letter)) { l in proxy.scrollTo(l, anchor: .top) }
                }
            }
        }
        .background(Palette.bg)
        .navigationTitle(model.title)
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $model.query, placement: .navigationBarDrawer(displayMode: .always), prompt: t("ios.contacts.search.prompt", "Search"))
        .toolbar {
            ToolbarItem(placement: .topBarLeading) { OwnWingHubButton() }
            ToolbarItem(placement: .topBarTrailing) {
                Button { model.newContact() } label: { Image(systemName: "plus") }
                    .accessibilityLabel(t("ios.contacts.new", "New contact"))
            }
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
            ToolbarItem(placement: .topBarTrailing) {
                ModuleAccountMenu(tint: ConTokens.accentText, extra: moreItems) { model.path.append(.settings) }
            }
            .sharedBackgroundVisibility(.hidden)
            // the filter and Address Books in their own glass, the count between them as plain status text
            // (Mail's "Updated just now", Notes' "N Notes"): never a capsule of its own
            ToolbarItem(placement: .bottomBar) { FilterMenu() }
            ToolbarSpacer(.flexible, placement: .bottomBar)
            ToolbarItem(placement: .status) {
                Text(countText).font(.footnote).foregroundStyle(Palette.ink3).lineLimit(1).fixedSize()
            }
            .sharedBackgroundVisibility(.hidden)
            ToolbarSpacer(.flexible, placement: .bottomBar)
            ToolbarItem(placement: .bottomBar) {
                Button { model.sheet = .books } label: { Text(t("ios.contacts.books", "Address Books")) }
            }
        }
        .refreshable { await model.refresh() }
    }

    /// A letter's contacts under its header.
    @ViewBuilder func letterSection(_ s: ConLayout.Section) -> some View {
        Section {
            ForEach(s.contacts) { c in
                Button { model.path.append(.contact(c.id)) } label: { ContactRow(contact: c) }
                    .swipeActions(edge: .leading) {
                        if c.writable {
                            Button { Task { await model.setFavorite(c, !c.favorite) } } label: {
                                Label(c.favorite ? t("ios.contacts.unfavorite", "Unfavourite") : t("ios.contacts.favorite", "Favourite"), systemImage: c.favorite ? "star.slash" : "star")
                            }
                            .tint(.yellow)
                        }
                    }
            }
        } header: {
            Text(s.letter)
        }
    }

    var countText: String {
        t("ios.contacts.count", "{n, plural, one {# contact} other {# contacts}}", ["n": model.filtered.count])
    }

    var showsIndex: Bool { model.query.isEmpty && model.sections.count > 1 }

    var moreItems: [(title: String, symbol: String, action: () -> Void)] {
        [
            (title: t("ios.contacts.groups", "Groups"), symbol: "person.2", action: { model.path.append(.groups) }),
            (title: t("ios.contacts.duplicates", "Duplicates"), symbol: "person.2.slash", action: { model.path.append(.duplicates) }),
            (title: t("ios.contacts.import", "Import"), symbol: "square.and.arrow.down", action: {
                if let b = ConLayout.defaultBook(model.bookList) { model.startImport(into: b.id) } else { model.say(t("ios.contacts.no_book", "Add an address book first."), error: true) }
            }),
            (title: t("ios.contacts.export_all", "Export all (vCard)"), symbol: "square.and.arrow.up", action: { Task { await model.exportAll(csv: false) } }),
            (title: t("ios.contacts.export_csv", "Export all (CSV)"), symbol: "tablecells", action: { Task { await model.exportAll(csv: true) } }),
        ]
    }
}

/// A list row: the picture, the name, and company or title under it; a star for a favourite.
struct ContactRow: View {
    let contact: ConContact
    var body: some View {
        HStack(spacing: 12) {
            ContactAvatar(contact: contact, size: 40)
            VStack(alignment: .leading, spacing: 1) {
                Text(contact.shownName).font(.body.weight(.medium)).foregroundStyle(Palette.ink).lineLimit(1)
                if !contact.subtitle.isEmpty { Text(contact.subtitle).font(.caption).foregroundStyle(Palette.ink3).lineLimit(1) }
            }
            Spacer(minLength: 0)
            if contact.favorite { Image(systemName: "star.fill").font(.caption).foregroundStyle(.yellow) }
        }
        .contentShape(Rectangle())
    }
}

/// The bottom bar's filter: All, Favourites, each address book, each group.
struct FilterMenu: View {
    @Environment(ContactsModel.self) private var model

    var body: some View {
        Menu {
            Picker(t("ios.contacts.filter", "Show"), selection: Binding(get: { model.filter }, set: { model.filter = $0 })) {
                Label(t("ios.contacts.filter.all", "All Contacts"), systemImage: "person.crop.circle").tag(ContactsFilter.all)
                Label(t("ios.contacts.filter.favorites", "Favourites"), systemImage: "star").tag(ContactsFilter.favorites)
            }
            let books = model.bookList
            if books.count > 1 {
                Section(t("ios.contacts.books", "Address Books")) {
                    Picker(t("ios.contacts.books", "Address Books"), selection: Binding(get: { model.filter }, set: { model.filter = $0 })) {
                        ForEach(books) { b in Label(b.name, systemImage: b.family ? "house" : "book").tag(ContactsFilter.book(b.id)) }
                    }
                }
            }
            if !model.groups.isEmpty {
                Section(t("ios.contacts.groups", "Groups")) {
                    Picker(t("ios.contacts.groups", "Groups"), selection: Binding(get: { model.filter }, set: { model.filter = $0 })) {
                        ForEach(model.groups) { g in Text(g.name).tag(ContactsFilter.group(g.name)) }
                    }
                }
            }
        } label: {
            Label(model.title, systemImage: "line.3.horizontal.decrease.circle")
                .labelStyle(.titleAndIcon).lineLimit(1)
        }
    }
}

/// The A–Z strip on the right: touch or drag along it to jump to a letter.
struct SectionIndex: View {
    let letters: [String]
    let pick: (String) -> Void
    @State private var last: String?

    var body: some View {
        GeometryReader { geo in
            let h = geo.size.height
            VStack(spacing: 0) {
                ForEach(letters, id: \.self) { l in
                    Text(l).font(.system(size: 11, weight: .semibold)).foregroundStyle(ConTokens.accentText)
                        .frame(maxWidth: .infinity).frame(height: min(18, h / CGFloat(max(letters.count, 1))))
                }
            }
            .frame(width: 22)
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { g in
                let rowH = min(18, h / CGFloat(max(letters.count, 1)))
                let total = rowH * CGFloat(letters.count)
                let top = (h - total) / 2
                let i = Int(((g.location.y - top) / rowH).rounded(.down))
                guard letters.indices.contains(i), letters[i] != last else { return }
                last = letters[i]
                pick(letters[i])
            }
            .onEnded { _ in last = nil })
            .frame(maxWidth: .infinity, alignment: .trailing)
        }
        .frame(width: 26)
        .accessibilityHidden(true)
    }
}

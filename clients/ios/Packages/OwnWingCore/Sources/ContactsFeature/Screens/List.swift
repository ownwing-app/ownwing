import SwiftUI
import OwnWingCore
import OwnWingUI
import ContactsCore

/// A contact's picture, or their initials on Contacts' own soft colour (a company: a building).
struct ContactAvatar: View {
    let contact: ConContact
    var size: CGFloat = 40
    /// the hub card has no environment: it passes the model
    var model: ContactsModel?
    @Environment(ContactsModel.self) private var env: ContactsModel?

    var body: some View {
        let m = model ?? env, look = ModuleStyle.contacts
        Group {
            if let url = m?.photoURL(contact), let headers = m?.headers {
                RemoteImage(url, headers: headers, maxPixel: size * 3, contentMode: .fill, placeholder: look.soft)
            } else if contact.isCompany {
                Image(systemName: "building.2").font(.system(size: size * 0.4, weight: .semibold))
            } else {
                Text(contact.initials).font(.custom(Typeface.name, fixedSize: size * 0.38))
            }
        }
        .foregroundStyle(look.text)
        .frame(width: size, height: size)
        .background(look.soft)
        .clipShape(Circle())
        .accessibilityHidden(true)
    }
}

/// The main screen: search, the favourites in a row, then contacts in A–Z sections with an index on the right;
/// what it shows (everyone, favourites, a book, a group) is chosen in the top row.
struct ContactsHome: View {
    @Environment(ContactsModel.self) private var model

    var body: some View {
        @Bindable var model = model
        let sections = model.sections
        ScrollViewReader { proxy in
            GroupedList {
                if let e = model.contacts.error { ErrorBanner(e) { Task { await model.refresh() } }.listRowSeparator(.hidden) }
                Section {
                    HStack(spacing: 10) {
                        Image(systemName: "magnifyingglass").foregroundStyle(Palette.label2)
                        TextField(t("ios.contacts.search.prompt", "Search"), text: $model.query)
                            .submitLabel(.search).autocorrectionDisabled()
                        if !model.query.isEmpty {
                            Button { model.query = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(Palette.label2) }
                                .buttonStyle(.plain)
                                .accessibilityLabel(t("ios.contacts.search.clear", "Clear search"))
                        }
                    }
                    .searchWell()
                    .listRowSeparator(.hidden)
                    if model.query.isEmpty, model.filter == .all { favorites }
                }
                ForEach(sections) { s in
                    // the A–Z index scrolls to a letter by its id
                    letterSection(s).id(s.letter)
                }
                if sections.isEmpty && !model.contacts.isLoading {
                    MessageView(model.query.isEmpty ? .noContacts : .nothingFound,
                                title: model.query.isEmpty ? t("ios.contacts.empty", "No contacts") : t("ios.contacts.search.none", "No contacts match “{q}”.", ["q": model.query]),
                                message: model.query.isEmpty ? t("ios.contacts.empty_note", "Add one with +, or import a file from the menu.") : nil)
                        .listRowInsets(.sheet).listRowSeparator(.hidden)
                } else {
                    Text(countText).font(.footnote).foregroundStyle(Palette.label2).frame(maxWidth: .infinity).listRowSeparator(.hidden)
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
        .listSectionSpacing(4)
        .roomTitle(model.title)
        .toolbar {
            RoomTool(.topBarLeading) { OwnWingHubButton(.contacts) }
            RoomTool {
                HStack(spacing: 14) {
                    FilterMenu()
                    ModuleAccountMenu(extra: moreItems) { model.path.append(.settings) }
                }
            }
        }
        .refreshable { await model.refresh() }
    }

    /// The favourites as faces, over everyone.
    @ViewBuilder var favorites: some View {
        let list = ConLayout.sorted(model.all.filter(\.favorite), by: model.settings.sortBy)
        if !list.isEmpty {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 14) {
                    ForEach(list) { c in
                        Button { model.path.append(.contact(c.id)) } label: {
                            VStack(spacing: 6) {
                                ContactAvatar(contact: c, size: 56)
                                Text(c.name.given.isEmpty ? c.shownName : c.name.given).font(.caption.weight(.semibold)).foregroundStyle(Brand.ink2).lineLimit(1)
                            }
                            .frame(width: 62)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(c.shownName)
                    }
                }
                .padding(.horizontal, Metrics.gutter)
            }
            .listRowInsets(EdgeInsets(top: 6, leading: 0, bottom: 6, trailing: 0))
            .listRowSeparator(.hidden)
        }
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
                            .tint(ModuleStyle.contacts.text)
                        }
                    }
            }
        } header: { SectionHead(s.letter) }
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
                Text(contact.shownName).font(.callout.weight(.semibold)).foregroundStyle(Palette.label).lineLimit(1)
                if !contact.subtitle.isEmpty { Text(contact.subtitle).font(.caption).foregroundStyle(Palette.label2).lineLimit(1) }
            }
            Spacer(minLength: 0)
            if contact.favorite { Image(systemName: "star.fill").font(.caption).foregroundStyle(ModuleStyle.contacts.text) }
        }
        .contentShape(Rectangle())
    }
}

/// What the list shows: All, Favourites, each address book, each group.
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
            Image(systemName: "line.3.horizontal.decrease").frame(minWidth: 30, minHeight: 44)
        }
        .accessibilityLabel(t("ios.contacts.filter", "Show"))
        .accessibilityValue(model.title)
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
                    Text(l).font(.system(size: 11, weight: .semibold)).foregroundStyle(ModuleStyle.contacts.text)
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

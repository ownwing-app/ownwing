import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import ContactsCore

/// What the list shows: everyone, the favourites, one address book, or one group.
public enum ContactsFilter: Hashable, Sendable {
    case all
    case favorites
    case book(String)
    case group(String)
}

/// Screens a Contacts navigation stack pushes.
public enum ContactsRoute: Hashable {
    case contact(String)
    case settings
    case groups
    case duplicates
}

/// Sheets over Contacts (one at a time).
enum ContactsSheet: Identifiable {
    case editor(ConDraft, ConContact?)
    case books
    case newBook
    case shareBook(ConBook)
    case photosLink(ConContact)
    case members(String)

    var id: String {
        switch self {
        case .editor(_, let c): "editor-\(c?.id ?? "new")"
        case .books: "books"
        case .newBook: "new-book"
        case .shareBook(let b): "share-\(b.id)"
        case .photosLink(let c): "photos-\(c.id)"
        case .members(let g): "members-\(g)"
        }
    }
}

/// A file made for the share sheet (an exported vCard or CSV).
struct ShareFile: Identifiable, Equatable {
    let id = UUID()
    let url: URL
}

/// Contacts' state on the phone: the person, the books, every contact they can see (filtered on
/// the phone, so search and the letters answer at once), groups and duplicates; every change is
/// shown at once, then saved, like the web.
@MainActor @Observable
public final class ContactsModel {
    public let api: ContactsAPI
    public internal(set) var me: Loadable<ConMe> = .idle
    var books: Loadable<[ConBook]> = .idle
    public internal(set) var contacts: Loadable<[ConContact]> = .idle
    var groups: [ConGroup] = []
    var people: [ConPerson] = []
    var settings = ConSettings()
    var duplicates: Loadable<[ConDuplicates.Group]> = .idle
    /// Photos' people can be linked (the install has Photos)
    var photosAvailable = false

    var filter: ContactsFilter = .all
    var query = ""
    var path: [ContactsRoute] = []
    var sheet: ContactsSheet?
    /// The Mac's card beside the list (macos.md § 1: fewer levels): the contact selected in the list. The iPhone
    /// pushes the card instead.
    var selected: String?
    var shareFile: ShareFile?
    /// the book a picked file goes into (the file picker is open when set)
    var importTarget: String?
    var showImporter = false
    var toast: String?
    var toastIsError = false
    /// auth headers and address for the pictures
    var headers: [String: String] = [:]
    var baseURL: URL?

    public init(api: ContactsAPI) { self.api = api }

    // MARK: loading

    func start() async {
        headers = await api.client.authHeaders()
        baseURL = await api.client.baseURL
        async let m: Void = loadMe()
        async let b: Void = loadBooks()
        async let c: Void = loadContacts()
        _ = await (m, b, c)
        async let g: Void = loadGroups()
        async let p: Void = loadPeople()
        async let ph: Void = loadPhotosAvailable()
        _ = await (g, p, ph)
    }

    func loadMe() async {
        me.start()
        do {
            let m = try await api.me()
            me.finish(m)
            settings = m.settings
        } catch { me.fail(error) }
    }

    func loadBooks() async {
        books.start()
        do { books.finish(try await api.books()) } catch { books.fail(error) }
    }

    func loadContacts() async {
        contacts.start()
        do { contacts.finish(try await api.contacts()) } catch { contacts.fail(error) }
    }

    func loadGroups() async { groups = (try? await api.groups()) ?? groups }
    func loadPeople() async { people = (try? await api.people()) ?? people }
    func loadPhotosAvailable() async { photosAvailable = ((try? await api.photosPeople())?.available) ?? false }

    func loadDuplicates() async {
        duplicates.start()
        do { duplicates.finish(try await api.duplicates()) } catch { duplicates.fail(error) }
    }

    /// Everything shown again after a change.
    func refresh() async {
        async let b: Void = loadBooks()
        async let c: Void = loadContacts()
        async let g: Void = loadGroups()
        _ = await (b, c, g)
    }

    /// A contact Home found (`FoundTarget.contact`, the web's `/contact/<id>`): their card; closing it
    /// goes back to Home (`homeReturn`).
    public func open(contact id: String) {
        sheet = nil
        #if os(macOS)
        // the Mac shows the card beside the list; the window's sidebar is the way back to Home
        path = []
        selected = id
        #else
        path = [.contact(id)]
        homeReturn.open(depth: 1)
        #endif
    }

    /// The item Home opened here, which goes back to Home when it closes (the stack's depth: `path`).
    public var homeReturn = HomeReturn()

    // MARK: what's shown

    var bookList: [ConBook] { books.value ?? [] }
    var all: [ConContact] { contacts.value ?? [] }
    var writableBooks: [ConBook] { bookList.filter(\.writable) }
    func book(_ id: String) -> ConBook? { bookList.first { $0.id == id } }
    func contact(_ id: String) -> ConContact? { all.first { $0.id == id } }

    /// What the filter keeps (before the search).
    var filtered: [ConContact] {
        switch filter {
        case .all: all
        case .favorites: all.filter(\.favorite)
        case .book(let id): all.filter { $0.book == id }
        case .group(let g): all.filter { $0.groups.contains(g) }
        }
    }

    /// The list: the filter, then the search, then the A–Z sections.
    var sections: [ConLayout.Section] {
        let q = query.trimmingCharacters(in: .whitespaces)
        let list = q.isEmpty ? filtered : filtered.filter { ConLayout.matches($0, q) }
        return ConLayout.sections(list, by: settings.sortBy)
    }

    var title: String {
        switch filter {
        case .all: t("ios.contacts.filter.all", "All Contacts")
        case .favorites: t("ios.contacts.filter.favorites", "Favourites")
        case .book(let id): book(id)?.name ?? t("ios.contacts.title", "Contacts")
        case .group(let g): g
        }
    }

    func color(of book: String) -> Color { Color(css: self.book(book)?.color ?? "") ?? Palette.ink3 }

    func photoURL(_ c: ConContact) -> URL? {
        guard c.hasPhoto, let baseURL else { return nil }
        return APIClient.join(baseURL, "/api/contacts/\(ConIDs.path(c.id))/photo", [.init(name: "v", value: c.photoTag)])
    }

    func faceURL(_ face: Int) -> URL? {
        baseURL.map { APIClient.join($0, "/api/photos/faces/\(face)", []) }
    }

    // MARK: messages

    func say(_ text: String, error: Bool = false) {
        toast = text
        toastIsError = error
        let now = text
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(3))
            if toast == now { toast = nil }
        }
    }

    func fail(_ e: Error) { say(Loadable<Int>.apiError(e).localizedDescription, error: true) }

    // MARK: contacts

    func newContact() {
        guard let target = ConLayout.defaultBook(bookList) else {
            say(t("ios.contacts.no_book", "Add an address book first."), error: true)
            return
        }
        var d = ConDraft(book: target.id)
        // a new contact made inside a group or the favourites starts in it
        switch filter {
        case .group(let g): d.groups = [g]
        case .favorites: d.favorite = true
        case .book(let id): if book(id)?.writable == true { d.book = id }
        case .all: break
        }
        sheet = .editor(d, nil)
    }

    /// Opens the file picker for a book.
    func startImport(into book: String) {
        importTarget = book
        showImporter = true
    }

    func edit(_ c: ConContact) { sheet = .editor(ConDraft(c), c) }

    /// Saves the editor: a new contact, or a change; then the picture. True when it is saved.
    func save(_ d: ConDraft, original: ConContact?, photo: PhotoChange) async -> Bool {
        do {
            var saved: ConContact
            if let c = original {
                saved = try await api.update(c, d)
            } else {
                saved = try await api.create(d)
            }
            switch photo {
            case .keep: break
            case .set(let data): saved = try await api.setPhoto(saved, data)
            case .remove: if saved.hasPhoto { saved = try await api.removePhoto(saved) }
            }
            say(t("ios.contacts.toast.saved", "Saved “{name}”", ["name": saved.shownName]))
            await refresh()
            // a moved contact has a new id: the open card follows it
            if case .contact(let id) = path.last, id == original?.id, saved.id != id { path[path.count - 1] = .contact(saved.id) }
            return true
        } catch { fail(error); return false }
    }

    func delete(_ c: ContactsDeletion) async {
        do {
            try await api.delete(c.id)
            say(t("ios.contacts.toast.deleted", "Deleted “{name}”", ["name": c.name]))
            if case .contact(let id) = path.last, id == c.id { path.removeLast() }
            if selected == c.id { selected = nil }
            await refresh()
        } catch { fail(error) }
    }

    func setFavorite(_ c: ConContact, _ on: Bool) async {
        patchLocal(c.id) { $0.favorite = on }
        do { _ = try await api.patch(c, ["favorite": on]) } catch { fail(error); await loadContacts() }
    }

    func setGroups(_ c: ConContact, _ groups: [String]) async {
        patchLocal(c.id) { $0.groups = groups }
        do {
            _ = try await api.patch(c, ["groups": groups])
            await loadGroups()
        } catch { fail(error); await loadContacts() }
    }

    private func patchLocal(_ id: String, _ f: (inout ConContact) -> Void) {
        guard var list = contacts.value, let i = list.firstIndex(where: { $0.id == id }) else { return }
        f(&list[i])
        contacts = .loaded(list)
    }

    func link(_ c: ConContact, to person: Int?, usePhoto: Bool) async {
        do {
            _ = try await api.linkPhotosPerson(c, personId: person, usePhoto: usePhoto)
            await loadContacts()
        } catch { fail(error) }
    }

    // MARK: books and groups

    func rename(_ b: ConBook, _ name: String) async {
        do { _ = try await api.updateBook(b.id, name: name); await loadBooks() } catch { fail(error) }
    }

    func recolor(_ b: ConBook, _ hex: String) async {
        do { _ = try await api.updateBook(b.id, color: hex); await loadBooks() } catch { fail(error) }
    }

    func deleteBook(_ b: ConBook) async {
        do {
            try await api.deleteBook(b.id)
            if case .book(let id) = filter, id == b.id { filter = .all }
            await refresh()
        } catch { fail(error) }
    }

    func renameGroup(_ g: ConGroup, to name: String) async {
        do {
            try await api.renameGroup(g.name, to: name)
            if case .group(let n) = filter, n == g.name { filter = .group(name) }
            await refresh()
        } catch { fail(error) }
    }

    func deleteGroup(_ g: ConGroup) async {
        do {
            try await api.deleteGroup(g.name)
            if case .group(let n) = filter, n == g.name { filter = .all }
            await refresh()
        } catch { fail(error) }
    }

    func setMembers(_ group: String, add: [String], remove: [String]) async {
        do { try await api.setMembers(group, add: add, remove: remove); await refresh() } catch { fail(error) }
    }

    func merge(_ g: ConDuplicates.Group) async {
        do {
            let m = try await api.merge(g.contacts.map(\.id), keep: g.contacts.first?.id)
            say(t("ios.contacts.toast.merged", "Merged into “{name}”", ["name": m.shownName]))
            await refresh()
            await loadDuplicates()
        } catch { fail(error) }
    }

    func saveSettings(sortBy: ConSortBy? = nil, displayOrder: ConSortBy? = nil) async {
        do {
            settings = try await api.saveSettings(sortBy: sortBy, displayOrder: displayOrder)
            await loadContacts()
        } catch { fail(error) }
    }

    // MARK: import and export

    func importFile(_ url: URL, into book: String) async {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        guard let data = try? Data(contentsOf: url) else {
            say(t("ios.contacts.import.unreadable", "That file couldn't be read."), error: true)
            return
        }
        let csv = url.pathExtension.lowercased() == "csv"
        do {
            let r = try await api.importFile(data, into: book, csv: csv)
            say(t("ios.contacts.import.done", "{n, plural, one {Imported # contact} other {Imported # contacts}}", ["n": r.imported]) + (r.skipped > 0 ? " · " + t("ios.contacts.import.skipped", "{n, plural, one {# skipped} other {# skipped}}", ["n": r.skipped]) : ""))
            await refresh()
        } catch { fail(error) }
    }

    /// Fetches an export and offers it in the share sheet.
    func share(_ data: Data, name: String, ext: String) {
        let safe = name.map { $0.isLetter || $0.isNumber || $0 == " " || $0 == "-" ? $0 : "_" }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("\(String(safe).trimmingCharacters(in: .whitespaces).prefix(60)).\(ext)")
        do {
            try data.write(to: url, options: .atomic)
            shareFile = ShareFile(url: url)
        } catch { fail(error) }
    }

    func exportContact(_ c: ConContact) async {
        do { share(try await api.export(c.id), name: c.shownName, ext: "vcf") } catch { fail(error) }
    }

    func exportBook(_ b: ConBook, csv: Bool) async {
        do { share(try await api.exportBook(b.id, csv: csv), name: b.name, ext: csv ? "csv" : "vcf") } catch { fail(error) }
    }

    func exportAll(csv: Bool) async {
        let book: String? = if case .book(let id) = filter { id } else { nil }
        do { share(try await api.exportAll(csv: csv, book: book), name: t("ios.contacts.title", "Contacts"), ext: csv ? "csv" : "vcf") } catch { fail(error) }
    }

    /// The main screen answered 401: the session ended (OwnWing reconnects it).
    public var unauthorized: Bool { me.error?.isUnauthorized ?? false }
}

/// What a save does with the picture.
enum PhotoChange {
    case keep
    case set(Data)
    case remove
}

/// What `delete` needs of a contact.
struct ContactsDeletion {
    let id: String
    let name: String
    init(_ c: ConContact) { id = c.id; name = c.shownName }
}

/// Contacts' slate, the web's accent (its mark's; white text on it 4.8:1 or more).
enum ConTokens {
    static let accent = Color(light: 0x5B6983, dark: 0x63728C)
    /// the accent as text or a glyph (4.5:1 in both modes; `AccentText`)
    static let accentText = Color(accentText: 0x5B6983)
    static let accentSoft = Color(light: 0xECEFF4, dark: 0x232831)
}

/// The colours an address book can take (the web's swatches).
enum ConSwatches {
    static let all: [String] = ["#ff3b30", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff", "#0a84ff", "#5e5ce6", "#bf5af2", "#ff375f", "#a2845e", "#8e8e93"]
}

/// Labels in the person's language: the contract's keywords, or their own text as written.
enum ConLabelText {
    static func title(_ label: String) -> String {
        switch label {
        case "mobile": t("ios.contacts.label.mobile", "mobile")
        case "iphone": t("ios.contacts.label.iphone", "iPhone")
        case "home": t("ios.contacts.label.home", "home")
        case "work": t("ios.contacts.label.work", "work")
        case "main": t("ios.contacts.label.main", "main")
        case "home-fax": t("ios.contacts.label.home_fax", "home fax")
        case "work-fax": t("ios.contacts.label.work_fax", "work fax")
        case "pager": t("ios.contacts.label.pager", "pager")
        case "other": t("ios.contacts.label.other", "other")
        case "homepage": t("ios.contacts.label.homepage", "homepage")
        case "anniversary": t("ios.contacts.label.anniversary", "anniversary")
        case "spouse": t("ios.contacts.label.spouse", "spouse")
        case "partner": t("ios.contacts.label.partner", "partner")
        case "child": t("ios.contacts.label.child", "child")
        case "parent": t("ios.contacts.label.parent", "parent")
        case "mother": t("ios.contacts.label.mother", "mother")
        case "father": t("ios.contacts.label.father", "father")
        case "sibling": t("ios.contacts.label.sibling", "sibling")
        case "brother": t("ios.contacts.label.brother", "brother")
        case "sister": t("ios.contacts.label.sister", "sister")
        case "friend": t("ios.contacts.label.friend", "friend")
        case "assistant": t("ios.contacts.label.assistant", "assistant")
        case "manager": t("ios.contacts.label.manager", "manager")
        case "mastodon": "Mastodon"
        case "x": "X"
        case "facebook": "Facebook"
        case "instagram": "Instagram"
        case "linkedin": "LinkedIn"
        case "github": "GitHub"
        default: label
        }
    }
}

/// Dates and numbers in the person's language.
enum ConFormat {
    static func date(_ d: ConDate) -> String {
        let f = DateFormatter()
        f.locale = I18n.locale
        f.timeZone = TimeZone(identifier: "UTC")
        f.setLocalizedDateFormatFromTemplate(d.year == nil ? "MMMMd" : "yMMMMd")
        return f.string(from: d.date)
    }

    /// "in 3 days", "today", "tomorrow"
    static func inDays(_ n: Int) -> String {
        switch n {
        case 0: t("ios.contacts.today", "today")
        case 1: t("ios.contacts.tomorrow", "tomorrow")
        default: t("ios.contacts.in_days", "in {n} days", ["n": n])
        }
    }
}

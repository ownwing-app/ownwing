import SwiftUI
import UniformTypeIdentifiers
import OwnWingCore
import OwnWingUI
import ContactsCore

/// Contacts, full screen inside OwnWing: everyone, favourites and the address books in the floating bar,
/// with New contact beside it; the list has search and the A–Z letters, and the top row what it shows
/// (a book, a group); a card opens on a tap.
public struct ContactsApp: View {
    @State private var model: ContactsModel
    /// Opened from OwnWing's Settings › Apps › Contacts: straight to its settings.
    @Environment(\.moduleEntry) private var entry
    @Environment(\.goHome) private var goHome

    public init(model: ContactsModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        @Bindable var model = model
        NavigationStack(path: $model.path) {
            ContactsHome()
                .roomStack()
                .navigationDestination(for: ContactsRoute.self) { r in
                    Group {
                        switch r {
                        case .contact(let id): ContactDetail(id: id)
                        case .settings: ContactsSettingsScreen()
                        case .groups: GroupsScreen()
                        case .duplicates: DuplicatesScreen()
                        }
                    }
                    .roomPage()
                }
        }
        .roomBar([
            RoomPlace(ContactsPlace.all, t("ios.contacts.title", "Contacts"), symbol: "person.2"),
            RoomPlace(ContactsPlace.favorites, t("ios.contacts.filter.favorites", "Favourites"), symbol: "star"),
            RoomPlace(ContactsPlace.books, t("ios.contacts.books", "Address Books"), symbol: "book.closed"),
        ], selection: Binding(get: { model.filter == .all ? .all : model.filter == .favorites ? .favorites : .books }, set: { place in
            switch place {
            case .all: model.path = []; model.filter = .all
            case .favorites: model.path = []; model.filter = .favorites
            case .books: model.sheet = .books
            }
        })) {
            RoomMain(t("ios.contacts.new", "New contact")) { model.newContact() }
        }
        .reportsModuleDepth(model.path.count)
        // opened at an item from Home: closing it goes back to Home
        .onChange(of: model.path.count, initial: true) { _, d in if model.homeReturn.moved(to: d) { goHome?.callAsFunction() } }
        .sheet(item: $model.sheet) { s in
            Group {
                switch s {
                case .editor(let d, let c): ContactEditor(draft: d, original: c)
                case .books: BooksSheet()
                case .newBook: NewBookSheet()
                case .shareBook(let b): ShareBookSheet(book: b)
                case .photosLink(let c): PhotosLinkSheet(contact: c)
                case .members(let g): GroupMembersSheet(group: g)
                }
            }
            .environment(model)
        }
        .sheet(item: $model.shareFile) { f in ShareSheet(items: [f.url]).presentationDetents([.medium, .large]) }
        .fileImporter(isPresented: $model.showImporter,
                      allowedContentTypes: [.vCard, .commaSeparatedText, .plainText], allowsMultipleSelection: false) { result in
            guard let target = model.importTarget, case .success(let urls) = result, let url = urls.first else { return }
            Task { await model.importFile(url, into: target) }
        }
        .overlay(alignment: .bottom) { ContactsToast(text: model.toast, error: model.toastIsError) }
        .animation(OwnWingMotion.everyday, value: model.toast)
        .room(.contacts)
        .environment(model)
        .task {
            if entry == .settings { model.path = [.settings] }
            #if DEBUG
            if !ContactsModel.devRouted, let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("contacts/") {
                ContactsModel.devRouted = true
                await model.start()
                model.applyDevRoute(String(r.dropFirst("contacts/".count)))
                return
            }
            #endif
            await model.start()
        }
    }
}

private enum ContactsPlace: Hashable { case all, favorites, books }

/// UIKit's share sheet (Save to Files is in it): SwiftUI's ShareLink can't wait for a download.
struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }
    func updateUIViewController(_ vc: UIActivityViewController, context: Context) {}
}

/// A short message above the bottom bar.
struct ContactsToast: View {
    let text: String?
    let error: Bool
    var body: some View {
        if let text {
            ToastBar(text, symbol: error ? "exclamationmark.circle.fill" : nil) { EmptyView() }
            .padding(.horizontal, 14).padding(.bottom, 92)
            .transition(.move(edge: .bottom).combined(with: .opacity))
        }
    }
}

#if DEBUG
extension ContactsModel {
    /// once per launch
    static var devRouted = false

    /// OWNWING_DEV_ROUTE=contacts/<route> (simulator screenshots); `tools/scripts/agent/routes.sh` lists
    /// every route this matcher takes.
    func applyDevRoute(_ r: String) {
        switch r {
        case "list": filter = .all
        case "favorites": filter = .favorites
        case "family": if let b = bookList.first(where: \.family) { filter = .book(b.id) }
        case "search": query = "a"
        case "settings": path = [.settings]
        case "groups": path = [.groups]
        case "duplicates": path = [.duplicates]
        case "books": sheet = .books
        case "new": newContact()
        case "detail": if let c = sections.first?.contacts.first { path = [.contact(c.id)] }
        // a contact linked to a Photos person; linked-open then taps "See their photos" (the Photos module opens on them)
        case "linked", "linked-open": if let c = sections.flatMap(\.contacts).first(where: { $0.photosPerson != nil }) { path = [.contact(c.id)] }
        case "edit": if let c = sections.first?.contacts.first { edit(c) }
        case "photos": if let c = sections.first?.contacts.first { sheet = .photosLink(c) }
        case "share": if let b = bookList.first(where: \.shareable) { sheet = .shareBook(b) }
        default: break
        }
    }
}
#endif

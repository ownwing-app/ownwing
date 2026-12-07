import SwiftUI
import UniformTypeIdentifiers
import OwnWingCore
import OwnWingUI
import ContactsCore

/// Contacts, full screen inside OwnWing: the list with search, the A–Z letters and the filter
/// (everyone, favourites, an address book, a group) at the bottom; a card opens on a tap; the way
/// back to OwnWing top left, the account menu top right. Contacts' slate is the one accent.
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
            Group {
                #if os(macOS)
                ContactsSplit()
                #else
                ContactsHome()
                #endif
            }
                .navigationDestination(for: ContactsRoute.self) { r in
                    switch r {
                    case .contact(let id): ContactDetail(id: id)
                    case .settings: ContactsSettingsScreen()
                    case .groups: GroupsScreen()
                    case .duplicates: DuplicatesScreen()
                    }
                }
        }
        .reportsModuleDepth(model.path.count)
        #if os(macOS)
        // a card opened from the list's level shows beside the list, not pushed over it
        .onChange(of: model.path) { _, p in
            if p.count == 1, case .contact(let id) = p[0] { model.selected = id; model.path = [] }
        }
        #endif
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
            // a Mac sheet: a grouped form, the card's editor taller than the rest
            .macSheet(width: 520, height: { if case .editor = s { 640 } else { 480 } }())
            .environment(model)
            .tint(ConTokens.accentText)
        }
        #if os(iOS)
        .sheet(item: $model.shareFile) { f in ShareSheet(items: [f.url]).presentationDetents([.medium, .large]) }
        #else
        .onChange(of: model.shareFile) { _, f in
            guard let f else { return }
            model.shareFile = nil
            ShareSheet.show([f.url])
        }
        #endif
        .fileImporter(isPresented: $model.showImporter,
                      allowedContentTypes: [.vCard, .commaSeparatedText, .plainText], allowsMultipleSelection: false) { result in
            guard let target = model.importTarget, case .success(let urls) = result, let url = urls.first else { return }
            Task { await model.importFile(url, into: target) }
        }
        .overlay(alignment: .bottom) { ContactsToast(text: model.toast, error: model.toastIsError) }
        .animation(.spring(duration: 0.35), value: model.toast)
        .tint(ConTokens.accentText)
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

#if os(macOS)
/// Contacts on the Mac, as Apple's: the list and, beside it, the selected contact's card.
struct ContactsSplit: View {
    @Environment(ContactsModel.self) private var model

    var body: some View {
        HStack(spacing: 0) {
            ContactsHome()
                .frame(width: 280)
            Divider()
            Group {
                if let id = model.selected {
                    ContactDetail(id: id).id(id)
                } else {
                    MessageView(symbol: "person.crop.circle", title: t("ios.contacts.none_selected", "No contact selected"))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        // the first contact shows at the start, as Contacts opens on one
        .onChange(of: model.sections.first?.contacts.first?.id, initial: true) { _, first in
            if model.selected == nil { model.selected = first }
        }
    }
}
#endif

#if os(iOS)
/// UIKit's share sheet (Save to Files is in it): SwiftUI's ShareLink can't wait for a download.
struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }
    func updateUIViewController(_ vc: UIActivityViewController, context: Context) {}
}
#else
/// The Mac's sharing picker, under the window's top edge.
enum ShareSheet {
    @MainActor static func show(_ items: [Any]) {
        guard let view = NSApp.keyWindow?.contentView else { return }
        let anchor = NSRect(x: view.bounds.midX, y: view.bounds.maxY - 1, width: 1, height: 1)
        NSSharingServicePicker(items: items).show(relativeTo: anchor, of: view, preferredEdge: .minY)
    }
}
#endif

/// A short message above the bottom bar.
struct ContactsToast: View {
    let text: String?
    let error: Bool
    var body: some View {
        if let text {
            HStack(spacing: 10) {
                if error { Image(systemName: "exclamationmark.circle.fill").foregroundStyle(Palette.danger) }
                Text(text).font(.subheadline.weight(.medium)).lineLimit(3)
            }
            .padding(.horizontal, 18).padding(.vertical, 14)
            .glassEffect(.regular, in: Capsule())
            .padding(.horizontal, 16).padding(.bottom, 70)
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

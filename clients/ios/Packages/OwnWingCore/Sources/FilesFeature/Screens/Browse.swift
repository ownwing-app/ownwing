import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// How a folder is sorted and shown (per phone, like the web's per browser: `files.sort` and
/// `files.sort.desc`).
enum FilesSort: String, CaseIterable, Identifiable {
    case name, modified, size, kind
    var id: String { rawValue }
    var label: String {
        switch self {
        case .name: t("ios.files.sort.name", "Name")
        case .modified: t("ios.files.sort.modified", "Modified")
        case .size: t("ios.files.sort.size", "Size")
        case .kind: t("ios.files.sort.kind", "Kind")
        }
    }

    /// Modified and Size start newest or largest first, Name and Kind A to Z (the web's sort menu).
    var startsDescending: Bool { self == .modified || self == .size }

    /// The order's words for this key ("Newest first", "Largest first", "A to Z").
    func order(descending: Bool) -> String {
        switch self {
        case .modified: descending ? t("ios.files.sort.newest_first", "Newest first") : t("ios.files.sort.oldest_first", "Oldest first")
        case .size: descending ? t("ios.files.sort.largest_first", "Largest first") : t("ios.files.sort.smallest_first", "Smallest first")
        case .name, .kind: descending ? t("ios.files.sort.z_to_a", "Z to A") : t("ios.files.sort.a_to_z", "A to Z")
        }
    }

    /// Folders first, then by the key (names compared like Finder).
    func sorted(_ items: [FilesNode], descending: Bool) -> [FilesNode] {
        items.sorted { a, b in
            if a.folder != b.folder { return a.folder }
            let byName = a.name.localizedStandardCompare(b.name)
            switch self {
            case .name: return descending ? byName == .orderedDescending : byName == .orderedAscending
            case .modified: return a.mtime == b.mtime ? byName == .orderedAscending : (descending ? a.mtime > b.mtime : a.mtime < b.mtime)
            case .size: return a.size == b.size ? byName == .orderedAscending : (descending ? a.size > b.size : a.size < b.size)
            case .kind: return a.mime == b.mime ? byName == .orderedAscending : (descending ? a.mime > b.mime : a.mime < b.mime)
            }
        }
    }
}

/// Sort by, in a sort menu (a folder's, Starred's), the web's way: another key starts in its own
/// direction, the current one again flips it; the current one shows its order.
struct FilesSortChoices: View {
    @AppStorage("files.sort") private var sortRaw = FilesSort.name.rawValue
    @AppStorage("files.sort.desc") private var desc = false

    var body: some View {
        let current = FilesSort(rawValue: sortRaw) ?? .name
        Section(t("ios.files.sort.by", "Sort by")) {
            ForEach(FilesSort.allCases) { s in
                Button {
                    desc = s == current ? !desc : s.startsDescending
                    sortRaw = s.rawValue
                } label: {
                    if s == current {
                        Label {
                            Text(s.label)
                            Text(s.order(descending: desc))
                        } icon: { Image(systemName: "checkmark") }
                    } else {
                        Text(s.label)
                    }
                }
            }
        }
    }
}

/// A folder: its path (every parent a tap away), the note of an app folder, its items in a list or
/// a grid, and New: a folder, pictures from Photos, files from Files.
struct FolderScreen: View {
    let id: Int
    let name: String
    /// the tab's root (My Drive): back to OwnWing and the account menu
    var root = false
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push
    @AppStorage("files.sort") private var sortRaw = FilesSort.name.rawValue
    @AppStorage("files.sort.desc") private var desc = false
    @AppStorage("files.view") private var view = "list"
    @State private var selection = FilesSelection()

    var body: some View {
        let state = model.listing(id)
        let listing = state.value
        let title = id == 1 ? t("ios.files.tab.drive", "My Drive") : (listing?.folder.name ?? name)
        let items = (FilesSort(rawValue: sortRaw) ?? .name).sorted(listing?.items ?? [], descending: desc)
        let readonly = listing?.folder.readonly ?? false
        Group {
            if listing == nil, let e = state.error {
                MessageView(symbol: "wifi.exclamationmark", title: t("ios.files.folder.missing", "This folder isn't here"), message: e.localizedDescription, action: (t("ios.files.try_again", "Try again"), { Task { await model.load(id) } }))
            } else if listing == nil {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if view == "grid" {
                ScrollView {
                    if !mac {
                        header(listing!, items: items)
                            .padding(.horizontal, 16)
                    }
                    // the Mac's icon view: Finder-sized tiles, 20 from the window's edges
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: mac ? 112 : 150), spacing: mac ? 8 : 12)], spacing: mac ? 8 : 12) {
                        ForEach(items) { n in
                            SelectableCard(node: n, list: items, selection: $selection) { model.open(n, in: items) { push?($0) } }
                        }
                    }
                    .padding(.horizontal, mac ? Metrics.gutter - 6 : 16)
                    .padding(.vertical, mac ? 14 : 0)
                    if items.isEmpty { empty(readonly: readonly) }
                }
                .refreshable { await model.load(id) }
            } else {
                FilesList(selection: $selection, items: items, mac: .table(sortable: true, showWhere: false), open: { n in model.open(n, in: items) { push?($0) } }, delete: { ns in
                    let free = ns.filter { !FilesRules.fixed($0) }
                    if !free.isEmpty { Task { await model.moveToTrash(free) } }
                }) {
                    PhoneHeaderSection {
                        ForEach(items) { n in
                            SelectableRow(node: n, list: items, selection: $selection) {
                                model.open(n, in: items) { push?($0) }
                            } trailing: {
                                if !FilesRules.fixed(n) {
                                    Button(t("ios.files.swipe.trash", "Trash" /* verb */), systemImage: "trash", role: .destructive) { Task { await model.moveToTrash([n]) } }
                                }
                            } leading: {
                                Button(n.starred ? t("ios.files.swipe.unstar", "Unstar") : t("ios.files.swipe.star", "Star" /* verb */), systemImage: n.starred ? "star.slash" : "star") { Task { await model.star([n], !n.starred) } }
                                    .tint(Color(oklch: 0.78, 0.15, 85))
                            }
                        }
                    } header: {
                        // on the Mac the path and the count are the bottom bar's (Finder's)
                        if !mac { header(listing!, items: items).textCase(nil).padding(.horizontal, -20) }
                    }
                    if items.isEmpty, !mac {
                        empty(readonly: readonly).listRowBackground(Color.clear).listRowInsets(EdgeInsets())
                    }
                }
                .macListBackground()
                .overlay { if mac, items.isEmpty { empty(readonly: readonly) } }
                .refreshable { await model.load(id) }
            }
        }
        .background(FilesTokens.shell.ignoresSafeArea())
        #if os(macOS)
        .safeAreaInset(edge: .top, spacing: 0) {
            if let app = listing?.folder.app {
                AppNote(app: app, readonly: readonly).padding(.horizontal, Metrics.gutter).padding(.vertical, 10)
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if let l = listing { FilesPathBar(path: l.path, summary: summary(items)) }
        }
        #endif
        .navigationTitle(selection.title(else: title))
        #if os(macOS)
        .navigationSubtitle(listing.map { _ in summary(items) } ?? "")
        #endif
        .navigationBarTitleDisplayMode(id == 1 ? .large : .inline)
        .filesChrome(root: root && !selection.on) {
            if !selection.on { tools(listing, title: title, readonly: readonly, empty: items.isEmpty) }
        }
        .filesSelectMode($selection, items: items)
        .task(id: id) { await model.load(id) }
        #if DEBUG
        .task(id: items.count) { if id == 1, !selection.on, let s = FilesSelection.dev(items, at: "drive") { selection = s } }
        #endif
    }

    @ViewBuilder func tools(_ listing: FilesListing?, title: String, readonly: Bool, empty: Bool) -> some View {
        Menu {
            // Select first, as in the Files app's menu (the top bar has no room for one more button)
            if !empty { Section { FilesSelectButton(selection: $selection, inMenu: true) } }
            FilesSortChoices()
            Picker(t("ios.files.view", "View"), selection: $view) {
                Label(t("ios.files.view.list", "List"), systemImage: "list.bullet").tag("list")
                Label(t("ios.files.view.grid", "Grid"), systemImage: "square.grid.2x2").tag("grid")
            }
            // the Trash isn't a tab (the five are My Drive, Shared, Recent, Starred, search): it opens from here
            if id == 1 {
                // the web's sidebar places that aren't tabs: Ask your files, Tidy up (P4), the Trash
                Section {
                    Button(t("ios.files.ask.title", "Ask your files"), systemImage: "bubble.left.and.text.bubble.right") { push?(.ask) }
                    Button(t("ios.files.tidy.title", "Tidy up"), systemImage: "wand.and.stars") { push?(.tidy) }
                    Button(t("ios.files.tab.trash", "Trash"), systemImage: "trash") { push?(.trash) }
                }
            }
        } label: { Image(systemName: "line.3.horizontal.decrease") }
        .accessibilityLabel(t("ios.files.sort_view", "Sort and view"))
        // the web's folder tools: the whole folder as a ZIP, its details (not My Drive itself)
        if id != 1, let folder = listing?.folder {
            Menu {
                Button(t("ios.files.folder.download", "Download this folder (ZIP)"), systemImage: "arrow.down.circle") { Task { await model.share([folder]) } }
                Button(t("ios.files.folder.details", "Folder details"), systemImage: "info.circle") { model.sheet = .info(folder) }
            } label: { Image(systemName: "ellipsis") }
            .accessibilityLabel(t("ios.files.folder.more", "This folder"))
        }
        NewMenu(folder: id, name: title, readonly: readonly)
    }

    private var mac: Bool { AppleDevice.isMac }

    /// "3 folders · 3 files · 117 bytes"
    func summary(_ items: [FilesNode]) -> String {
        let files = items.filter { !$0.folder }
        return files.isEmpty
            ? t("ios.files.summary", "{folders} · {files}", ["folders": FilesFormat.folders(items.count - files.count), "files": FilesFormat.files(files.count)])
            : t("ios.files.summary_size", "{folders} · {files} · {size}", ["folders": FilesFormat.folders(items.count - files.count), "files": FilesFormat.files(files.count), "size": FilesFormat.bytes(files.reduce(0) { $0 + $1.size })])
    }

    @ViewBuilder func header(_ l: FilesListing, items: [FilesNode]) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            if l.path.count > 1 { FolderCrumbs(path: l.path).padding(.horizontal, -10) }
            Text(summary(items))
                .font(.subheadline).foregroundStyle(FilesTokens.ink3)
            if let app = l.folder.app { AppNote(app: app, readonly: l.folder.readonly) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.bottom, 6)
    }

    func empty(readonly: Bool) -> some View {
        VStack(spacing: 10) {
            Image(systemName: "arrow.up.doc").font(.system(size: Metrics.type(30), weight: .medium)).foregroundStyle(Iris.text)
                .frame(width: 64, height: 64).background(Iris.soft, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
            Text(id == 1 ? t("ios.files.empty.drive", "Your drive is empty") : t("ios.files.empty.folder", "This folder is empty")).font(.headline).foregroundStyle(FilesTokens.ink)
            Text(readonly ? t("ios.files.empty.app", "Its app puts files here.") : t("ios.files.empty.hint", "Add pictures from Photos, files from Files, or a folder."))
                .font(.subheadline).foregroundStyle(FilesTokens.ink3).multilineTextAlignment(.center)
            if !readonly {
                HStack {
                    Button { model.picking = (.photos, id, model.folderName(id)) } label: { Label(t("ios.files.source.photos", "Photos"), systemImage: "photo.on.rectangle") }
                        .buttonStyle(.borderedProminent).tint(FilesTokens.primary)
                    Button { model.picking = (.files, id, model.folderName(id)) } label: { Label(t("ios.files.app", "Files"), systemImage: "folder") }
                        .buttonStyle(.bordered)
                }
                .padding(.top, 4)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 40)
    }
}

/// New: a folder here, pictures and videos from Photos, files from Files (into this folder).
struct NewMenu: View {
    let folder: Int
    let name: String
    let readonly: Bool
    @Environment(FilesModel.self) private var model

    var body: some View {
        Menu {
            if readonly {
                Section(t("ios.files.new.managed", "Managed by its app: nothing can go in here from Files")) {}
            } else {
                Button(t("ios.files.sheet.new_folder", "New folder"), systemImage: "folder.badge.plus") { model.sheet = .newFolder(parent: folder, name: name) }
                Button(t("ios.files.new.from_photos", "Upload from Photos"), systemImage: "photo.on.rectangle") { model.picking = (.photos, folder, name) }
                Button(t("ios.files.new.from_files", "Upload from Files"), systemImage: "folder") { model.picking = (.files, folder, name) }
                Button(t("ios.files.new.folder_from_files", "Upload a folder"), systemImage: "folder.badge.plus") { model.picking = (.folders, folder, name) }
                if FilesDocumentScanner.isSupported {
                    Button(t("ios.files.new.scan", "Scan documents"), systemImage: "doc.viewfinder") { model.scanning = (folder, name) }
                }
            }
        } label: { Image(systemName: "plus") }
        #if os(macOS)
        // the place's one primary action, prominent at the toolbar's trailing end (macos.md § 4)
        .menuStyle(.button)
        .buttonStyle(.borderedProminent)
        .menuIndicator(.hidden)
        #endif
        .accessibilityLabel(t("ios.files.new", "New" /* verb: add something */))
    }
}

/// Recent, Starred and Trash: lists outside a folder, each item with the folder it is in.
struct NodeListScreen: View {
    enum Kind { case recent, starred, trash }
    let kind: Kind
    /// a tab's root (Recent, Starred); the Trash is pushed (from My Drive's menu or Settings)
    var root = true
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push
    @AppStorage("files.sort") private var sortRaw = FilesSort.name.rawValue
    @AppStorage("files.sort.desc") private var desc = false
    @State private var selection = FilesSelection()

    var title: String {
        switch kind { case .recent: t("ios.files.tab.recent", "Recent"); case .starred: t("ios.files.tab.starred", "Starred"); case .trash: t("ios.files.tab.trash", "Trash") }
    }

    var body: some View {
        let state: Loadable<[FilesNode]> = switch kind { case .recent: model.recent; case .starred: model.starred; case .trash: model.trash }
        // Starred sorts like a folder (the web's Starred has the same sort menu); the rest keep the server's order
        let items = kind == .starred ? (FilesSort(rawValue: sortRaw) ?? .name).sorted(state.value ?? [], descending: desc) : (state.value ?? [])
        Group {
            if state.value == nil, let e = state.error {
                MessageView(symbol: "wifi.exclamationmark", title: t("ios.files.list.failed", "Couldn't load {title}", ["title": title]), message: e.localizedDescription, action: (t("ios.files.try_again", "Try again"), { Task { await load() } }))
            } else if state.value == nil {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                FilesList(selection: $selection, items: items, showInFolder: true, mac: .table(sortable: kind == .starred, showWhere: true, trash: kind == .trash), open: { n in
                    if kind == .trash { if !n.folder { model.open(n, in: items) { _ in } } } else { model.open(n, in: items) { push?($0) } }
                }, delete: { ns in
                    if kind == .trash { model.askPurge(ns) } else {
                        let free = ns.filter { !FilesRules.fixed($0) }
                        if !free.isEmpty { Task { await model.moveToTrash(free) } }
                    }
                }) {
                    PhoneHeaderSection {
                        ForEach(items) { n in
                            SelectableRow(node: n, list: items, selection: $selection, showWhere: true) {
                                if kind == .trash { if !n.folder { model.open(n, in: items) { _ in } } } else { model.open(n, in: items) { push?($0) } }
                            } trailing: {
                                if kind == .trash {
                                    Button(t("ios.files.swipe.delete", "Delete" /* verb */), systemImage: "trash", role: .destructive) { model.askPurge([n]) }
                                    Button(t("ios.files.menu.restore", "Restore"), systemImage: "arrow.uturn.backward") { Task { await model.restore([n]) } }.tint(Iris.text)
                                } else if !FilesRules.fixed(n) {
                                    Button(t("ios.files.swipe.trash", "Trash" /* verb */), systemImage: "trash", role: .destructive) { Task { await model.moveToTrash([n]) } }
                                }
                            }
                        }
                    } header: {
                        // on the Mac the note sits above the list, the count in the bottom bar
                        if let note, !AppleDevice.isMac { Text(note).textCase(nil).font(.subheadline).foregroundStyle(FilesTokens.ink3).padding(.horizontal, -20).padding(.bottom, 4) }
                    }
                    if items.isEmpty, !AppleDevice.isMac {
                        Text(emptyText).font(.subheadline).foregroundStyle(FilesTokens.ink3)
                            .frame(maxWidth: .infinity).padding(.vertical, 40).listRowBackground(Color.clear)
                    }
                }
                .macListBackground()
                .overlay { if AppleDevice.isMac, items.isEmpty { Text(emptyText).foregroundStyle(FilesTokens.ink3) } }
                .refreshable { await load() }
            }
        }
        .background(FilesTokens.shell.ignoresSafeArea())
        #if os(macOS)
        .safeAreaInset(edge: .top, spacing: 0) {
            if let note {
                Text(note).font(.subheadline).foregroundStyle(FilesTokens.ink3)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Metrics.gutter).padding(.vertical, 8)
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if let list = state.value { FilesPathBar(summary: FilesFormat.items(list.count)) }
        }
        #endif
        .navigationTitle(selection.title(else: title))
        #if os(macOS)
        .navigationSubtitle(state.value.map { FilesFormat.items($0.count) } ?? "")
        #endif
        .filesChrome(root: root && !selection.on) {
            if !selection.on {
                if kind == .starred {
                    Menu {
                        if !items.isEmpty { Section { FilesSelectButton(selection: $selection, inMenu: true) } }
                        FilesSortChoices()
                    } label: { Image(systemName: "line.3.horizontal.decrease") }
                        .accessibilityLabel(t("ios.files.sort.by", "Sort by"))
                } else if !items.isEmpty {
                    FilesSelectButton(selection: $selection)
                }
                if kind == .trash, !items.isEmpty {
                    Button(t("ios.files.empty_action", "Empty" /* verb: empty the trash */), role: .destructive) { model.askEmptyTrash() }.tint(FilesTokens.danger)
                }
            }
        }
        .filesSelectMode($selection, items: items, trash: kind == .trash)
        .task { await load() }
        #if DEBUG
        .task(id: items.count) { if !selection.on, let s = FilesSelection.dev(items, at: "\(kind)") { selection = s } }
        #endif
    }

    var note: String? {
        switch kind {
        case .recent: t("ios.files.note.recent", "What you added, changed or opened lately.")
        case .starred: nil
        case .trash: t("ios.files.note.trash", "Items are deleted for good {n, plural, one {# day} other {# days}} after they were trashed. Until then, Restore puts them back.", ["n": model.me.value?.trashDays ?? 30])
        }
    }

    var emptyText: String {
        switch kind {
        case .recent: t("ios.files.empty.recent", "Nothing yet.")
        case .starred: t("ios.files.empty.starred", "Star a file or folder to keep it here.")
        case .trash: t("ios.files.empty.trash", "The trash is empty.")
        }
    }

    func load() async {
        switch kind {
        case .recent: await model.loadRecent()
        case .starred: await model.loadStarred()
        case .trash: await model.loadTrash()
        }
    }
}

/// Search names (any part, any case), with the web's filters: a type, when it changed (Today, Last
/// 7 days, Last 30 days, Last 12 months), Starred (pages/Lists.tsx `Search`, the same chips in the
/// same order); a chip tapped again lets go.
struct SearchScreen: View {
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push
    @State private var query = ""
    @State private var kind: FilesKind?
    @State private var when: FilesWhen?
    @State private var starred = false
    @State private var tag: String?
    @State private var tags: [FilesTagCount] = []
    /// P4: a document type, only flagged files
    @State private var doctype: FilesDocType?
    @State private var sensitive = false
    @State private var results: Loadable<[FilesNode]> = .idle
    @State private var selection = FilesSelection()

    var body: some View {
        let items = results.value ?? []
        Group {
            #if os(macOS)
            // the Mac: the filters above Finder's list of what was found
            FilesList(selection: $selection, items: items, showInFolder: true, open: { n in model.open(n, in: items) { push?($0) } }) { found }
                .safeAreaInset(edge: .top, spacing: 0) {
                    VStack(alignment: .leading, spacing: 6) { chips }
                        .padding(.horizontal, Metrics.gutter).padding(.vertical, 10)
                }
            #else
            GroupedList {
                Section { chips }
                    .listRowSeparator(.hidden)
                found
            }
            .scrollContentBackground(.hidden)
            #endif
        }
        .background(FilesTokens.shell.ignoresSafeArea())
        .navigationTitle(selection.title(else: t("ios.files.search.title", "Search")))
        .filesChrome(root: !selection.on) {
            if !selection.on, !items.isEmpty { FilesSelectButton(selection: $selection) }
        }
        .filesSelectMode($selection, items: items)
        // the Mac: the toolbar's own search field (§ 11), not a drawer under it
        #if os(macOS)
        .searchable(text: $query, placement: .toolbar, prompt: t("ios.files.search.prompt_words", "Names and words in your drive"))
        #else
        .searchable(text: $query, prompt: t("ios.files.search.prompt_words", "Names and words in your drive"))
        #endif
        .task { tags = (try? await model.api.tags()) ?? [] }
        .task(id: "\(query)|\(kind?.rawValue ?? "")|\(when?.rawValue ?? "")|\(starred)|\(tag ?? "")|\(doctype?.rawValue ?? "")|\(sensitive)") {
            let q = query.trimmingCharacters(in: .whitespaces)
            guard !q.isEmpty || kind != nil || when != nil || starred || tag != nil || doctype != nil || sensitive else { results = .idle; return }
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled else { return }
            results.start()
            do { results.finish(try await model.api.search(q, kind: kind, after: when?.after(), starred: starred, tag: tag, doctype: doctype, sensitive: sensitive)) } catch { if !Task.isCancelled { results.fail(error) } }
        }
        #if DEBUG
        .task {
            // files/search-starred, files/search-week, files/search-select: the filters set at once
            guard let r = FilesModel.devSearch else { return }
            if r == "starred" { starred = true }
            if let w = FilesWhen(rawValue: r) { when = w }
            if r == "select" { when = .year }
            if r == "meaning" { query = "lease for the flat" }
        }
        .task(id: items.count) { if !selection.on, let s = FilesSelection.dev(items, at: "search") { selection = s } }
        #endif
    }

    /// the filter rows: a type, when it changed and Starred, tags, document types
    @ViewBuilder var chips: some View {
                ScrollView(.horizontal) {
                    HStack(spacing: 8) {
                        chip(t("ios.files.search.all", "All"), on: kind == nil) { kind = nil }
                        // the web's type chips, in its order (pages/Lists.tsx `types`)
                        ForEach([FilesKind.folder, .doc, .sheet, .slides, .pdf, .image, .video, .audio, .archive, .code, .text], id: \.self) { k in
                            chip(k.label, on: kind == k) { kind = kind == k ? nil : k }
                        }
                    }
                }
                .scrollIndicators(.hidden)
                .listRowInsets(EdgeInsets(top: 4, leading: 0, bottom: 4, trailing: 0))
                .listRowBackground(Color.clear)
                // the web's second row: when it changed, then Starred
                ScrollView(.horizontal) {
                    HStack(spacing: 8) {
                        ForEach(FilesWhen.allCases, id: \.self) { w in
                            chip(w.label, on: when == w) { when = when == w ? nil : w }
                        }
                        chip(t("ios.files.tab.starred", "Starred"), symbol: starred ? "star.fill" : "star", on: starred) { starred.toggle() }
                    }
                }
                .scrollIndicators(.hidden)
                .listRowInsets(EdgeInsets(top: 4, leading: 0, bottom: 4, trailing: 0))
                .listRowBackground(Color.clear)
                .accessibilityElement(children: .contain)
                .accessibilityLabel(t("ios.files.search.when", "When"))
                // the web's third row: the person's tags (P3)
                if !tags.isEmpty {
                    ScrollView(.horizontal) {
                        HStack(spacing: 8) {
                            ForEach(tags) { x in
                                chip("# \(x.tag)", on: tag?.caseInsensitiveCompare(x.tag) == .orderedSame) { tag = tag?.caseInsensitiveCompare(x.tag) == .orderedSame ? nil : x.tag }
                            }
                        }
                    }
                    .scrollIndicators(.hidden)
                    .listRowInsets(EdgeInsets(top: 4, leading: 0, bottom: 4, trailing: 0))
                    .listRowBackground(Color.clear)
                    .accessibilityElement(children: .contain)
                    .accessibilityLabel(t("ios.files.tags", "Tags"))
                }
                // the web's fourth row (P4): what the document is, then Sensitive
                ScrollView(.horizontal) {
                    HStack(spacing: 8) {
                        ForEach(FilesDocType.chips) { d in
                            chip(d.label, on: doctype == d) { doctype = doctype == d ? nil : d }
                        }
                        chip(t("ios.files.search.sensitive", "Sensitive"), symbol: "exclamationmark.shield", on: sensitive) { sensitive.toggle() }
                    }
                }
                .scrollIndicators(.hidden)
                .listRowInsets(EdgeInsets(top: 4, leading: 0, bottom: 4, trailing: 0))
                .listRowBackground(Color.clear)
                .accessibilityElement(children: .contain)
                .accessibilityLabel(t("ios.files.search.doctypes", "Document types"))
    }

    /// what was found, or the hint before a search
    @ViewBuilder var found: some View {
            if let hits = results.value {
                Section {
                    ForEach(hits) { n in
                        SelectableRow(node: n, list: hits, selection: $selection, showWhere: true) { model.open(n, in: hits) { push?($0) } }
                    }
                } header: {
                    Text(hits.isEmpty ? t("ios.files.search.none", "No matches") : FilesFormat.results(hits.count)).textCase(nil)
                } footer: {
                    if hits.isEmpty {
                        Text(query.trimmingCharacters(in: .whitespaces).count < 3 ? t("ios.files.search.short", "Names are searched in any part; try a longer word.") : t("ios.files.search.other_words", "Names and the words inside documents are searched. Try another word, or fewer filters."))
                    }
                }
            } else if results.isLoading {
                ProgressView().frame(maxWidth: .infinity).listRowBackground(Color.clear)
            } else if let e = results.error {
                Text(e.localizedDescription).foregroundStyle(FilesTokens.danger)
            } else {
                Text(t("ios.files.search.hint_meaning", "Search every name in your drive, the words inside your documents and scans, and what they're about.")).font(.subheadline).foregroundStyle(FilesTokens.ink3).listRowBackground(Color.clear)
            }
    }

    func chip(_ text: String, symbol: String? = nil, on: Bool, _ tap: @escaping () -> Void) -> some View {
        Button(action: { Haptics.selection(); tap() }) {
            HStack(spacing: 5) {
                if let symbol { Image(systemName: symbol).font(.footnote.weight(.semibold)).foregroundStyle(on ? FilesTokens.primaryInk : Color(oklch: 0.78, 0.15, 85)) }
                Text(text)
            }
            .font(.subheadline.weight(.medium))
            .padding(.horizontal, AppleDevice.isMac ? 10 : 14).frame(height: AppleDevice.isMac ? 22 : 34)
            .foregroundStyle(on ? FilesTokens.primaryInk : FilesTokens.ink2)
            .background(on ? FilesTokens.primary : FilesTokens.surface, in: Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

import SwiftUI
import OwnWingCore
import OwnWingUI
import NotesCore

/// The Notes tab's first page, like the web's sidebar: the places (All notes, Pinned, Locked), your
/// folders, then your tags.
struct NotesHomeScreen: View {
    @Environment(NotesModel.self) private var model
    @Environment(\.notesPush) private var push

    var body: some View {
        GroupedList {
            if model.pendingCount > 0 {
                Section {
                    Label(t("ios.notes.outbox.waiting", "{n, plural, one {# change} other {# changes}} waiting for your server", ["n": model.pendingCount]), systemImage: "icloud.slash")
                        .foregroundStyle(Brand.ink2)
                }
            }
            Section {
                ForEach([NotesView.all, .pinned, .locked], id: \.self) { v in
                    NavigationLink(value: NotesRoute.list(.view(v))) {
                        SettingLabel(v.title) { IconChip(v.symbol) }
                    }
                }
            }
            Section(head: t("ios.notes.folders", "Folders")) {
                let mine = model.subfolders(of: nil).filter { $0.owner == nil }
                if mine.isEmpty, model.folders.value != nil {
                    Text(t("ios.notes.folders.none", "No folders yet.")).foregroundStyle(Palette.label2)
                }
                ForEach(mine) { f in FolderRow(folder: f) }
                Button { model.sheet = .newFolder(parent: nil) } label: {
                    SettingLabel(t("ios.notes.folder.new", "New folder")) { IconChip("folder.badge.plus") }
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            if !model.tags.isEmpty {
                Section(head: t("ios.notes.tags", "Tags")) {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(model.tags) { tag in
                                Button { push?(.list(.tag(tag.tag))) } label: {
                                    Text("#\(tag.tag)")
                                }
                                .buttonStyle(ChoiceChip(on: false))
                            }
                        }
                        .padding(.vertical, 6)
                    }
                    .listRowInsets(.sheet)
                    .listRowBackground(Color.clear)
                }
            }
        }
        .notesShell()
        .roomTitle(t("ios.notes.app", "Notes"))
        .refreshable { await model.refresh() }
        .notesChrome()
    }
}

/// A folder in a list: opens it; swipe or hold for rename, share and delete (yours only).
struct FolderRow: View {
    @Environment(NotesModel.self) private var model
    let folder: NotesFolder
    @State private var confirmDelete = false

    var body: some View {
        NavigationLink(value: NotesRoute.list(.folder(id: folder.id, name: folder.name))) {
            SettingLabel(folder.name, subtitle: folder.owner.map { t("ios.notes.shared_by", "Shared by {name}", ["name": $0.name]) }, value: "\(folder.count)") {
                IconChip(folder.shared ? "folder.fill.badge.person.crop" : "folder.fill")
            }
        }
        .swipeActions {
            if folder.role == .owner {
                Button(role: .destructive) { confirmDelete = true } label: { Label(t("ios.notes.delete", "Delete"), systemImage: "trash") }
                Button { model.sheet = .renameFolder(folder) } label: { Label(t("ios.notes.rename", "Rename"), systemImage: "pencil") }.tint(Palette.label2)
            }
        }
        .contextMenu {
            if folder.role == .owner {
                Button { model.sheet = .renameFolder(folder) } label: { Label(t("ios.notes.rename", "Rename"), systemImage: "pencil") }
                Button { model.sheet = .share(kind: .folder, id: folder.id, title: folder.name) } label: { Label(t("ios.notes.share", "Share"), systemImage: "person.crop.circle.badge.plus") }
                Button { model.sheet = .newFolder(parent: folder.id) } label: { Label(t("ios.notes.folder.new_inside", "New folder inside"), systemImage: "folder.badge.plus") }
                Button(role: .destructive) { confirmDelete = true } label: { Label(t("ios.notes.delete", "Delete"), systemImage: "trash") }
            }
        }
        .confirmationDialog(t("ios.notes.folder.delete_title", "Delete “{name}”?", ["name": folder.name]), isPresented: $confirmDelete, titleVisibility: .visible) {
            Button(t("ios.notes.delete", "Delete"), role: .destructive) { Task { await model.delete(folder) } }
        } message: {
            Text(t("ios.notes.folder.delete_message", "Its notes and folders go to the trash."))
        }
    }
}

/// A list of notes: a view, a folder (its folders first), or a tag. Pinned notes first.
struct NoteListScreen: View {
    @Environment(NotesModel.self) private var model
    let place: NotesPlace
    let root: Bool
    @State private var confirmEmpty = false
    @Environment(\.notesPush) private var outerPush

    var folderID: String? { if case .folder(let id, _) = place { id } else { nil } }
    var isTrash: Bool { place == .view(.trash) }

    var body: some View {
        let state = model.list(place)
        let notes = state.value ?? []
        let pinned = place == .view(.all) || folderID != nil ? notes.filter(\.pinned) : []
        let rest = notes.filter { !pinned.contains($0) }
        let sub = folderID.map { model.subfolders(of: $0) } ?? (place == .view(.shared) ? (model.folders.value ?? []).filter { $0.owner != nil && $0.parent == nil } : [])
        GroupedList {
            if !sub.isEmpty {
                Section(head: t("ios.notes.folders", "Folders")) { ForEach(sub) { FolderRow(folder: $0) } }
            }
            if !pinned.isEmpty {
                Section(head: t("ios.notes.view.pinned", "Pinned")) { ForEach(pinned) { NoteRow(note: $0, trash: isTrash) } }
            }
            Section {
                ForEach(rest) { NoteRow(note: $0, trash: isTrash) }
            } header: {
                if !pinned.isEmpty { SectionHead(t("ios.notes.notes", "Notes")) }
            } footer: {
                if isTrash, !notes.isEmpty {
                    Text(t("ios.notes.trash.footer", "Notes in the trash are deleted for good after {n, plural, one {# day} other {# days}}.", ["n": model.me.value?.trashDays ?? 30]))
                }
            }
        }
        .overlay {
            if notes.isEmpty && sub.isEmpty {
                if let e = state.error {
                    Moment(.offline, title: t("ios.notes.down", "Notes isn't answering"), message: e.localizedDescription, floor: 0.52, height: 200)
                } else if !state.isLoading, state.value != nil {
                    Moment(empty.bird, title: empty.title, message: empty.text)
                } else {
                    ProgressView()
                }
            }
        }
        .notesShell()
        .roomTitle(place.title)
        .refreshable { await model.load(place); await model.loadFolders() }
        .task(id: place) { await model.load(place) }
        .notesChrome(root: root) {
            if isTrash {
                if !notes.isEmpty {
                    Button(t("ios.notes.trash.empty", "Empty")) { confirmEmpty = true }.typeface(.label)
                }
            }
        }
        .confirmationDialog(t("ios.notes.trash.empty_title", "Empty the trash?"), isPresented: $confirmEmpty, titleVisibility: .visible) {
            Button(t("ios.notes.trash.empty_action", "Delete for good"), role: .destructive) { Task { await model.emptyTrash() } }
        } message: {
            Text(t("ios.notes.trash.empty_message", "Every note in the trash is deleted for good. This can't be undone."))
        }
    }

    var empty: (bird: Drawing, title: String, text: String) {
        switch place {
        case .view(.trash): (.trashEmpty, t("ios.notes.empty.trash", "The trash is empty"), t("ios.notes.empty.trash_text", "Deleted notes stay here for 30 days."))
        case .view(.shared): (.nothingShared, t("ios.notes.empty.shared", "Nothing shared with you"), t("ios.notes.empty.shared_text", "Notes and folders others share with you show here."))
        case .view(.locked): (.locked, t("ios.notes.empty.locked", "No locked notes"), t("ios.notes.empty.locked_text", "Lock a note from its menu to keep it behind {biometry}.", ["biometry": Biometry.name]))
        case .view(.pinned): (.nothingPinned, t("ios.notes.empty.pinned", "No pinned notes"), t("ios.notes.empty.pinned_text", "Pin a note to keep it at the top."))
        default: (.firstNote, t("ios.notes.empty.notes", "No notes yet"), t("ios.notes.empty.notes_text", "Write the first one. It stays in your house."))
        }
    }
}

/// One note in a list: its title, when, the first words (none for a locked note), a picture.
struct NoteRow: View {
    @Environment(NotesModel.self) private var model
    let note: NotesSummary
    let trash: Bool
    @State private var confirmPurge = false

    var body: some View {
        let content = HStack(alignment: .center, spacing: 14) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    if note.locked { Image(systemName: "lock.fill").font(.caption2).foregroundStyle(Palette.label2) }
                    if note.shared { Image(systemName: "person.2.fill").font(.caption2).foregroundStyle(Palette.label2) }
                    Text(note.title.isEmpty ? t("ios.notes.untitled", "New note") : note.title).font(.callout.weight(.semibold)).foregroundStyle(Palette.label).lineLimit(1)
                }
                // the date and the first words, both ink-3 like Files' second line and the web's row
                HStack(spacing: 6) {
                    Text(NotesFormat.when(note.updated)).monospacedDigit()
                    Text(note.locked ? t("ios.notes.locked", "Locked") : (note.snippet.isEmpty ? t("ios.notes.no_text", "No more text") : note.snippet)).lineLimit(1)
                }
                .font(.subheadline).foregroundStyle(Palette.label2)
                if let o = note.owner {
                    Text(t("ios.notes.shared_by", "Shared by {name}", ["name": o.name])).font(.caption).foregroundStyle(Palette.label2)
                }
            }
            Spacer(minLength: 0)
            if let thumb = note.thumb {
                RemoteImage(model.attachmentURL(thumb), headers: model.headers, maxPixel: 160)
                    .frame(width: 52, height: 52)
                    .clipShape(RoundedRectangle(cornerRadius: 12))
            }
        }
        Group {
            if trash {
                content.padding(.vertical, 4)
            } else {
                NavigationLink(value: NotesRoute.note(note.id)) { content.padding(.vertical, 4) }
            }
        }
        .swipeActions(edge: .leading) {
            if !trash, note.role == .owner {
                Button { Task { await model.setPinned(note, !note.pinned) } } label: {
                    Label(note.pinned ? t("ios.notes.unpin", "Unpin") : t("ios.notes.pin", "Pin"), systemImage: note.pinned ? "pin.slash" : "pin")
                }
                .tint(ModuleStyle.notes.text)
            }
        }
        .swipeActions(edge: .trailing) {
            if trash {
                Button(role: .destructive) { confirmPurge = true } label: { Label(t("ios.notes.delete_for_good", "Delete for good"), systemImage: "trash") }
                Button { Task { await model.restore(note) } } label: { Label(t("ios.notes.restore", "Put back"), systemImage: "arrow.uturn.backward") }.tint(ModuleStyle.notes.text)
            } else if note.role == .owner {
                Button(role: .destructive) { Task { await model.trash(note) } } label: { Label(t("ios.notes.trash", "Trash"), systemImage: "trash") }
                Button { model.sheet = .move(note) } label: { Label(t("ios.notes.move", "Move"), systemImage: "folder") }.tint(ModuleStyle.notes.paint)
            }
        }
        .confirmationDialog(t("ios.notes.purge_title", "Delete this note for good?"), isPresented: $confirmPurge, titleVisibility: .visible) {
            Button(t("ios.notes.delete_for_good", "Delete for good"), role: .destructive) { Task { await model.purge(note) } }
        }
    }
}

/// Search inside every note (titles and words, yours and shared with you).
struct NotesSearchScreen: View {
    @Environment(NotesModel.self) private var model
    @State private var query = ""
    @State private var results: [NotesSearch.Item] = []
    @State private var error: String?

    var body: some View {
        GroupedList { ForEach(results) { r in
            NavigationLink(value: NotesRoute.note(r.id)) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(r.title.isEmpty ? t("ios.notes.untitled", "New note") : r.title).font(.callout.weight(.semibold)).foregroundStyle(Palette.label).lineLimit(1)
                    if let s = r.subtitle, !s.isEmpty { Text(s).font(.subheadline).foregroundStyle(Palette.label2).lineLimit(2) }
                }
                .padding(.vertical, 4)
            }
        } }
        .overlay {
            if let error {
                MessageView(.offline, title: t("ios.notes.down", "Notes isn't answering"), message: error).padding(16)
            } else if query.isEmpty {
                MessageView(.nothingFound, title: t("ios.notes.search.title", "Search your notes"), message: t("ios.notes.search.text", "Words inside every note, and #tags.")).padding(16)
            } else if results.isEmpty {
                MessageView(.nothingFound, title: t("ios.notes.search.none", "No results for “{query}”", ["query": query])).padding(16)
            }
        }
        .notesShell()
        .navigationTitle(t("ios.notes.search", "Search"))
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, prompt: t("ios.notes.search.prompt", "Search notes"))
        .task(id: query) {
            let q = query.trimmingCharacters(in: .whitespaces)
            guard !q.isEmpty else { results = []; return }
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled else { return }
            do {
                results = try await model.api.search(q).items
                error = nil
            } catch {
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
        .notesChrome()
    }
}

/// Settings (the account menu's, the same order in every OwnWing app, drawn like Files'): you,
/// Storage, Locked notes, Appearance, About and Sign out; every group is chips, rows and a footer.
struct NotesSettingsScreen: View {
    @Environment(NotesModel.self) private var model

    var body: some View {
        GroupedList {
            ModuleSettingsYou()
            if let s = model.me.value?.storage {
                Section {
                    SettingLabel(t("ios.notes.settings.notes", "Notes"), value: NotesFormat.bytes(s.notes)) { IconChip("note.text") }
                    SettingLabel(t("ios.notes.settings.attachments", "Pictures and files"), value: NotesFormat.bytes(s.attachments)) { IconChip("photo") }
                    SettingLabel(t("ios.notes.settings.versions", "Earlier versions"), value: NotesFormat.bytes(s.versions)) { IconChip("clock.arrow.circlepath") }
                } header: { SectionHead(t("ios.notes.settings.storage", "Storage · {size}", ["size": NotesFormat.bytes(s.used)])) } footer: {
                    Text(t("ios.notes.settings.storage_note", "What your notes take on your server."))
                }
            }
            Section {
                SettingLabel(t("ios.notes.settings.lock", "Locked notes open with {biometry}", ["biometry": Biometry.name])) { IconChip(Biometry.symbol) }
            } header: { SectionHead(t("ios.notes.settings.locked", "Locked notes")) } footer: {
                Text(t("ios.notes.lock.not_encryption", "A lock keeps a note out of sight until you confirm it's you. It isn't encryption: whoever runs your server can still read it."))
            }
            if model.pendingCount > 0 {
                Section {
                    Button { Task { await model.flush() } } label: {
                        SettingLabel(t("ios.notes.outbox.send", "Send waiting changes")) { IconChip("arrow.triangle.2.circlepath") }
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                } footer: {
                    Text(t("ios.notes.outbox.waiting", "{n, plural, one {# change} other {# changes}} waiting for your server", ["n": model.pendingCount]))
                }
            }
            Section {
                ModuleSettingsScheme()
            } header: { SectionHead(t("ios.notes.settings.appearance", "Appearance")) } footer: {
                Text(t("ios.notes.settings.appearance_note", "Light or dark is set once for every app, in your OwnWing account."))
            }
            Section {
                SettingLabel(t("ios.notes.app", "Notes"), subtitle: t("ios.notes.settings.tagline", "Your notes on your own server")) { AppMark(.notes, size: IconChip.size) }
            } header: { SectionHead(t("ios.notes.settings.about", "About")) } footer: {
                Text(t("ios.notes.settings.about_note", "The same notes as on the web. Your passcode, passkeys and devices are in your OwnWing account."))
            }
            ModuleSettingsSignOut()
        }
        .notesShell()
        .roomTitle(t("ios.notes.settings", "Settings"))
        .task { await model.loadMe() }
    }
}

extension View {
    /// The sheet under a page.
    func notesShell() -> some View {
        scrollContentBackground(.hidden).background(Palette.bg.ignoresSafeArea())
    }
}

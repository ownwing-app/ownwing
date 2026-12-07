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
        List {
            if model.pendingCount > 0 {
                Section {
                    Label(t("ios.notes.outbox.waiting", "{n, plural, one {# change} other {# changes}} waiting for your server", ["n": model.pendingCount]), systemImage: "icloud.slash")
                        .foregroundStyle(NotesTokens.ink2)
                }
            }
            Section {
                ForEach([NotesView.all, .pinned, .locked], id: \.self) { v in
                    NavigationLink(value: NotesRoute.list(.view(v))) {
                        SettingLabel(v.title) { IconChip(v.symbol, color: v == .all ? NotesTokens.accent : v == .pinned ? IconChip.Tone.indigo.color : IconChip.Tone.gray.color) }
                    }
                }
            }
            Section(t("ios.notes.folders", "Folders")) {
                let mine = model.subfolders(of: nil).filter { $0.owner == nil }
                if mine.isEmpty, model.folders.value != nil {
                    Text(t("ios.notes.folders.none", "No folders yet.")).foregroundStyle(NotesTokens.ink3)
                }
                ForEach(mine) { f in FolderRow(folder: f) }
                Button { model.sheet = .newFolder(parent: nil) } label: {
                    SettingLabel(t("ios.notes.folder.new", "New folder")) { IconChip("folder.badge.plus", .gray) }
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            if !model.tags.isEmpty {
                Section(t("ios.notes.tags", "Tags")) {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(model.tags) { tag in
                                Button { push?(.list(.tag(tag.tag))) } label: {
                                    // Files' chip: 34 pt, subheadline medium, the surface colour
                                    Text("#\(tag.tag)").font(.subheadline.weight(.medium))
                                        .padding(.horizontal, 14).frame(height: 34)
                                        .foregroundStyle(NotesTokens.ink2)
                                        .background(NotesTokens.card2, in: Capsule())
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .padding(.horizontal, 16).padding(.vertical, 6)
                    }
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.clear)
                }
            }
        }
        .notesShell()
        .navigationTitle(t("ios.notes.app", "Notes"))
        .refreshable { await model.refresh() }
        .notesChrome {
            NewNoteButton(folder: nil)
        }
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
                IconChip(folder.shared ? "folder.fill.badge.person.crop" : "folder.fill", color: NotesTokens.accent)
            }
        }
        .swipeActions {
            if folder.role == .owner {
                Button(role: .destructive) { confirmDelete = true } label: { Label(t("ios.notes.delete", "Delete"), systemImage: "trash") }
                Button { model.sheet = .renameFolder(folder) } label: { Label(t("ios.notes.rename", "Rename"), systemImage: "pencil") }.tint(.gray)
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

/// The "new note" button: the note opens at once (made on the phone when offline).
struct NewNoteButton: View {
    @Environment(NotesModel.self) private var model
    @Environment(\.notesPush) private var push
    let folder: String?

    var body: some View {
        Button {
            Task {
                let id = await model.newNote(in: folder)
                Haptics.tap()
                push?(.note(id))
            }
        } label: {
            Label(t("ios.notes.new_note", "New note"), systemImage: "square.and.pencil")
        }
        .macPrimaryAction()
        .accessibilityLabel(t("ios.notes.new_note", "New note"))
    }
}

/// A list of notes: a view, a folder (its folders first), or a tag. Pinned notes first.
struct NoteListScreen: View {
    @Environment(NotesModel.self) private var model
    let place: NotesPlace
    let root: Bool
    @State private var confirmEmpty = false
    /// the Mac's note open beside the list (macos.md § 1: fewer levels); the iPhone pushes it
    @State private var selected: String?
    @Environment(\.notesPush) private var outerPush

    var folderID: String? { if case .folder(let id, _) = place { id } else { nil } }
    var isTrash: Bool { place == .view(.trash) }

    var body: some View {
        let state = model.list(place)
        let notes = state.value ?? []
        let pinned = place == .view(.all) || folderID != nil ? notes.filter(\.pinned) : []
        let rest = notes.filter { !pinned.contains($0) }
        let sub = folderID.map { model.subfolders(of: $0) } ?? (place == .view(.shared) ? (model.folders.value ?? []).filter { $0.owner != nil && $0.parent == nil } : [])
        let list = listBody {
            if !sub.isEmpty {
                Section(t("ios.notes.folders", "Folders")) { ForEach(sub) { FolderRow(folder: $0) } }
            }
            if !pinned.isEmpty {
                Section(t("ios.notes.view.pinned", "Pinned")) { ForEach(pinned) { NoteRow(note: $0, trash: isTrash) } }
            }
            Section {
                ForEach(rest) { NoteRow(note: $0, trash: isTrash) }
            } header: {
                if !pinned.isEmpty { Text(t("ios.notes.notes", "Notes")) }
            } footer: {
                if isTrash, !notes.isEmpty {
                    Text(t("ios.notes.trash.footer", "Notes in the trash are deleted for good after {n, plural, one {# day} other {# days}}.", ["n": model.me.value?.trashDays ?? 30]))
                }
            }
        }
        .overlay {
            if notes.isEmpty && sub.isEmpty {
                if let e = state.error {
                    ContentUnavailableView(t("ios.notes.down", "Notes isn't answering"), systemImage: "exclamationmark.icloud", description: Text(e.localizedDescription))
                } else if !state.isLoading, state.value != nil {
                    ContentUnavailableView(empty.title, systemImage: empty.symbol, description: Text(empty.text))
                } else {
                    ProgressView()
                }
            }
        }
        .notesShell()
        split(list, first: (pinned + rest).first?.id, ids: notes.map(\.id))
        .navigationTitle(place.title)
        .refreshable { await model.load(place); await model.loadFolders() }
        .task(id: place) { await model.load(place) }
        .notesChrome(root: root) {
            if isTrash {
                if !notes.isEmpty {
                    Button(t("ios.notes.trash.empty", "Empty"), role: .destructive) { confirmEmpty = true }.tint(NotesTokens.danger)
                }
            } else if place != .view(.shared) {
                NewNoteButton(folder: folderID)
            }
        }
        .confirmationDialog(t("ios.notes.trash.empty_title", "Empty the trash?"), isPresented: $confirmEmpty, titleVisibility: .visible) {
            Button(t("ios.notes.trash.empty_action", "Delete for good"), role: .destructive) { Task { await model.emptyTrash() } }
        } message: {
            Text(t("ios.notes.trash.empty_message", "Every note in the trash is deleted for good. This can't be undone."))
        }
        #if os(macOS)
        // a new note, and a note trashed from its editor, change what's open beside the list
        .environment(\.notesPush) { r in
            if case .note(let id) = r, !isTrash { selected = id } else { outerPush?(r) }
        }
        .environment(\.notesCloseNote, isTrash ? nil : {
            let others = (model.list(place).value ?? []).filter { $0.id != selected }
            selected = (others.filter(\.pinned) + others.filter { !$0.pinned }).first?.id
        })
        #endif
    }

    /// The notes' list: on the Mac a list that selects (the note opens beside it), the iPhone's list of links.
    @ViewBuilder func listBody<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        #if os(macOS)
        if isTrash { List { content() } } else { List(selection: $selected) { content() } }
        #else
        List { content() }
        #endif
    }

    /// The Mac's Notes: the list and, beside it, the selected note (the first one at the start, as Notes opens);
    /// the trash keeps its list alone. The iPhone shows the list.
    @ViewBuilder func split<L: View>(_ list: L, first: String?, ids: [String]) -> some View {
        #if os(macOS)
        if isTrash {
            list
        } else {
            HStack(spacing: 0) {
                list.frame(width: 300)
                Divider()
                Group {
                    if let id = selected {
                        NoteEditorScreen(noteID: id).id(id)
                    } else {
                        NotesTokens.card
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .onChange(of: ids, initial: true) { _, _ in if selected == nil { selected = first } }
        }
        #else
        list
        #endif
    }

    var empty: (title: String, symbol: String, text: String) {
        switch place {
        case .view(.trash): (t("ios.notes.empty.trash", "The trash is empty"), "trash", t("ios.notes.empty.trash_text", "Deleted notes stay here for 30 days."))
        case .view(.shared): (t("ios.notes.empty.shared", "Nothing shared with you"), "person.2", t("ios.notes.empty.shared_text", "Notes and folders others share with you show here."))
        case .view(.locked): (t("ios.notes.empty.locked", "No locked notes"), "lock", t("ios.notes.empty.locked_text", "Lock a note from its menu to keep it behind {biometry}.", ["biometry": Biometry.name]))
        case .view(.pinned): (t("ios.notes.empty.pinned", "No pinned notes"), "pin", t("ios.notes.empty.pinned_text", "Pin a note to keep it at the top."))
        default: (t("ios.notes.empty.notes", "No notes yet"), "note.text", t("ios.notes.empty.notes_text", "Tap the pencil to write one."))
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
            VStack(alignment: .leading, spacing: AppleDevice.isMac ? 1 : 3) {
                HStack(spacing: 6) {
                    if note.locked { Image(systemName: "lock.fill").font(.caption2).foregroundStyle(NotesTokens.ink3) }
                    if note.shared { Image(systemName: "person.2.fill").font(.caption2).foregroundStyle(NotesTokens.ink3) }
                    Text(note.title.isEmpty ? t("ios.notes.untitled", "New note") : note.title).font(.body.weight(AppleDevice.isMac ? .semibold : .medium)).foregroundStyle(NotesTokens.ink).lineLimit(1)
                }
                // the date and the first words, both ink-3 like Files' second line and the web's row
                HStack(spacing: 6) {
                    Text(NotesFormat.when(note.updated)).monospacedDigit()
                    Text(note.locked ? t("ios.notes.locked", "Locked") : (note.snippet.isEmpty ? t("ios.notes.no_text", "No more text") : note.snippet)).lineLimit(1)
                }
                .font(.subheadline).foregroundStyle(NotesTokens.ink3)
                if let o = note.owner {
                    Text(t("ios.notes.shared_by", "Shared by {name}", ["name": o.name])).font(.caption).foregroundStyle(NotesTokens.ink3)
                }
            }
            Spacer(minLength: 0)
            if let thumb = note.thumb {
                // a Mac list's thumbnail fits its two-line row
                RemoteImage(model.attachmentURL(thumb), headers: model.headers, maxPixel: 160)
                    .frame(width: AppleDevice.isMac ? 34 : 52, height: AppleDevice.isMac ? 34 : 52)
                    .clipShape(RoundedRectangle(cornerRadius: AppleDevice.isMac ? 6 : 12, style: .continuous))
            }
        }
        // two lines in 40–44 pt on the Mac (Notes' list), the iPhone's roomier row
        let pad: CGFloat = AppleDevice.isMac ? 1 : 4
        Group {
            if trash {
                content.padding(.vertical, pad)
            } else {
                #if os(macOS)
                // the Mac's list selects: the note opens beside it
                content.padding(.vertical, pad).tag(note.id)
                #else
                NavigationLink(value: NotesRoute.note(note.id)) { content.padding(.vertical, pad) }
                #endif
            }
        }
        .swipeActions(edge: .leading) {
            if !trash, note.role == .owner {
                Button { Task { await model.setPinned(note, !note.pinned) } } label: {
                    Label(note.pinned ? t("ios.notes.unpin", "Unpin") : t("ios.notes.pin", "Pin"), systemImage: note.pinned ? "pin.slash" : "pin")
                }
                .tint(NotesTokens.accentText)
            }
        }
        .swipeActions(edge: .trailing) {
            if trash {
                Button(role: .destructive) { confirmPurge = true } label: { Label(t("ios.notes.delete_for_good", "Delete for good"), systemImage: "trash") }
                Button { Task { await model.restore(note) } } label: { Label(t("ios.notes.restore", "Put back"), systemImage: "arrow.uturn.backward") }.tint(.blue)
            } else if note.role == .owner {
                Button(role: .destructive) { Task { await model.trash(note) } } label: { Label(t("ios.notes.trash", "Trash"), systemImage: "trash") }
                Button { model.sheet = .move(note) } label: { Label(t("ios.notes.move", "Move"), systemImage: "folder") }.tint(.indigo)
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
        List(results) { r in
            NavigationLink(value: NotesRoute.note(r.id)) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(r.title.isEmpty ? t("ios.notes.untitled", "New note") : r.title).font(.body.weight(.medium)).foregroundStyle(NotesTokens.ink).lineLimit(1)
                    if let s = r.subtitle, !s.isEmpty { Text(s).font(.subheadline).foregroundStyle(NotesTokens.ink3).lineLimit(2) }
                }
                .padding(.vertical, 4)
            }
        }
        .overlay {
            if let error {
                ContentUnavailableView(t("ios.notes.down", "Notes isn't answering"), systemImage: "exclamationmark.icloud", description: Text(error))
            } else if query.isEmpty {
                ContentUnavailableView(t("ios.notes.search.title", "Search your notes"), systemImage: "magnifyingglass", description: Text(t("ios.notes.search.text", "Words inside every note, and #tags.")))
            } else if results.isEmpty {
                ContentUnavailableView.search(text: query)
            }
        }
        .notesShell()
        .navigationTitle(t("ios.notes.search", "Search"))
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
        Form {
            ModuleSettingsYou()
            if let s = model.me.value?.storage {
                Section {
                    SettingLabel(t("ios.notes.settings.notes", "Notes"), value: NotesFormat.bytes(s.notes)) { IconChip("note.text", color: NotesTokens.accent) }
                    SettingLabel(t("ios.notes.settings.attachments", "Pictures and files"), value: NotesFormat.bytes(s.attachments)) { IconChip("photo.fill", .pink) }
                    SettingLabel(t("ios.notes.settings.versions", "Earlier versions"), value: NotesFormat.bytes(s.versions)) { IconChip("clock.arrow.circlepath", .indigo) }
                } header: {
                    Text(t("ios.notes.settings.storage", "Storage · {size}", ["size": NotesFormat.bytes(s.used)]))
                } footer: {
                    Text(t("ios.notes.settings.storage_note", "What your notes take on your server."))
                }
            }
            Section {
                SettingLabel(t("ios.notes.settings.lock", "Locked notes open with {biometry}", ["biometry": Biometry.name])) { IconChip(Biometry.symbol, .indigo) }
            } header: {
                Text(t("ios.notes.settings.locked", "Locked notes"))
            } footer: {
                Text(t("ios.notes.lock.not_encryption", "A lock keeps a note out of sight until you confirm it's you. It isn't encryption: whoever runs your server can still read it."))
            }
            if model.pendingCount > 0 {
                Section {
                    Button { Task { await model.flush() } } label: {
                        SettingLabel(t("ios.notes.outbox.send", "Send waiting changes")) { IconChip("arrow.triangle.2.circlepath", .blue) }
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                } footer: {
                    Text(t("ios.notes.outbox.waiting", "{n, plural, one {# change} other {# changes}} waiting for your server", ["n": model.pendingCount]))
                }
            }
            Section {
                ModuleSettingsScheme()
            } header: {
                Text(t("ios.notes.settings.appearance", "Appearance"))
            } footer: {
                Text(t("ios.notes.settings.appearance_note", "Light or dark is set once for every app, in your OwnWing account."))
            }
            Section {
                SettingLabel(t("ios.notes.app", "Notes"), subtitle: t("ios.notes.settings.tagline", "Your notes on your own server")) { AppMark(.notes, size: 29) }
            } header: {
                Text(t("ios.notes.settings.about", "About"))
            } footer: {
                Text(t("ios.notes.settings.about_note", "The same notes as on the web. Your passcode, passkeys and devices are in your OwnWing account."))
            }
            ModuleSettingsSignOut()
        }
        .macGroupedForm()
        .notesShell()
        .navigationTitle(t("ios.notes.settings", "Settings"))
        .navigationBarTitleDisplayMode(.large)
        .task { await model.loadMe() }
    }
}

extension View {
    /// Files' shell: the lighter grey under the white cards, not the system's grouped grey.
    func notesShell() -> some View {
        scrollContentBackground(.hidden).background(NotesTokens.shell.ignoresSafeArea())
    }
}

import SwiftUI
import PhotosUI
import OwnWingCore
import OwnWingUI
import NotesCore

/// A note, open: native blocks you type in (a Return goes on with the list), a formatting bar
/// over the keyboard, checklists ticked with a tap, pictures from a scan or the library. Saved a
/// second after the last keystroke, offline too (the outbox); who else is here shows top right.
struct NoteEditorScreen: View {
    @Environment(NotesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @Environment(\.notesCloseNote) private var closeNote
    let noteID: String
    @State private var editor: NoteEditorModel?
    @FocusState private var focus: UUID?
    @State private var scanning = false
    @State private var picking = false
    @State private var picked: [PhotosPickerItem] = []
    @State private var confirmTrash = false

    var body: some View {
        Group {
            if let editor {
                content(editor)
            } else {
                ProgressView()
            }
        }
        .background(NotesTokens.card)
        .navigationBarTitleDisplayMode(.inline)
        .task {
            if editor == nil {
                let e = NoteEditorModel(model: model, noteID: model.renamed[noteID] ?? noteID)
                editor = e
                await e.load()
                #if DEBUG
                if NotesModel.devFocus { NotesModel.devFocus = false; try? await Task.sleep(for: .seconds(0.6)); e.focusRequest = e.items.first(where: { $0.block.kind == .paragraph })?.id }
                #endif
            }
        }
        .onDisappear { if let editor { Task { await editor.close() } } }
    }

    @ViewBuilder
    func content(_ editor: NoteEditorModel) -> some View {
        switch editor.phase {
        case .loading:
            ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
        case .failed(let message):
            ContentUnavailableView(t("ios.notes.cant_open", "Can't open this note"), systemImage: "exclamationmark.icloud", description: Text(message))
        case .locked(let message):
            LockedNoteView(message: message) { Task { await editor.unlock() } }
        case .ready:
            ready(editor)
        }
    }

    func ready(_ editor: NoteEditorModel) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 6) {
                status(editor)
                let numbers = Self.numbers(editor.items)
                ForEach(editor.items) { item in
                    BlockRow(editor: editor, item: item, number: numbers[item.id] ?? 1, first: item.id == editor.items.first?.id, focus: $focus)
                }
                // a tap below the text writes on at the end
                Color.clear.frame(height: 240).contentShape(Rectangle())
                    .onTapGesture { focus = editor.items.last?.id }
            }
            .padding(.horizontal, 20)
            .padding(.top, 8)
        }
        .scrollDismissesKeyboard(.interactively)
        .onChange(of: editor.focusRequest) { _, id in
            if let id { focus = id; editor.focusRequest = nil }
        }
        .onChange(of: focus) { _, id in if id != nil { editor.editing = id } }
        .toolbar { readyToolbar(editor) }
        #if os(macOS)
        // the note's title is the window's (the toolbar's centre holds the app's tabs)
        .navigationTitle({ let title = NotesRules.title(editor.blocks); return title.isEmpty ? t("ios.notes.untitled", "New note") : title }())
        #endif
        .fullScreenCover(isPresented: $scanning) {
            DocumentScanner { pages in
                scanning = false
                let data = pages.compactMap { $0.jpegData(compressionQuality: 0.85) }
                guard !data.isEmpty else { return }
                Task { await editor.addPictures(data, after: focus, prefix: t("ios.notes.scan.name", "Scan")) }
            }
            .ignoresSafeArea()
        }
        .photosPicker(isPresented: $picking, selection: $picked, matching: .images)
        .onChange(of: picked) { _, items in
            guard !items.isEmpty else { return }
            picked = []
            Task {
                var data: [Data] = []
                for i in items {
                    if let d = try? await i.loadTransferable(type: Data.self), let img = PlatformImage(data: d), let jpg = img.jpegData(compressionQuality: 0.85) { data.append(jpg) }
                }
                await editor.addPictures(data, after: focus, prefix: t("ios.notes.photo.name", "Photo"))
            }
        }
        .confirmationDialog(t("ios.notes.trash_title", "Move this note to the trash?"), isPresented: $confirmTrash, titleVisibility: .visible) {
            Button(t("ios.notes.trash", "Trash"), role: .destructive) {
                Task {
                    if let s = editor.summary { await model.trash(s) }
                    if let closeNote { closeNote() } else { dismiss() }
                }
            }
        }
    }

    @ToolbarContentBuilder
    func readyToolbar(_ editor: NoteEditorModel) -> some ToolbarContent {
            #if os(iOS)
            ToolbarItem(placement: .principal) {
                let title = NotesRules.title(editor.blocks)
                Text(title.isEmpty ? t("ios.notes.untitled", "New note") : title).font(.headline).lineLimit(1)
            }
            #endif
            ToolbarItemGroup(placement: .topBarTrailing) {
                if !editor.peers.isEmpty { PeersView(peers: editor.peers) }
                menu(editor)
            }
            if editor.canEdit {
                ToolbarItemGroup(placement: .keyboard) {
                    FormatBar(editor: editor, id: focus, done: { focus = nil })
                }
            }
    }

    /// "Saved", "Saving…", "Waiting for your server", and who can't edit.
    @ViewBuilder
    func status(_ editor: NoteEditorModel) -> some View {
        let text: String? = {
            if !editor.canEdit { return t("ios.notes.view_only", "You can view this note") }
            if editor.saving { return t("ios.notes.saving", "Saving…") }
            if editor.waiting { return (AppleDevice.isMac ? t("ios.notes.waiting_mac", "Saved on this Mac · waiting for your server") : t("ios.notes.waiting", "Saved on this iPhone · waiting for your server")) }
            return editor.summary.map { NotesFormat.long($0.updated) }
        }()
        if let text {
            Text(text).font(.caption).foregroundStyle(NotesTokens.ink3).frame(maxWidth: .infinity)
        }
    }

    func menu(_ editor: NoteEditorModel) -> some View {
        Menu {
            if let s = editor.summary, editor.isOwner {
                Button { Task { await model.setPinned(s, !s.pinned); await editor.load() } } label: {
                    Label(s.pinned ? t("ios.notes.unpin", "Unpin") : t("ios.notes.pin", "Pin"), systemImage: s.pinned ? "pin.slash" : "pin")
                }
                Button { model.sheet = .move(s) } label: { Label(t("ios.notes.move", "Move"), systemImage: "folder") }
                if model.me.value?.canShare ?? true {
                    Button { model.sheet = .share(kind: .note, id: s.id, title: s.title) } label: { Label(t("ios.notes.share", "Share"), systemImage: "person.crop.circle.badge.plus") }
                }
            }
            if editor.summary != nil {
                Button { model.sheet = .versions(noteID: editor.noteID) } label: { Label(t("ios.notes.versions", "Version history"), systemImage: "clock.arrow.circlepath") }
            }
            if editor.canEdit {
                Section {
                    if DocumentScanner.isSupported {
                        Button { scanning = true } label: { Label(t("ios.notes.scan", "Scan documents"), systemImage: "doc.viewfinder") }
                    }
                    Button { picking = true } label: { Label(t("ios.notes.add_photo", "Add a photo"), systemImage: "photo") }
                }
            }
            if editor.summary != nil {
                Section {
                    Button { Task { await export(editor, .md) } } label: { Label(t("ios.notes.export_md", "Export as Markdown"), systemImage: "doc.plaintext") }
                    Button { Task { await export(editor, .pdf) } } label: { Label(t("ios.notes.export_pdf", "Export as PDF"), systemImage: "doc.richtext") }
                }
            }
            if let s = editor.summary, editor.isOwner {
                Section {
                    Button {
                        Task { if await model.setLocked(s.id, !s.locked) { await editor.load() } }
                    } label: {
                        Label(s.locked ? t("ios.notes.lock.remove", "Remove lock") : t("ios.notes.lock.add", "Lock"), systemImage: s.locked ? "lock.open" : "lock")
                    }
                    Button(role: .destructive) { confirmTrash = true } label: { Label(t("ios.notes.trash", "Trash"), systemImage: "trash") }
                }
            }
        } label: {
            Image(systemName: "ellipsis")
        }
        .accessibilityLabel(t("ios.notes.more", "More"))
    }

    /// The server's Markdown or PDF of the note, handed to the share sheet.
    func export(_ editor: NoteEditorModel, _ format: NotesAPI.ExportFormat) async {
        await editor.save()
        let url = await model.api.exportURL(editor.noteID, format: format)
        var req = URLRequest(url: url)
        for (k, v) in await model.api.client.authHeaders() { req.setValue(v, forHTTPHeaderField: k) }
        do {
            let (tmp, response) = try await URLSession.shared.download(for: req)
            guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
                model.say(t("ios.notes.export_failed", "The note couldn't be exported."))
                return
            }
            let title = (editor.summary?.title).flatMap { $0.isEmpty ? nil : $0 } ?? t("ios.notes.untitled", "New note")
            let safe = title.replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-")
            let dest = FileManager.default.temporaryDirectory.appendingPathComponent("\(safe).\(format.rawValue)")
            try? FileManager.default.removeItem(at: dest)
            try FileManager.default.moveItem(at: tmp, to: dest)
            model.sheet = .files([dest])
        } catch {
            model.fail(error)
        }
    }

    /// Each numbered item's number: counted within a run of numbered items at the same indent.
    static func numbers(_ items: [EditorItem]) -> [UUID: Int] {
        var out: [UUID: Int] = [:]
        var counters: [Int: Int] = [:]
        for it in items {
            let b = it.block
            if b.kind == .ordered {
                let level = b.indent ?? 0
                counters = counters.filter { $0.key <= level }
                counters[level, default: 0] += 1
                out[it.id] = counters[level]
            } else if !b.kind.isListItem {
                counters = [:]
            }
        }
        return out
    }
}

/// One block: its marker (a dot, a number, a tick box), then its words.
struct BlockRow: View {
    @Environment(NotesModel.self) private var model
    let editor: NoteEditorModel
    let item: EditorItem
    let number: Int
    let first: Bool
    var focus: FocusState<UUID?>.Binding

    var b: NotesBlock { item.block }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            marker
            blockContent
        }
        .padding(.leading, CGFloat(b.indent ?? 0) * 22)
        .padding(.vertical, b.kind == .heading ? 4 : 1)
        .contextMenu {
            if editor.canEdit {
                Button(role: .destructive) { editor.delete(item.id) } label: { Label(t("ios.notes.block.delete", "Delete block"), systemImage: "trash") }
            }
        }
    }

    @ViewBuilder var marker: some View {
        switch b.kind {
        case .bullet:
            Text("•").font(font).foregroundStyle(NotesTokens.accentText)
        case .ordered:
            Text("\(number).").font(font).monospacedDigit().foregroundStyle(NotesTokens.ink2)
        case .check:
            Button { editor.toggleCheck(item.id) } label: {
                Image(systemName: b.checked == true ? "checkmark.circle.fill" : "circle")
                    .font(.title3)
                    .foregroundStyle(b.checked == true ? NotesTokens.accentText : NotesTokens.ink3)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(b.checked == true ? t("ios.notes.check.done", "Done") : t("ios.notes.check.todo", "Not done"))
        case .quote:
            RoundedRectangle(cornerRadius: 2).fill(NotesTokens.accent).frame(width: 4, height: 22)
        default:
            EmptyView()
        }
    }

    @ViewBuilder var blockContent: some View {
        switch b.kind {
        case .divider:
            Rectangle().fill(Palette.line).frame(maxWidth: .infinity).frame(height: 1).padding(.vertical, 12)
        case .image:
            RemoteImage(b.attachment.flatMap { model.attachmentURL($0) }, headers: model.headers, maxPixel: 1400, contentMode: .fit, placeholder: NotesTokens.card2)
                .frame(maxWidth: .infinity, minHeight: 120, maxHeight: 420)
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                .accessibilityLabel(b.name ?? t("ios.notes.picture", "Picture"))
        case .file:
            HStack(spacing: 10) {
                Image(systemName: "doc.fill").font(.title2).foregroundStyle(NotesTokens.accentText)
                VStack(alignment: .leading) {
                    Text(b.name ?? t("ios.notes.file", "File")).font(.subheadline.weight(.medium)).lineLimit(1)
                    if let s = b.size { Text(NotesFormat.bytes(s)).font(.caption).foregroundStyle(NotesTokens.ink2) }
                }
                Spacer()
            }
            .padding(12)
            .background(NotesTokens.card2, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        case .table:
            TableBlock(rows: b.rows ?? [])
        case .code:
            TextField("", text: Binding(get: { b.text ?? "" }, set: { editor.setText(item.id, $0) }), axis: .vertical)
                .font(.system(.callout, design: .monospaced))
                .focused(focus, equals: item.id)
                .disabled(!editor.canEdit)
                .padding(12)
                .background(NotesTokens.card2, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        default:
            textContent
        }
    }

    /// Rich text when its marks are mixed and it isn't being edited; a text field otherwise.
    @ViewBuilder var textContent: some View {
        let runs = b.runs ?? []
        let mixed = Set(runs.map { $0.with(text: "") }).count > 1 || runs.contains { $0.link != nil }
        if editor.canEdit && (!mixed || editor.editing == item.id) {
            TextField(first ? t("ios.notes.title_placeholder", "Title") : "", text: Binding(get: { b.plainText }, set: { editor.setText(item.id, $0) }), axis: .vertical)
                .font(font)
                .bold(NotesEditing.all(.bold, in: runs))
                .italic(NotesEditing.all(.italic, in: runs))
                .underline(NotesEditing.all(.underline, in: runs))
                .strikethrough(NotesEditing.all(.strike, in: runs) || (b.kind == .check && b.checked == true))
                .foregroundStyle(textColor(runs))
                .focused(focus, equals: item.id)
                .onAppear { if editor.editing == item.id { focus.wrappedValue = item.id } }
        } else {
            Text(Self.attributed(runs))
                .font(font)
                .strikethrough(b.kind == .check && b.checked == true)
                .foregroundStyle(b.kind == .quote ? NotesTokens.ink2 : NotesTokens.ink)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
                .onTapGesture { if editor.canEdit { editor.editing = item.id } }
        }
    }

    func textColor(_ runs: [NotesRun]) -> Color {
        if b.kind == .check && b.checked == true { return NotesTokens.ink2 }
        if let c = runs.first?.color, runs.allSatisfy({ $0.color == c }), let col = NotesTokens.color(c) { return col }
        return b.kind == .quote ? NotesTokens.ink2 : NotesTokens.ink
    }

    var font: Font {
        switch b.kind {
        case .heading:
            switch b.level ?? 1 {
            case 1: .title.weight(.bold)
            case 2: .title2.weight(.bold)
            default: .title3.weight(.semibold)
            }
        case .quote: .body.italic()
        default: .body
        }
    }

    static func attributed(_ runs: [NotesRun]) -> AttributedString {
        var out = AttributedString()
        for r in runs {
            var a = AttributedString(r.text)
            var f = Font.body
            if r.bold { f = f.bold() }
            if r.italic { f = f.italic() }
            if r.code { f = .system(.body, design: .monospaced) }
            if r.bold || r.italic || r.code { a.font = f }
            if r.underline { a.underlineStyle = .single }
            if r.strike { a.strikethroughStyle = .single }
            if let c = NotesTokens.color(r.color) { a.foregroundColor = c }
            if let l = r.link, let u = URL(string: l) { a.link = u; a.underlineStyle = .single }
            out += a
        }
        return out
    }
}

/// A table, read on the phone (its cells are edited on the web).
struct TableBlock: View {
    let rows: [[String]]
    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
                ForEach(Array(rows.enumerated()), id: \.offset) { r, row in
                    GridRow {
                        ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                            Text(cell).font(r == 0 ? .subheadline.weight(.semibold) : .subheadline)
                                .padding(.horizontal, 10).padding(.vertical, 8)
                                .frame(minWidth: 80, alignment: .leading)
                                .background(r == 0 ? NotesTokens.card2 : .clear)
                                .overlay(Rectangle().stroke(Palette.line, lineWidth: 0.5))
                        }
                    }
                }
            }
        }
    }
}

/// The bar over the keyboard: what the block is, bold, italic, underline, strikethrough, its colour,
/// indent, a divider, done.
struct FormatBar: View {
    let editor: NoteEditorModel
    let id: UUID?
    let done: () -> Void

    var body: some View {
        let block = id.flatMap { id in editor.items.first { $0.id == id }?.block }
        let runs = block?.runs ?? []
        HStack(spacing: 0) {
        Menu {
            Button(t("ios.notes.kind.title", "Title")) { set(.heading, 1) }
            Button(t("ios.notes.kind.heading", "Heading")) { set(.heading, 2) }
            Button(t("ios.notes.kind.subheading", "Subheading")) { set(.heading, 3) }
            Button(t("ios.notes.kind.body", "Body")) { set(.paragraph) }
            Divider()
            Button(t("ios.notes.kind.checklist", "Checklist"), systemImage: "checklist") { set(.check) }
            Button(t("ios.notes.kind.bullets", "Bulleted list"), systemImage: "list.bullet") { set(.bullet) }
            Button(t("ios.notes.kind.numbers", "Numbered list"), systemImage: "list.number") { set(.ordered) }
            Button(t("ios.notes.kind.quote", "Quote"), systemImage: "text.quote") { set(.quote) }
            Button(t("ios.notes.kind.code", "Code"), systemImage: "chevron.left.forwardslash.chevron.right") { set(.code) }
        } label: {
            Image(systemName: "textformat").barItem()
        }
        .accessibilityLabel(t("ios.notes.format", "Format"))
        mark(.bold, "bold", t("ios.notes.bold", "Bold"), runs)
        mark(.italic, "italic", t("ios.notes.italic", "Italic"), runs)
        mark(.underline, "underline", t("ios.notes.underline", "Underline"), runs)
        mark(.strike, "strikethrough", t("ios.notes.strike", "Strikethrough"), runs)
        Menu {
            Button(t("ios.notes.color.none", "No colour")) { if let id { editor.color(id, nil) } }
            ForEach(NotesTokens.colors, id: \.hex) { c in
                Button(c.name) { if let id { editor.color(id, c.hex) } }
            }
        } label: {
            Image(systemName: "paintpalette").barItem()
        }
        .accessibilityLabel(t("ios.notes.color", "Colour"))
        if block?.kind.isListItem == true, let id {
            Button { editor.indent(id, by: -1) } label: { Image(systemName: "decrease.indent").barItem() }
                .accessibilityLabel(t("ios.notes.outdent", "Outdent"))
            Button { editor.indent(id, by: 1) } label: { Image(systemName: "increase.indent").barItem() }
                .accessibilityLabel(t("ios.notes.indent", "Indent"))
        } else {
            Button { editor.insert(NotesBlock(.divider), after: id) } label: { Image(systemName: "minus").barItem() }
                .accessibilityLabel(t("ios.notes.divider", "Divider"))
        }
        Spacer()
        Button(t("ios.notes.done", "Done"), action: done).fontWeight(.semibold).frame(height: 44).padding(.horizontal, 8)
        }
        .padding(.horizontal, 8)
    }

    func set(_ kind: NotesBlockKind, _ level: Int? = nil) {
        guard let id else { return }
        editor.setKind(id, kind, level: level)
    }

    func mark(_ m: NotesEditing.Mark, _ symbol: String, _ label: String, _ runs: [NotesRun]) -> some View {
        Button { if let id { editor.toggle(id, m) } } label: {
            Image(systemName: symbol).barItem().foregroundStyle(NotesEditing.all(m, in: runs) ? NotesTokens.accentText : NotesTokens.ink)
        }
        .accessibilityLabel(label)
    }
}

/// Who else has the note open: their initials in their colours.
struct PeersView: View {
    let peers: [NotesPeer]
    var body: some View {
        HStack(spacing: -6) {
            ForEach(peers.prefix(3)) { p in
                Text(String(p.name.prefix(1)).uppercased())
                    .font(.caption.weight(.bold)).foregroundStyle(.white)
                    .frame(width: 26, height: 26)
                    .background(p.color, in: Circle())
                    .overlay(Circle().stroke(NotesTokens.card, lineWidth: 2))
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(t("ios.notes.peers", "Also here: {names}", ["names": peers.map(\.name).joined(separator: ", ")]))
            }
}

/// A locked note before Face ID, saying plainly what a lock is.
struct LockedNoteView: View {
    let message: String
    let unlock: () -> Void
    var body: some View {
        VStack(spacing: 16) {
            Image(systemName: "lock.fill").font(.system(size: Metrics.type(30), weight: .semibold))
                .foregroundStyle(NotesTokens.accentText)
                .frame(width: 64, height: 64)
                .background(NotesTokens.accentSoft, in: Circle())
            Text(t("ios.notes.lock.title", "This note is locked")).font(.title3.weight(.semibold))
            Text(t("ios.notes.lock.not_encryption", "A lock keeps a note out of sight until you confirm it's you. It isn't encryption: whoever runs your server can still read it."))
                .font(.subheadline).foregroundStyle(NotesTokens.ink2).multilineTextAlignment(.center)
            Button(action: unlock) {
                Label(t("ios.notes.lock.open", "Open with {biometry}", ["biometry": Biometry.name]), systemImage: Biometry.symbol).frame(maxWidth: .infinity)
            }
            .buttonStyle(.plain)
            .font(.body.weight(.semibold)).foregroundStyle(NotesTokens.primaryInk)
            .frame(height: 50)
            .background(NotesTokens.primary, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
        .padding(32)
        .frame(maxWidth: 420)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .accessibilityHint(message)
    }
}

private extension Image {
    /// One keyboard-bar item: a 44 pt square, so the bar's items line up and every one is a full tap target.
    func barItem() -> some View { self.frame(width: 44, height: 44) }
}

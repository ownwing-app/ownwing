import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// New folder or Rename: a name (the stem selected, as in Finder), and for a new folder where it
/// goes, picked like Move to… (starting on the folder it was asked from).
struct NameSheet: View {
    enum Mode { case newFolder(parent: Int, name: String), rename(FilesNode) }
    let mode: Mode
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var selection: TextSelection?
    @State private var busy = false
    @State private var picker: FolderBrowser?
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(t("ios.files.sheet.name", "Name"), text: $name, selection: $selection)
                        .focused($focused)
                        .submitLabel(.done)
                        .onSubmit { Task { await save() } }
                        .autocorrectionDisabled()
                } footer: {
                    if let p = problem { Text(p).foregroundStyle(FilesTokens.danger) }
                }
                if case .newFolder = mode, let picker {
                    Section(t("ios.files.sheet.where", "Where")) { FolderBrowserView(browser: picker) }
                }
            }
            .scrollContentBackground(.hidden)
            .background(FilesTokens.shell)
            .navigationTitle(isRename ? t("ios.files.sheet.rename", "Rename") : t("ios.files.sheet.new_folder", "New folder"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.files.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(isRename ? t("ios.files.sheet.rename", "Rename") : t("ios.files.sheet.create_in", "Create in {folder}", ["folder": picker?.name ?? ""])) { Task { await save() } }
                        .disabled(busy || problem != nil || (picker?.readonly ?? false))
                        .fontWeight(.semibold)
                }
            }
        }
        .presentationDetents(isRename ? [.height(220)] : [.large])
        .macSheet(width: 480, height: isRename ? 180 : 520)
        .onAppear {
            switch mode {
            case .rename(let n): name = n.name
            case .newFolder(let parent, _):
                name = t("ios.files.sheet.untitled", "Untitled folder")
                picker = FolderBrowser(api: model.api, start: parent)
            }
            // the name without its extension is selected, as in Finder
            let folder: Bool = if case .rename(let n) = mode { n.folder } else { true }
            let stem = FilesRules.stem(name, folder: folder)
            focused = true
            // a selection holds once the field has focus (the sheet is still rising before that)
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(800))
                selection = TextSelection(range: name.startIndex..<name.index(name.startIndex, offsetBy: stem.count))
            }
        }
    }

    var isRename: Bool { if case .rename = mode { true } else { false } }
    var problem: String? { name.isEmpty ? nil : FilesRules.problem(with: name) }

    func save() async {
        guard FilesRules.problem(with: name) == nil, !busy else { return }
        busy = true
        defer { busy = false }
        switch mode {
        case .rename(let n):
            if await model.rename(n, to: name) { dismiss() }
        case .newFolder:
            guard let picker, !picker.readonly else { return }
            if let made = await model.createFolder(in: picker.at, name: name) {
                dismiss()
                model.toaster.show(t("ios.files.toast.made", "Made “{name}” in {folder}", ["name": made.name, "folder": picker.name]))
            }
        }
    }
}

/// Browsing folders to choose one (Move to…, Make a copy in…, New folder's Where): My Drive and down.
@MainActor @Observable
final class FolderBrowser {
    let api: FilesAPI
    var at: Int
    var path: [FilesCrumb] = []
    var items: [FilesNode]?
    var folderNode: FilesNode?
    var error: String?

    init(api: FilesAPI, start: Int) {
        self.api = api
        self.at = start
        Task { await go(start) }
    }

    var name: String { path.last?.name ?? t("ios.files.tab.drive", "My Drive") }
    /// Files only reads this folder (a read-only app folder): nothing can go in
    var readonly: Bool { folderNode?.readonly ?? false }

    func go(_ id: Int) async {
        at = id
        items = nil
        do {
            let l = try await api.children(id == 1 ? nil : id)
            guard at == id else { return }
            folderNode = l.folder
            path = l.path.isEmpty ? [FilesCrumb(id: 1, name: t("ios.files.tab.drive", "My Drive"))] : l.path
            items = l.items.filter(\.folder)
            error = nil
        } catch {
            self.error = Loadable<Int>.apiError(error).localizedDescription
        }
    }
}

struct FolderBrowserView: View {
    let browser: FolderBrowser
    var skip: Set<Int> = []

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ScrollView(.horizontal) {
                HStack(spacing: 2) {
                    ForEach(Array(browser.path.enumerated()), id: \.element.id) { i, c in
                        if i > 0 { Image(systemName: "chevron.forward").font(.caption2.weight(.bold)).foregroundStyle(FilesTokens.ink3) }
                        Button(c.name) { Task { await browser.go(c.id) } }
                            .font(.subheadline.weight(i == browser.path.count - 1 ? .semibold : .medium))
                            .foregroundStyle(i == browser.path.count - 1 ? FilesTokens.ink : FilesTokens.ink3)
                            .buttonStyle(.plain)
                            .padding(.horizontal, 4).frame(minHeight: 32)
                    }
                }
            }
            .scrollIndicators(.hidden)
            .defaultScrollAnchor(.trailing, for: .initialOffset)
            if let e = browser.error {
                Text(e).font(.subheadline).foregroundStyle(FilesTokens.danger)
            } else if let items = browser.items {
                if items.isEmpty { Text(t("ios.files.sheet.no_folders", "No folders in here.")).font(.subheadline).foregroundStyle(FilesTokens.ink3).padding(.vertical, 8) }
                ForEach(items) { f in
                    Button { Task { await browser.go(f.id) } } label: {
                        HStack(spacing: 12) {
                            Glyph(node: f, size: 30)
                            Text(f.name).foregroundStyle(FilesTokens.ink).lineLimit(1)
                            Spacer()
                            Image(systemName: f.readonly ? "lock.fill" : "chevron.forward").font(.caption.weight(.semibold)).foregroundStyle(FilesTokens.ink3)
                        }
                        .frame(minHeight: 40)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .disabled(skip.contains(f.id) || f.readonly)
                    .opacity(skip.contains(f.id) || f.readonly ? 0.45 : 1)
                }
            } else {
                ProgressView().frame(maxWidth: .infinity, minHeight: 80)
            }
        }
    }
}

/// Move to… / Make a copy in…: browse to a folder, a new folder on the way if needed.
struct MovePicker: View {
    let nodes: [FilesNode]
    let copy: Bool
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var browser: FolderBrowser?

    var body: some View {
        NavigationStack {
            Form {
                if let browser { Section { FolderBrowserView(browser: browser, skip: Set(nodes.map(\.id))) } }
            }
            .scrollContentBackground(.hidden)
            .background(FilesTokens.shell)
            .navigationTitle(copy ? t("ios.files.sheet.copy_in", "Make a copy in…") : t("ios.files.sheet.move_to", "Move to…"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.files.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .bottomBar) {
                    Button {
                        guard let b = browser else { return }
                        Task {
                            if let n = await model.createFolder(in: b.at, name: t("ios.files.sheet.new_folder", "New folder")) { await b.go(n.id) }
                        }
                    } label: { Label(t("ios.files.sheet.new_folder", "New folder"), systemImage: "folder.badge.plus") }
                    .disabled(browser?.readonly ?? true)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(copy ? t("ios.files.sheet.copy_to", "Copy to {folder}", ["folder": browser?.name ?? ""]) : t("ios.files.sheet.move_here", "Move to {folder}", ["folder": browser?.name ?? ""])) {
                        guard let b = browser else { return }
                        dismiss()
                        Task { if copy { await model.copy(nodes, to: b.at) } else { await model.move(nodes, to: b.at) } }
                    }
                    .fontWeight(.semibold)
                    .disabled(!canDrop)
                }
            }
        }
        .macSheet(width: 520, height: 520)
        .onAppear {
            if browser == nil { browser = FolderBrowser(api: model.api, start: nodes.count == 1 ? (nodes[0].parent ?? 1) : 1) }
        }
    }

    var canDrop: Bool {
        guard let b = browser, b.items != nil, !b.readonly else { return false }
        let ids = Set(nodes.map(\.id))
        if b.path.contains(where: { ids.contains($0.id) }) { return false }
        if !copy, nodes.allSatisfy({ $0.parent == b.at }) { return false }
        return true
    }
}

/// Details: what an item is, where it lives on the NAS, what a folder holds (the web's pane).
struct InfoSheet: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var details: Loadable<FilesDetails> = .idle
    @State private var activity: Loadable<[FilesActivity]> = .idle

    var body: some View {
        let n = model.current(node)
        NavigationStack {
            SheetList {
                Section {
                    HStack(spacing: 14) {
                        Glyph(node: n, size: AppleDevice.isMac ? 40 : 56)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(n.name).font(.headline).foregroundStyle(FilesTokens.ink).lineLimit(3)
                            Text(n.folder ? t("ios.files.info.folder", "Folder") : t("ios.files.info.kind_size", "{kind} · {size}", ["kind": n.kind.single, "size": FilesFormat.bytes(n.size)])).font(.subheadline).foregroundStyle(FilesTokens.ink3)
                        }
                    }
                    .padding(.vertical, 4)
                    if let app = n.app, !n.isTrashed { AppNote(app: app, readonly: n.readonly).listRowInsets(EdgeInsets(top: 6, leading: 12, bottom: 6, trailing: 12)) }
                }
                Section {
                    fact(t("ios.files.info.kind", "Kind"), n.folder ? t("ios.files.info.folder", "Folder") : (n.mime.isEmpty ? n.kind.single : t("ios.files.info.kind_mime", "{kind} · {mime}", ["kind": n.kind.single, "mime": n.mime])))
                    if !n.folder { fact(t("ios.files.info.size", "Size"), FilesFormat.bytes(n.size)) }
                    if let c = details.value?.contents {
                        fact(t("ios.files.info.holds", "Holds"), t("ios.files.info.holds_value", "{folders} · {files} · {size}", ["folders": FilesFormat.folders(c.folders), "files": FilesFormat.files(c.files), "size": FilesFormat.bytes(c.bytes)]))
                    }
                    fact(t("ios.files.info.modified", "Modified"), FilesFormat.long(n.modified))
                    fact(t("ios.files.info.added", "In Files since"), FilesFormat.long(n.addedDate))
                    if let o = n.openedDate { fact(t("ios.files.info.opened", "Opened"), FilesFormat.long(o)) }
                    if let gone = n.trashedDate { fact(t("ios.files.info.trashed", "Trashed"), FilesFormat.long(gone)) }
                }
                // tags, versions, comments (P3)
                NodeExtrasSections(node: n)
                // type, the guard, OCR, a summary, similar files (P4)
                NodeAISection(node: n)
                if let d = details.value {
                    Section(t("ios.files.info.folder", "Folder")) {
                        Button {
                            dismiss()
                            Task { await model.showInDrive(n) }
                        } label: {
                            Text(d.path.map(\.name).joined(separator: " / ")).foregroundStyle(Iris.text)
                        }
                        .disabled(n.isTrashed)
                    }
                    Section {
                        Text(d.where).font(.system(.footnote, design: .monospaced)).foregroundStyle(FilesTokens.ink2).textSelection(.enabled)
                            .contextMenu { Button(t("ios.files.info.copy_path", "Copy path"), systemImage: "doc.on.doc") { Pasteboard.copy(d.where) } }
                    } header: { Text(t("ios.files.info.on_server", "On your server")) } footer: { Text(t("ios.files.info.plain_files", "Plain files: any other tool on your server sees the same.")) }
                } else if let e = details.error {
                    Text(e.localizedDescription).foregroundStyle(FilesTokens.danger)
                }
                Section(t("ios.files.activity", "Activity")) { ActivityRows(items: activity) }
            }
            .scrollContentBackground(.hidden)
            .background(FilesTokens.shell)
            .navigationTitle(t("ios.files.info.details", "Details"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(t("ios.files.done", "Done")) { dismiss() } }
                if !n.isTrashed {
                    ToolbarItem(placement: .topBarLeading) {
                        Button { Task { await model.star([n], !n.starred) } } label: {
                            Image(systemName: n.starred ? "star.fill" : "star").foregroundStyle(n.starred ? Color(oklch: 0.78, 0.15, 85) : FilesTokens.ink2)
                        }
                        .accessibilityLabel(n.starred ? t("ios.files.info.unstar", "Remove from Starred") : t("ios.files.info.star", "Add to Starred"))
                    }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .macSheet(width: 520, height: 640)
        .task {
            details.start()
            do { details.finish(try await model.api.details(node.id)) } catch { details.fail(error) }
            activity.start()
            do { activity.finish(try await model.api.activity(node.id)) } catch { activity.fail(error) }
        }
    }

    func fact(_ label: String, _ value: String) -> some View {
        LabeledContent(label) { Text(value).multilineTextAlignment(.trailing).foregroundStyle(FilesTokens.ink) }
            .font(.subheadline)
    }
}

/// A folder's colour and emoji: shown in Files only, the folder on the NAS keeps its name.
struct DecorateSheet: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let n = model.current(node)
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    HStack(spacing: 10) {
                        Glyph(node: n, size: 44)
                        Text(n.name).font(.headline).foregroundStyle(FilesTokens.ink)
                    }
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 5), spacing: 10) {
                        swatch(nil, n.color == nil)
                        ForEach(FolderColor.all, id: \.name) { c in swatch(c, n.color == c.name) }
                    }
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 6), spacing: 8) {
                        Button { Task { await model.decorate(n, emoji: .some(nil)) } } label: {
                            Image(systemName: "xmark").frame(maxWidth: .infinity, minHeight: 44)
                                .background(n.emoji == nil ? Iris.soft : FilesTokens.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        }
                        .buttonStyle(.plain).accessibilityLabel(t("ios.files.decorate.no_emoji", "No emoji"))
                        ForEach(FolderColor.emoji, id: \.self) { e in
                            Button { Task { await model.decorate(n, emoji: .some(e)) } } label: {
                                Text(e).font(.title2).frame(maxWidth: .infinity, minHeight: 44)
                                    .background(n.emoji == e ? Iris.soft : FilesTokens.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .padding(16)
            }
            .background(FilesTokens.shell)
            .navigationTitle(t("ios.files.decorate.title", "Colour and emoji"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(t("ios.files.done", "Done")) { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
        .macSheet(width: 440, height: 440)
    }

    func swatch(_ c: (name: String, hue: Double)?, _ on: Bool) -> some View {
        Button { Task { await model.decorate(node, color: .some(c?.name)) } } label: {
            ZStack {
                Circle().fill(c.map { FolderColor.swatch($0.hue) } ?? FilesTokens.surface)
                    .overlay(Circle().stroke(FilesTokens.line, lineWidth: c == nil ? 1 : 0))
                if on { Image(systemName: "checkmark").font(.system(size: Metrics.type(14), weight: .bold)).foregroundStyle(c == nil ? FilesTokens.ink : .white) }
            }
            .frame(width: 44, height: 44)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(c.map { FolderColor.label($0.name) } ?? t("ios.files.decorate.no_colour", "No colour"))
    }
}

extension FilesModel {
    /// The freshest copy of an item on screen (after a star or a rename while a sheet shows it).
    func current(_ n: FilesNode) -> FilesNode {
        for l in folders.values { if let x = l.value?.items.first(where: { $0.id == n.id }) { return x } }
        for key in Self.lists { if let x = self[keyPath: key].value?.first(where: { $0.id == n.id }) { return x } }
        if let x = viewer?.items.first(where: { $0.id == n.id }) { return x }
        return n
    }
}

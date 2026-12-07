import SwiftUI
import QuickLook
import OwnWingCore
import OwnWingUI
import FilesCore

// Files phase 3 on the phone, the web's in native SwiftUI: Office previews drawn from the server's
// JSON (and Quick Look on the file itself), text and Markdown edited in place, the details sheet's
// tags, versions and comments, a search hit's passage, and the Vault behind Face ID.

// MARK: Office previews

/// A .docx .xlsx .pptx .odt .ods .odp, drawn from the server's light preview: a page, a grid of the
/// first rows, or slides. "Quick Look" hands the file itself to iOS for the full look.
struct OfficePage: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @State private var preview: FilesOfficePreview?
    @State private var error: String?
    @State private var sheet = 0
    @State private var quickLook: URL?
    @State private var opening = false

    var body: some View {
        Group {
            if let p = preview {
                ScrollView([.vertical]) {
                    VStack(spacing: 16) {
                        switch p.kind {
                        case "sheet": sheetView(p)
                        case "slides": ForEach(p.slides) { SlideCard(nodeID: node.id, slide: $0) }
                        default: DocPaper(blocks: p.blocks)
                        }
                        if p.truncated {
                            Text(t("ios.files.office.truncated", "The preview shows the beginning. Use Quick Look or Share for all of it."))
                                .font(.footnote).foregroundStyle(FilesTokens.Dark.ink2).multilineTextAlignment(.center)
                        }
                        quickLookButton
                    }
                    .padding(.horizontal, 12)
                    .padding(.top, 64)
                    .padding(.bottom, 28)
                }
            } else if let error {
                VStack(spacing: 14) {
                    NoPreview(node: node, why: error)
                    quickLookButton
                }
            } else {
                ProgressView(t("ios.files.viewer.opening", "Opening…")).tint(.white).foregroundStyle(FilesTokens.Dark.ink2)
            }
        }
        .quickLookPreview($quickLook)
        .task(id: node.ver) {
            do { preview = try await model.api.officePreview(node) } catch { self.error = Loadable<Int>.apiError(error).localizedDescription }
        }
    }

    var quickLookButton: some View {
        Button {
            opening = true
            Task {
                defer { opening = false }
                do { quickLook = try await model.download(node) } catch { model.toaster.error(error) }
            }
        } label: {
            Label(opening ? t("ios.files.viewer.opening", "Opening…") : t("ios.files.office.quick_look", "Quick Look"), systemImage: "eye")
                .font(.subheadline.weight(.semibold)).padding(.horizontal, 18).frame(height: 44)
                .foregroundStyle(FilesTokens.Dark.bg).background(FilesTokens.Dark.ink, in: Capsule())
        }
        .buttonStyle(.plain)
        .disabled(opening)
    }

    @ViewBuilder func sheetView(_ p: FilesOfficePreview) -> some View {
        if p.sheets.count > 1 {
            SegmentedPicker(t("ios.files.office.sheets", "Sheets"), selection: $sheet, options: p.sheets.enumerated().map { ($0.offset, $0.element.name) })
        }
        if p.sheets.indices.contains(sheet) {
            let s = p.sheets[sheet]
            SheetGrid(rows: s.rows)
            if s.totalRows > s.rows.count {
                Text(t("ios.files.office.rows", "The first {shown} of {total} rows.", ["shown": s.rows.count, "total": s.totalRows]))
                    .font(.footnote).foregroundStyle(FilesTokens.Dark.ink2)
            }
        }
    }
}

/// Runs of text with their bold and italic.
func runsText(_ runs: [FilesRun]) -> Text {
    runs.reduce(Text("")) { acc, r in
        var x = Text(r.text)
        if r.bold { x = x.bold() }
        if r.italic { x = x.italic() }
        return acc + x
    }
}

/// Paragraphs, headings, lists and tables.
struct BlocksView: View {
    let blocks: [FilesBlock]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { i, b in
                switch b {
                case .heading(let level, let runs):
                    runsText(runs).font(level <= 1 ? .title2.weight(.bold) : level == 2 ? .title3.weight(.semibold) : .headline)
                        .padding(.top, i == 0 ? 0 : 6)
                case .paragraph(let runs):
                    runsText(runs).font(.body)
                case .item(let ordered, let level, let runs):
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text(ordered ? "\(number(at: i))." : "•").monospacedDigit()
                        runsText(runs)
                    }
                    .padding(.leading, CGFloat(level) * 18)
                case .table(let rows):
                    ScrollView(.horizontal, showsIndicators: false) {
                        Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
                            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                                GridRow {
                                    ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                                        Text(cell).font(.subheadline).padding(.horizontal, 8).padding(.vertical, 5)
                                            .border(Color.black.opacity(0.15), width: 0.5)
                                    }
                                }
                            }
                        }
                    }
                case .unknown:
                    EmptyView()
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// A numbered item's number: its place among the items of its level just before it.
    func number(at i: Int) -> Int {
        guard case .item(_, let level, _) = blocks[i] else { return 1 }
        var n = 1
        var j = i - 1
        while j >= 0, case .item(_, let l, _) = blocks[j], l >= level {
            if l == level { n += 1 }
            j -= 1
        }
        return n
    }
}

/// A document, as a white page on the darkroom.
struct DocPaper: View {
    let blocks: [FilesBlock]
    var body: some View {
        Group {
            if blocks.isEmpty {
                Text(t("ios.files.office.empty_doc", "This document has no text.")).foregroundStyle(.secondary)
            } else {
                BlocksView(blocks: blocks)
            }
        }
        .foregroundStyle(Color.black.opacity(0.86))
        .padding(22)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.white, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .environment(\.colorScheme, .light)
    }
}

/// A sheet's first rows, with the column letters and row numbers.
struct SheetGrid: View {
    let rows: [[String]]

    var body: some View {
        ScrollView(.horizontal) {
            Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
                GridRow {
                    head("")
                    ForEach(0..<(rows.first?.count ?? 0), id: \.self) { head(Self.column($0)) }
                }
                ForEach(Array(rows.enumerated()), id: \.offset) { i, r in
                    GridRow {
                        head("\(i + 1)")
                        ForEach(Array(r.enumerated()), id: \.offset) { _, cell in
                            Text(cell).font(.footnote.monospacedDigit()).lineLimit(1).frame(minWidth: 64, maxWidth: 220, alignment: Double(cell) != nil ? .trailing : .leading)
                                .padding(.horizontal, 8).padding(.vertical, 5).border(Color.black.opacity(0.1), width: 0.5)
                        }
                    }
                }
            }
            .foregroundStyle(Color.black.opacity(0.86))
            .background(Color.white)
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        }
        .environment(\.colorScheme, .light)
    }

    func head(_ s: String) -> some View {
        Text(s).font(.caption2.weight(.medium)).foregroundStyle(Color.black.opacity(0.5)).frame(minWidth: 28).padding(.horizontal, 6).padding(.vertical, 5)
            .background(Color.black.opacity(0.04)).border(Color.black.opacity(0.1), width: 0.5)
    }

    static func column(_ i: Int) -> String {
        var s = ""
        var n = i + 1
        while n > 0 {
            let r = (n - 1) % 26
            s = String(UnicodeScalar(65 + r).map(Character.init) ?? "A") + s
            n = (n - 1) / 26
        }
        return s
    }
}

/// A slide: its title, text and pictures on a white card.
struct SlideCard: View {
    let nodeID: Int
    let slide: FilesOfficePreview.Slide

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let title = slide.title { Text(title).font(.title3.weight(.bold)) }
            BlocksView(blocks: slide.blocks)
            if !slide.images.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(slide.images, id: \.name) { p in
                            if let url = p.url { SlidePicture(path: url) }
                        }
                    }
                }
            }
            Spacer(minLength: 0)
            HStack { Spacer(); Text("\(slide.n)").font(.caption2.monospacedDigit()).foregroundStyle(Color.black.opacity(0.4)) }
        }
        .foregroundStyle(Color.black.opacity(0.86))
        .padding(18)
        .frame(maxWidth: .infinity, minHeight: 190, alignment: .topLeading)
        .background(Color.white, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .environment(\.colorScheme, .light)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(t("ios.files.office.slide", "Slide {n}", ["n": slide.n]))
    }
}

struct SlidePicture: View {
    let path: String
    @Environment(FilesModel.self) private var model
    @State private var image: PlatformImage?

    var body: some View {
        Group {
            if let image { Image(platformImage: image).resizable().scaledToFit() } else { Color.black.opacity(0.05) }
        }
        .frame(height: 120)
        .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
        .task(id: path) { image = await ImageLoader.shared.image(await model.api.previewMediaURL(path), headers: model.headers, maxPixel: 1200) }
    }
}

// MARK: text edited in place

/// Text, Markdown and code edited in place: the text, Save (it keeps the old text as a version) and
/// Cancel; a change made elsewhere meanwhile is refused (409) and the text stays here.
struct TextEditSheet: View {
    let node: FilesNode
    let text: String
    let saved: (FilesNode) -> Void
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var draft = ""
    @State private var saving = false
    @State private var error: String?
    @State private var askLeave = false

    var body: some View {
        NavigationStack {
            TextEditor(text: $draft)
                .font(.system(size: Metrics.type(14), design: .monospaced))
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .scrollContentBackground(.hidden)
                .padding(.horizontal, 10)
                .background(FilesTokens.shell)
                .safeAreaInset(edge: .bottom) {
                    if let error {
                        Text(error).font(.footnote).foregroundStyle(FilesTokens.danger).padding(10).frame(maxWidth: .infinity).background(.bar)
                    }
                }
                .navigationTitle(node.name)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(t("ios.files.cancel", "Cancel")) { if draft != text { askLeave = true } else { dismiss() } }
                    }
                    ToolbarItem(placement: .confirmationAction) {
                        Button(saving ? t("ios.files.edit.saving", "Saving…") : t("ios.files.edit.save", "Save")) { save() }
                            .disabled(saving || draft == text)
                    }
                }
                .confirmationDialog(t("ios.files.edit.discard", "Leave without saving your changes?"), isPresented: $askLeave, titleVisibility: .visible) {
                    Button(t("ios.files.edit.discard_yes", "Don't save"), role: .destructive) { dismiss() }
                }
        }
        .interactiveDismissDisabled(draft != text)
        .onAppear { draft = text }
        .macSheet(width: 640, height: 560)
    }

    func save() {
        saving = true
        error = nil
        Task {
            defer { saving = false }
            do {
                let n = try await model.api.saveText(node, draft)
                Haptics.success()
                model.toaster.show(t("ios.files.edit.saved", "Saved. The earlier text is kept in Versions."))
                await model.refresh(folders: [n.parent ?? 1])
                saved(n)
                dismiss()
            } catch {
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}

// MARK: a search hit's passage

/// The passage of a file that matched a search, the matched words in bold.
struct SnippetText: View {
    let snippet: String
    var body: some View {
        FilesSnippet.parts(snippet).reduce(Text("")) { acc, p in
            acc + (p.hit ? Text(p.text).bold().foregroundStyle(FilesTokens.ink) : Text(p.text))
        }
        .font(.caption)
        .foregroundStyle(FilesTokens.ink3)
        .lineLimit(2)
    }
}

// MARK: the details sheet: tags, versions, comments

/// The details sheet's P3 sections, the web's details pane in its order.
struct NodeExtrasSections: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @State private var tags: [String] = []
    @State private var draftTag = ""
    @State private var versions: FilesVersions?
    @State private var comments: [FilesComment]?
    @State private var draftComment = ""
    @State private var reload = 0
    @State private var days: [FilesSnapshotDay] = []
    @State private var openDay: FilesSnapshotDay?

    var body: some View {
        Group {
            if !node.isTrashed {
                Section(t("ios.files.tags", "Tags")) {
                    if !tags.isEmpty {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 6) {
                                ForEach(tags, id: \.self) { tg in
                                    HStack(spacing: 4) {
                                        Text(tg)
                                        if !node.readonly {
                                            Button { setTags(tags.filter { $0 != tg }) } label: { Image(systemName: "xmark").font(.caption2.weight(.bold)) }
                                                .buttonStyle(.plain)
                                                .accessibilityLabel(t("ios.files.tags.remove", "Remove the tag {tag}", ["tag": tg]))
                                        }
                                    }
                                    .font(.subheadline.weight(.medium)).foregroundStyle(Iris.text)
                                    .padding(.horizontal, 10).frame(height: 28).background(Iris.soft, in: Capsule())
                                }
                            }
                        }
                    }
                    if !node.readonly {
                        TextField(t("ios.files.tags.add", "Add a tag"), text: $draftTag)
                            .textInputAutocapitalization(.never)
                            .submitLabel(.done)
                            .onSubmit {
                                let next = FilesWorkspaceRules.adding(draftTag, to: tags)
                                draftTag = ""
                                if next != tags { setTags(next) }
                            }
                    }
                }
            }
            if !node.folder {
                Section {
                    if let v = versions {
                        if v.items.isEmpty {
                            Text(t("ios.files.versions.none", "No earlier versions. When you replace this file or edit it here, what it had is kept for {days} days.", ["days": v.keepDays]))
                                .font(.footnote).foregroundStyle(FilesTokens.ink3)
                        }
                        ForEach(v.items) { ver in versionRow(ver) }
                    } else {
                        ProgressView()
                    }
                } header: { Text(t("ios.files.versions", "Versions")) }
            }
            // earlier days: only when the server shows the filesystem's snapshots to Files (else nothing)
            if node.folder && !node.isTrashed && !node.readonly && !node.vault && !days.isEmpty {
                Section {
                    ForEach(days) { d in
                        Button { openDay = d } label: {
                            HStack {
                                Text(d.date?.formatted(date: .complete, time: .omitted) ?? d.day).foregroundStyle(FilesTokens.ink)
                                Spacer()
                                Text(t("ios.files.snapshots.items", "{count, plural, one {# item} other {# items}}", ["count": d.items])).font(.footnote).foregroundStyle(FilesTokens.ink3)
                            }
                        }
                    }
                } header: { Text(t("ios.files.snapshots", "Earlier days")) } footer: {
                    Text(t("ios.files.snapshots.note", "See this folder as it was on an earlier day and bring back what is missing or changed. Nothing is deleted, and a file that changed is kept as a version."))
                }
            }
            Section(t("ios.files.comments", "Comments")) {
                if let comments {
                    ForEach(comments) { c in
                        VStack(alignment: .leading, spacing: 3) {
                            HStack {
                                Text(c.author.name).font(.subheadline.weight(.semibold))
                                Text(c.date, style: .relative).font(.caption).foregroundStyle(FilesTokens.ink3)
                            }
                            Text(c.body).font(.subheadline).foregroundStyle(FilesTokens.ink).textSelection(.enabled)
                        }
                        .swipeActions {
                            if c.mine {
                                Button(t("ios.files.comments.delete", "Delete"), role: .destructive) {
                                    Task {
                                        do { try await model.api.deleteComment(node.id, c.id); reload += 1 } catch { model.toaster.error(error) }
                                    }
                                }
                            }
                        }
                    }
                }
                HStack {
                    TextField(t("ios.files.comments.placeholder", "Add a comment"), text: $draftComment, axis: .vertical).lineLimit(1...4)
                    Button(t("ios.files.comments.send", "Comment")) {
                        let body = draftComment.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard !body.isEmpty else { return }
                        Task {
                            do { _ = try await model.api.addComment(node.id, body); draftComment = ""; reload += 1 } catch { model.toaster.error(error) }
                        }
                    }
                    .disabled(draftComment.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        .task(id: "\(node.id)-\(node.ver)-\(reload)") {
            tags = model.current(node).tags
            if !node.folder { versions = try? await model.api.versions(node.id) }
            comments = (try? await model.api.comments(node.id)) ?? []
            if node.folder, let s = try? await model.api.snapshots(node.id), s.enabled { days = s.days } else { days = [] }
        }
        .sheet(item: $openDay) { d in
            SnapshotDaySheet(node: node, day: d) { reload += 1 }
        }
    }

    func versionRow(_ v: FilesVersion) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(FilesFormat.long(v.modified)).font(.subheadline).foregroundStyle(FilesTokens.ink)
                Text(v.keep ? t("ios.files.versions.kept", "{size} · Kept forever", ["size": FilesFormat.bytes(v.size)]) : t("ios.files.versions.replaced", "{size} · Replaced {when}", ["size": FilesFormat.bytes(v.size), "when": v.replaced.formatted(.relative(presentation: .named))]))
                    .font(.caption).foregroundStyle(FilesTokens.ink3)
                if let via = v.via, !via.isEmpty {
                    Text(t("ios.files.versions.via", "Through {tool}", ["tool": via])).font(.caption).foregroundStyle(FilesTokens.ink3)
                }
            }
            Spacer()
            if v.keep { Image(systemName: "star.fill").foregroundStyle(Color(oklch: 0.78, 0.15, 85)).accessibilityHidden(true) }
        }
        .contextMenu {
            if !node.readonly {
                Button(t("ios.files.versions.restore", "Restore this version"), systemImage: "clock.arrow.circlepath") {
                    Task {
                        do {
                            _ = try await model.api.restoreVersion(node.id, v.id)
                            Haptics.success()
                            model.toaster.show(t("ios.files.versions.restored", "That version is back. What was there is kept as a version."))
                            await model.refresh(folders: [node.parent ?? 1])
                            reload += 1
                        } catch { model.toaster.error(error) }
                    }
                }
                Button(v.keep ? t("ios.files.versions.unkeep", "Don't keep forever") : t("ios.files.versions.keep", "Keep forever"), systemImage: v.keep ? "star.slash" : "star") {
                    Task {
                        do { try await model.api.keepVersion(node.id, v.id, keep: !v.keep); reload += 1 } catch { model.toaster.error(error) }
                    }
                }
                Button(t("ios.files.versions.delete", "Delete this version"), systemImage: "trash", role: .destructive) {
                    Task {
                        do { try await model.api.deleteVersion(node.id, v.id); reload += 1 } catch { model.toaster.error(error) }
                    }
                }
            }
        }
    }

    func setTags(_ next: [String]) {
        let before = tags
        tags = next
        Task {
            do {
                let n = try await model.api.setTags(node.id, next)
                tags = n.tags
                await model.refresh(folders: [node.parent ?? 1])
            } catch {
                tags = before
                model.toaster.error(error)
            }
        }
    }
}

// MARK: earlier days

/// One earlier day of a folder: what is missing or changed since, each one pickable, and "Bring back".
struct SnapshotDaySheet: View {
    let node: FilesNode
    let day: FilesSnapshotDay
    let done: () -> Void
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var items: [FilesSnapshotItem]?
    @State private var off: Set<String> = []
    @State private var busy = false

    private var picked: [FilesSnapshotItem] { (items ?? []).filter { $0.state != .same && !off.contains($0.name) } }

    var body: some View {
        NavigationStack {
            List {
                if let items {
                    let differing = items.filter { $0.state != .same }
                    if differing.isEmpty {
                        Text(t("ios.files.snapshots.same", "This folder already has everything it had that day.")).foregroundStyle(FilesTokens.ink3)
                    }
                    ForEach(differing) { i in
                        Button {
                            if off.contains(i.name) { off.remove(i.name) } else { off.insert(i.name) }
                        } label: {
                            HStack(spacing: 12) {
                                Image(systemName: off.contains(i.name) ? "circle" : "checkmark.circle.fill").foregroundStyle(off.contains(i.name) ? FilesTokens.ink3 : Iris.text)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(i.name).foregroundStyle(FilesTokens.ink)
                                    Text(i.state == .missing ? t("ios.files.snapshots.missing", "Not here now") : t("ios.files.snapshots.changed", "Changed since"))
                                        .font(.caption).foregroundStyle(FilesTokens.ink3)
                                }
                                Spacer()
                                if !i.folder { Text(FilesFormat.bytes(i.size)).font(.caption).foregroundStyle(FilesTokens.ink3) }
                            }
                        }
                    }
                } else {
                    ProgressView()
                }
            }
            .navigationTitle(day.date?.formatted(date: .abbreviated, time: .omitted) ?? day.day)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.files.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.files.snapshots.restore", "{count, plural, one {Bring back # item} other {Bring back # items}}", ["count": picked.count])) { restore() }
                        .disabled(busy || picked.isEmpty)
                }
            }
            .task {
                do { items = try await model.api.snapshotDay(node.id, day.snapshot).items } catch { model.toaster.error(error); dismiss() }
            }
        }
        .macSheet(width: 520, height: 520)
    }

    private func restore() {
        busy = true
        Task {
            do {
                let r = try await model.api.restoreSnapshot(node.id, day.snapshot, names: picked.map(\.name))
                Haptics.success()
                model.toaster.show(t("ios.files.snapshots.done", "{count, plural, one {# item is} other {# items are}} back from {day}.", ["count": r.count, "day": day.date?.formatted(date: .long, time: .omitted) ?? day.day]))
                await model.refresh(folders: [node.id])
                done()
                dismiss()
            } catch {
                busy = false
                model.toaster.error(error)
            }
        }
    }
}

// MARK: the Vault

/// The Vault: a folder that opens only after Face ID (OwnWing's step-up), for ten minutes on this
/// phone. A lock, not encryption, and the screen says so.
struct VaultScreen: View {
    @Environment(FilesModel.self) private var model
    @State private var state: Loadable<FilesVault> = .idle
    @State private var busy = false

    var body: some View {
        Group {
            if let v = state.value {
                if let node = v.node, v.open {
                    FolderScreen(id: node.id, name: node.name, root: false)
                        .safeAreaInset(edge: .top) { openBar(v) }
                } else {
                    ScrollView {
                        VStack(spacing: 14) {
                            Image(systemName: "lock.fill").font(.system(size: Metrics.type(30), weight: .semibold)).foregroundStyle(Iris.text)
                                .frame(width: 72, height: 72).background(Iris.soft, in: RoundedRectangle(cornerRadius: 22, style: .continuous))
                            Text(v.node == nil ? t("ios.files.vault.make_title", "Keep private files behind {biometry}", ["biometry": Biometry.name]) : t("ios.files.vault.locked", "The Vault is locked"))
                                .font(.title3.weight(.semibold)).multilineTextAlignment(.center)
                            Text(v.node == nil
                                 ? (AppleDevice.isMac ? t("ios.files.vault.make_text_mac", "The Vault stays locked until you confirm it's you, then stays open for {minutes} minutes on this Mac. Its files never show in Recent, Starred or search.", ["minutes": v.openMinutes]) : t("ios.files.vault.make_text", "The Vault stays locked until you confirm it's you, then stays open for {minutes} minutes on this iPhone. Its files never show in Recent, Starred or search.", ["minutes": v.openMinutes]))
                                 : t("ios.files.vault.locked_text", "Confirm it's you to open it for {minutes} minutes.", ["minutes": v.openMinutes]))
                                .font(.subheadline).foregroundStyle(FilesTokens.ink2).multilineTextAlignment(.center)
                            Button { Task { if v.node == nil { await make() } else { await unlock() } } } label: {
                                Text(v.node == nil ? t("ios.files.vault.make", "Make my Vault") : t("ios.files.vault.open", "Open with {biometry}", ["biometry": Biometry.name]))
                                    .font(.headline).padding(.horizontal, 22).frame(height: 50)
                                    .foregroundStyle(FilesTokens.primaryInk).background(FilesTokens.primary, in: Capsule())
                            }
                            .buttonStyle(.plain)
                            .disabled(busy)
                            Text(t("ios.files.vault.not_encryption", "A lock, not encryption: the files are stored as plain files on your server, like the rest of your drive."))
                                .font(.footnote).foregroundStyle(FilesTokens.ink3).multilineTextAlignment(.center).padding(.top, 8)
                        }
                        .padding(28)
                        .frame(maxWidth: .infinity)
                        .background(FilesTokens.surface, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
                        .padding(16)
                    }
                    .background(FilesTokens.shell)
                }
            } else if let e = state.error {
                Text(e.localizedDescription).foregroundStyle(FilesTokens.danger).padding()
            } else {
                ProgressView()
            }
        }
        .navigationTitle(t("ios.files.vault", "Vault"))
        .task { await load() }
        .task(id: state.value?.until) {
            // it closes by itself: ask again when the time is up
            guard let until = state.value?.untilDate else { return }
            try? await Task.sleep(for: .seconds(max(1, until.timeIntervalSinceNow + 0.5)))
            await load()
        }
    }

    func openBar(_ v: FilesVault) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "lock.open.fill")
            Text(t("ios.files.vault.open_until", "Open until {time}", ["time": (v.untilDate ?? Date()).formatted(date: .omitted, time: .shortened)]))
                .frame(maxWidth: .infinity, alignment: .leading)
            Button(t("ios.files.vault.lock", "Lock now")) { Task { await lock() } }.fontWeight(.semibold)
        }
        .font(.subheadline)
        .foregroundStyle(Iris.text)
        .padding(.horizontal, 14).frame(height: 40)
        .background(Iris.soft, in: Capsule())
        .padding(.horizontal, 12).padding(.vertical, 4)
    }

    func load() async {
        if state.value == nil { state.start() }
        do { state.finish(try await model.api.vault()) } catch { state.fail(error) }
    }

    func make() async {
        busy = true
        defer { busy = false }
        do { state.finish(try await model.api.makeVault()); await model.refresh(folders: [1]) } catch { model.toaster.error(error) }
    }

    func unlock() async {
        busy = true
        defer { busy = false }
        do {
            let token = try await OwnWingStepUp.token(for: ModuleID.files, reason: t("ios.files.vault.reason", "Open your Vault"))
            state.finish(try await model.api.unlockVault(stepUp: token))
            Haptics.success()
        } catch is CancellationError {
        } catch { model.toaster.error(error) }
    }

    func lock() async {
        do { state.finish(try await model.api.lockVault()) } catch { model.toaster.error(error) }
    }
}

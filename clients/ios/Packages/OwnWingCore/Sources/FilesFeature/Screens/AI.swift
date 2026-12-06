import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

// Files phase 4 on the phone (the web's pages/AI.tsx): Ask your files, Tidy up (storage tips,
// duplicates, organise suggestions), Settings › Search & AI, and the details sheet's AI section.
// Everything runs on the server; ask and summaries only when it has a GPU.

/// The "By meaning" mark on a search hit found by its meaning alone.
struct MeaningMark: View {
    var body: some View {
        Label(t("ios.files.search.by_meaning", "By meaning"), systemImage: "sparkles")
            .labelStyle(.titleAndIcon)
            .font(.caption2.weight(.semibold)).foregroundStyle(Iris.text)
            .padding(.horizontal, 7).frame(height: 18).background(Iris.soft, in: Capsule())
            .fixedSize()
    }
}

/// The sensitive-file guard's mark on a row.
struct SensitiveMark: View {
    let codes: [String]
    var body: some View {
        Image(systemName: "exclamationmark.shield.fill")
            .font(.caption).foregroundStyle(FilesTokens.danger)
            .accessibilityLabel(codes.map(FilesSensitive.label).joined(separator: ", "))
    }
}

/// "Needs a GPU": ask and summaries are off on a server without one.
struct NeedsGPUNote: View {
    var message: String?
    var body: some View {
        VStack(spacing: 10) {
            Image(systemName: "cpu").font(.system(size: 34, weight: .medium)).foregroundStyle(FilesTokens.ink3)
            Text(t("ios.files.ai.needs_gpu_title", "Needs a GPU")).font(.headline).foregroundStyle(FilesTokens.ink)
            Text(message?.isEmpty == false ? message! : t("ios.files.ai.needs_gpu", "Ask and summaries run on a local language model, which needs a GPU on your server. Search by meaning, text in scans, types, duplicates and tips work without one."))
                .font(.subheadline).foregroundStyle(FilesTokens.ink3).multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 20)
    }
}

// MARK: Ask your files

struct AskScreen: View {
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push
    @State private var question = ""
    @State private var asked = ""
    @State private var answer: Loadable<FilesAskAnswer> = .idle
    @State private var status: FilesAIStatus?
    @FocusState private var focused: Bool

    var body: some View {
        List {
            if let s = status, !s.gpu {
                Section { NeedsGPUNote() }
            } else {
                Section {
                    TextField(t("ios.files.ask.prompt", "When does my lease end?"), text: $question, axis: .vertical)
                        .lineLimit(1...4)
                        .focused($focused)
                        .submitLabel(.send)
                        .onSubmit { ask() }
                    Button {
                        ask()
                    } label: {
                        Label(t("ios.files.ask.ask", "Ask"), systemImage: "arrow.up.circle.fill").fontWeight(.semibold)
                    }
                    .disabled(question.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || answer.isLoading)
                } footer: {
                    Text(t("ios.files.ask.note", "Answered from your own files by a model on your server. Nothing leaves it; the Vault and sensitive files are never read."))
                }
                if answer.isLoading {
                    Section { HStack(spacing: 10) { ProgressView(); Text(t("ios.files.ask.thinking", "Reading your files…")).foregroundStyle(FilesTokens.ink3) } }
                } else if let e = answer.error {
                    Section { Text(e.localizedDescription).foregroundStyle(FilesTokens.danger) }
                }
                switch answer.value {
                case .answer(let text, let sources):
                    Section {
                        Text(text).font(.body).foregroundStyle(FilesTokens.ink).textSelection(.enabled)
                    } header: { Text(asked).textCase(nil) }
                    if !sources.isEmpty {
                        Section(t("ios.files.ask.sources", "From these files")) {
                            ForEach(ordered(sources, by: text)) { s in
                                Button { Task { await openSource(s) } } label: { sourceRow(s) }
                                    .buttonStyle(.plain)
                            }
                        }
                    }
                case .needsGPU(let m):
                    Section { NeedsGPUNote(message: m) }
                case nil: EmptyView()
                }
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .background(FilesTokens.shell.ignoresSafeArea())
        .navigationTitle(t("ios.files.ask.title", "Ask your files"))
        .task { status = try? await model.api.aiStatus() }
    }

    func ask() {
        let q = question.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty, !answer.isLoading else { return }
        focused = false
        asked = q
        answer.start()
        Task {
            do { answer.finish(try await model.api.ask(q)); Haptics.success() } catch { answer.fail(error) }
        }
    }

    /// The sources the answer cites first, in its order.
    func ordered(_ sources: [FilesAskSource], by text: String) -> [FilesAskSource] {
        let cited = FilesAIRules.cited(text)
        return sources.sorted { (cited.firstIndex(of: $0.n) ?? 99, $0.n) < (cited.firstIndex(of: $1.n) ?? 99, $1.n) }
    }

    func sourceRow(_ s: FilesAskSource) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Text("\(s.n)").font(.caption.weight(.bold)).foregroundStyle(Iris.text)
                .frame(width: 22, height: 22).background(Iris.soft, in: Circle())
            VStack(alignment: .leading, spacing: 3) {
                Text(s.name).font(.body.weight(.medium)).foregroundStyle(FilesTokens.ink).lineLimit(1).truncationMode(.middle)
                if let f = s.folderName { Text(f).font(.subheadline).foregroundStyle(FilesTokens.ink3).lineLimit(1) }
                if let p = s.passage { Text(p).font(.footnote).foregroundStyle(FilesTokens.ink2).lineLimit(3) }
            }
            Spacer(minLength: 0)
            Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(FilesTokens.ink3)
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    func openSource(_ s: FilesAskSource) async {
        do {
            let d = try await model.api.details(s.id)
            model.open(d.node, in: [d.node]) { push?($0) }
        } catch { model.toaster.error(error) }
    }
}

// MARK: Tidy up

struct TidyScreen: View {
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push
    @State private var tips: Loadable<FilesTips> = .idle
    @State private var dups: Loadable<FilesDuplicates> = .idle
    @State private var suggestions: Loadable<[FilesSuggestion]> = .idle
    @State private var busy: Set<Int> = []

    var body: some View {
        List {
            // organise suggestions first: the one-tap work
            Section {
                if let list = suggestions.value {
                    if list.isEmpty {
                        Text(t("ios.files.tidy.no_suggestions", "Nothing to file away: the top of My Drive and Downloads are tidy.")).foregroundStyle(FilesTokens.ink3)
                    }
                    ForEach(list) { s in suggestionRow(s) }
                } else if let e = suggestions.error {
                    Text(e.localizedDescription).foregroundStyle(FilesTokens.danger)
                } else {
                    ProgressView().frame(maxWidth: .infinity)
                }
            } header: { Text(t("ios.files.tidy.suggestions", "Suggestions")) } footer: {
                Text(t("ios.files.tidy.suggestions_note", "Files left at the top of My Drive or in Downloads, and where they seem to belong. Nothing moves until you accept."))
            }

            if let tp = tips.value {
                Section(t("ios.files.tidy.space", "Space")) {
                    tipRow("doc.on.doc.fill", .indigo, t("ios.files.tidy.duplicates", "Duplicates"), tp.duplicates.groups == 0 ? t("ios.files.tidy.none", "None") : t("ios.files.tidy.dup_value", "{n, plural, one {# group} other {# groups}} · {size}", ["n": tp.duplicates.groups, "size": FilesFormat.bytes(tp.duplicates.wasted)]))
                    tipRow("arrow.down.circle.fill", .blue, t("ios.files.tidy.old_downloads", "Old downloads"), bunch(tp.oldDownloads))
                    tipRow("shippingbox.fill", .teal, t("ios.files.tidy.installers", "Old installers"), bunch(tp.installers))
                    Button { push?(.trash) } label: {
                        SettingLabel(t("ios.files.tab.trash", "Trash"), value: tp.trash.items == 0 ? t("ios.files.tidy.none", "None") : t("ios.files.tidy.trash_value", "{items} · {size}", ["items": FilesFormat.items(tp.trash.items), "size": FilesFormat.bytes(tp.trash.bytes)]), chevron: true) { IconChip("trash.fill", .gray) }
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
                if !tp.largest.isEmpty { nodes(t("ios.files.tidy.largest", "Largest files"), tp.largest) }
                if !tp.oldDownloads.items.isEmpty { nodes(t("ios.files.tidy.old_downloads", "Old downloads"), tp.oldDownloads.items) }
                if !tp.installers.items.isEmpty { nodes(t("ios.files.tidy.installers", "Old installers"), tp.installers.items) }
            } else if let e = tips.error {
                Section { Text(e.localizedDescription).foregroundStyle(FilesTokens.danger) }
            }

            if let d = dups.value, !d.groups.isEmpty {
                ForEach(d.groups) { g in
                    Section {
                        ForEach(g.items) { n in
                            Button { model.open(n, in: g.items) { push?($0) } } label: { NodeRow(node: n, showWhere: true) }
                                .buttonStyle(.plain)
                                .contextMenu { NodeMenu(nodes: [n], list: g.items, showInFolder: true) }
                        }
                    } header: {
                        Text(g.copies ? t("ios.files.tidy.copies", "Exact copies · {size} extra", ["size": FilesFormat.bytes(g.wasted)]) : t("ios.files.tidy.similar", "Nearly the same")).textCase(nil)
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .background(FilesTokens.shell.ignoresSafeArea())
        .navigationTitle(t("ios.files.tidy.title", "Tidy up"))
        .refreshable { await load() }
        .task { await load() }
    }

    func load() async {
        async let a: Void = loadSuggestions()
        async let b: Void = loadTips()
        async let c: Void = loadDuplicates()
        _ = await (a, b, c)
    }

    func loadTips() async {
        tips.start()
        do { tips.finish(try await model.api.tips()) } catch { tips.fail(error) }
    }

    func loadDuplicates() async {
        dups.start()
        do { dups.finish(try await model.api.duplicates()) } catch { dups.fail(error) }
    }

    func loadSuggestions() async {
        suggestions.start()
        do { suggestions.finish(try await model.api.suggestions()) } catch { suggestions.fail(error) }
    }

    func bunch(_ b: FilesTips.Bunch) -> String {
        b.items.isEmpty ? t("ios.files.tidy.none", "None") : t("ios.files.tidy.bunch", "{files} · {size}", ["files": FilesFormat.files(b.items.count), "size": FilesFormat.bytes(b.bytes)])
    }

    func tipRow(_ symbol: String, _ tone: IconChip.Tone, _ title: String, _ value: String) -> some View {
        SettingLabel(title, value: value) { IconChip(symbol, tone) }
    }

    @ViewBuilder func nodes(_ title: String, _ list: [FilesNode]) -> some View {
        Section(title) {
            ForEach(list) { n in
                Button { model.open(n, in: list) { push?($0) } } label: { NodeRow(node: n, showWhere: true) }
                    .buttonStyle(.plain)
                    .contextMenu { NodeMenu(nodes: [n], list: list, showInFolder: true) }
            }
        }
    }

    func suggestionRow(_ s: FilesSuggestion) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            NodeRow(node: s.item, showWhere: true)
            HStack(spacing: 6) {
                Image(systemName: s.folder.new ? "folder.badge.plus" : "folder.fill").foregroundStyle(Iris.text)
                Text(s.folder.path).font(.subheadline.weight(.semibold)).foregroundStyle(FilesTokens.ink).lineLimit(1).truncationMode(.head)
                Text("· " + s.reason).font(.subheadline).foregroundStyle(FilesTokens.ink3).lineLimit(1)
            }
            HStack(spacing: 10) {
                Button {
                    act(s) { _ = try await model.api.accept(s) }
                } label: {
                    Text(s.folder.new ? t("ios.files.tidy.accept_new", "Move to a new folder") : t("ios.files.tidy.accept", "Move")).frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                Button {
                    act(s) { try await model.api.dismiss(s) }
                } label: {
                    Text(t("ios.files.tidy.dismiss", "Not now")).frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
            }
            .controlSize(.small)
            .disabled(busy.contains(s.id))
        }
        .padding(.vertical, 4)
    }

    func act(_ s: FilesSuggestion, _ op: @escaping () async throws -> Void) {
        busy.insert(s.id)
        Task {
            do {
                try await op()
                Haptics.success()
                withAnimation { suggestions = .loaded((suggestions.value ?? []).filter { $0.id != s.id }) }
                await model.refresh(folders: [s.item.parent ?? 1] + (s.folder.id.map { [$0] } ?? [1]))
            } catch { model.toaster.error(error) }
            busy.remove(s.id)
        }
    }
}

// MARK: Settings › Search & AI

struct AISettingsScreen: View {
    @Environment(FilesModel.self) private var model
    @State private var status: Loadable<FilesAIStatus> = .idle
    @State private var confirmRebuild = false

    var body: some View {
        Form {
            if let s = status.value {
                Section {
                    Toggle(isOn: Binding(get: { s.on }, set: { on in Task { await set(on) } })) {
                        SettingLabel(t("ios.files.ai.on", "Search & AI")) { IconChip("sparkles", .indigo) }
                    }
                } footer: {
                    Text(t("ios.files.ai.on_note", "Search by meaning, text in scans, document types, duplicates, tips and suggestions, for your own files. It all runs on your server; the Vault is never read."))
                }
                if s.on {
                    Section(t("ios.files.ai.status", "Status")) {
                        VStack(alignment: .leading, spacing: 8) {
                            HStack {
                                Text(s.done ? t("ios.files.ai.indexed_all", "All files read") : t("ios.files.ai.indexing", "Reading your files…")).foregroundStyle(FilesTokens.ink)
                                Spacer()
                                Text(t("ios.files.ai.progress", "{done} of {total}", ["done": s.indexed, "total": s.total])).foregroundStyle(FilesTokens.ink3).monospacedDigit()
                            }
                            ProgressView(value: s.progress).tint(Iris.accent)
                        }
                        .padding(.vertical, 4)
                        SettingLabel(t("ios.files.ai.models", "Models"), value: s.ml ? t("ios.files.ai.models_on", "On the server") : t("ios.files.ai.models_off", "Not reachable")) { IconChip("cpu", s.ml ? .green : .gray) }
                        SettingLabel(t("ios.files.ai.ask", "Ask and summaries"), value: s.gpu ? t("ios.files.ai.gpu_on", "On (GPU)") : t("ios.files.ai.gpu_off", "Needs a GPU")) { IconChip("bubble.left.and.text.bubble.right.fill", s.gpu ? .purple : .gray) }
                        if s.sensitive > 0 {
                            SettingLabel(t("ios.files.ai.sensitive", "Sensitive files"), value: FilesFormat.files(s.sensitive)) { IconChip("exclamationmark.shield.fill", .red) }
                        }
                    }
                    if !s.types.isEmpty {
                        Section(t("ios.files.ai.types", "Document types")) {
                            ForEach(s.types) { x in
                                SettingLabel(x.type.label, value: FilesFormat.files(x.count)) { IconChip("doc.text.fill", .blue) }
                            }
                        }
                    }
                    Section {
                        Button(t("ios.files.ai.rebuild", "Rebuild the index")) { confirmRebuild = true }
                    } footer: {
                        Text(t("ios.files.ai.rebuild_note", "Forgets what was learnt about your files and reads them all again, in the background."))
                    }
                }
            } else if let e = status.error {
                Section { Text(e.localizedDescription).foregroundStyle(FilesTokens.danger) }
            } else {
                ProgressView().frame(maxWidth: .infinity)
            }
        }
        .scrollContentBackground(.hidden)
        .background(FilesTokens.shell)
        .navigationTitle(t("ios.files.ai.title", "Search & AI"))
        .confirmationDialog(t("ios.files.ai.rebuild_q", "Rebuild the index?"), isPresented: $confirmRebuild, titleVisibility: .visible) {
            Button(t("ios.files.ai.rebuild", "Rebuild the index")) { Task { await rebuild() } }
        }
        .task {
            // while it reads, the status follows every few seconds
            while !Task.isCancelled {
                do { status.finish(try await model.api.aiStatus()) } catch { status.fail(error) }
                let busy = status.value.map { $0.on && !$0.done } ?? false
                try? await Task.sleep(for: .seconds(busy ? 3 : 30))
            }
        }
    }

    func set(_ on: Bool) async {
        do { status.finish(try await model.api.setAI(on: on)); Haptics.selection() } catch { model.toaster.error(error) }
    }

    func rebuild() async {
        do { status.finish(try await model.api.rebuildAI()); Haptics.success() } catch { model.toaster.error(error) }
    }
}

// MARK: the details sheet's section

/// What the server's AI knows of a file: its type, the guard's flags, OCR, a summary (GPU) and
/// similar files (`InfoSheet`, after the P3 sections).
struct NodeAISection: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @State private var info: FilesNodeAI?
    @State private var gpu = false
    @State private var summary: String?
    @State private var summarising = false
    @State private var similar: [FilesNode] = []

    var body: some View {
        if !node.folder, !node.isTrashed, !node.vault {
            Group { sections }
                .task(id: node.id) {
                    info = try? await model.api.nodeAI(node.id)
                    gpu = (try? await model.api.aiStatus())?.gpu ?? false
                    similar = (try? await model.api.similar(node.id)) ?? []
                }
        }
    }

    @ViewBuilder var sections: some View {
        Section {
            if let i = info {
                if let ty = i.doctype { fact(t("ios.files.ai.type", "Type"), ty.single) }
                if !i.sensitive.isEmpty {
                    HStack(alignment: .top, spacing: 10) {
                        SensitiveMark(codes: i.sensitive)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(t("ios.files.ai.looks_sensitive", "Looks sensitive")).font(.subheadline.weight(.semibold)).foregroundStyle(FilesTokens.ink)
                            Text(i.sensitive.map(FilesSensitive.label).joined(separator: ", ")).font(.footnote).foregroundStyle(FilesTokens.ink3)
                        }
                    }
                }
                if i.ocr { fact(t("ios.files.ai.words", "Words"), t("ios.files.ai.ocr", "Read from the picture")) }
                if !i.indexed { Text(t("ios.files.ai.not_yet", "Not read yet.")).font(.footnote).foregroundStyle(FilesTokens.ink3) }
                if let s = summary ?? i.summary {
                    Text(s).font(.subheadline).foregroundStyle(FilesTokens.ink).textSelection(.enabled)
                } else if gpu, i.sensitive.isEmpty {
                    Button {
                        Task { await summarise() }
                    } label: {
                        HStack { Label(t("ios.files.ai.summarise", "Summarise"), systemImage: "text.append"); if summarising { Spacer(); ProgressView() } }
                    }
                    .disabled(summarising)
                }
            } else {
                ProgressView().frame(maxWidth: .infinity)
            }
        } header: { Text(t("ios.files.ai.section", "Search & AI")) }
        if !similar.isEmpty {
            Section(t("ios.files.ai.similar", "Similar files")) {
                ForEach(similar) { n in
                    Button { model.sheet = .info(n) } label: {
                        HStack {
                            NodeRow(node: n, showWhere: true)
                            if n.copy { Text(t("ios.files.ai.copy", "Copy")).font(.caption2.weight(.semibold)).foregroundStyle(FilesTokens.ink3) }
                        }
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    func fact(_ label: String, _ value: String) -> some View {
        LabeledContent(label) { Text(value).foregroundStyle(FilesTokens.ink2) }
    }

    func summarise() async {
        summarising = true
        defer { summarising = false }
        do {
            switch try await model.api.summary(node.id) {
            case .summary(let s, _): withAnimation { summary = s }
            case .needsGPU: gpu = false
            }
        } catch { model.toaster.error(error) }
    }
}

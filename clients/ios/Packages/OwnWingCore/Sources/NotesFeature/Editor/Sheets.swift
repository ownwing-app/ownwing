import SwiftUI
import OwnWingCore
import OwnWingUI
import NotesCore

/// A new folder's name, or a folder's new name.
struct FolderNameSheet: View {
    @Environment(NotesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    let folder: NotesFolder?
    let parent: String?
    @State private var name = ""
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            GroupedList {
                TextField(t("ios.notes.folder.name", "Name"), text: $name).focused($focused).submitLabel(.done).onSubmit(save)
            }
            .notesShell()
            .navigationTitle(folder == nil ? t("ios.notes.folder.new", "New folder") : t("ios.notes.folder.rename", "Rename folder"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.notes.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) { Button(t("ios.notes.save", "Save"), action: save).disabled(clean.isEmpty) }
            }
        }
        .presentationDetents([.medium])
        .onAppear { name = folder?.name ?? ""; focused = true }
    }

    var clean: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    func save() {
        guard !clean.isEmpty else { return }
        let n = clean
        Task {
            if let folder { await model.rename(folder, n) } else { await model.createFolder(n, parent: parent) }
        }
        dismiss()
    }
}

/// Move a note to one of your folders (or out of every folder).
struct MoveSheet: View {
    @Environment(NotesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    let note: NotesSummary

    var body: some View {
        NavigationStack {
            GroupedList {
                row(nil, name: t("ios.notes.no_folder", "No folder"), depth: 0)
                ForEach(tree(nil, 0), id: \.0.id) { f, depth in row(f.id, name: f.name, depth: depth) }
            }
            .notesShell()
            .navigationTitle(t("ios.notes.move_to", "Move to"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button(t("ios.notes.cancel", "Cancel")) { dismiss() } } }
        }
    }

    /// Your folders, each followed by its own (depth for the indent).
    func tree(_ parent: String?, _ depth: Int) -> [(NotesFolder, Int)] {
        model.subfolders(of: parent).filter { $0.role == .owner }.flatMap { [($0, depth)] + tree($0.id, depth + 1) }
    }

    func row(_ id: String?, name: String, depth: Int) -> some View {
        Button {
            Task { await model.move(note, to: id) }
            dismiss()
        } label: {
            HStack {
                SettingLabel(name) { IconChip(id == nil ? "tray" : "folder") }
                    .padding(.leading, CGFloat(depth) * 18)
                Spacer()
                if note.folder == id { Image(systemName: "checkmark").font(.body.weight(.bold)).foregroundStyle(ModuleStyle.notes.text) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

/// Who a note or a folder is shared with (the suite's share sheet): people or the whole family,
/// each a viewer or an editor.
struct NotesShareSheet: View {
    @Environment(NotesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    let kind: NotesAPI.ShareKind
    let id: String
    let title: String
    @State private var shares: Loadable<NotesShares> = .idle
    @State private var grants: [NotesGrant] = []
    @State private var saving = false

    var body: some View {
        NavigationStack {
            GroupedList {
                if let s = shares.value {
                    Section {
                        if grants.isEmpty {
                            Text(t("ios.notes.share.only_you", "Only you can see this.")).foregroundStyle(Palette.label2)
                        }
                        ForEach(Array(grants.enumerated()), id: \.element.grantee) { i, g in
                            HStack(spacing: 14) {
                                who(g.grantee, s.people)
                                Spacer(minLength: 8)
                                // the system menu, as Files' role menu: the current role, a check on it
                                Menu {
                                    Picker("", selection: $grants[i].role) {
                                        Text(t("ios.notes.share.viewer", "Can view")).tag(NotesGrant.Role.viewer)
                                        Text(t("ios.notes.share.editor", "Can edit")).tag(NotesGrant.Role.editor)
                                    }
                                } label: {
                                    HStack(spacing: 4) {
                                        Text(grants[i].role == .editor ? t("ios.notes.share.editor", "Can edit") : t("ios.notes.share.viewer", "Can view"))
                                        Image(systemName: "chevron.up.chevron.down").font(.caption2.weight(.semibold))
                                    }
                                    .foregroundStyle(Brand.ink2)
                                }
                            }
                            .swipeActions { Button(role: .destructive) { grants.remove(at: i) } label: { Label(t("ios.notes.share.remove", "Remove"), systemImage: "minus.circle") } }
                        }
                    } header: { SectionHead(t("ios.notes.share.with", "Shared with")) } footer: {
                        Text(kind == .folder ? t("ios.notes.share.folder_note", "Everything in the folder is shared the same way.") : t("ios.notes.share.note_note", "Editors see each other's changes live."))
                    }
                    let others = s.people.filter { p in !grants.contains { $0.grantee.sub == p.sub } }
                    if !others.isEmpty || !grants.contains(where: { $0.grantee.kind == .family }) {
                    Section(head: t("ios.notes.share.add", "Add")) {
                        if !grants.contains(where: { $0.grantee.kind == .family }) {
                            Button { grants.append(NotesGrant(grantee: .family, role: .viewer)) } label: {
                                SettingLabel(t("ios.notes.share.family", "Everyone in the family")) { IconChip("house") }
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        }
                        ForEach(others) { p in
                            Button { grants.append(NotesGrant(grantee: NotesGrantee(kind: .person, sub: p.sub), role: .viewer)) } label: {
                                HStack(spacing: 14) {
                                    OwnWingAvatar(name: p.name, size: IconChip.size)
                                    Text(p.name).foregroundStyle(Palette.label)
                                    Spacer(minLength: 8)
                                    Image(systemName: "plus.circle.fill").foregroundStyle(ModuleStyle.notes.text)
                                }
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    }
                } else if let e = shares.error {
                    Text(e.localizedDescription).foregroundStyle(Palette.danger)
                } else {
                    ProgressView()
                }
            }
            .notesShell()
            .navigationTitle(t("ios.notes.share.title", "Share “{name}”", ["name": title.isEmpty ? t("ios.notes.untitled", "New note") : title]))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.notes.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.notes.save", "Save")) { Task { await save() } }.disabled(saving || shares.value == nil || grants == shares.value?.grants)
                }
            }
        }
        .task {
            shares.start()
            do {
                let s = try await model.api.shares(kind, id)
                grants = s.grants
                shares.finish(s)
            } catch { shares.fail(error) }
        }
    }

    /// who a grant is for: the family's chip or the person's avatar, and their name
    @ViewBuilder func who(_ g: NotesGrantee, _ people: [NotesPerson]) -> some View {
        HStack(spacing: 14) {
            if g.kind == .family {
                IconChip("house")
            } else {
                OwnWingAvatar(name: name(g, people), size: IconChip.size)
            }
            Text(name(g, people)).foregroundStyle(Palette.label).lineLimit(2)
        }
    }

    func name(_ g: NotesGrantee, _ people: [NotesPerson]) -> String {
        if g.kind == .family { return t("ios.notes.share.family", "Everyone in the family") }
        return people.first { $0.sub == g.sub }?.name ?? g.sub
    }

    func save() async {
        saving = true
        defer { saving = false }
        do {
            _ = try await model.api.setShares(kind, id, grants: grants)
            Haptics.success()
            await model.refresh()
            dismiss()
        } catch { model.fail(error) }
    }
}

/// A note's history: every version kept, newest first; one opens read-only, with Restore.
struct VersionsSheet: View {
    @Environment(NotesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    let noteID: String
    @State private var versions: Loadable<[NotesVersion]> = .idle

    var body: some View {
        NavigationStack {
            GroupedList {
                ForEach(versions.value ?? []) { v in
                    NavigationLink(value: v) {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(NotesFormat.long(v.created)).font(.callout.weight(.semibold)).foregroundStyle(Palette.label)
                            Text([v.by?.name, t("ios.notes.versions.words", "{n, plural, one {# word} other {# words}}", ["n": v.words])].compactMap { $0 }.joined(separator: " · "))
                                .font(.subheadline).foregroundStyle(Palette.label2)
                        }
                        .padding(.vertical, 4)
                    }
                }
            }
            .overlay {
                if let e = versions.error {
                    MessageView(.offline, title: t("ios.notes.down", "Notes isn't answering"), message: e.localizedDescription)
                } else if versions.value?.isEmpty == true {
                    MessageView(.nothingRecent, title: t("ios.notes.versions.none", "No earlier versions yet"), message: t("ios.notes.versions.none_text", "Versions are kept as the note changes."))
                }
            }
            .notesShell()
            .navigationTitle(t("ios.notes.versions", "Version history"))
            .navigationBarTitleDisplayMode(.inline)
            .navigationDestination(for: NotesVersion.self) { v in VersionPreview(noteID: noteID, version: v) { dismiss() } }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.notes.close", "Close")) { dismiss() } }
            }
            // the one action at the bottom, a full-width primary button like the sheets' in Files,
            // so the title keeps the bar to itself
            .safeAreaInset(edge: .bottom) {
                Button {
                    Task { try? await model.api.saveVersion(noteID); await load() }
                } label: {
                    Label(t("ios.notes.versions.keep", "Keep this version"), systemImage: "bookmark")
                }
                .buttonStyle(.primary)
                .padding(.horizontal, 16).padding(.vertical, 8)
            }
        }
        .task { await load() }
    }

    func load() async {
        versions.start()
        do { versions.finish(try await model.api.versions(noteID)) } catch { versions.fail(error) }
    }
}

/// One earlier version, read-only, and the way to put it back.
struct VersionPreview: View {
    @Environment(NotesModel.self) private var model
    let noteID: String
    let version: NotesVersion
    let restored: () -> Void
    @State private var blocks: [NotesBlock] = []
    @State private var confirm = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(Array(blocks.enumerated()), id: \.offset) { _, b in
                    if b.kind.hasRuns || b.kind == .code {
                        Text(b.kind == .code ? AttributedString(b.text ?? "") : BlockRow.attributed(b.runs ?? []))
                            .font(b.kind == .heading ? .display(.title) : .body)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    } else if b.kind == .divider {
                        Divider()
                    } else if b.kind == .image, let a = b.attachment {
                        RemoteImage(model.attachmentURL(a), headers: model.headers, maxPixel: 1000, contentMode: .fit).frame(maxHeight: 300)
                    } else if b.kind == .table {
                        TableBlock(rows: b.rows ?? [])
                    } else {
                        Text(b.plainText).foregroundStyle(Brand.ink2)
                    }
                }
            }
            .padding(20)
        }
        .background(Palette.bg)
        .navigationTitle(NotesFormat.long(version.created))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .confirmationAction) { Button(t("ios.notes.versions.restore", "Restore")) { confirm = true } }
        }
        .confirmationDialog(t("ios.notes.versions.restore_title", "Restore this version?"), isPresented: $confirm, titleVisibility: .visible) {
            Button(t("ios.notes.versions.restore", "Restore")) {
                Task {
                    do {
                        _ = try await model.api.restoreVersion(noteID, version.id)
                        model.say(t("ios.notes.versions.restored", "Restored. The text before it is kept as a version."))
                        await model.refresh()
                        restored()
                    } catch { model.fail(error) }
                }
            }
        } message: {
            Text(t("ios.notes.versions.restore_message", "The note's text now is kept as a version too."))
        }
        .task {
            blocks = (try? await model.api.version(noteID, version.id).blocks) ?? []
        }
    }
}

/// A quick note from the hub: type, save, done (sent later when offline).
struct QuickNoteSheet: View {
    @Environment(NotesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            TextEditor(text: $text)
                .focused($focused)
                .padding(.horizontal, 16)
                .navigationTitle(t("ios.notes.quick", "Quick note"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button(t("ios.notes.cancel", "Cancel")) { dismiss() } }
                    ToolbarItem(placement: .confirmationAction) {
                        Button(t("ios.notes.save", "Save")) {
                            let s = text
                            Task { await model.quickNote(s); Haptics.success() }
                            dismiss()
                        }
                        .disabled(text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
        }
        .presentationDetents([.medium, .large])
        .onAppear { focused = true }
    }
}

import VisionKit

/// The camera's document scanner (VisionKit): each page straightened, handed back as a picture.
struct DocumentScanner: UIViewControllerRepresentable {
    let done: ([UIImage]) -> Void

    static var isSupported: Bool { VNDocumentCameraViewController.isSupported }

    func makeUIViewController(context: Context) -> VNDocumentCameraViewController {
        let vc = VNDocumentCameraViewController()
        vc.delegate = context.coordinator
        return vc
    }
    func updateUIViewController(_ vc: VNDocumentCameraViewController, context: Context) {}
    func makeCoordinator() -> Coordinator { Coordinator(done: done) }

    final class Coordinator: NSObject, VNDocumentCameraViewControllerDelegate {
        let done: ([UIImage]) -> Void
        init(done: @escaping ([UIImage]) -> Void) { self.done = done }
        func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFinishWith scan: VNDocumentCameraScan) {
            done((0..<scan.pageCount).map { scan.imageOfPage(at: $0) })
        }
        func documentCameraViewControllerDidCancel(_ controller: VNDocumentCameraViewController) { done([]) }
        func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFailWithError error: Error) { done([]) }
    }
}

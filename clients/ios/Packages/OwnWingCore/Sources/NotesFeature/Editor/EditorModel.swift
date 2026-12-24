import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import NotesCore

/// One block in the editor, with an identity for SwiftUI and focus.
struct EditorItem: Identifiable, Equatable {
    let id: UUID
    var block: NotesBlock
    init(_ block: NotesBlock, id: UUID = UUID()) { self.id = id; self.block = block }
}

/// Someone else in the note right now (the live socket's `peers`).
struct NotesPeer: Identifiable, Equatable {
    let id: String
    let name: String
    let color: Color
}

/// An open note on the phone. The phone has no Yjs: it edits plain blocks, keeps what the server
/// last gave it (`base`), and saves through the outbox, where the server merges three-way. The
/// live socket only says who is here and when someone else changed the note: then, if nothing
/// typed here is waiting, the note is read again.
@MainActor @Observable
final class NoteEditorModel {
    enum Phase: Equatable { case loading, locked(String), failed(String), ready }

    let model: NotesModel
    private(set) var noteID: String
    var summary: NotesSummary?
    /// the blocks the server had when this phone last synced
    private(set) var base: [NotesBlock]?
    var items: [EditorItem] = []
    var phase: Phase = .loading
    /// a block being edited whose marks are mixed (shown as rich text until tapped)
    var editing: UUID?
    private(set) var dirty = false
    private(set) var saving = false
    private(set) var waiting = false
    var peers: [NotesPeer] = []
    private var saveTask: Task<Void, Never>?
    private var refetchTask: Task<Void, Never>?
    private var live: NotesLive?

    init(model: NotesModel, noteID: String) {
        self.model = model
        self.noteID = noteID
    }

    var canEdit: Bool { summary?.role.canEdit ?? true }
    var isOwner: Bool { summary?.role == .owner || summary == nil }

    /// What is sent: the blocks, without trailing empty paragraphs (the editor's empty line).
    var blocks: [NotesBlock] {
        var b = items.map(\.block)
        while let last = b.last, last.kind == .paragraph, last.plainText.isEmpty { b.removeLast() }
        return b
    }

    // MARK: loading

    func load() async {
        if let p = await model.outbox.pending(noteID) {
            // edits made here that the server hasn't taken yet: they are the note
            base = p.base
            show(p.blocks)
            phase = .ready
            waiting = true
            if !p.isNew, let n = try? await model.api.note(noteID) { summary = n.summary }
            connect()
            return
        }
        do {
            let n = try await model.api.note(noteID)
            summary = n.summary
            base = n.blocks
            show(n.blocks)
            phase = .ready
            connect()
        } catch let e as NotesLockedError {
            phase = .locked(e.message)
        } catch {
            phase = .failed(Loadable<Int>.apiError(error).localizedDescription)
        }
    }

    /// Shows `blocks`, keeping each unchanged block's identity (and so the focus).
    private func show(_ blocks: [NotesBlock]) {
        var out: [EditorItem] = []
        for (i, b) in blocks.enumerated() {
            if i < items.count, items[i].block == b { out.append(items[i]) } else { out.append(EditorItem(b)) }
        }
        if canEdit && (out.isEmpty || out.last?.block.kind != .paragraph || !(out.last?.block.plainText.isEmpty ?? true)) {
            out.append(i: items.count > out.count ? items[out.count] : nil)
        }
        items = out
    }

    func unlock() async {
        do {
            try await model.unlockSession()
            phase = .loading
            await load()
        } catch is CancellationError {
        } catch {
            model.fail(error)
        }
    }

    // MARK: saving

    /// Something changed: saved a second after the last keystroke.
    func changed() {
        dirty = true
        saveTask?.cancel()
        saveTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(1))
            guard !Task.isCancelled else { return }
            await self?.save()
        }
    }

    func save() async {
        guard dirty, canEdit else { return }
        dirty = false
        saving = true
        let sent = blocks
        let id = noteID
        let merged = await model.save(id, base: base, blocks: sent)
        saving = false
        if let new = model.renamed[id] { noteID = new }
        guard let merged else {
            waiting = await model.outbox.pending(noteID) != nil
            return
        }
        waiting = await model.outbox.pending(noteID) != nil
        summary = merged.summary
        base = merged.blocks
        // what others wrote meanwhile came back merged in: show it, if nothing was typed since
        if !dirty, merged.blocks != sent { show(merged.blocks) }
        if live == nil { connect() }
    }

    /// Leaving the note: whatever is typed goes now.
    func close() async {
        saveTask?.cancel()
        live?.close()
        live = nil
        await save()
    }

    // MARK: live

    private func connect() {
        guard live == nil, !noteID.hasPrefix(NotesOutboxQueue.localPrefix) else { return }
        let l = NotesLive()
        live = l
        let id = noteID
        Task {
            let url = await model.api.liveURL(id)
            let headers = await model.api.client.authHeaders()
            l.start(url: url, headers: headers) { [weak self] event in
                Task { @MainActor in self?.handle(event) }
            }
        }
    }

    private func handle(_ e: NotesLive.Event) {
        switch e {
        case .peers(let p): peers = p
        case .changed:
            // someone else typed: read the note again once they pause, unless something here waits
            refetchTask?.cancel()
            refetchTask = Task { [weak self] in
                try? await Task.sleep(for: .milliseconds(800))
                guard let self, !Task.isCancelled, !self.dirty, !self.saving, !self.waiting else { return }
                if let n = try? await self.model.api.note(self.noteID), !self.dirty {
                    self.summary = n.summary
                    self.base = n.blocks
                    if n.blocks != self.blocks { self.show(n.blocks) }
                }
            }
        }
    }

    // MARK: editing

    private func index(_ id: UUID) -> Int? { items.firstIndex { $0.id == id } }

    /// Typed text: a Return splits the block (a list goes on), anything else keeps the marks.
    func setText(_ id: UUID, _ text: String) {
        guard let i = index(id) else { return }
        let b = items[i].block
        if b.kind == .code {
            items[i].block.text = text
            changed()
            return
        }
        guard text != b.plainText else { return }
        let parts = NotesEditing.splitAtReturn(b, text: text)
        if parts.count == 1 {
            items[i].block = parts[0]
        } else {
            items[i].block = parts[0]
            let more = parts.dropFirst().map { EditorItem($0) }
            items.insert(contentsOf: more, at: i + 1)
            editing = more.last?.id
            focusRequest = more.last?.id
        }
        changed()
    }

    /// A block the editor wants focused next (after a Return or a new block).
    var focusRequest: UUID?

    func setKind(_ id: UUID, _ kind: NotesBlockKind, level: Int? = nil) {
        guard let i = index(id) else { return }
        var b = items[i].block
        let text = b.plainText
        let runs = b.kind.hasRuns ? (b.runs ?? []) : (text.isEmpty ? [] : [NotesRun(text)])
        b = NotesBlock(kind, runs: kind == .code ? nil : runs, level: kind == .heading ? (level ?? 1) : nil,
                       indent: kind.isListItem ? (b.indent ?? 0) : nil, checked: kind == .check ? false : nil,
                       language: kind == .code ? "" : nil, text: kind == .code ? text : nil)
        items[i].block = b
        changed()
    }

    func toggle(_ id: UUID, _ mark: NotesEditing.Mark) {
        guard let i = index(id), items[i].block.kind.hasRuns else { return }
        items[i].block.runs = NotesEditing.toggle(mark, in: items[i].block.runs ?? [])
        changed()
    }

    func color(_ id: UUID, _ hex: String?) {
        guard let i = index(id), items[i].block.kind.hasRuns else { return }
        items[i].block.runs = NotesEditing.color(hex, in: items[i].block.runs ?? [])
        changed()
    }

    func toggleCheck(_ id: UUID) {
        guard canEdit, let i = index(id), items[i].block.kind == .check else { return }
        items[i].block.checked = !(items[i].block.checked ?? false)
        Haptics.selection()
        changed()
    }

    func indent(_ id: UUID, by d: Int) {
        guard let i = index(id), items[i].block.kind.isListItem else { return }
        items[i].block.indent = max(0, min(6, (items[i].block.indent ?? 0) + d))
        changed()
    }

    func delete(_ id: UUID) {
        guard let i = index(id) else { return }
        items.remove(at: i)
        if items.isEmpty { items = [EditorItem(.paragraph(""))] }
        changed()
    }

    /// A new block after `id` (at the end when nil), focused when it takes text.
    func insert(_ block: NotesBlock, after id: UUID?) {
        let at = id.flatMap(index).map { $0 + 1 } ?? endIndex
        let item = EditorItem(block)
        items.insert(item, at: at)
        if block.kind.hasRuns || block.kind == .code { focusRequest = item.id }
        if block.kind == .divider || block.kind == .image {
            // writing goes on below it
            if at + 1 >= items.count || items[at + 1].block.kind != .paragraph {
                let next = EditorItem(.paragraph(""))
                items.insert(next, at: at + 1)
            }
        }
        changed()
    }

    /// Where an added block goes: before the empty line at the end.
    private var endIndex: Int {
        if let last = items.last, last.block.kind == .paragraph, last.block.plainText.isEmpty { return items.count - 1 }
        return items.count
    }

    /// Pictures (a scan, the photo library) uploaded and placed after `id`.
    func addPictures(_ images: [Data], after id: UUID?, prefix: String) async {
        if noteID.hasPrefix(NotesOutboxQueue.localPrefix) {
            dirty = true
            await save()
        }
        guard !noteID.hasPrefix(NotesOutboxQueue.localPrefix) else {
            model.say(t("ios.notes.pictures_offline", "Pictures go in once your server answers."))
            return
        }
        var after = id
        for (n, data) in images.enumerated() {
            do {
                let name = "\(prefix) \(n + 1).jpg"
                let a = try await model.api.upload(note: noteID, data: data, name: name, mime: "image/jpeg")
                let block = NotesBlock(.image, attachment: a.id, name: a.name)
                insert(block, after: after)
                after = items.first { $0.block == block }?.id
            } catch {
                model.fail(error)
                return
            }
        }
        await save()
    }
}

private extension Array where Element == EditorItem {
    /// The empty line at the end the editor always has (reused when it was there).
    mutating func append(i reuse: EditorItem?) {
        if let reuse, reuse.block.kind == .paragraph, reuse.block.plainText.isEmpty { append(reuse) } else { append(EditorItem(.paragraph(""))) }
    }
}

/// The note's live socket (contract § Live editing), read for presence and changes only.
final class NotesLive: @unchecked Sendable {
    enum Event { case peers([NotesPeer]), changed }

    private var task: URLSessionWebSocketTask?
    private var closed = false

    func start(url: URL, headers: [String: String], on: @escaping @Sendable (Event) -> Void) {
        var req = URLRequest(url: url)
        for (k, v) in headers { req.setValue(v, forHTTPHeaderField: k) }
        let task = URLSession.shared.webSocketTask(with: req)
        self.task = task
        task.resume()
        receive(task, on: on, me: nil)
    }

    private func receive(_ task: URLSessionWebSocketTask, on: @escaping @Sendable (Event) -> Void, me: String?) {
        task.receive { [weak self] result in
            guard let self, !self.closed else { return }
            guard case .success(let message) = result else { return }
            var me = me
            if case .string(let s) = message, let obj = try? JSONSerialization.jsonObject(with: Data(s.utf8)) as? [String: Any] {
                switch obj["type"] as? String {
                case "hello":
                    me = obj["you"] as? String
                    on(.peers(NotesLive.peers(obj["peers"], me: me)))
                case "peers": on(.peers(NotesLive.peers(obj["peers"], me: me)))
                case "update": if (obj["from"] as? String) != me { on(.changed) }
                default: break
                }
            }
            self.receive(task, on: on, me: me)
        }
    }

    static func peers(_ any: Any?, me: String?) -> [NotesPeer] {
        guard let list = any as? [[String: Any]] else { return [] }
        var seen = Set<String>()
        return list.compactMap { p in
            guard let id = p["id"] as? String, id != me else { return nil }
            let sub = p["sub"] as? String ?? id
            guard seen.insert(sub).inserted else { return nil }
            let color = NotesColors.color(p["color"] as? String) ?? ModuleStyle.notes.paint
            return NotesPeer(id: id, name: p["name"] as? String ?? "", color: color)
        }
    }

    func close() {
        closed = true
        task?.cancel(with: .goingAway, reason: nil)
        task = nil
    }
}

import Foundation
import OwnWingCore

/// One note's edits waiting to reach the server: the blocks the phone started from (`base`, the
/// server's at the last sync; nil for a note made on the phone) and the blocks it has now.
public struct NotesPendingEdit: Codable, Sendable, Equatable, Identifiable {
    /// the server's id, or `local_…` for a note made while offline
    public var noteID: String
    public var base: [NotesBlock]?
    public var blocks: [NotesBlock]
    /// a note made on the phone: its folder (sent once, when the note is made)
    public var folder: String?
    public var savedAt: Date

    public var id: String { noteID }
    public var isNew: Bool { noteID.hasPrefix(NotesOutboxQueue.localPrefix) }
}

/// The phone's offline edits (no Yjs on the phone: the server merges three-way, contract §
/// Merging). Rules, kept here so they're tested on Linux:
/// - one entry per note: a later edit keeps the first one's `base` and replaces its blocks, so the
///   server sees one change from what it last sent;
/// - an edit that changes nothing (blocks == base) is dropped;
/// - once sent, the entry goes, unless the note changed again meanwhile: then what was sent becomes
///   its new `base` (the server has it now);
/// - entries go in the order they were first saved.
public struct NotesOutboxQueue: Codable, Sendable, Equatable {
    public static let localPrefix = "local_"
    public private(set) var entries: [NotesPendingEdit] = []

    public init() {}

    public var isEmpty: Bool { entries.isEmpty }

    public func pending(_ noteID: String) -> NotesPendingEdit? { entries.first { $0.noteID == noteID } }

    /// Saves the note's blocks for sending. `base`: the blocks the editor started from (used only
    /// for the note's first pending edit).
    public mutating func enqueue(noteID: String, base: [NotesBlock]?, blocks: [NotesBlock], folder: String? = nil, now: Date = Date()) {
        if let i = entries.firstIndex(where: { $0.noteID == noteID }) {
            entries[i].blocks = blocks
            entries[i].savedAt = now
            if let b = entries[i].base, b == blocks, !entries[i].isNew { entries.remove(at: i) }
            return
        }
        if let base, base == blocks, !noteID.hasPrefix(Self.localPrefix) { return }
        entries.append(NotesPendingEdit(noteID: noteID, base: base, blocks: blocks, folder: folder, savedAt: now))
    }

    /// A new note, written on the phone (a quick note, a scan offline): sent with POST.
    public mutating func enqueueNew(blocks: [NotesBlock], folder: String?, now: Date = Date()) -> String {
        let id = Self.localPrefix + UUID().uuidString.lowercased()
        entries.append(NotesPendingEdit(noteID: id, base: nil, blocks: blocks, folder: folder, savedAt: now))
        return id
    }

    /// The server took `sent` for `noteID` (a new note became `serverID`).
    public mutating func sent(_ noteID: String, blocks sent: [NotesBlock], serverID: String? = nil) {
        guard let i = entries.firstIndex(where: { $0.noteID == noteID }) else { return }
        if entries[i].blocks == sent {
            entries.remove(at: i)
        } else {
            entries[i].base = sent
            if let serverID { entries[i].noteID = serverID; entries[i].folder = nil }
        }
    }

    /// Forgets a note's pending edit (it was refused for good).
    public mutating func drop(_ noteID: String) {
        entries.removeAll { $0.noteID == noteID }
    }
}

/// The outbox on disk (Application Support), sent when the phone is back online.
public actor NotesOutbox {
    public private(set) var queue: NotesOutboxQueue
    private let file: URL?
    private var flushing = false

    /// `file` nil: in memory only (tests, previews).
    public init(file: URL?) {
        self.file = file
        if let file, let data = try? Data(contentsOf: file), let q = try? JSONDecoder().decode(NotesOutboxQueue.self, from: data) {
            queue = q
        } else {
            queue = NotesOutboxQueue()
        }
    }

    /// The phone's outbox for one signed-in module (its file in Application Support).
    public static func standard() -> NotesOutbox {
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first ?? FileManager.default.temporaryDirectory
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return NotesOutbox(file: dir.appendingPathComponent("notes-outbox.json"))
    }

    public func enqueue(noteID: String, base: [NotesBlock]?, blocks: [NotesBlock]) {
        queue.enqueue(noteID: noteID, base: base, blocks: blocks)
        save()
    }

    public func enqueueNew(blocks: [NotesBlock], folder: String?) -> String {
        let id = queue.enqueueNew(blocks: blocks, folder: folder)
        save()
        return id
    }

    public func pending(_ noteID: String) -> NotesPendingEdit? { queue.pending(noteID) }
    public var count: Int { queue.entries.count }

    public func clear() {
        queue = NotesOutboxQueue()
        save()
    }

    /// What one flush did.
    public struct Report: Sendable {
        /// notes the server answered (its merge), by the id the phone knew them under
        public var saved: [(phoneID: String, note: NotesNote)] = []
        /// edits refused for good, and why
        public var refused: [(noteID: String, message: String)] = []
        /// stopped early: offline, or the server is down
        public var offline = false
    }

    /// Sends every pending edit, in order; stops at the first one that fails for now.
    public func flush(_ api: NotesAPI) async -> Report {
        var report = Report()
        guard !flushing else { return report }
        flushing = true
        defer { flushing = false }
        while let e = queue.entries.first {
            do {
                let note: NotesNote
                if e.isNew {
                    note = try await api.create(folder: e.folder, blocks: e.blocks)
                } else {
                    note = try await api.putBlocks(e.noteID, base: e.base, blocks: e.blocks)
                }
                // the entry may have changed while this was on the wire
                queue.sent(e.noteID, blocks: e.blocks, serverID: e.isNew ? note.id : nil)
                report.saved.append((e.noteID, note))
            } catch {
                if NotesRules.isPermanent(error) {
                    queue.drop(e.noteID)
                    report.refused.append((e.noteID, error.localizedDescription))
                } else {
                    report.offline = true
                    break
                }
            }
            save()
        }
        save()
        return report
    }

    private func save() {
        guard let file, let data = try? JSONEncoder().encode(queue) else { return }
        try? data.write(to: file, options: .atomic)
    }
}

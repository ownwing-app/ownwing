import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

// OwnWing in the iPhone's Files app (an `NSFileProviderReplicatedExtension`, clients/ios/FileProvider) and
// the Share sheet (clients/ios/ShareExtension). Everything they decide that doesn't need UIKit lives here,
// Foundation only, so it is tested on Linux: item ids, what a person may do with an item, which
// items Files never shows, conflict copy names, and change tracking from listings.

/// Files' item identifiers for the File Provider: a node's id as text, with the system's three
/// containers standing for My Drive (`1`), the trash (`0`, as in the event stream) and the working set.
public enum FilesProviderID {
    public enum Target: Equatable, Sendable {
        case root, trash, workingSet
        case node(Int)

        /// The node id to ask the server for (`nil` for the trash and the working set).
        public var nodeID: Int? {
            switch self {
            case .root: 1
            case .node(let id): id
            case .trash, .workingSet: nil
            }
        }
    }

    // the raw values of NSFileProviderItemIdentifier.rootContainer, .trashContainer and .workingSet
    public static let rootRaw = "NSFileProviderRootContainerItemIdentifier"
    public static let trashRaw = "NSFileProviderTrashContainerItemIdentifier"
    public static let workingSetRaw = "NSFileProviderWorkingSetContainerItemIdentifier"

    public static func parse(_ raw: String) -> Target? {
        switch raw {
        case rootRaw: return .root
        case trashRaw: return .trash
        case workingSetRaw: return .workingSet
        default:
            guard let id = Int(raw), id > 0 else { return nil }
            return id == 1 ? .root : .node(id)
        }
    }

    public static func raw(for node: Int) -> String { node == 1 ? rootRaw : String(node) }

    /// Where an item sits for Files: its parent's identifier, or the trash's.
    public static func parentRaw(of n: FilesNode) -> String {
        n.isTrashed ? trashRaw : raw(for: n.parent ?? 1)
    }
}

/// What the Files app may do with an item (it maps onto `NSFileProviderItemCapabilities`).
public struct FilesProviderCaps: Equatable, Sendable {
    public var read = true
    public var write = false
    public var rename = false
    public var reparent = false
    /// into Files' Recently Deleted (OwnWing's trash)
    public var trash = false
    /// for good (only from the trash)
    public var delete = false
    public var addSub = false
    public var enumerate = false

    public init(read: Bool = true, write: Bool = false, rename: Bool = false, reparent: Bool = false, trash: Bool = false, delete: Bool = false, addSub: Bool = false, enumerate: Bool = false) {
        self.read = read; self.write = write; self.rename = rename; self.reparent = reparent
        self.trash = trash; self.delete = delete; self.addSub = addSub; self.enumerate = enumerate
    }
}

/// The rules of the Files app's view of the drive.
public enum FilesProviderRules {
    /// Never shown: the Vault (it opens only after a fresh Face ID check in the app) and, at the top
    /// of My Drive, what belongs to the NAS (`.files`, `#recycle`).
    public static func visible(_ n: FilesNode, in parent: Int) -> Bool {
        if n.vault { return false }
        if parent == 1 && FilesRules.hiddenAtTop(n.name) { return false }
        return true
    }

    /// Names the NAS keeps at the top of My Drive (`isNASName`), as a folder picker leaves them out.
    public static func isNASName(_ n: FilesNode, in parent: Int) -> Bool {
        parent == 1 && FilesRules.hiddenAtTop(n.name)
    }

    public static func caps(for n: FilesNode) -> FilesProviderCaps {
        var c = FilesProviderCaps()
        if n.isTrashed {
            // Recently Deleted: put back (moved out), or deleted for good
            c.reparent = true
            c.delete = true
            c.enumerate = n.folder
            return c
        }
        c.enumerate = n.folder
        if n.readonly { return c }
        c.write = !n.folder
        c.addSub = n.folder
        if !FilesRules.fixed(n) {
            c.rename = true
            c.reparent = true
            c.trash = true
        }
        return c
    }

    /// My Drive itself: people add to it, nothing else.
    public static var rootCaps: FilesProviderCaps {
        var c = FilesProviderCaps()
        c.addSub = true
        c.enumerate = true
        return c
    }

    /// Opening a file that changed on both sides keeps the other's copy beside it:
    /// `report (conflict from Alice's iPhone 2026-12-03).pdf`.
    public static func conflictName(_ name: String, device: String, date: Date = Date(), timeZone: TimeZone = .current) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = timeZone
        f.dateFormat = "yyyy-MM-dd"
        let stem = FilesRules.stem(name, folder: false)
        let ext = String(name.dropFirst(stem.count))
        let who = FilesRules.clean(device).replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: "\\", with: "-")
        let tag = " (conflict from \(who.isEmpty ? "iPhone" : who) \(f.string(from: date)))"
        let cut = max(1, 255 - ext.utf8.count - tag.utf8.count)
        var s = stem
        while s.utf8.count > cut { s.removeLast() }
        return s + tag + ext
    }

    /// A scan's file name: `Scan 2026-12-03 14.05.pdf` (a day and a minute, no colons: a name in Files).
    public static func scanName(_ date: Date = Date(), timeZone: TimeZone = .current) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = timeZone
        f.dateFormat = "yyyy-MM-dd HH.mm"
        return t("ios.files.scan.name", "Scan {when}", ["when": f.string(from: date)]) + ".pdf"
    }

    /// The content version Files compares: changes with the bytes.
    public static func contentVersion(_ n: FilesNode) -> String { n.ver }

    /// The metadata version: changes with the name, place, star or tags.
    public static func metadataVersion(_ n: FilesNode) -> String {
        "\(n.ver)|\(n.name)|\(FilesProviderID.parentRaw(of: n))|\(n.starred)|\(n.tags.joined(separator: ","))"
    }
}

/// What the Files app has been told, so the next listing can be turned into changes. The extension
/// keeps one in its app group folder; every refresh lists the folders Files has looked at (or only
/// those the server's event stream named) and `apply` says what is new, changed or gone. A folder
/// is `0` for the trash, as in the event stream.
public struct FilesProviderState: Codable, Equatable, Sendable {
    public struct Entry: Codable, Equatable, Sendable {
        public var parent: Int
        public var meta: String
        public var folder: Bool
        public init(parent: Int, meta: String, folder: Bool) { self.parent = parent; self.meta = meta; self.folder = folder }
    }

    public struct Delta: Sendable {
        public var updated: [FilesNode] = []
        public var deleted: [Int] = []
        public var isEmpty: Bool { updated.isEmpty && deleted.isEmpty }
        public init(updated: [FilesNode] = [], deleted: [Int] = []) { self.updated = updated; self.deleted = deleted }

        /// Folds another folder's delta in: an item that left one folder and arrived in another is
        /// an update, not a deletion.
        public mutating func merge(_ other: Delta) {
            for n in other.updated {
                if let i = updated.firstIndex(where: { $0.id == n.id }) { updated[i] = n } else { updated.append(n) }
            }
            deleted += other.deleted.filter { d in !deleted.contains(d) }
            let up = Set(updated.map(\.id))
            deleted.removeAll { up.contains($0) }
        }
    }

    public var anchor = 0
    public var entries: [Int: Entry] = [:]
    /// folders (and `0`, the trash) whose contents Files knows
    public var listed: Set<Int> = []

    public init() {}

    /// The anchor as the system stores it.
    public var anchorData: Data { Data(String(anchor).utf8) }

    /// Can changes be told since `raw`? Only from the anchor last handed out; any other has
    /// to start over (`NSFileProviderError.syncAnchorExpired`).
    public func canResume(from raw: Data) -> Bool {
        String(data: raw, encoding: .utf8) == String(anchor)
    }

    /// A folder as it is now (`0`: the trash). Returns what differs from what was known and moves
    /// the anchor when something does.
    @discardableResult
    public mutating func apply(folder: Int, children: [FilesNode]) -> Delta {
        var delta = Delta()
        let shown = children.filter { FilesProviderRules.visible($0, in: folder) }
        let first = !listed.contains(folder)
        listed.insert(folder)
        var present = Set<Int>()
        for n in shown {
            present.insert(n.id)
            let e = Entry(parent: folder, meta: FilesProviderRules.metadataVersion(n), folder: n.folder)
            if entries[n.id] != e {
                entries[n.id] = e
                if !first { delta.updated.append(n) }
            }
        }
        for (id, e) in entries where e.parent == folder && !present.contains(id) {
            forget(id)
            if !first { delta.deleted.append(id) }
        }
        delta.deleted.sort()
        if !delta.isEmpty { anchor += 1 }
        return delta
    }

    /// Items that were taken away by Files itself (deleted, moved) and need no report.
    public mutating func forget(_ id: Int) {
        guard let e = entries.removeValue(forKey: id) else { return }
        if e.folder {
            listed.remove(id)
            for (child, c) in entries where c.parent == id { forget(child) }
        }
    }

    /// The folders to list again: every one Files has looked at, or only those named (the event
    /// stream's `folders`), when any are.
    public func foldersToRefresh(named dirty: Set<Int>?) -> [Int] {
        guard let dirty, !dirty.isEmpty else { return listed.sorted() }
        return dirty.intersection(listed).sorted()
    }
}

/// What the app hands the File Provider and Share extensions: Files' address and the session the
/// app itself holds (the extensions never sign in on their own), in a keychain group they share.
public struct FilesProviderLink: Codable, Equatable, Sendable {
    public let url: URL
    public let token: String
    public let sub: String
    public let username: String
    /// "Alice's iPhone", for conflict copies
    public let device: String

    public init(url: URL, token: String, sub: String, username: String, device: String) {
        self.url = url
        self.token = token
        self.sub = sub
        self.username = username
        self.device = device
    }

    public static let key = "files-provider"

    /// The keychain service the link lives under (`<app bundle id>.files-provider`; an extension's
    /// bundle id is the app's plus a suffix, so it passes the app's).
    public static func service(appBundleID: String) -> String { "\(appBundleID).files-provider" }

    public static func load(from store: CredentialStore) -> FilesProviderLink? {
        guard case .bearer(let json)? = store.load(key), let data = json.data(using: .utf8) else { return nil }
        return try? JSONDecoder().decode(FilesProviderLink.self, from: data)
    }

    public static func save(_ link: FilesProviderLink?, to store: CredentialStore) {
        guard let link, let data = try? JSONEncoder().encode(link), let json = String(data: data, encoding: .utf8) else {
            store.save(nil, for: key)
            return
        }
        store.save(.bearer(json), for: key)
    }

    /// The same Files API the app uses, on the session the app holds.
    public func api(session: URLSession? = nil) -> FilesAPI {
        FilesAPI(client: APIClient(module: .files, baseURL: url, store: MemoryCredentialStore([ModuleID.files.rawValue: .bearer(token)]), session: session))
    }
}

/// Where the app, the File Provider and the Share extension meet: the keychain group the link lives
/// in and the app group they keep files in. Each target's Info.plist names them (`OwnWingAppBundleID`,
/// `OwnWingKeychainGroup`, `OwnWingAppGroup`, filled in from the build settings).
public struct FilesProviderConfig: Sendable {
    public let appBundleID: String
    public let keychainGroup: String
    public let appGroup: String

    public init(appBundleID: String, keychainGroup: String, appGroup: String) {
        self.appBundleID = appBundleID
        self.keychainGroup = keychainGroup
        self.appGroup = appGroup
    }

    /// From a target's Info.plist; nil when it names none (a build without the extensions).
    public init?(bundle: Bundle = .main) {
        func text(_ key: String) -> String? {
            guard let v = bundle.object(forInfoDictionaryKey: key) as? String, !v.isEmpty, !v.hasPrefix("$(") else { return nil }
            return v
        }
        guard let id = text("OwnWingAppBundleID"), let keychain = text("OwnWingKeychainGroup"), let group = text("OwnWingAppGroup") else { return nil }
        self.init(appBundleID: id, keychainGroup: keychain, appGroup: group)
    }

    /// The domain's identifier and name in the Files app.
    public static let domainID = "ownwing"

    #if canImport(Security)
    /// The keychain the link is kept in, shared by the app and its extensions.
    public func store() -> KeychainCredentialStore {
        KeychainCredentialStore(service: FilesProviderLink.service(appBundleID: appBundleID), accessGroup: keychainGroup)
    }
    #endif

    /// The folder the File Provider keeps what it knows in, shared with the app.
    public func folder(fileManager fm: FileManager = .default) -> URL? {
        #if canImport(FoundationNetworking)
        return nil
        #else
        return fm.containerURL(forSecurityApplicationGroupIdentifier: appGroup)?.appendingPathComponent("files-provider", isDirectory: true)
        #endif
    }
}

extension FilesProviderState {
    /// Keeps what a listing says without reporting it (a folder Files was just given in full).
    public mutating func absorb(folder: Int, children: [FilesNode]) {
        let kept = anchor
        apply(folder: folder, children: children)
        anchor = kept
    }

    /// Reads and writes the state as one JSON file (a person's own: `<sub>.json`).
    public static func load(from url: URL) -> FilesProviderState {
        guard let data = try? Data(contentsOf: url), let s = try? JSONDecoder().decode(FilesProviderState.self, from: data) else { return FilesProviderState() }
        return s
    }

    public func save(to url: URL) {
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        if let data = try? JSONEncoder().encode(self) { try? data.write(to: url, options: .atomic) }
    }
}

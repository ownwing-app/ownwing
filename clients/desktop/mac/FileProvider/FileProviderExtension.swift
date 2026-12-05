// OwnWing in Finder: a replicated File Provider on the engine. Finder keeps the local copies and
// asks us item by item: a folder's contents (listed from Files when opened), a file's bytes (when
// opened), and what changed here (uploaded; a stale version is kept beside as a conflicting copy).
// Changes from Files come in through the working set's anchors (the engine's change numbers), which
// the app signals as Files' change stream names folders.
import FileProvider
import UniformTypeIdentifiers

/// A node from the engine as Finder sees it.
final class Item: NSObject, NSFileProviderItem {
    let node: [String: Any]
    init(_ node: [String: Any]) { self.node = node }

    var id: Int { node["id"] as? Int ?? 0 }
    var isFolder: Bool { node["folder"] as? Bool ?? false }
    var ver: String { node["ver"] as? String ?? "" }

    static func identifier(_ id: Int) -> NSFileProviderItemIdentifier {
        id == 1 ? .rootContainer : NSFileProviderItemIdentifier(String(id))
    }

    static func remoteID(_ identifier: NSFileProviderItemIdentifier) -> Int? {
        identifier == .rootContainer ? 1 : Int(identifier.rawValue)
    }

    var itemIdentifier: NSFileProviderItemIdentifier { Item.identifier(id) }
    var parentItemIdentifier: NSFileProviderItemIdentifier { Item.identifier(node["parent"] as? Int ?? 1) }
    var filename: String { id == 1 ? "OwnWing" : node["name"] as? String ?? "" }
    var contentType: UTType { isFolder ? .folder : UTType(filenameExtension: (filename as NSString).pathExtension) ?? .data }
    var documentSize: NSNumber? { isFolder ? nil : node["size"] as? NSNumber }
    var contentModificationDate: Date? { (node["mtime"] as? Double).map { Date(timeIntervalSince1970: $0 / 1000) } }

    var capabilities: NSFileProviderItemCapabilities {
        if node["readonly"] as? Bool == true { return [.allowsReading, .allowsContentEnumerating] }
        return [.allowsReading, .allowsWriting, .allowsRenaming, .allowsReparenting, .allowsDeleting, .allowsAddingSubItems, .allowsContentEnumerating]
    }

    var itemVersion: NSFileProviderItemVersion {
        let meta = "\(ver)/\(filename)/\(node["parent"] as? Int ?? 0)"
        return NSFileProviderItemVersion(contentVersion: Data(ver.utf8), metadataVersion: Data(meta.utf8))
    }
}

private func providerError(_ error: Error) -> Error {
    guard let e = error as? EngineError else { return error }
    let code: NSFileProviderError.Code = switch e.code {
    case "signed_out": .notAuthenticated
    case "offline": .serverUnreachable
    case "not_found": .noSuchItem
    case "full": .insufficientQuota
    case "conflict": .filenameCollision
    default: .cannotSynchronize
    }
    return NSError(domain: NSFileProviderErrorDomain, code: code.rawValue, userInfo: [NSLocalizedDescriptionKey: e.message])
}

final class FileProviderExtension: NSObject, NSFileProviderReplicatedExtension {
    let domain: NSFileProviderDomain
    let engine: SyncEngine?

    required init(domain: NSFileProviderDomain) {
        self.domain = domain
        engine = Shared.idURL.flatMap { SyncEngine(idURL: $0) }
        super.init()
    }

    func invalidate() {}

    /// Runs off the caller's thread and answers once; a missing engine is "sign in".
    private func work(_ body: @escaping @Sendable (SyncEngine) throws -> Void, failed: @escaping @Sendable (Error) -> Void) -> Progress {
        let progress = Progress(totalUnitCount: 1)
        guard let e = engine else {
            failed(NSError(domain: NSFileProviderErrorDomain, code: NSFileProviderError.Code.notAuthenticated.rawValue))
            return progress
        }
        DispatchQueue.global(qos: .userInitiated).async {
            do { try body(e) } catch { failed(providerError(error)) }
            progress.completedUnitCount = 1
        }
        return progress
    }

    private func paused(_ e: SyncEngine) throws {
        if (try e.object("status"))["paused"] as? Bool == true {
            throw NSError(domain: NSFileProviderErrorDomain, code: NSFileProviderError.Code.serverUnreachable.rawValue)
        }
    }

    func item(for identifier: NSFileProviderItemIdentifier, request: NSFileProviderRequest, completionHandler: @escaping (NSFileProviderItem?, Error?) -> Void) -> Progress {
        let done = UncheckedSendable(completionHandler)
        return work({ e in
            guard let id = Item.remoteID(identifier) else { throw EngineError(code: "not_found", message: "") }
            if id == 1 {
                done.value(Item(["id": 1, "folder": true, "name": "", "ver": "root"]), nil)
                return
            }
            done.value(Item(try e.object("item", ["id": id])), nil)
        }, failed: { done.value(nil, $0) })
    }

    func fetchContents(for itemIdentifier: NSFileProviderItemIdentifier, version requestedVersion: NSFileProviderItemVersion?, request: NSFileProviderRequest, completionHandler: @escaping (URL?, NSFileProviderItem?, Error?) -> Void) -> Progress {
        let done = UncheckedSendable(completionHandler)
        let tmp = (try? NSFileProviderManager(for: domain)?.temporaryDirectoryURL()) ?? FileManager.default.temporaryDirectory
        return work({ e in
            guard let id = Item.remoteID(itemIdentifier) else { throw EngineError(code: "not_found", message: "") }
            let url = tmp.appendingPathComponent(UUID().uuidString)
            try e.call("download", ["id": id, "path": url.path])
            done.value(url, Item(try e.object("item", ["id": id])), nil)
        }, failed: { done.value(nil, nil, $0) })
    }

    func createItem(basedOn itemTemplate: NSFileProviderItem, fields: NSFileProviderItemFields, contents url: URL?, options: NSFileProviderCreateItemOptions = [], request: NSFileProviderRequest, completionHandler: @escaping (NSFileProviderItem?, NSFileProviderItemFields, Bool, Error?) -> Void) -> Progress {
        let done = UncheckedSendable(completionHandler)
        let parent = Item.remoteID(itemTemplate.parentItemIdentifier) ?? 1
        let name = itemTemplate.filename
        let folder = itemTemplate.contentType == .folder
        let path = url?.path
        return work({ e in
            try self.paused(e)
            var args: [String: Any] = ["parent": parent, "name": name]
            if !folder, let path { args["path"] = path }
            done.value(Item(try e.object("create", args)), [], false, nil)
        }, failed: { done.value(nil, [], false, $0) })
    }

    func modifyItem(_ item: NSFileProviderItem, baseVersion version: NSFileProviderItemVersion, changedFields: NSFileProviderItemFields, contents newContents: URL?, options: NSFileProviderModifyItemOptions = [], request: NSFileProviderRequest, completionHandler: @escaping (NSFileProviderItem?, NSFileProviderItemFields, Bool, Error?) -> Void) -> Progress {
        let done = UncheckedSendable(completionHandler)
        var args: [String: Any] = ["id": Item.remoteID(item.itemIdentifier) ?? 0, "baseVer": String(data: version.contentVersion, encoding: .utf8) ?? ""]
        if changedFields.contains(.filename) { args["name"] = item.filename }
        if changedFields.contains(.parentItemIdentifier) { args["parent"] = Item.remoteID(item.parentItemIdentifier) ?? 1 }
        if changedFields.contains(.contents), let path = newContents?.path { args["path"] = path }
        let send = UncheckedSendable(args)
        return work({ e in
            try self.paused(e)
            done.value(Item(try e.object("modify", send.value)), [], false, nil)
        }, failed: { done.value(nil, [], false, $0) })
    }

    func deleteItem(identifier: NSFileProviderItemIdentifier, baseVersion version: NSFileProviderItemVersion, options: NSFileProviderDeleteItemOptions = [], request: NSFileProviderRequest, completionHandler: @escaping (Error?) -> Void) -> Progress {
        let done = UncheckedSendable(completionHandler)
        let base = String(data: version.contentVersion, encoding: .utf8) ?? ""
        return work({ e in
            try self.paused(e)
            let r = try e.object("delete", ["id": Item.remoteID(identifier) ?? 0, "baseVer": base])
            // changed on Files meanwhile: it stays, and comes back with the next change
            done.value(r["deleted"] as? Bool == false ? NSError(domain: NSFileProviderErrorDomain, code: NSFileProviderError.Code.cannotSynchronize.rawValue) : nil)
        }, failed: { done.value($0) })
    }

    func enumerator(for containerItemIdentifier: NSFileProviderItemIdentifier, request: NSFileProviderRequest) throws -> NSFileProviderEnumerator {
        guard let engine else { throw NSError(domain: NSFileProviderErrorDomain, code: NSFileProviderError.Code.notAuthenticated.rawValue) }
        return Enumerator(engine: engine, container: containerItemIdentifier)
    }
}

/// A folder's contents (listed from Files now), or the working set (every item the mirror holds,
/// then the changes after an anchor).
final class Enumerator: NSObject, NSFileProviderEnumerator {
    let engine: SyncEngine
    let container: NSFileProviderItemIdentifier

    init(engine: SyncEngine, container: NSFileProviderItemIdentifier) {
        self.engine = engine
        self.container = container
    }

    func invalidate() {}

    func enumerateItems(for observer: NSFileProviderEnumerationObserver, startingAt page: NSFileProviderPage) {
        do {
            let nodes: [[String: Any]]
            if container == .workingSet {
                nodes = (try engine.object("changes", ["anchor": 0]))["changed"] as? [[String: Any]] ?? []
            } else {
                nodes = try engine.list("list", ["id": Item.remoteID(container) ?? 1])
            }
            observer.didEnumerate(nodes.filter { $0["id"] as? Int != 1 }.map(Item.init))
            observer.finishEnumerating(upTo: nil)
        } catch {
            observer.finishEnumeratingWithError(providerError(error))
        }
    }

    func enumerateChanges(for observer: NSFileProviderChangeObserver, from anchor: NSFileProviderSyncAnchor) {
        do {
            let from = Int(String(data: anchor.rawValue, encoding: .utf8) ?? "") ?? 0
            let r = try engine.object("changes", ["anchor": from])
            let changed = (r["changed"] as? [[String: Any]] ?? []).filter { $0["id"] as? Int != 1 }
            observer.didUpdate(changed.map(Item.init))
            observer.didDeleteItems(withIdentifiers: (r["gone"] as? [Int] ?? []).map(Item.identifier))
            observer.finishEnumeratingChanges(upTo: NSFileProviderSyncAnchor(Data(String(r["anchor"] as? Int ?? from).utf8)), moreComing: false)
        } catch {
            observer.finishEnumeratingWithError(providerError(error))
        }
    }

    func currentSyncAnchor(completionHandler: @escaping (NSFileProviderSyncAnchor?) -> Void) {
        let anchor = (try? engine.object("status"))?["anchor"] as? Int ?? 0
        completionHandler(NSFileProviderSyncAnchor(Data(String(anchor).utf8)))
    }
}


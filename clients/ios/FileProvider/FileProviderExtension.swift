// OwnWing in the Files app: a replicated File Provider. The Files app keeps the local copies and
// asks us item by item: a folder's contents (listed from the server when opened), a file's bytes
// (downloaded when opened; "Keep Downloaded" and "Remove Download" are the system's, which is why
// every file allows evicting), and what changed on the phone (created, renamed, moved, deleted to
// Recently Deleted, uploaded on the resumable protocol). What changed on the server comes back
// through the working set: the app signals it when the event stream names a change, and each
// refresh lists the folders Files has looked at (`FilesProviderState`). The Vault is never listed.
// The session is the app's own, read from the keychain group they share; this extension never signs in.
import FileProvider
import Foundation
import UniformTypeIdentifiers
import OwnWingCore
import FilesCore

final class FileProviderExtension: NSObject, NSFileProviderReplicatedExtension {
    let context: ProviderContext

    required init(domain: NSFileProviderDomain) {
        context = ProviderContext(domain: domain)
        super.init()
    }

    func invalidate() {}

    /// Runs `body` off the caller's thread; its error is answered in the Files app's words.
    private func work(_ body: @escaping @Sendable () async throws -> Void, failed: @escaping @Sendable (Error) -> Void) -> Progress {
        let progress = Progress(totalUnitCount: 1)
        let task = Task {
            do { try await body() } catch { failed(ProviderError.map(error)) }
            progress.completedUnitCount = 1
        }
        progress.cancellationHandler = { task.cancel() }
        return progress
    }

    // MARK: reading

    func item(for identifier: NSFileProviderItemIdentifier, request: NSFileProviderRequest, completionHandler: @escaping (NSFileProviderItem?, Error?) -> Void) -> Progress {
        let done = Sendably(completionHandler)
        let context = context
        return work({
            switch FilesProviderID.parse(identifier.rawValue) {
            case .root: done.value(ProviderItem.root, nil)
            case .trash: done.value(ProviderItem.trash, nil)
            case .node(let id):
                let d = try await context.requireAPI().details(id)
                guard FilesProviderRules.visible(d.node, in: d.node.parent ?? 1) else { throw NSFileProviderError(.noSuchItem) }
                done.value(ProviderItem(d.node), nil)
            case .workingSet, nil: throw NSFileProviderError(.noSuchItem)
            }
        }, failed: { done.value(nil, $0) })
    }

    func fetchContents(for itemIdentifier: NSFileProviderItemIdentifier, version requestedVersion: NSFileProviderItemVersion?, request: NSFileProviderRequest, completionHandler: @escaping (URL?, NSFileProviderItem?, Error?) -> Void) -> Progress {
        let done = Sendably(completionHandler)
        let context = context
        let domain = context.domain
        return work({
            guard case .node(let id)? = FilesProviderID.parse(itemIdentifier.rawValue) else { throw NSFileProviderError(.noSuchItem) }
            let api = try context.requireAPI()
            let node = try await api.details(id).node
            guard !node.folder, FilesProviderRules.visible(node, in: node.parent ?? 1) else { throw NSFileProviderError(.noSuchItem) }
            let temp = (try? NSFileProviderManager(for: domain)?.temporaryDirectoryURL()) ?? FileManager.default.temporaryDirectory
            let dir = temp.appendingPathComponent(UUID().uuidString, isDirectory: true)
            let file = try await api.download(node, into: dir)
            await api.opened(id)
            done.value(file, ProviderItem(node), nil)
        }, failed: { done.value(nil, nil, $0) })
    }

    // MARK: changes made in the Files app

    func createItem(basedOn itemTemplate: NSFileProviderItem, fields: NSFileProviderItemFields, contents url: URL?, options: NSFileProviderCreateItemOptions = [], request: NSFileProviderRequest, completionHandler: @escaping (NSFileProviderItem?, NSFileProviderItemFields, Bool, Error?) -> Void) -> Progress {
        let done = Sendably(completionHandler)
        let context = context
        let name = itemTemplate.filename
        let parentRaw = itemTemplate.parentItemIdentifier.rawValue
        let isFolder = itemTemplate.contentType == .folder
        let contents = url
        return work({
            let api = try context.requireAPI()
            guard let parent = FilesProviderID.parse(parentRaw)?.nodeID else { throw NSFileProviderError(.noSuchItem) }
            if let why = FilesRules.problem(with: name) { throw NSError(domain: NSFileProviderErrorDomain, code: NSFileProviderError.Code.cannotSynchronize.rawValue, userInfo: [NSLocalizedDescriptionKey: why]) }
            if isFolder {
                // a taken name is refused (the Files app then renames its copy)
                done.value(ProviderItem(try await api.mkdir(in: parent, name: name)), [], false, nil)
                return
            }
            var file = contents
            var empty: URL?
            if file == nil {
                let e = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
                FileManager.default.createFile(atPath: e.path, contents: Data())
                empty = e
                file = e
            }
            defer { if let empty { try? FileManager.default.removeItem(at: empty) } }
            // never over a file of the same name: a taken name becomes "name (2)"
            guard let node = try await FilesTransfer(api: api).upload(file: file!, name: name, parent: parent, conflict: .keep) else { throw CancellationError() }
            done.value(ProviderItem(node), [], false, nil)
        }, failed: { done.value(nil, [], false, $0) })
    }

    func modifyItem(_ item: NSFileProviderItem, baseVersion version: NSFileProviderItemVersion, changedFields: NSFileProviderItemFields, contents newContents: URL?, options: NSFileProviderModifyItemOptions = [], request: NSFileProviderRequest, completionHandler: @escaping (NSFileProviderItem?, NSFileProviderItemFields, Bool, Error?) -> Void) -> Progress {
        let done = Sendably(completionHandler)
        let context = context
        let raw = item.itemIdentifier.rawValue
        let newName = item.filename
        let newParent = item.parentItemIdentifier.rawValue
        let fields = changedFields
        let contents = newContents
        let baseContent = String(data: version.contentVersion, encoding: .utf8) ?? ""
        return work({
            guard case .node(let id)? = FilesProviderID.parse(raw) else { throw NSFileProviderError(.noSuchItem) }
            let api = try context.requireAPI()
            var node = try await api.details(id).node
            var trashed = node.isTrashed

            // the content: a version of the file changed on both sides keeps the other's copy
            // beside it, named with this device, and the Files app takes the server's file
            if fields.contains(.contents), let contents, !node.folder {
                if node.ver != baseContent && !baseContent.isEmpty {
                    let device = context.link?.device ?? "iPhone"
                    _ = try await FilesTransfer(api: api).upload(file: contents, name: FilesProviderRules.conflictName(node.name, device: device), parent: node.parent ?? 1, conflict: .keep)
                    done.value(ProviderItem(node), [], true, nil)
                    return
                }
                node = try await FilesTransfer(api: api).upload(file: contents, name: node.name, parent: node.parent ?? 1, conflict: .replace) ?? node
            }
            if fields.contains(.filename), newName != node.name {
                node = try await api.change(id, name: newName)
            }
            if fields.contains(.parentItemIdentifier) {
                switch FilesProviderID.parse(newParent) {
                case .trash:
                    // Recently Deleted: OwnWing's trash
                    if !trashed { try await api.trash([id]); trashed = true }
                case .root, .node:
                    let target = FilesProviderID.parse(newParent)?.nodeID ?? 1
                    if trashed {
                        // put back where it was, then where it was dropped
                        if let back = try await api.restore([id]).first { node = back; trashed = false }
                    }
                    if (node.parent ?? 1) != target { node = try await api.move([id], to: target).first ?? node }
                default: throw NSFileProviderError(.noSuchItem)
                }
            }
            done.value(ProviderItem(node, inTrash: trashed), [], false, nil)
        }, failed: { done.value(nil, [], false, $0) })
    }

    func deleteItem(identifier: NSFileProviderItemIdentifier, baseVersion version: NSFileProviderItemVersion, options: NSFileProviderDeleteItemOptions = [], request: NSFileProviderRequest, completionHandler: @escaping (Error?) -> Void) -> Progress {
        let done = Sendably(completionHandler)
        let context = context
        return work({
            guard case .node(let id)? = FilesProviderID.parse(identifier.rawValue) else { throw NSFileProviderError(.noSuchItem) }
            let api = try context.requireAPI()
            let node = try await api.details(id).node
            // from Recently Deleted it goes for good; anywhere else it goes to the trash first
            if node.isTrashed { try await api.purge(id) } else { try await api.trash([id]) }
            context.forget(id)
            done.value(nil)
        }, failed: { done.value($0) })
    }

    func enumerator(for containerItemIdentifier: NSFileProviderItemIdentifier, request: NSFileProviderRequest) throws -> NSFileProviderEnumerator {
        guard context.api != nil else { throw NSFileProviderError(.notAuthenticated) }
        guard let target = FilesProviderID.parse(containerItemIdentifier.rawValue) else { throw NSFileProviderError(.noSuchItem) }
        return ProviderEnumerator(context: context, target: target)
    }
}

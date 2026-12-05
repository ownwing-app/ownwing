import FileProvider
import Foundation
import OwnWingCore
import FilesCore

/// A folder's contents (listed from Files now), the trash, or the working set: what changed since
/// the last anchor, found by listing the folders the Files app has looked at again. The app signals
/// the working set when the server's event stream names a change.
final class ProviderEnumerator: NSObject, NSFileProviderEnumerator {
    let context: ProviderContext
    let target: FilesProviderID.Target

    init(context: ProviderContext, target: FilesProviderID.Target) {
        self.context = context
        self.target = target
    }

    func invalidate() {}

    func enumerateItems(for observer: NSFileProviderEnumerationObserver, startingAt page: NSFileProviderPage) {
        let observer = Sendably(observer)
        let context = context
        let target = target
        Task {
            do {
                switch target {
                case .workingSet:
                    // changes arrive through enumerateChanges
                    break
                case .trash:
                    let items = try await context.requireAPI().trash()
                    context.absorb(folder: 0, items)
                    observer.value.didEnumerate(items.map { ProviderItem($0, inTrash: true) })
                case .root, .node:
                    let id = target.nodeID ?? 1
                    let children = try await context.requireAPI().children(id == 1 ? nil : id).items
                    context.absorb(folder: id, children)
                    observer.value.didEnumerate(children.filter { FilesProviderRules.visible($0, in: id) }.map { ProviderItem($0) })
                }
                observer.value.finishEnumerating(upTo: nil)
            } catch {
                observer.value.finishEnumeratingWithError(ProviderError.map(error))
            }
        }
    }

    func enumerateChanges(for observer: NSFileProviderChangeObserver, from anchor: NSFileProviderSyncAnchor) {
        let observer = Sendably(observer)
        let context = context
        let isWorkingSet = target == .workingSet
        Task {
            guard isWorkingSet else {
                observer.value.finishEnumeratingChanges(upTo: anchor, moreComing: false)
                return
            }
            do {
                let (delta, next) = try await context.changes(since: anchor)
                if !delta.updated.isEmpty { observer.value.didUpdate(delta.updated.map { ProviderItem($0) }) }
                if !delta.deleted.isEmpty { observer.value.didDeleteItems(withIdentifiers: delta.deleted.map { NSFileProviderItemIdentifier(FilesProviderID.raw(for: $0)) }) }
                observer.value.finishEnumeratingChanges(upTo: next, moreComing: false)
            } catch {
                observer.value.finishEnumeratingWithError(ProviderError.map(error))
            }
        }
    }

    func currentSyncAnchor(completionHandler: @escaping (NSFileProviderSyncAnchor?) -> Void) {
        completionHandler(context.anchor)
    }
}

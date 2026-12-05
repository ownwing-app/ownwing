import FileProvider
import Foundation
import UniformTypeIdentifiers
import OwnWingCore
import FilesCore

/// A node of the drive as the Files app sees it.
final class ProviderItem: NSObject, NSFileProviderItem {
    enum Kind { case root, trashFolder, node(FilesNode, inTrash: Bool) }
    let kind: Kind

    init(_ node: FilesNode, inTrash: Bool = false) { kind = .node(node, inTrash: inTrash || node.isTrashed) }
    private init(kind: Kind) { self.kind = kind }

    static let root = ProviderItem(kind: .root)
    static let trash = ProviderItem(kind: .trashFolder)

    var node: FilesNode? { if case .node(let n, _) = kind { n } else { nil } }
    private var inTrash: Bool { if case .node(_, let t) = kind { t } else { false } }

    var itemIdentifier: NSFileProviderItemIdentifier {
        switch kind {
        case .root: .rootContainer
        case .trashFolder: .trashContainer
        case .node(let n, _): NSFileProviderItemIdentifier(FilesProviderID.raw(for: n.id))
        }
    }

    var parentItemIdentifier: NSFileProviderItemIdentifier {
        switch kind {
        case .root, .trashFolder: .rootContainer
        case .node(let n, let t): t ? .trashContainer : NSFileProviderItemIdentifier(FilesProviderID.raw(for: n.parent ?? 1))
        }
    }

    var filename: String {
        switch kind {
        case .root: t("ios.files.provider.root", "OwnWing")
        case .trashFolder: t("ios.files.tab.trash", "Trash")
        case .node(let n, _): n.name
        }
    }

    var contentType: UTType {
        guard let n = node else { return .folder }
        if n.folder { return .folder }
        return UTType(filenameExtension: (n.name as NSString).pathExtension) ?? UTType(mimeType: n.mime) ?? .data
    }

    var documentSize: NSNumber? {
        guard let n = node, !n.folder else { return nil }
        return NSNumber(value: n.size)
    }

    var contentModificationDate: Date? { node?.modified }
    var creationDate: Date? { node?.addedDate }

    var capabilities: NSFileProviderItemCapabilities {
        let c: FilesProviderCaps
        switch kind {
        case .root: c = FilesProviderRules.rootCaps
        case .trashFolder: c = FilesProviderCaps(read: true, enumerate: true)
        case .node(let n, _): c = FilesProviderRules.caps(for: n)
        }
        var out: NSFileProviderItemCapabilities = []
        if c.read { out.insert(.allowsReading) }
        if c.write { out.insert(.allowsWriting) }
        if c.rename { out.insert(.allowsRenaming) }
        if c.reparent { out.insert(.allowsReparenting) }
        if c.trash { out.insert(.allowsTrashing) }
        if c.delete { out.insert(.allowsDeleting) }
        if c.addSub { out.insert(.allowsAddingSubItems) }
        if c.enumerate { out.insert(.allowsContentEnumerating) }
        // "Remove Download": the copy on the phone can go, the file stays on the server
        if let n = node, !n.folder { out.insert(.allowsEvicting) }
        return out
    }

    var itemVersion: NSFileProviderItemVersion {
        guard let n = node else { return NSFileProviderItemVersion(contentVersion: Data("root".utf8), metadataVersion: Data("root".utf8)) }
        return NSFileProviderItemVersion(contentVersion: Data(FilesProviderRules.contentVersion(n).utf8), metadataVersion: Data(FilesProviderRules.metadataVersion(n).utf8))
    }
}

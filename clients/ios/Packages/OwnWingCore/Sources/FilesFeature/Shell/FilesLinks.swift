import SwiftUI
import OwnWingCore
import FilesCore

public extension FilesModel {
    /// Opens Files at a path its server names (a search hit's `url`, packages/contracts/workspace/README.md):
    /// `/drive/<folder>` that folder in My Drive, `/drive/<folder>?open=<file>` the file in the
    /// viewer over its folder (`folderName` titles the folder until its listing names it). Set
    /// before the module opens; anything else leaves Files at its start.
    func openLink(_ path: String, folderName: String) {
        let r = WorkspaceSearch.route(path)
        guard r.segments.first == "drive", let id = r.segments.dropFirst().first.flatMap(Int.init) else { return }
        tab = .drive
        let file = r.query["open"].flatMap(Int.init)
        drivePath = id == 1 ? [] : [.folder(id: id, name: folderName)]
        guard let file else { return }
        Task { @MainActor in
            if listing(id).value == nil { await load(id) }
            let files = (listing(id).value?.items ?? []).filter { !$0.folder }
            if let i = files.firstIndex(where: { $0.id == file }) { viewer = FilesViewerState(items: files, index: i) }
        }
    }

    /// Opens Files at its Recent tab (the hub's Recent files card).
    func openRecent() { tab = .recent }
}

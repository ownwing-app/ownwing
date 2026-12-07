import SwiftUI
import OwnWingCore
import FilesCore

public extension FilesModel {
    /// Opens Files at what Home found (`FoundTarget.drive`, from a hit's path on Files' address):
    /// folder `id` in My Drive, and file `file` in the viewer over it (`folderName` titles the
    /// folder until its listing names it). Set before the module opens.
    /// Closing what Home opened (the file, else the folder) goes back to Home (`homeReturn`).
    func open(folder id: Int, file: Int?, folderName: String) {
        tab = .drive
        drivePath = id == 1 ? [] : [.folder(id: id, name: folderName)]
        homeReturn.open(depth: drivePath.count + (file == nil ? 0 : 1))
        guard let file else { return }
        Task { @MainActor in
            if listing(id).value == nil { await load(id) }
            let files = (listing(id).value?.items ?? []).filter { !$0.folder }
            if let i = files.firstIndex(where: { $0.id == file }) {
                viewer = FilesViewerState(items: files, index: i)
            } else {
                // the file isn't there any more: the folder is what Home opened
                homeReturn.open(depth: drivePath.count)
                _ = homeReturn.moved(to: homeDepth)
            }
        }
    }

    /// How deep Files is for `homeReturn`: My Drive's pages, and the viewer over them.
    var homeDepth: Int { drivePath.count + (viewer == nil ? 0 : 1) }
}

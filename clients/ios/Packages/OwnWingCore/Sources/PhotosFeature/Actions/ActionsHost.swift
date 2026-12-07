import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// The sheets behind every action (the web's actions.tsx sheets).
enum PhotosSheet: Identifiable {
    case move([UInt32])
    case rename(UInt32)
    case date([UInt32])
    case place([UInt32])
    case caption([UInt32])
    case album([UInt32])
    case fileAs([UInt32])
    case share(ids: [UInt32], albumID: Int64?, title: String)
    case files([URL])

    var id: String {
        switch self {
        case .move(let i): return "move\(i)"
        case .rename(let i): return "rename\(i)"
        case .date(let i): return "date\(i)"
        case .place(let i): return "place\(i)"
        case .caption(let i): return "caption\(i)"
        case .album(let i): return "album\(i)"
        case .fileAs(let i): return "fileAs\(i)"
        case .share(let i, let a, _): return "share\(i)\(a ?? 0)"
        case .files(let u): return "files\(u.count)"
        }
    }
}

/// Opens action sheets and the trash confirmation from anywhere below an `ActionsHost`.
@MainActor @Observable
final class PhotosActions {
    var sheet: PhotosSheet?
    var trashing: [UInt32]?
    /// photos waiting for the family-library confirmation, and which way they go
    var moving: (ids: [UInt32], to: LibrarySpace)?
    @ObservationIgnored var afterMove: (() -> Void)?
    var preparingFiles = false
    @ObservationIgnored var afterTrash: (() -> Void)?
    @ObservationIgnored var afterSheet: (() -> Void)?

    func open(_ s: PhotosSheet, then: (() -> Void)? = nil) { afterSheet = then; sheet = s }

    /// Asks first, like the web (Undo right after still works).
    func trash(_ ids: [UInt32], then: (() -> Void)? = nil) {
        guard !ids.isEmpty else { return }
        afterTrash = then
        trashing = ids
    }

    /// Asks first, like the web (the files move).
    func moveFamily(_ ids: [UInt32], to: LibrarySpace, then: (() -> Void)? = nil) {
        guard !ids.isEmpty else { return }
        afterMove = then
        moving = (ids, to)
    }

    /// Downloads the originals and opens the share sheet (Save to Photos, AirDrop, Files…).
    /// The photos' originals into the iPhone's photo library.
    func saveToPhotos(_ ids: [UInt32], model: PhotosModel) async {
        preparingFiles = true
        defer { preparingFiles = false }
        let n = await PhotoLibrarySaver.save(ids, model: model)
        if n > 0 {
            Haptics.notify(.success)
            model.toaster.show(t("ios.photos.saved_to_photos_toast", "{n, plural, one {Saved to Photos} other {# saved to Photos}}", ["n": n]))
        } else if ids.count > 0 {
            model.toaster.error(t("ios.photos.could_not_save", "Could not save to Photos."))
        }
    }

    /// what the share sheet's "Save to Photos" saves
    var sharing: [UInt32] = []

    func shareFiles(_ ids: [UInt32], model: PhotosModel) async {
        sharing = ids
        preparingFiles = true
        defer { preparingFiles = false }
        var urls: [URL] = []
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("photos-share", isDirectory: true)
        try? FileManager.default.removeItem(at: dir)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        for id in ids.prefix(50) {
            guard let url = model.original(id) else { continue }
            var req = URLRequest(url: url)
            for (k, v) in model.headers { req.setValue(v, forHTTPHeaderField: k) }
            guard let (tmp, resp) = try? await URLSession.shared.download(for: req), let http = resp as? HTTPURLResponse, http.statusCode == 200 else { continue }
            let name = http.suggestedFilename ?? model.brief[id]?.name ?? "photo-\(id)"
            let dest = dir.appendingPathComponent(name)
            try? FileManager.default.moveItem(at: tmp, to: dest)
            urls.append(dest)
        }
        if urls.isEmpty { model.toaster.error(t("ios.photos.could_not_fetch", "Could not fetch the original files.")) } else { sheet = .files(urls) }
    }
}

struct ActionsHost: ViewModifier {
    @State private var actions = PhotosActions()
    @Environment(PhotosModel.self) private var model
    @AppStorage(PhotosPrefs.trashDaysKey) private var trashDays = 30

    func body(content: Content) -> some View {
        @Bindable var a = actions
        content
            .environment(actions)
            .sheet(item: $a.sheet, onDismiss: { actions.afterSheet?(); actions.afterSheet = nil }) { s in
                Group {
                    switch s {
                    case .move(let ids): MoveSheet(ids: ids)
                    case .rename(let id): RenameSheet(id: id)
                    case .date(let ids): DateSheet(ids: ids)
                    case .place(let ids): PlaceSheet(ids: ids)
                    case .caption(let ids): CaptionSheet(ids: ids)
                    case .album(let ids): AlbumSheet(ids: ids)
                    case .fileAs(let ids): FileAsSheet(ids: ids)
                    case .share(let ids, let album, let title): ShareLinkSheet(ids: ids, albumId: album, defaultTitle: title)
                    case .files(let urls):
                        let ids = actions.sharing
                        ActivitySheet(items: urls, saveToPhotos: {
                            actions.sheet = nil
                            Task { await actions.saveToPhotos(ids, model: model) }
                        }).ignoresSafeArea()
                    }
                }
                .environment(model)
                .presentationBackground(PhotosTokens.canvas)
            }
            .confirmationDialog(trashTitle, isPresented: Binding(get: { actions.trashing != nil }, set: { if !$0 { actions.trashing = nil } }), titleVisibility: .visible) {
                Button(t("ios.photos.move_to_trash", "Move to trash"), role: .destructive) {
                    guard let ids = actions.trashing else { return }
                    let then = actions.afterTrash
                    actions.trashing = nil
                    Task { if await model.trash(ids) { then?() } }
                }
            } message: { Text(trashMessage) }
            .confirmationDialog(moveTitle, isPresented: Binding(get: { actions.moving != nil }, set: { if !$0 { actions.moving = nil } }), titleVisibility: .visible) {
                Button(t("ios.photos.family.move", "Move")) {
                    guard let m = actions.moving else { return }
                    let then = actions.afterMove
                    actions.moving = nil
                    Task { if await model.moveFamily(m.ids, to: m.to) { then?() } }
                }
            } message: { Text(actions.moving?.to == .family
                ? t("ios.photos.family.move_in_body", "Everyone in the family sees them and can change them. Their files move to the family's folder.")
                : t("ios.photos.family.move_out_body", "Only you see them again. Their files move to the Family folder of your library.")) }
            .overlay {
                if actions.preparingFiles {
                    ProgressView(t("ios.photos.fetching_originals", "Fetching the originals…")).padding(20).glassEffect(.regular, in: RoundedRectangle(cornerRadius: 20))
                }
            }
    }

    var moveTitle: String {
        guard let m = actions.moving else { return "" }
        let n = m.ids.filter { m.to == .family ? !FamilyID.isFamily($0) : FamilyID.isFamily($0) }.count
        return m.to == .family
            ? t("ios.photos.family.move_in_title", "{count, plural, one {Move this photo to the family library?} other {Move # photos to the family library?}}", ["count": n])
            : t("ios.photos.family.move_out_title", "{count, plural, one {Move this photo to your library?} other {Move # photos to your library?}}", ["count": n])
    }

    var trashTitle: String {
        let n = actions.trashing?.count ?? 0
        return t("ios.photos.trash_title", "{n, plural, one {Move this photo to the trash?} other {Move # photos to the trash?}}", ["n": n])
    }

    var trashMessage: String {
        let one = (actions.trashing?.count ?? 0) == 1
        let days = PhotosFormat.count(trashDays, "day")
        return one
            ? t("ios.photos.trash_message_one", "It leaves the library and its folder on your server. The file is kept in the Photos trash for {days}, then deleted for good.\n\nChange your mind: Undo right after, or Restore from the trash puts it back in its folder. A Live Photo's motion and a RAW file move with their photo.", ["days": days])
            : t("ios.photos.trash_message_many", "They leave the library and their folders on your server. The files are kept in the Photos trash for {days}, then deleted for good.\n\nChange your mind: Undo right after, or Restore from the trash puts them back in their folders. A Live Photo's motion and a RAW file move with their photo.", ["days": days])
    }
}

extension View {
    func photosActions() -> some View { modifier(ActionsHost()) }
}

#if os(iOS)
/// UIKit's share sheet, for files (SwiftUI's ShareLink can't wait for a download).
struct ActivitySheet: UIViewControllerRepresentable {
    let items: [Any]
    var saveToPhotos: (() -> Void)? = nil
    func makeUIViewController(context: Context) -> UIActivityViewController {
        let extra: [UIActivity] = saveToPhotos.map { [SaveToPhotosActivity(run: $0)] } ?? []
        let vc = UIActivityViewController(activityItems: items, applicationActivities: extra)
        // our own Save to Photos keeps the originals; hide the system's file-based duplicate
        if saveToPhotos != nil { vc.excludedActivityTypes = [.saveToCameraRoll] }
        return vc
    }
    func updateUIViewController(_ vc: UIActivityViewController, context: Context) {}
}
#else
/// The Mac's share sheet for the downloaded files: the system's Share menu (AirDrop, Mail,
/// Messages…) and Save to Photos, in a small sheet.
struct ActivitySheet: View {
    let items: [Any]
    var saveToPhotos: (() -> Void)? = nil
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        let urls = items.compactMap { $0 as? URL }
        VStack(spacing: 14) {
            ShareLink(items: urls) { Label(t("ios.photos.share_2", "Share"), systemImage: "square.and.arrow.up") }
            if let saveToPhotos {
                Button(action: saveToPhotos) { Label(t("ios.photos.save_to_photos", "Save to Photos"), systemImage: "photo.badge.plus") }
            }
            Button(t("ios.photos.done", "Done")) { dismiss() }.keyboardShortcut(.cancelAction)
        }
        .padding(24)
        .frame(minWidth: 260)
    }
}
#endif

import SwiftUI
import Photos
#if canImport(UIKit)
import UIKit
#endif
import OwnWingCore
import PhotosCore

/// Save to Photos: the original files (full quality, with their metadata) go into the iPhone's
/// photo library; a Live Photo keeps its motion when the server has the paired video.
@MainActor
enum PhotoLibrarySaver {
    struct Original { let url: URL; let isVideo: Bool; let live: URL? }

    /// Downloads one file to a temporary folder with the name the server gives it.
    static func download(_ url: URL, headers: [String: String], fallbackName: String, into dir: URL) async -> URL? {
        var req = URLRequest(url: url)
        for (k, v) in headers { req.setValue(v, forHTTPHeaderField: k) }
        guard let (tmp, resp) = try? await URLSession.shared.download(for: req), let http = resp as? HTTPURLResponse, http.statusCode == 200 else { return nil }
        let dest = dir.appendingPathComponent(http.suggestedFilename ?? fallbackName)
        try? FileManager.default.removeItem(at: dest)
        try? FileManager.default.moveItem(at: tmp, to: dest)
        return dest
    }

    static let videoExts: Set<String> = ["mov", "mp4", "m4v", "avi", "mkv", "3gp", "webm"]

    /// Returns how many were saved.
    static func save(_ ids: [UInt32], model: PhotosModel) async -> Int {
        let status = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard status == .authorized || status == .limited else {
            model.toaster.error(t("ios.photos.cant_add", "OwnWing can't add to your photos. Allow it in Settings › OwnWing › Photos."))
            return 0
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("photos-save-\(UUID().uuidString)", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        var saved = 0
        for id in ids.prefix(100) {
            guard let src = model.original(id),
                  let file = await download(src, headers: model.headers, fallbackName: model.brief[id]?.name ?? "photo-\(id)", into: dir) else { continue }
            let isVideo = videoExts.contains(file.pathExtension.lowercased())
            var paired: URL?
            if !isVideo, let a = try? await model.api.asset(id), let live = a.live_video_id, let v = model.video(live) {
                paired = await download(v, headers: model.headers, fallbackName: "live-\(id).mov", into: dir)
            }
            if await add(file, isVideo: isVideo, paired: paired) { saved += 1 }
        }
        return saved
    }

    static func add(_ file: URL, isVideo: Bool, paired: URL?) async -> Bool {
        do {
            try await PHPhotoLibrary.shared().performChanges {
                let r = PHAssetCreationRequest.forAsset()
                let o = PHAssetResourceCreationOptions()
                o.shouldMoveFile = false
                r.addResource(with: isVideo ? .video : .photo, fileURL: file, options: o)
                if let paired { r.addResource(with: .pairedVideo, fileURL: paired, options: o) }
            }
            return true
        } catch {
            // a motion the library doesn't accept as a pair: keep the photo itself
            guard paired != nil else { return false }
            return await add(file, isVideo: isVideo, paired: nil)
        }
    }
}

#if os(iOS)
/// "Save to Photos" as the first action in the share sheet.
final class SaveToPhotosActivity: UIActivity {
    let run: () -> Void
    init(run: @escaping () -> Void) { self.run = run }
    override var activityTitle: String? { t("ios.photos.save_to_photos", "Save to Photos") }
    override var activityImage: UIImage? { UIImage(systemName: "photo.badge.plus") }
    override var activityType: UIActivity.ActivityType? { .init("ownwing.photos.save-to-photos") }
    override class var activityCategory: UIActivity.Category { .action }
    override func canPerform(withActivityItems activityItems: [Any]) -> Bool { true }
    override func perform() {
        run()
        activityDidFinish(true)
    }
}
#endif

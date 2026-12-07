#if os(iOS)
import Foundation
import OwnWingCore
import CryptoKit
import Photos
import UIKit
import UniformTypeIdentifiers
import PhotosCore

/// The phone's photo library, as the backup sees it (PhotoKit). Full or limited access; the
/// persistent change token so a pass only looks at what is new or changed since the last one.
protocol PhotoSourcing: Sendable {
    func access() -> BackupAccess
    func requestAccess() async -> BackupAccess
    /// Everything that matches the settings, newest first.
    func all(_ s: BackupSettings) -> [LocalAsset]
    /// Inserted or updated, and deleted, since the token; nil when the token is too old (start over).
    func changes(since token: Data?) -> (changed: [String], deleted: [String], token: Data?)?
    func currentToken() -> Data?
    func assets(_ keys: [String]) -> [LocalAsset]
    func albums() -> [BackupAlbum]
    /// Keys in the chosen albums (nil = no album filter).
    func keys(inAlbums ids: [String]) -> Set<String>?
    /// Write one resource to a file. `network`: may fetch it from iCloud.
    func export(_ key: String, _ resource: LocalAsset.Resource, to url: URL, network: Bool) async throws
    func thumbnail(_ key: String, side: CGFloat) async -> UIImage?
    /// SHA-256 and size of one resource as it is on the phone now, streamed (no copy on disk).
    /// `network`: may fetch it from iCloud (Free up space never does: it reads only what is here).
    func hash(_ key: String, _ resource: LocalAsset.Resource, network: Bool) async throws -> (hex: String, size: Int64)
    /// Delete from the phone's library (iOS asks the person first; Recently Deleted keeps them 30 days).
    func delete(_ keys: [String]) async throws
}

enum BackupAccess: Equatable, Sendable {
    case notAsked, denied, limited, full
    var canRead: Bool { self == .limited || self == .full }
}

struct BackupAlbum: Identifiable, Hashable, Sendable {
    let id: String
    let title: String
    let count: Int
}

final class PhotoSource: PhotoSourcing, @unchecked Sendable {
    private let images = PHCachingImageManager()

    func access() -> BackupAccess {
        switch PHPhotoLibrary.authorizationStatus(for: .readWrite) {
        case .authorized: return .full
        case .limited: return .limited
        case .notDetermined: return .notAsked
        default: return .denied
        }
    }

    func requestAccess() async -> BackupAccess {
        _ = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
        return access()
    }

    private func options(_ s: BackupSettings) -> PHFetchOptions {
        let o = PHFetchOptions()
        o.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: false)]
        var preds: [NSPredicate] = []
        var types: [Int] = []
        if s.photos { types.append(PHAssetMediaType.image.rawValue) }
        if s.videos { types.append(PHAssetMediaType.video.rawValue) }
        preds.append(NSPredicate(format: "mediaType IN %@", types))
        if let d = s.startDate { preds.append(NSPredicate(format: "creationDate >= %@", d as NSDate)) }
        o.predicate = NSCompoundPredicate(andPredicateWithSubpredicates: preds)
        // the person's own library (not albums others share with them)
        o.includeAssetSourceTypes = [.typeUserLibrary, .typeiTunesSynced]
        return o
    }

    func all(_ s: BackupSettings) -> [LocalAsset] {
        let r = PHAsset.fetchAssets(with: options(s))
        var out: [LocalAsset] = []
        out.reserveCapacity(r.count)
        r.enumerateObjects { a, _, _ in out.append(PhotoSource.describe(a, resources: false)) }
        return out
    }

    func assets(_ keys: [String]) -> [LocalAsset] {
        guard !keys.isEmpty else { return [] }
        let r = PHAsset.fetchAssets(withLocalIdentifiers: keys, options: nil)
        var out: [LocalAsset] = []
        r.enumerateObjects { a, _, _ in out.append(PhotoSource.describe(a, resources: true)) }
        return out
    }

    /// What PhotoKit says about one photo. `resources`: also list its files (slower; only for
    /// photos about to be sent).
    static func describe(_ a: PHAsset, resources: Bool) -> LocalAsset {
        var files: [LocalAsset.Resource: String] = [:]
        var sizes: [LocalAsset.Resource: Int64] = [:]
        var raw = false
        if resources {
            for r in PHAssetResource.assetResources(for: a) {
                guard let kind = resourceKind(r.type) else { continue }
                files[kind] = r.originalFilename
                if let n = fileSize(r) { sizes[kind] = n }
                if kind == .photo, let t = UTType(r.uniformTypeIdentifier), t.conforms(to: .rawImage) { raw = true }
            }
        }
        var out = LocalAsset(key: a.localIdentifier, kind: a.mediaType == .video ? .video : .photo, created: a.creationDate,
                             resources: files, photoIsRAW: raw, favorite: a.isFavorite, pixelWidth: a.pixelWidth, pixelHeight: a.pixelHeight,
                             lat: a.location?.coordinate.latitude, lon: a.location?.coordinate.longitude)
        out.modified = a.modificationDate
        out.sizes = sizes
        return out
    }

    /// The file's size as PhotoKit knows it (not public API, read defensively: an estimate only;
    /// what is deleted is decided by hashes, never by this).
    static func fileSize(_ r: PHAssetResource) -> Int64? {
        guard r.responds(to: NSSelectorFromString("fileSize")) else { return nil }
        return (r.value(forKey: "fileSize") as? NSNumber)?.int64Value
    }

    static func resourceKind(_ t: PHAssetResourceType) -> LocalAsset.Resource? {
        switch t {
        case .photo: return .photo
        case .fullSizePhoto: return .fullSizePhoto
        case .alternatePhoto: return .alternatePhoto
        case .pairedVideo: return .pairedVideo
        case .fullSizePairedVideo: return .fullSizePairedVideo
        case .video: return .video
        case .fullSizeVideo: return .fullSizeVideo
        case .adjustmentData: return .adjustmentData
        default: return nil
        }
    }

    static func resourceType(_ r: LocalAsset.Resource) -> PHAssetResourceType {
        switch r {
        case .photo: return .photo
        case .fullSizePhoto: return .fullSizePhoto
        case .alternatePhoto: return .alternatePhoto
        case .pairedVideo: return .pairedVideo
        case .fullSizePairedVideo: return .fullSizePairedVideo
        case .video: return .video
        case .fullSizeVideo: return .fullSizeVideo
        case .adjustmentData: return .adjustmentData
        }
    }

    func currentToken() -> Data? {
        let t = PHPhotoLibrary.shared().currentChangeToken
        return try? NSKeyedArchiver.archivedData(withRootObject: t, requiringSecureCoding: true)
    }

    func changes(since token: Data?) -> (changed: [String], deleted: [String], token: Data?)? {
        guard let token, let t = try? NSKeyedUnarchiver.unarchivedObject(ofClass: PHPersistentChangeToken.self, from: token) else { return nil }
        guard let result = try? PHPhotoLibrary.shared().fetchPersistentChanges(since: t) else { return nil }
        var changed = Set<String>()
        var deleted = Set<String>()
        var last: PHPersistentChangeToken?
        for change in result {
            if let d = try? change.changeDetails(for: .asset) {
                changed.formUnion(d.insertedLocalIdentifiers)
                changed.formUnion(d.updatedLocalIdentifiers)
                deleted.formUnion(d.deletedLocalIdentifiers)
            }
            last = change.changeToken
        }
        let newToken = last.flatMap { try? NSKeyedArchiver.archivedData(withRootObject: $0, requiringSecureCoding: true) } ?? currentToken()
        return (Array(changed.subtracting(deleted)), Array(deleted), newToken)
    }

    func albums() -> [BackupAlbum] {
        var out: [BackupAlbum] = []
        for type in [PHAssetCollectionType.smartAlbum, .album] {
            let r = PHAssetCollection.fetchAssetCollections(with: type, subtype: .any, options: nil)
            r.enumerateObjects { c, _, _ in
                // skip the smart albums that are just the whole library or the trash
                let skip: [PHAssetCollectionSubtype] = [.smartAlbumUserLibrary, .smartAlbumAllHidden, .smartAlbumRecentlyAdded]
                if type == .smartAlbum, skip.contains(c.assetCollectionSubtype) { return }
                let n = PHAsset.fetchAssets(in: c, options: nil).count
                if n > 0 { out.append(BackupAlbum(id: c.localIdentifier, title: c.localizedTitle ?? t("ios.photos.album", "Album"), count: n)) }
            }
        }
        return out
    }

    func keys(inAlbums ids: [String]) -> Set<String>? {
        guard !ids.isEmpty else { return nil }
        var keys = Set<String>()
        PHAssetCollection.fetchAssetCollections(withLocalIdentifiers: ids, options: nil).enumerateObjects { c, _, _ in
            PHAsset.fetchAssets(in: c, options: nil).enumerateObjects { a, _, _ in keys.insert(a.localIdentifier) }
        }
        return keys
    }

    func export(_ key: String, _ resource: LocalAsset.Resource, to url: URL, network: Bool) async throws {
        guard let a = PHAsset.fetchAssets(withLocalIdentifiers: [key], options: nil).firstObject else { throw BackupFailure.gone }
        let type = PhotoSource.resourceType(resource)
        guard let r = PHAssetResource.assetResources(for: a).first(where: { $0.type == type }) else { throw BackupFailure.gone }
        try? FileManager.default.removeItem(at: url)
        let opts = PHAssetResourceRequestOptions()
        opts.isNetworkAccessAllowed = network
        try await PHAssetResourceManager.default().writeData(for: r, toFile: url, options: opts)
    }

    func thumbnail(_ key: String, side: CGFloat) async -> UIImage? {
        guard let a = PHAsset.fetchAssets(withLocalIdentifiers: [key], options: nil).firstObject else { return nil }
        let o = PHImageRequestOptions()
        o.deliveryMode = .opportunistic
        o.isNetworkAccessAllowed = true
        o.resizeMode = .fast
        let size = CGSize(width: side * 3, height: side * 3)
        return await withCheckedContinuation { cont in
            var resumed = false
            images.requestImage(for: a, targetSize: size, contentMode: .aspectFill, options: o) { img, info in
                let degraded = (info?[PHImageResultIsDegradedKey] as? Bool) ?? false
                if !degraded, !resumed { resumed = true; cont.resume(returning: img) }
                else if (info?[PHImageErrorKey] != nil || info?[PHImageCancelledKey] != nil), !resumed { resumed = true; cont.resume(returning: nil) }
            }
        }
    }
}

extension PhotoSource {
    func hash(_ key: String, _ resource: LocalAsset.Resource, network: Bool) async throws -> (hex: String, size: Int64) {
        guard let a = PHAsset.fetchAssets(withLocalIdentifiers: [key], options: nil).firstObject else { throw BackupFailure.gone }
        let type = PhotoSource.resourceType(resource)
        guard let r = PHAssetResource.assetResources(for: a).first(where: { $0.type == type }) else { throw BackupFailure.gone }
        let opts = PHAssetResourceRequestOptions()
        opts.isNetworkAccessAllowed = network
        let state = StreamHash()
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (cont: CheckedContinuation<(hex: String, size: Int64), Error>) in
                let id = PHAssetResourceManager.default().requestData(for: r, options: opts) { data in
                    state.add(data)
                } completionHandler: { error in
                    if let error { cont.resume(throwing: error) } else { cont.resume(returning: state.finish()) }
                }
                state.setRequest(id)
            }
        } onCancel: {
            if let id = state.request { PHAssetResourceManager.default().cancelDataRequest(id) }
        }
    }

    func delete(_ keys: [String]) async throws {
        guard !keys.isEmpty else { return }
        try await PHPhotoLibrary.shared().performChanges {
            PHAssetChangeRequest.deleteAssets(PHAsset.fetchAssets(withLocalIdentifiers: keys, options: nil))
        }
    }
}

/// A SHA-256 fed by PhotoKit's data callbacks (one queue, in order).
final class StreamHash: @unchecked Sendable {
    private var h = SHA256()
    private var size: Int64 = 0
    private let lock = NSLock()
    private(set) var request: PHAssetResourceDataRequestID?
    func add(_ d: Data) { lock.withLock { h.update(data: d); size += Int64(d.count) } }
    func setRequest(_ id: PHAssetResourceDataRequestID) { lock.withLock { request = id } }
    func finish() -> (hex: String, size: Int64) {
        lock.withLock { (BackupDigest.hex(Array(h.finalize())), size) }
    }
}

enum BackupFailure: LocalizedError {
    case gone
    case notOnPhone
    case server(String)
    var errorDescription: String? {
        switch self {
        case .gone: return "This photo is no longer on the iPhone."
        case .notOnPhone: return "Only in iCloud; it downloads when mobile data or Wi-Fi allows."
        case .server(let m): return m
        }
    }
}
#endif

import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

/// Sending a file to the drive on the resumable protocol (a manifest, then chunks with a digest),
/// for the app's uploads, the File Provider and the Share sheet alike. A chunk that fails on the
/// way (Wi-Fi to cellular) is sent again, twice; the chunks the server already has are skipped.
public struct FilesTransfer: Sendable {
    public let api: FilesAPI
    public init(api: FilesAPI) { self.api = api }

    public enum Conflict: String, Sendable {
        /// a taken name becomes "name (2)"
        case keep
        /// the old file keeps its id; its content becomes an earlier version
        case replace
    }

    /// Sends `file` as `name` into `parent` (under `dirs`, made first). `started` gets the upload's id
    /// (to cancel it), `progress` the bytes the server has, `cancelled` is asked between chunks.
    /// Answers the placed file; nil when cancelled.
    @discardableResult
    public func upload(file: URL, name: String, parent: Int, dirs: [String] = [], conflict: Conflict = .keep,
                       started: @Sendable (String) async -> Void = { _ in },
                       progress: @Sendable (Int64) async -> Void = { _ in },
                       cancelled: @Sendable () async -> Bool = { false }) async throws -> FilesNode? {
        let size = (try file.resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init) ?? 0
        let mtime = (try? file.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate).map { Int64($0.timeIntervalSince1970 * 1000) }
        let up = try await api.startUpload(parent: parent, name: name, size: size, mtime: mtime, dirs: dirs, conflict: conflict.rawValue)
        await started(up.id)
        let handle = try FileHandle(forReadingFrom: file)
        defer { try? handle.close() }
        var sent: Int64 = 0
        var answer: FilesChunkAnswer?
        for n in 0..<up.chunks {
            if await cancelled() { return nil }
            let r = FilesRules.range(of: n, size: size, chunk: up.chunk)
            if up.received.contains(n) { sent += r.upperBound - r.lowerBound; await progress(sent); continue }
            try handle.seek(toOffset: UInt64(r.lowerBound))
            let bytes = try handle.read(upToCount: Int(r.upperBound - r.lowerBound)) ?? Data()
            answer = try await Self.retrying { try await api.putChunk(up.id, n, bytes) }
            sent = r.upperBound
            await progress(sent)
        }
        if let node = answer?.node { return node }
        // every chunk was already there: the server's own record has the file
        return try await api.uploadStatus(up.id).node
    }

    static func retrying<T>(_ f: () async throws -> T) async throws -> T {
        var tries = 0
        while true {
            do { return try await f() } catch let e as APIError {
                if case .transport = e, tries < 2 { tries += 1; try? await Task.sleep(nanoseconds: UInt64(tries) * 2_000_000_000); continue }
                throw e
            }
        }
    }
}

/// A folder picked on the phone, as the files to send: each with the folders to make under the
/// destination (the web's whole-folder upload: the picked folder's name first).
public enum FilesFolderWalk {
    public struct Entry: Equatable, Sendable {
        public let url: URL
        public let name: String
        public let dirs: [String]
    }

    public struct Plan: Equatable, Sendable {
        public var files: [Entry] = []
        /// folders with nothing in them (made on their own: `POST /api/nodes {parent, dirs}`)
        public var emptyDirs: [[String]] = []
        /// the server takes 64 levels
        public var tooDeep = 0
    }

    /// Everything under `root`, in name order; hidden files (`.DS_Store`) and links stay behind.
    public static func plan(_ root: URL, fileManager fm: FileManager = .default) -> Plan {
        var plan = Plan()
        walk(root, path: [FilesRules.safeFileName(root.lastPathComponent)], into: &plan, fm: fm)
        return plan
    }

    private static func walk(_ dir: URL, path: [String], into plan: inout Plan, fm: FileManager) {
        guard path.count <= 64 else { plan.tooDeep += 1; return }
        let keys: [URLResourceKey] = [.isDirectoryKey, .isSymbolicLinkKey, .isRegularFileKey]
        let all = (try? fm.contentsOfDirectory(at: dir, includingPropertiesForKeys: keys, options: [.skipsHiddenFiles])) ?? []
        let kids = all.sorted { $0.lastPathComponent.localizedStandardCompare($1.lastPathComponent) == .orderedAscending }
        var any = false
        for k in kids {
            let v = try? k.resourceValues(forKeys: Set(keys))
            if v?.isSymbolicLink == true { continue }
            if v?.isDirectory == true {
                any = true
                walk(k, path: path + [FilesRules.safeFileName(k.lastPathComponent)], into: &plan, fm: fm)
            } else if v?.isRegularFile == true {
                any = true
                plan.files.append(Entry(url: k, name: k.lastPathComponent, dirs: path))
            }
        }
        if !any { plan.emptyDirs.append(path) }
    }
}

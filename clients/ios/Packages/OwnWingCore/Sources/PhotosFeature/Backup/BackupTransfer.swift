#if os(iOS)
import Foundation
import CryptoKit
import PhotosCore
import OwnWingCore

/// The background `URLSession`s that carry chunks to the NAS while the app is suspended or even
/// closed: iOS uploads each chunk from its file and wakes the app only to hand back the answers.
/// Two sessions, because the cellular switch is fixed per session: Wi-Fi only, and Wi-Fi or
/// cellular. Low Data Mode always holds them (`allowsConstrainedNetworkAccess = false`).
final class BackupTransfer: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    static let wifiID = AppIdentity.id("photos.backup")
    static let cellularID = AppIdentity.id("photos.backup.cellular")

    let store: BackupStore
    /// Called (on any thread) when a chunk finished, so the engine can follow up.
    var onChange: (@Sendable (_ key: String, _ status: Int?) -> Void)?
    private let lock = NSLock()
    private var sessions: [String: URLSession] = [:]
    private var completions: [String: () -> Void] = [:]
    private var bodies: [Int: Data] = [:]

    init(store: BackupStore) {
        self.store = store
        super.init()
    }

    func session(cellular: Bool) -> URLSession {
        let id = cellular ? BackupTransfer.cellularID : BackupTransfer.wifiID
        lock.lock(); defer { lock.unlock() }
        if let s = sessions[id] { return s }
        let c = URLSessionConfiguration.background(withIdentifier: id)
        c.sessionSendsLaunchEvents = true
        c.isDiscretionary = false
        c.allowsCellularAccess = cellular
        c.allowsExpensiveNetworkAccess = cellular
        c.allowsConstrainedNetworkAccess = false
        c.httpMaximumConnectionsPerHost = 3
        c.timeoutIntervalForResource = 24 * 3600
        c.httpShouldSetCookies = false
        c.httpCookieAcceptPolicy = .never
        c.httpCookieStorage = nil
        c.urlCache = nil
        let s = URLSession(configuration: c, delegate: self, delegateQueue: nil)
        sessions[id] = s
        return s
    }

    /// Both sessions exist again after a relaunch, so iOS can deliver what finished meanwhile.
    func attach() {
        _ = session(cellular: false)
        _ = session(cellular: true)
    }

    /// iOS relaunched the app for a session's events (`application(_:handleEventsForBackgroundURLSession:)`).
    func handleEvents(_ identifier: String, completion: @escaping () -> Void) {
        lock.lock(); completions[identifier] = completion; lock.unlock()
        _ = session(cellular: identifier == BackupTransfer.cellularID)
    }

    func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
        guard let id = session.configuration.identifier else { return }
        lock.lock(); let done = completions.removeValue(forKey: id); lock.unlock()
        DispatchQueue.main.async { done?() }
    }

    /// Chunks iOS is still carrying.
    func inFlight() async -> Int {
        var n = 0
        for cellular in [false, true] {
            n += await session(cellular: cellular).allTasks.filter { $0.state == .running || $0.state == .suspended }.count
        }
        return n
    }

    /// Mobile data was turned off: stop what rides on the cellular session; it goes again on Wi-Fi.
    func cancelCellular() async {
        for t in await session(cellular: true).allTasks { t.cancel() }
    }

    func cancelAll() async {
        for cellular in [false, true] { for t in await session(cellular: cellular).allTasks { t.cancel() } }
    }

    func enqueue(_ request: URLRequest, file: URL, chunk: BackupStore.Chunk, cellular: Bool) {
        let task = session(cellular: cellular).uploadTask(with: request, fromFile: file)
        task.taskDescription = "\(chunk.upload)|\(chunk.index)|\(chunk.key)"
        let size = (try? FileManager.default.attributesOfItem(atPath: file.path)[.size] as? Int64) ?? 0
        task.countOfBytesClientExpectsToSend = size + 1024
        task.countOfBytesClientExpectsToReceive = 512
        store.setChunk(chunk.upload, chunk.index, state: "sent")
        task.resume()
    }

    // MARK: delegate

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        lock.lock(); bodies[dataTask.taskIdentifier, default: Data()].append(data); lock.unlock()
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        lock.lock(); let body = bodies.removeValue(forKey: task.taskIdentifier); lock.unlock()
        let parts = (task.taskDescription ?? "").split(separator: "|", maxSplits: 2).map(String.init)
        guard parts.count == 3, let index = Int(parts[1]) else { return }
        let (upload, key) = (parts[0], parts[2])
        let status = (task.response as? HTTPURLResponse)?.statusCode
        let file = store.chunks(for: key).first { $0.upload == upload && $0.index == index }?.file
        if error == nil, let status, (200..<300).contains(status) {
            store.setChunk(upload, index, state: "done")
            if let file { try? FileManager.default.removeItem(at: store.staging.appendingPathComponent(file)) }
            // every chunk of the photo is through: the server checks it now
            let rows = store.chunks(for: key)
            if !rows.isEmpty, rows.allSatisfy({ $0.state == "done" }) {
                store.update(key) { if $0.state == .uploading { $0.state = .verifying } }
            }
        } else if let status, !BackupRetry.isTransient(status: status), status != 401 {
            // the server refused this chunk for good (a failed or forgotten upload): start the photo over
            let message = body.flatMap { APIClientMessage.parse($0) } ?? HTTPURLResponse.localizedString(forStatusCode: status)
            store.clearChunks(for: key)
            store.update(key) {
                $0.state = .failed
                $0.attempts += 1
                $0.nextTry = Date().addingTimeInterval(BackupRetry.delay(afterAttempt: $0.attempts)).timeIntervalSince1970
                $0.error = message
                $0.serverAsset = nil
            }
        } else {
            // offline, busy, cancelled or signed out: the chunk waits for the next pass
            store.setChunk(upload, index, state: "queued")
        }
        onChange?(key, status)
    }

    // MARK: files

    /// SHA-256 of a whole file (hex) and its size, read in 4 MB pieces.
    static func sha256(of url: URL) throws -> (hex: String, size: Int64) {
        let h = try FileHandle(forReadingFrom: url)
        defer { try? h.close() }
        var hasher = SHA256()
        var size: Int64 = 0
        while let d = try h.read(upToCount: 4 << 20), !d.isEmpty {
            hasher.update(data: d)
            size += Int64(d.count)
        }
        return (BackupDigest.hex(Array(hasher.finalize())), size)
    }

    /// SHA-256 bytes of a small file (a chunk).
    static func sha256Bytes(of url: URL) throws -> [UInt8] {
        Array(SHA256.hash(data: try Data(contentsOf: url)))
    }

    /// Cut chunk `index` of `source` into its own file; answers its SHA-256.
    static func cut(_ source: URL, index: Int, chunkSize: Int64, size: Int64, to dest: URL) throws -> [UInt8] {
        let h = try FileHandle(forReadingFrom: source)
        defer { try? h.close() }
        let r = ChunkPlan.range(index, size: size, chunk: chunkSize)
        try h.seek(toOffset: UInt64(r.lowerBound))
        let d = try h.read(upToCount: Int(r.upperBound - r.lowerBound)) ?? Data()
        try? FileManager.default.removeItem(at: dest)
        try d.write(to: dest, options: .atomic)
        return Array(SHA256.hash(data: d))
    }
}

/// `{ "error": "…" }`, the shape every server answers errors in.
enum APIClientMessage {
    static func parse(_ d: Data) -> String? {
        (try? JSONSerialization.jsonObject(with: d) as? [String: Any])?["error"] as? String
    }
}
#endif

import Foundation

/// The read-only offline cache (§ 12): for each person and extension, the last document of each
/// screen path and its sources' values, kept in the app's private storage (protected by the
/// platform while the phone is locked). At most 50 MB per person per extension; the least recently
/// opened go first. Signing out deletes the person's.
public struct UIScreenCache: Sendable {
    public struct Entry: Equatable, Sendable {
        public var path: String
        public var document: JSON
        public var sources: [String: JSON]
        public var updatedAt: String
        public init(path: String, document: JSON, sources: [String: JSON], updatedAt: String) {
            self.path = path; self.document = document; self.sources = sources; self.updatedAt = updatedAt
        }
    }

    public static let limit = 50 * 1024 * 1024
    public let root: URL
    public let person: String
    public let ext: String
    public let limitBytes: Int

    /// `root`: the app's private folder for it (`Application Support/ownwing-ui`).
    public init(root: URL, person: String, ext: String, limitBytes: Int = UIScreenCache.limit) {
        self.root = root; self.person = person; self.ext = ext; self.limitBytes = limitBytes
    }

    var folder: URL { root.appendingPathComponent(Self.safe(person), isDirectory: true).appendingPathComponent(Self.safe(ext), isDirectory: true) }

    static func safe(_ s: String) -> String {
        String(s.unicodeScalars.map { $0.properties.isAlphabetic || ("0"..."9").contains($0) || $0 == "-" || $0 == "_" ? Character($0) : "_" })
    }

    /// FNV-1a over the path: a stable file name.
    static func name(_ path: String) -> String {
        var h: UInt64 = 0xcbf29ce484222325
        for b in path.utf8 { h = (h ^ UInt64(b)) &* 0x100000001b3 }
        return String(h, radix: 16)
    }

    func file(_ path: String) -> URL { folder.appendingPathComponent(Self.name(path) + ".json") }

    public func store(_ e: Entry) {
        let fm = FileManager.default
        try? fm.createDirectory(at: folder, withIntermediateDirectories: true)
        let json: JSON = .map(["path": .string(e.path), "updatedAt": .string(e.updatedAt), "document": e.document, "sources": .map(sourcesMap(e.sources))])
        var attrs: [FileAttributeKey: Any] = [:]
        #if os(iOS)
        attrs[.protectionKey] = FileProtectionType.complete
        #endif
        fm.createFile(atPath: file(e.path).path, contents: json.serializedData(), attributes: attrs.isEmpty ? nil : attrs)
        evict()
    }

    private func sourcesMap(_ s: [String: JSON]) -> JSONMap {
        var m = JSONMap()
        for k in s.keys.sorted() { m[k] = s[k] }
        return m
    }

    /// The screen kept for `path`, marking it as just opened.
    public func load(_ path: String) -> Entry? {
        let f = file(path)
        guard let data = try? Data(contentsOf: f), let j = try? JSON.parse(data), j["path"].string == path else { return nil }
        try? FileManager.default.setAttributes([.modificationDate: Date()], ofItemAtPath: f.path)
        var sources: [String: JSON] = [:]
        for (k, v) in (j["sources"].map ?? JSONMap()).entries { sources[k] = v }
        return Entry(path: path, document: j["document"], sources: sources, updatedAt: j["updatedAt"].string ?? "")
    }

    public func has(_ path: String) -> Bool { FileManager.default.fileExists(atPath: file(path).path) }

    /// Bytes kept for this person and extension.
    public func size() -> Int {
        let fm = FileManager.default
        let files = ((try? fm.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.fileSizeKey])) ?? []).filter { $0.lastPathComponent != UIPersistStore.fileName }
        return files.reduce(0) { $0 + ((try? $1.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0) }
    }

    /// The least recently opened go first, until it is within the limit.
    func evict() {
        let fm = FileManager.default
        let keys: [URLResourceKey] = [.fileSizeKey, .contentModificationDateKey]
        var files = ((try? fm.contentsOfDirectory(at: folder, includingPropertiesForKeys: keys)) ?? []).filter { $0.lastPathComponent != UIPersistStore.fileName }.map { u -> (url: URL, size: Int, date: Date) in
            let v = try? u.resourceValues(forKeys: Set(keys))
            return (u, v?.fileSize ?? 0, v?.contentModificationDate ?? .distantPast)
        }
        var total = files.reduce(0) { $0 + $1.size }
        files.sort { $0.date < $1.date }
        while total > limitBytes, let oldest = files.first {
            try? fm.removeItem(at: oldest.url)
            total -= oldest.size
            files.removeFirst()
        }
    }

    /// Signing out: everything kept for this person, in every extension.
    public static func removeAll(root: URL, person: String) {
        try? FileManager.default.removeItem(at: root.appendingPathComponent(safe(person), isDirectory: true))
    }
}

import Foundation

/// Persisted state (packages/contracts/ui/README.md § 7, revision 3): a document's `persist` keys, kept on this device between
/// visits, for this person and extension: `app` (shared by every screen of the extension that persists the key) or
/// `screen:<path without its query>`. At most 64 KiB for the whole extension (a write beyond it is dropped); wiped with
/// the offline cache when the person signs out or is removed from the device (`UIScreenCache.removeAll`).
public struct UIPersistStore: Sendable {
    public static let limit = 64 * 1024
    public static let fileName = "persist.json"
    public let root: URL
    public let person: String
    public let ext: String

    public init(root: URL, person: String, ext: String) { self.root = root; self.person = person; self.ext = ext }

    var file: URL {
        root.appendingPathComponent(UIScreenCache.safe(person), isDirectory: true).appendingPathComponent(UIScreenCache.safe(ext), isDirectory: true).appendingPathComponent(Self.fileName)
    }

    /// `app` or `screen:<path>` (the query dropped)
    public static func scopeKey(_ scope: String, path: String) -> String {
        scope == "app" ? "app" : "screen:" + (path.firstIndex(of: "?").map { String(path[..<$0]) } ?? path)
    }

    private func all() -> JSONMap {
        guard let data = try? Data(contentsOf: file), let j = try? JSON.parse(data), case .map(let m) = j else { return JSONMap() }
        return m
    }

    /// What was kept under `scopeKey`.
    public func load(_ scopeKey: String) -> JSONMap { all()[scopeKey]?.map ?? JSONMap() }

    /// Replaces what is kept under `scopeKey` with `values`; false (nothing written) when the whole would pass 64 KiB.
    @discardableResult
    public func save(_ scopeKey: String, _ values: JSONMap) -> Bool {
        var whole = all()
        // a key kept under the app's scope is shared; the rest of the scope's keys stay
        var merged = whole[scopeKey]?.map ?? JSONMap()
        for (k, v) in values.entries { merged[k] = v }
        whole[scopeKey] = .map(merged)
        let data = JSON.map(whole).serializedData()
        guard data.count <= Self.limit else { return false }
        let fm = FileManager.default
        try? fm.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        var attrs: [FileAttributeKey: Any] = [:]
        #if os(iOS)
        attrs[.protectionKey] = FileProtectionType.complete
        #endif
        return fm.createFile(atPath: file.path, contents: data, attributes: attrs.isEmpty ? nil : attrs)
    }
}

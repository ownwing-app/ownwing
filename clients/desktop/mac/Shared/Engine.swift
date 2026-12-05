// The engine for Swift: one handle per process (the app, the File Provider), the refresh token in
// the shared keychain group, the state database in the shared app-group folder.
import Foundation
import Security

/// What the app and its File Provider share.
enum Shared {
    static var appGroup: String { Bundle.main.object(forInfoDictionaryKey: "OwnWingAppGroup") as? String ?? "" }
    static var keychainGroup: String { Bundle.main.object(forInfoDictionaryKey: "OwnWingKeychainGroup") as? String ?? "" }

    static var container: URL {
        FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: appGroup)
            ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("OwnWing")
    }

    /// OwnWing ID's address, chosen at sign-in.
    static var idURL: String? {
        get { UserDefaults(suiteName: appGroup)?.string(forKey: "idUrl") }
        set { UserDefaults(suiteName: appGroup)?.set(newValue, forKey: "idUrl") }
    }

    static var deviceName: String { Host.current().localizedName ?? "Mac" }
}

/// The keychain group both processes read (service "OwnWing", one item per key).
enum Keychain {
    private static func query(_ key: String) -> [String: Any] {
        var q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "OwnWing", kSecAttrAccount as String: key, kSecUseDataProtectionKeychain as String: true]
        if !Shared.keychainGroup.isEmpty { q[kSecAttrAccessGroup as String] = Shared.keychainGroup }
        return q
    }

    static func get(_ key: String) -> String? {
        var q = query(key)
        q[kSecReturnData as String] = true
        var out: AnyObject?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data else { return nil }
        return String(data: d, encoding: .utf8)
    }

    static func set(_ key: String, _ value: String) -> Bool {
        let data = Data(value.utf8)
        let found = SecItemUpdate(query(key) as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        if found == errSecSuccess { return true }
        var q = query(key)
        q[kSecValueData as String] = data
        q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        return SecItemAdd(q as CFDictionary, nil) == errSecSuccess
    }

    static func remove(_ key: String) -> Bool {
        SecItemDelete(query(key) as CFDictionary) == errSecSuccess
    }
}

/// Carries a value the compiler can't prove Sendable across threads (a completion handler, a JSON
/// dictionary): File Provider's callbacks predate Sendable, and each is called exactly once.
struct UncheckedSendable<T>: @unchecked Sendable {
    let value: T
    init(_ value: T) { self.value = value }
}

struct EngineError: Error, LocalizedError {
    let code: String
    let message: String
    var errorDescription: String? { message }
    var signedOut: Bool { code == "signed_out" }
}

private func storeGet(_: UnsafeMutableRawPointer?, _ key: UnsafePointer<CChar>?) -> UnsafeMutablePointer<CChar>? {
    guard let key, let v = Keychain.get(String(cString: key)) else { return nil }
    return strdup(v)
}

private func storeSet(_: UnsafeMutableRawPointer?, _ key: UnsafePointer<CChar>?, _ value: UnsafePointer<CChar>?) -> Bool {
    guard let key, let value else { return false }
    return Keychain.set(String(cString: key), String(cString: value))
}

private func storeRemove(_: UnsafeMutableRawPointer?, _ key: UnsafePointer<CChar>?) -> Bool {
    guard let key else { return false }
    return Keychain.remove(String(cString: key))
}

private func storeFree(_: UnsafeMutableRawPointer?, _ s: UnsafeMutablePointer<CChar>?) {
    free(s)
}

/// One account's engine. Every call may block on the network: never on the main thread.
final class SyncEngine: @unchecked Sendable {
    private let handle: OpaquePointer

    init?(idURL: String) {
        try? FileManager.default.createDirectory(at: Shared.container, withIntermediateDirectories: true)
        let config: [String: Any] = [
            "idUrl": idURL,
            "dbPath": Shared.container.appendingPathComponent("sync.db").path,
            "deviceName": Shared.deviceName,
            "deviceKind": "mac",
            "conflictTemplate": t("desktop.conflict.copy", "{name} ({device})"),
        ]
        guard let data = try? JSONSerialization.data(withJSONObject: config), let json = String(data: data, encoding: .utf8) else { return nil }
        let store = OwSecretStore(ctx: nil, get: storeGet, set: storeSet, remove: storeRemove, free: storeFree)
        guard let h = ow_engine_new(json, store) else { return nil }
        handle = h
    }

    deinit { ow_engine_free(handle) }

    private func answer(_ p: UnsafeMutablePointer<CChar>?) throws -> Any {
        guard let p else { throw EngineError(code: "protocol", message: "no answer") }
        defer { ow_string_free(p) }
        let data = Data(String(cString: p).utf8)
        let v = try JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed]) as? [String: Any] ?? [:]
        if let e = v["error"] as? [String: Any] {
            throw EngineError(code: e["code"] as? String ?? "protocol", message: e["message"] as? String ?? "")
        }
        return v["ok"] ?? NSNull()
    }

    /// A method of `clients/desktop/engine/src/ffi.rs` (`call`) with its arguments.
    @discardableResult
    func call(_ method: String, _ args: [String: Any] = [:]) throws -> Any {
        let data = try JSONSerialization.data(withJSONObject: args)
        return try answer(ow_engine_call(handle, method, String(data: data, encoding: .utf8)))
    }

    func object(_ method: String, _ args: [String: Any] = [:]) throws -> [String: Any] {
        try call(method, args) as? [String: Any] ?? [:]
    }

    func list(_ method: String, _ args: [String: Any] = [:]) throws -> [[String: Any]] {
        try call(method, args) as? [[String: Any]] ?? []
    }

    /// Follows Files' change stream until it ends; `changed` after each change.
    func watch(_ changed: @escaping () -> Void) throws {
        let box = Unmanaged.passRetained(Box(changed))
        defer { box.release() }
        _ = try answer(ow_engine_watch(handle, { ctx in
            guard let ctx else { return }
            Unmanaged<Box>.fromOpaque(ctx).takeUnretainedValue().run()
        }, box.toOpaque()))
    }

    private final class Box {
        let run: () -> Void
        init(_ run: @escaping () -> Void) { self.run = run }
    }
}

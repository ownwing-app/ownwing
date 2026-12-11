import Foundation
#if canImport(Security)
import Security
#endif

public protocol CredentialStore: Sendable {
    func load(_ key: String) -> Credential?
    func save(_ credential: Credential?, for key: String)
}

/// In memory only: tests and previews.
public final class MemoryCredentialStore: CredentialStore, @unchecked Sendable {
    private var items: [String: Credential] = [:]
    private let lock = NSLock()
    public init(_ items: [String: Credential] = [:]) { self.items = items }
    public func load(_ key: String) -> Credential? { lock.lock(); defer { lock.unlock() }; return items[key] }
    public func save(_ credential: Credential?, for key: String) { lock.lock(); items[key] = credential; lock.unlock() }
}

#if canImport(Security)
/// The device keychain, this device only, readable after the first unlock (so background refresh works).
public final class KeychainCredentialStore: CredentialStore, @unchecked Sendable {
    private let service: String
    private let accessGroup: String?
    /// `accessGroup`: a keychain sharing group (the File Provider and Share extensions read the
    /// items the app keeps there); nil is the app's own.
    public init(service: String = AppIdentity.id("credentials"), accessGroup: String? = nil) {
        self.service = service
        self.accessGroup = accessGroup
    }

    private func query(_ key: String) -> [String: Any] {
        var q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: key]
        if let accessGroup, !accessGroup.isEmpty {
            q[kSecAttrAccessGroup as String] = accessGroup
            #if os(macOS)
            // a Mac shares items between an app and its extensions only in the iOS-style keychain
            q[kSecUseDataProtectionKeychain as String] = true
            #endif
        }
        return q
    }

    public func load(_ key: String) -> Credential? {
        var q = query(key)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let data = out as? Data else { return nil }
        return try? JSONDecoder().decode(Credential.self, from: data)
    }

    public func save(_ credential: Credential?, for key: String) {
        SecItemDelete(query(key) as CFDictionary)
        guard let credential, let data = try? JSONEncoder().encode(credential) else { return }
        var q = query(key)
        q[kSecValueData as String] = data
        q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        SecItemAdd(q as CFDictionary, nil)
    }
}
#endif

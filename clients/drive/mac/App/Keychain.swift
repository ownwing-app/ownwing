// This Mac's OwnWing session, its refresh token, in the login keychain. Files' session is in the
// keychain group the File Provider shares (`Finder`); the rest is in UserDefaults.
import Foundation
import Security

enum Keychain {
    static var service: String { Bundle.main.bundleIdentifier ?? "app.ownwing.drive" }
    enum Item: String { case refresh }

    static func get(_ item: Item) -> String? {
        let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                                kSecAttrAccount as String: item.rawValue, kSecReturnData as String: true, kSecMatchLimit as String: kSecMatchLimitOne]
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data else { return nil }
        return String(data: d, encoding: .utf8)
    }

    static func set(_ item: Item, _ value: String) {
        let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: item.rawValue]
        let d = Data(value.utf8)
        if SecItemUpdate(q as CFDictionary, [kSecValueData as String: d] as CFDictionary) == errSecItemNotFound {
            var add = q
            add[kSecValueData as String] = d
            add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock
            add[kSecAttrLabel as String] = "OwnWing Drive"
            SecItemAdd(add as CFDictionary, nil)
        }
    }

    static func delete(_ item: Item) {
        let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: item.rawValue]
        SecItemDelete(q as CFDictionary)
    }
}

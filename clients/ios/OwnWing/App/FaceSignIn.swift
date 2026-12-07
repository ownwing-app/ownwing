import Foundation
import LocalAuthentication
import Security
import OwnWingCore

/// "Sign in with Face ID": the OwnWing passcode kept in the keychain behind this phone's Face ID
/// (`.biometryCurrentSet`: enrolling a new face makes it unreadable, so the passcode is asked again),
/// never leaving the device and never readable without a glance. OwnWing checks the passcode
/// (`verify`) before it is kept. Passkeys can't do this natively: Apple can't reach a private server.
/// Each person on a shared iPhone keeps their own, under their username (the one the sign-in screen
/// shows), so it outlives signing out, as the sign-in again needs it.
enum FaceSignIn {
    static let service = AppIdentity.id("ownwing-passcode")
    static var username: String { UserDefaults.standard.string(forKey: AppModel.usernameKey) ?? "" }
    /// mirrors whether a passcode is kept (reading the item itself would ask for Face ID)
    static var key: String { AccountScope.key("ownwing.faceSignIn", account: username) }
    private static var item: String { AccountScope.key("passcode", account: username) }

    static var isOn: Bool { UserDefaults.standard.bool(forKey: key) }

    /// Once, with accounts: the passcode kept before them moves under its username. Where the
    /// keychain won't move it without Face ID, it's dropped and asked again.
    static func adoptSingle() {
        let d = UserDefaults.standard
        guard d.bool(forKey: "ownwing.faceSignIn") else { return }
        d.removeObject(forKey: "ownwing.faceSignIn")
        let old: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: "passcode"]
        let quiet = LAContext()
        quiet.interactionNotAllowed = true
        var q = old
        q[kSecUseAuthenticationContext as String] = quiet
        if !username.isEmpty, SecItemUpdate(q as CFDictionary, [kSecAttrAccount as String: item] as CFDictionary) == errSecSuccess {
            d.set(true, forKey: key)
        } else {
            SecItemDelete(old as CFDictionary)
        }
    }

    /// Whether this phone can do it at all (Face ID / Touch ID / Optic ID set up).
    static var available: Bool {
        var e: NSError?
        return LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &e)
    }

    enum Failure: LocalizedError {
        case unavailable, missing, keychain(OSStatus)
        var errorDescription: String? {
            switch self {
            case .unavailable: return (AppleDevice.isMac ? t("ios.app.signin.face_unavailable_mac", "Touch ID isn't set up on this Mac.") : t("ios.app.signin.face_unavailable", "Face ID, Touch ID or Optic ID isn't set up on this iPhone."))
            case .missing: return (AppleDevice.isMac ? t("ios.app.signin.face_changed_mac", "{biometry} changed on this Mac, so OwnWing needs the passcode once more.", ["biometry": Biometry.name]) : t("ios.app.signin.face_changed", "{biometry} changed on this iPhone, so OwnWing needs the passcode once more.", ["biometry": Biometry.name]))
            case .keychain(let s): return t("ios.app.signin.keychain", "The keychain refused ({status}).", ["status": Int(s)])
            }
        }
    }

    static func save(_ passcode: String) throws {
        guard let access = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, .biometryCurrentSet, nil) else {
            throw Failure.unavailable
        }
        clear()
        let attrs: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: FaceSignIn.item,
            kSecAttrAccessControl as String: access,
            kSecValueData as String: Data(passcode.utf8),
        ]
        let status = SecItemAdd(attrs as CFDictionary, nil)
        guard status == errSecSuccess else { throw Failure.keychain(status) }
        UserDefaults.standard.set(true, forKey: key)
    }

    /// Face ID, then the kept passcode. Throws `LAError.userCancel` when the person cancels.
    static func read(reason: String) async throws -> String {
        let ctx = LAContext()
        ctx.localizedFallbackTitle = ""
        guard try await ctx.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: reason) else { throw Failure.unavailable }
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: item,
            kSecReturnData as String: true,
            kSecUseAuthenticationContext as String: ctx,
        ]
        // the context already passed Face ID, so this doesn't ask again; off the main thread anyway
        return try await Task.detached {
            var out: CFTypeRef?
            let status = SecItemCopyMatching(query as CFDictionary, &out)
            if status == errSecItemNotFound || status == errSecAuthFailed {
                await MainActor.run { UserDefaults.standard.set(false, forKey: key) }
                throw Failure.missing
            }
            guard status == errSecSuccess, let d = out as? Data, let p = String(data: d, encoding: .utf8) else { throw Failure.keychain(status) }
            return p
        }.value
    }

    static func clear() {
        SecItemDelete([kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: item] as CFDictionary)
        UserDefaults.standard.set(false, forKey: key)
    }
}

import Foundation
import CryptoKit
import LocalAuthentication
import Security
import DeviceCheck
import OwnWingCore

/// This phone's step-up key for OwnWing (packages/contracts/auth/README.md § Step-up): a P-256 key in
/// the Secure Enclave with `.biometryCurrentSet` + `.privateKeyUsage`, so it signs only after Face
/// ID and dies when the Face ID enrolment changes. Its public half is registered with the passcode
/// sign-in; OwnWing then trusts its signature over a challenge as "Face ID just now". No key on
/// the simulator (no Secure Enclave): step-ups there use the passcode. Each account on the phone has
/// its own (`scope`), and App Attest vouches for it when OwnWing asks (`attester`).
@MainActor
final class StepUpKey {
    static let shared = StepUpKey()

    enum Failure: LocalizedError {
        case noKey, cancelled
        var errorDescription: String? {
            switch self {
            case .noKey: (AppleDevice.isMac ? t("ios.app.lock.no_key_mac", "This Mac has no OwnWing key yet. Sign in with your passcode once.") : t("ios.app.lock.no_key", "This iPhone has no OwnWing key yet. Sign in with your passcode once."))
            case .cancelled: t("ios.app.lock.cancelled", "{biometry} was cancelled.", ["biometry": Biometry.name])
            }
        }
    }

    private static let service = AppIdentity.id("ownwingid.stepup")
    /// Whose key: the open account's (`AppModel.scope`).
    var scope = AccountScope.adding
    private var account: String { AccountScope.key("stepup", account: scope) }
    /// The Face ID the app just asked for (`confirmIdentity`), so signing doesn't ask again.
    private var recent: (context: LAContext, at: Date)?

    func remember(_ context: LAContext) { recent = (context, Date()) }

    var exists: Bool { read() != nil }

    /// A new key, replacing any; its public half (X9.63) to send with the passcode sign-in.
    func make() -> Data? {
        guard SecureEnclave.isAvailable else { return nil }
        var error: Unmanaged<CFError>?
        guard let access = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, [.biometryCurrentSet, .privateKeyUsage], &error),
              let key = try? SecureEnclave.P256.Signing.PrivateKey(accessControl: access) else { return nil }
        forget()
        var q = query()
        q[kSecValueData as String] = key.dataRepresentation
        q[kSecAttrAccessible as String] = kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly
        guard SecItemAdd(q as CFDictionary, nil) == errSecSuccess else { return nil }
        return key.publicKey.x963Representation
    }

    /// Face ID (or the one the app just asked for), then the key's DER signature over `message`.
    func sign(_ message: Data) async throws -> Data {
        guard let handle = read() else { throw Failure.noKey }
        let ctx: LAContext
        if let r = recent, Date().timeIntervalSince(r.at) < 30 {
            ctx = r.context
        } else {
            ctx = LAContext()
            ctx.localizedCancelTitle = t("ios.app.lock.cancel", "Cancel")
            do {
                try await ctx.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: t("ios.app.lock.confirm_its_you", "Confirm it's you"))
            } catch {
                throw Failure.cancelled
            }
        }
        // one Face ID covers the next half minute (a form asked first, then the save signs again)
        recent = (ctx, Date())
        do {
            let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: handle, authenticationContext: ctx)
            return try key.signature(for: message).derRepresentation
        } catch let e as CryptoKitError {
            // the Face ID enrolment changed (.biometryCurrentSet): the key is gone for good
            forget()
            throw e
        }
    }

    func forget() { SecItemDelete(query() as CFDictionary) }

    private func query() -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: Self.service, kSecAttrAccount as String: account]
    }

    /// Moves a key to another account's name (a sign-in learning whose it is; nil: the one name
    /// from before there were accounts), replacing any there.
    static func move(from old: String?, to new: String) {
        let name = { (scope: String?) in scope.map { AccountScope.key("stepup", account: $0) } ?? "stepup" }
        guard name(old) != name(new) else { return }
        let q = { (scope: String?) -> [String: Any] in [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: name(scope)] }
        SecItemDelete(q(new) as CFDictionary)
        SecItemUpdate(q(old) as CFDictionary, [kSecAttrAccount as String: name(new)] as CFDictionary)
    }

    /// App Attest (packages/contracts/auth/README.md § Step-up): a new App Attest key, attested by Apple over
    /// SHA-256(OwnWing's challenge ‖ the step-up public key), so OwnWing knows the key was made
    /// by the genuine OwnWing app on a real iPhone. Nil where App Attest isn't supported (the simulator).
    nonisolated static let attester: OwnWingID.Attester = { challenge, publicKey in
        let service = DCAppAttestService.shared
        guard service.isSupported else { return nil }
        let keyId = try await service.generateKey()
        let hash = Data(SHA256.hash(data: Data(challenge.utf8) + publicKey))
        let attestation = try await service.attestKey(keyId, clientDataHash: hash)
        return (attestation, keyId)
    }

    /// The Secure Enclave's wrapped handle (useless anywhere else); reading it asks nothing.
    private func read() -> Data? {
        var q = query()
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        return SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess ? out as? Data : nil
    }
}

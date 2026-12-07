import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// Step-up (packages/contracts/auth/README.md § Step-up): the phone proves to a server that
/// it is its person, now. Its Secure Enclave key, made with `.biometryCurrentSet` so it signs only
/// after Face ID and registered with the passcode, signs OwnWing's challenge; OwnWing answers
/// a 60-second OwnWing token for one audience with `acr` "bio" and `auth_time` = now. Without a key,
/// the passcode does (`acr` "passcode").
extension OwnWingID {
    /// The phone has no step-up key here: ask for the passcode (`stepUp(audience:passcode:)`).
    public struct StepUpNeedsPasscode: Error, LocalizedError, Equatable, Sendable {
        public var errorDescription: String? { t("ios.core.confirm_passcode", "Confirm with your OwnWing passcode.") }
    }

    /// The audience of a step-up for OwnWing's own changes.
    public static let ownwingAudience = "ownwing-id"

    /// What the app signs with: Face ID, then the Secure Enclave key's DER signature.
    public func setStepUpSigner(_ signer: (@Sendable (Data) async throws -> Data)?) {
        stepUpSigner = signer
        ownwingStepUp = nil
    }

    /// App Attest (packages/contracts/auth/README.md § Step-up): given OwnWing's challenge and the step-up
    /// public key, the app's `DCAppAttestService` attestation of a new App Attest key over
    /// `SHA-256(challenge ‖ public key)`, and that key's id; nil where the phone can't attest (the
    /// simulator).
    public typealias Attester = @Sendable (_ challenge: String, _ publicKey: Data) async throws -> (attestation: Data, keyId: String)?

    /// OwnWing refuses a key without App Attest, and this phone can't attest it.
    public struct AttestationRequired: Error, LocalizedError, Equatable, Sendable {
        public var errorDescription: String? { (AppleDevice.isMac ? t("ios.core.attest_required_mac", "OwnWing only accepts a quick sign-in from an OwnWing app on a device that can prove it (App Attest).") : t("ios.core.attest_required", "OwnWing only accepts a quick sign-in from the OwnWing app on an iPhone that can prove it (App Attest).")) }
    }

    /// Registers this phone's step-up key (`POST /api/account/device-key`), attested when OwnWing
    /// asks for it and the phone can. `passcode`: needed for a new key; nil attests the key the
    /// passcode sign-in just registered.
    public func enrollStepUpKey(_ publicKey: Data, passcode: String?, totp: String? = nil, attest: Attester?) async throws {
        struct Challenge: Decodable { let mode: String; let challenge: String? }
        let c = try await flowCall("/api/account/device-key/challenge", [:], as: Challenge.self)
        var body: [String: Any] = ["publicKey": OwnWingID.base64url(publicKey)]
        if let passcode { body["passcode"] = passcode }
        if let totp, !totp.isEmpty { body["totp"] = totp }
        if let challenge = c.challenge, let attest, let a = try await attest(challenge, publicKey) {
            body["attestation"] = OwnWingID.base64url(a.attestation)
            body["keyId"] = a.keyId
        } else if c.mode == "required" {
            throw AttestationRequired()
        } else if passcode == nil {
            // nothing to add to the key the sign-in registered
            return
        }
        struct R: Decodable { let stepUp: Bool }
        _ = try await flowCall("/api/account/device-key", body, as: R.self)
    }

    /// A step-up token for `audience` (a module's client id, e.g. "photos", or `ownwingAudience`), signed with the
    /// phone's key (Face ID). `StepUpNeedsPasscode` when this phone has no key.
    public func stepUp(audience: String, sign: (@Sendable (Data) async throws -> Data)? = nil) async throws -> String {
        let c = try await flowCall("/api/flows/stepup", ["audience": audience], as: FlowChallenge.self)
        guard c.stage == .bio, let message = c.message, let signer = sign ?? stepUpSigner else { throw StepUpNeedsPasscode() }
        let signature = try await signer(Data(message.utf8))
        let done = try await flowCall("/api/flows/stepup", ["id": c.id, "stage": "bio", "signature": OwnWingID.base64url(signature)], as: FlowChallenge.self)
        guard let token = done.token else { throw APIError.decoding("no step-up token") }
        return token
    }

    /// A step-up token with the passcode (and the two-step code when they have it: `CodeRequired`).
    public func stepUp(audience: String, passcode: String, totp: String? = nil) async throws -> String {
        let c = try await flowCall("/api/flows/stepup", ["audience": audience, "method": "passcode"], as: FlowChallenge.self)
        var next = try await flowCall("/api/flows/stepup", ["id": c.id, "stage": "passcode", "passcode": passcode], as: FlowChallenge.self)
        if next.stage == .totp {
            guard let totp else { throw CodeRequired(message: t("ios.core.enter_totp", "Enter the 6-digit code from your authenticator app.")) }
            next = try await flowCall("/api/flows/stepup", ["id": c.id, "stage": "totp", "code": totp], as: FlowChallenge.self)
        }
        guard let token = next.token else { throw APIError.decoding("no step-up token") }
        return token
    }

    /// For OwnWing's own changes (`confirmed: true`): a step-up token while one lives, or a new
    /// one with the key. Nil when there is no key (the change then answers `reauth`).
    func ownwingStepUpToken() async -> String? {
        if let s = ownwingStepUp, s.until > Date() { return s.token }
        guard stepUpSigner != nil, let t = try? await stepUp(audience: OwnWingID.ownwingAudience) else { return nil }
        ownwingStepUp = (t, Date().addingTimeInterval(50))
        return t
    }

    /// RFC 4648 §5 base64url, no padding.
    public static func base64url(_ d: Data) -> String {
        d.base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    /// POST with this phone's token as Bearer; OwnWing's `{ok,data}` envelope.
    private func flowCall<T: Decodable>(_ path: String, _ body: [String: Any], as: T.Type) async throws -> T {
        let device = try await bearer()
        var req = URLRequest(url: APIClient.join(baseURL, path, []))
        req.httpMethod = "POST"
        req.setValue("Bearer \(device)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: body)
        let data: Data, response: URLResponse
        do { (data, response) = try await session.data(for: req) } catch {
            throw APIError.transport(APIClient.describe(error, host: baseURL.host ?? "OwnWing"))
        }
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        let env = try? JSONDecoder().decode(Envelope<T>.self, from: data)
        if let d = env?.data, env?.ok == true { return d }
        let message = env?.error ?? APIClient.message(in: data) ?? t("ios.core.id_answered", "OwnWing answered {status}.", ["status": status])
        if status == 401, env?.mfa == "totp" { throw CodeRequired(message: message) }
        throw status == 401 ? APIError.unauthorized(message) : APIError.server(status: status, message: message)
    }
}

import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// Step-up (packages/contracts/auth/README.md § Step-up): a 60-second OwnWing token for one audience, minted
/// right after Face ID (`acr` "bio") or the passcode (`acr` "passcode"), that the module sends with
/// a sensitive request and its server checks.
///
/// Getting one on the phone is the OwnWing app's job: in a module call
/// `OwnWingStepUp.token(for: "<your client id>", reason: "…", bioOnly: false)` from OwnWingCore
/// (clients/ios/Packages/OwnWingCore/Sources/OwnWingCore/OwnWingStepUp.swift), which shows Face ID or asks for the
/// passcode. This type holds the rules both sides agree on.
public enum StepUp {
    /// The header the token travels in.
    public static let header = "X-OwnWing-Step-Up"
    /// How long a step-up counts as "just now".
    public static let seconds: Int64 = 60

    /// What the phone's Secure Enclave key signs (UTF-8) to answer OwnWing ID's challenge.
    public static func message(challenge: String, deviceID: String, audience: String) -> String {
        "ownwing-stepup:v1\n\(challenge)\n\(deviceID)\n\(audience)"
    }

    /// What a server requires of a verified token before a sensitive action: `acr` "bio" (or
    /// "passcode", unless `bioOnly`), `auth_time` at most a minute ago, and the same person as the
    /// session asking. A token from the token exchange has no `acr`: it never counts.
    public static func isFresh(_ c: OwnWingToken.Claims, now: Int64, bioOnly: Bool = false, sessionSub: String? = nil) -> Bool {
        let acr = c.acr == "bio" || (!bioOnly && c.acr == "passcode")
        let same = sessionSub.map { $0 == c.sub } ?? true
        return acr && same && now - c.authTime <= seconds && c.authTime <= now + 30
    }
}

public extension URLRequest {
    /// Attaches a step-up token to a sensitive request.
    mutating func setStepUp(_ token: String) {
        setValue(token, forHTTPHeaderField: StepUp.header)
    }
}

/// The module's sign-in exchange (`OwnWingModule.signIn(ownwingToken:deviceName:)`): the app hands
/// the module a five-minute OwnWing token (audience = its client id); the module trades it at its
/// server, `POST <base>/api/auth/phone {token, deviceName}`, for its own credential.
public enum OwnWingExchange {
    public static func request(base: URL, ownwingToken: String, deviceName: String, path: String = "/api/auth/phone") throws -> URLRequest {
        var req = URLRequest(url: base.appendingPathComponent(String(path.drop(while: { $0 == "/" }))))
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: ["token": ownwingToken, "deviceName": deviceName], options: [.sortedKeys])
        return req
    }
}

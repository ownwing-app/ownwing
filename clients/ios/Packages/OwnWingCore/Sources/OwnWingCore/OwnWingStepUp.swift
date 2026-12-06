import Foundation

/// How a module asks "is this really its person, now?" before a sensitive action (OwnWing ID's
/// step-up, packages/contracts/auth/README.md). The OwnWing app sets `provider`: Face ID with this phone's
/// Secure Enclave key, or the OwnWing passcode where the phone has no key yet (which then registers
/// one). The answer is a 60-second OwnWing token for `audience` that the module's server verifies
/// (`acr`, `auth_time`, `sub`), sent as `X-OwnWing-Step-Up`.
public enum OwnWingStepUp {
    /// The header a module sends the token in.
    public static let header = "X-OwnWing-Step-Up"

    /// Set by the OwnWing app. `bioOnly`: Face ID itself is needed (a module's most
    /// sensitive gates), the passcode alone won't do. Throws `CancellationError` when the person cancels.
    nonisolated(unsafe) public static var provider: (@Sendable (_ audience: String, _ reason: String, _ bioOnly: Bool) async throws -> String)?

    /// A step-up token for `audience` (an application id as OwnWing ID knows it).
    public static func token(for audience: String, reason: String, bioOnly: Bool = false) async throws -> String {
        guard let provider else { throw APIError.unauthorized(t("ios.core.sign_in_first", "Sign in to OwnWing first.")) }
        return try await provider(audience, reason, bioOnly)
    }

    /// A step-up token for a module's server: its audience is the module's id on this install
    /// (`ServerSettings.clientID`: the id OwnWing ID lists it under, its own id by default).
    public static func token(for module: ModuleID, reason: String, bioOnly: Bool = false) async throws -> String {
        try await token(for: ServerSettings.clientID(for: module), reason: reason, bioOnly: bioOnly)
    }
}

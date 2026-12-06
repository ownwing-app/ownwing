import Foundation

/// OwnWing ID's events (packages/contracts/auth/README.md § Events): `POST /auth/events {token}` to the
/// app's server, signed like an OwnWing token. Mostly a server's business; here for Swift servers and
/// tests.
public enum OwnWingEvent: Equatable, Sendable {
    /// end every session of this person
    case revoke(sub: String)
    /// their light or dark changed ("system", "light" or "dark"), and their language: a BCP 47 tag,
    /// "" for automatic (the browser's own), nil when OwnWing ID didn't say (keep what you have)
    case prefs(sub: String, theme: String, locale: String? = nil)
    /// end the one session `sid`
    case logout(sub: String, sid: String)
    /// an event this app doesn't know: verified, then ignored (never taken for a revoke)
    case other(String)

    struct Payload: Decodable {
        let iss: String, sub: String, aud: String, iat: Int64, exp: Int64, jti: String, evt: String
        let theme: String?, locale: String?, sid: String?
    }

    /// Signature, issuer, audience, lifetime, single use; then what it asks.
    public static func verify(_ token: String, publicKey: String, issuer: String, audience: String, now: Int64 = Int64(Date().timeIntervalSince1970), spent: SpentTokenIDs) throws -> OwnWingEvent {
        let (data, _) = try OwnWingToken.signedPayload(token, publicKey: publicKey)
        guard let e = try? JSONDecoder().decode(Payload.self, from: data) else { throw OwnWingToken.Refusal.malformed("not an event") }
        guard e.iss == issuer, OwnWingToken.validSub(e.sub), e.aud == audience else { throw OwnWingToken.Refusal.claims("not for this app") }
        guard e.exp > e.iat, e.exp - e.iat <= OwnWingToken.maxLifetime, now >= e.iat - OwnWingToken.skew, now < e.exp else { throw OwnWingToken.Refusal.claims("expired") }
        guard !e.jti.isEmpty, spent.spend(e.jti, until: e.exp, now: now) else { throw OwnWingToken.Refusal.replayed }
        switch e.evt {
        case "revoke": return .revoke(sub: e.sub)
        case "prefs": return .prefs(sub: e.sub, theme: ["light", "dark"].contains(e.theme ?? "") ? e.theme! : "system", locale: e.locale)
        case "logout" where !(e.sid ?? "").isEmpty: return .logout(sub: e.sub, sid: e.sid!)
        default: return .other(e.evt)
        }
    }
}

import Foundation
#if canImport(CryptoKit)
import CryptoKit
#else
import Crypto
#endif

/// Home tokens (packages/contracts/auth/README.md § OwnWing token): a compact JWS signed with Ed25519 by
/// OwnWing ID. On the phone a module mostly *reads* one (who, which roles, until when) with
/// `decode`; a server, or a test, *verifies* one with `verify` (the spec's steps 1–5).
public enum OwnWingToken {
    public struct Claims: Decodable, Sendable, Equatable {
        public let iss: String
        /// "owner", or `u_` and ten base32 characters
        public let sub: String
        /// the client id it was minted for
        public let aud: String
        public let iat: Int64
        public let exp: Int64
        public let jti: String
        /// when the person last proved who they are at OwnWing ID (`auth_time`)
        public let authTime: Int64
        public let amr: [String]
        public let nonce: String?
        public let name: String?
        /// the username: the folder name under /users
        public let usr: String?
        public let kind: String?
        /// the app's role slugs this person has, space-separated
        public let scope: String?
        /// "system", "light" or "dark"
        public let theme: String?
        /// their language for every app, a BCP 47 tag (the OIDC `locale` claim); nil = automatic
        public let locale: String?
        public let sid: String?
        /// step-up tokens only: "bio" (Face ID) or "passcode"
        public let acr: String?

        /// The role slugs this person has in the app.
        public var scopes: [String] { (scope ?? "").split(separator: " ").map(String.init) }
        public func can(_ scope: String) -> Bool { scopes.contains(scope) }
        public var expiresAt: Date { Date(timeIntervalSince1970: TimeInterval(exp)) }

        enum CodingKeys: String, CodingKey {
            case iss, sub, aud, iat, exp, jti, amr, nonce, name, usr, kind, scope, theme, locale, sid, acr
            case authTime = "auth_time"
        }
    }

    public enum Refusal: Error, Equatable, Sendable {
        case malformed(String)
        case badSignature
        case claims(String)
        case replayed
    }

    static let maxLifetime: Int64 = 300
    static let skew: Int64 = 60

    /// The claims *without* checking the signature: for showing who a token is for, its roles and
    /// expiry on the phone (which got it from OwnWing ID over TLS). Never trust it for access:
    /// the module's server verifies.
    public static func decode(_ token: String) throws -> Claims {
        let parts = token.split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count == 3, let payload = Base64URL.decode(String(parts[1])) else { throw Refusal.malformed("not a compact JWS") }
        do { return try JSONDecoder().decode(Claims.self, from: payload) } catch { throw Refusal.malformed("payload") }
    }

    /// Steps 1–2: three parts, alg EdDSA, the Ed25519 signature. The payload's JSON object.
    static func signedPayload(_ token: String, publicKey: String) throws -> (Data, [String: Any]) {
        guard token.utf8.count <= 4096 else { throw Refusal.malformed("too long") }
        let parts = token.split(separator: ".", omittingEmptySubsequences: false).map(String.init)
        guard parts.count == 3,
              let headerData = Base64URL.decode(parts[0]),
              let header = (try? JSONSerialization.jsonObject(with: headerData)) as? [String: Any]
        else { throw Refusal.malformed("header") }
        guard header["alg"] as? String == "EdDSA" else { throw Refusal.malformed("alg must be EdDSA") }
        guard let sig = Base64URL.decode(parts[2]), sig.count == 64 else { throw Refusal.badSignature }
        guard let raw = Base64URL.decode(publicKey.trimmingCharacters(in: .whitespaces)), raw.count == 32,
              let key = try? Curve25519.Signing.PublicKey(rawRepresentation: raw)
        else { throw Refusal.malformed("no usable OwnWing ID public key") }
        guard key.isValidSignature(sig, for: Data("\(parts[0]).\(parts[1])".utf8)) else { throw Refusal.badSignature }
        guard let payload = Base64URL.decode(parts[1]),
              let object = (try? JSONSerialization.jsonObject(with: payload)) as? [String: Any]
        else { throw Refusal.malformed("payload") }
        return (payload, object)
    }

    /// The subjects an OwnWing token may name: the owner, or `u_` and ten base32 characters.
    public static func validSub(_ s: String) -> Bool {
        s == "owner" || (s.count == 12 && s.hasPrefix("u_") && s.dropFirst(2).allSatisfy { ("a"..."z").contains($0) || ("2"..."7").contains($0) })
    }

    /// The spec's steps 1–5. `nonce`: the web sign-in's nonce, or nil for the phone's device token
    /// (amr ["device"], no nonce). `now`: seconds since the epoch. The jti is spent at step 4.
    public static func verify(_ token: String, publicKey: String, issuer: String, audience: String, nonce: String?, now: Int64 = Int64(Date().timeIntervalSince1970), spent: SpentTokenIDs) throws -> Claims {
        let (data, object) = try signedPayload(token, publicKey: publicKey)
        // 3. claims. An event never signs anyone in.
        guard object["evt"] == nil else { throw Refusal.claims("an event, not a sign-in") }
        if let n = object["nonce"], !(n is String) { throw Refusal.claims("bad nonce") }
        guard object["scope"] is String else { throw Refusal.claims("no scope") }
        let c: Claims
        do { c = try JSONDecoder().decode(Claims.self, from: data) } catch { throw Refusal.malformed("payload") }
        guard c.iss == issuer else { throw Refusal.claims("wrong issuer") }
        guard validSub(c.sub) else { throw Refusal.claims("wrong subject") }
        let words = (c.scope ?? "").split(separator: " ", omittingEmptySubsequences: false)
        guard words.allSatisfy({ !$0.isEmpty && $0.allSatisfy { ("a"..."z").contains($0) } }) else { throw Refusal.claims("bad scope") }
        guard c.aud == audience else { throw Refusal.claims("wrong audience") }
        guard c.exp > c.iat, c.exp - c.iat <= maxLifetime else { throw Refusal.claims("lifetime too long") }
        guard now >= c.iat - skew else { throw Refusal.claims("issued in the future") }
        guard now < c.exp else { throw Refusal.claims("expired") }
        guard !c.jti.isEmpty, c.jti.utf8.count <= 128 else { throw Refusal.claims("bad jti") }
        guard c.authTime <= c.iat else { throw Refusal.claims("bad auth_time") }
        guard !c.amr.isEmpty else { throw Refusal.claims("bad amr") }
        // 4. single use
        guard spent.spend(c.jti, until: c.exp, now: now) else { throw Refusal.replayed }
        // 5. web: this browser's nonce, never a device token; phone: amr ["device"], no nonce
        if let nonce {
            guard !c.amr.contains("device") else { throw Refusal.claims("a device token can't sign a browser in") }
            guard !nonce.isEmpty, c.nonce == nonce else { throw Refusal.claims("wrong nonce") }
        } else {
            guard c.nonce == nil, c.amr == ["device"] else { throw Refusal.claims("not a device token") }
        }
        return c
    }
}

/// Spent token ids (step 4: a token is single use), each kept until its token expires.
public final class SpentTokenIDs: @unchecked Sendable {
    private var used: [String: Int64] = [:]
    private let lock = NSLock()
    public init() {}

    /// true if `jti` was unused (and is now spent until `until`); false on a replay.
    public func spend(_ jti: String, until: Int64, now: Int64) -> Bool {
        lock.lock(); defer { lock.unlock() }
        used = used.filter { $0.value > now }
        guard used[jti] == nil else { return false }
        used[jti] = until
        return true
    }
}

/// RFC 4648 §5 base64url without padding, canonical only.
public enum Base64URL {
    public static func encode(_ d: Data) -> String {
        d.base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    public static func decode(_ s: String) -> Data? {
        guard s.utf8.allSatisfy({ $0 == 45 || $0 == 95 || (48...57).contains($0) || (65...90).contains($0) || (97...122).contains($0) }), s.count % 4 != 1 else { return nil }
        var b = s.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
        b += String(repeating: "=", count: (4 - b.count % 4) % 4)
        guard let d = Data(base64Encoded: b), encode(d) == s else { return nil }
        return d
    }
}

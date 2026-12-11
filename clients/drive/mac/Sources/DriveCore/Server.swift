// OwnWing's side of OwnWing Drive: the address, the browser sign-in (code + PKCE at a loopback
// address, RFC 8252), the Files address and Files' session (token exchange, as the iPhone), signing out. The server's rules are in
// apps/auth (client `ownwing-drive`, decision 0022).
import Foundation
import OwnWingCore

/// Something to tell the person, already in words.
public struct DriveError: LocalizedError, Equatable {
    public enum Kind: Sendable { case notOwnWing, signedOut, refused, unreachable, noFiles, other }
    public let kind: Kind
    public let message: String
    public init(_ kind: Kind, _ message: String) { self.kind = kind; self.message = message }
    public var errorDescription: String? { message }
}

public enum Address {
    /// What the person typed (`ownwing.example.com`, `https://ownwing.example.com/`) as OwnWing's
    /// address: https (http only for this computer), a host, no path, query or fragment.
    public static func normalize(_ typed: String) -> URL? {
        var s = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        while s.hasSuffix("/") { s.removeLast() }
        guard !s.isEmpty, !s.contains(where: \.isWhitespace) else { return nil }
        if !s.contains("://") { s = "https://" + s }
        guard let c = URLComponents(string: s), let host = c.host, !host.isEmpty,
              c.path.isEmpty, c.query == nil, c.fragment == nil, c.user == nil else { return nil }
        switch c.scheme?.lowercased() {
        case "https": break
        case "http" where ["localhost", "127.0.0.1", "[::1]", "::1"].contains(host): break
        default: return nil
        }
        return c.url
    }

    /// `files.example.com`, with `:port` when it isn't the scheme's own.
    public static func label(_ url: URL) -> String {
        guard let host = url.host else { return url.absoluteString }
        return url.port.map { "\(host):\($0)" } ?? host
    }
}

/// One browser sign-in's secrets: PKCE (RFC 7636, OwnWingCore's) and the state.
public struct Attempt: Sendable {
    public let pkce: PKCE
    public let state: String

    public init() {
        var g = SystemRandomNumberGenerator()
        self.init(pkce: PKCE(), state: OwnWingID.base64url(Data((0..<16).map { _ in UInt8.random(in: 0...255, using: &g) })))
    }

    public init(pkce: PKCE, state: String) {
        self.pkce = pkce
        self.state = state
    }
}

public struct Tokens: Sendable, Equatable {
    public let access: String
    public let refresh: String?
}

/// Files' session for this computer (`/api/auth/phone`, as the iPhone's): what OwnWing in Finder
/// works on. It lasts a day; OwnWing Drive renews it while the computer is on.
public struct FilesSession: Sendable, Equatable {
    public let token: String
    public let sub: String
    public let username: String
}

/// One OwnWing install, at the address the person signs in at (its OIDC issuer).
public struct Server: Sendable {
    public static let clientID = "ownwing-drive"
    public let address: URL
    let http: @Sendable (URLRequest) async throws -> (Data, HTTPURLResponse)

    public init(address: URL, http: (@Sendable (URLRequest) async throws -> (Data, HTTPURLResponse))? = nil) {
        self.address = address
        self.http = http ?? { req in
            let (d, r) = try await URLSession.shared.data(for: req)
            guard let h = r as? HTTPURLResponse else { throw URLError(.badServerResponse) }
            return (d, h)
        }
    }

    static var signedOut: String { t("drive.error.signed_out", "You're signed out. Sign in again in Settings.") }

    func url(_ path: String) -> URL { URL(string: address.absoluteString + path)! }

    func send(_ req: URLRequest) async throws -> (Data, HTTPURLResponse) {
        do { return try await http(req) } catch {
            throw DriveError(.unreachable, t("drive.error.unreachable", "Can't reach {host}.", ["host": Address.label(address)]))
        }
    }

    /// Is this an OwnWing server? Its OpenID discovery names it as the issuer.
    public func check() async throws {
        let (d, r) = try await send(URLRequest(url: url("/.well-known/openid-configuration")))
        let issuer = (try? JSONSerialization.jsonObject(with: d) as? [String: Any])?["issuer"] as? String
        guard r.statusCode == 200, let issuer, issuer.hasPrefix("http") else {
            throw DriveError(.notOwnWing, t("drive.error.not_ownwing", "{host} doesn't look like an OwnWing server. Use the address you sign in at in a browser, like ownwing.example.com.", ["host": Address.label(address)]))
        }
    }

    /// Where the browser goes: OwnWing's sign-in, the code sent back to `redirect`
    /// (`http://127.0.0.1:<port>/auth/callback`).
    public func authorizeURL(redirect: String, attempt: Attempt) -> URL {
        let pairs = [
            ("response_type", "code"), ("client_id", Self.clientID), ("redirect_uri", redirect),
            ("scope", "openid offline_access"), ("state", attempt.state),
            ("code_challenge", attempt.pkce.challenge), ("code_challenge_method", "S256"),
        ]
        // every value fully encoded: a proxy's "block common exploits" rule (Nginx Proxy Manager)
        // refuses a query with `=http://` in it, which is what the loopback redirect would be
        return URL(string: url("/oauth/authorize").absoluteString + "?" + pairs.map { "\($0.0)=\(Self.encode($0.1))" }.joined(separator: "&"))!
    }

    /// A query or form value, percent-encoded but for RFC 3986's unreserved characters.
    static func encode(_ v: String) -> String {
        var allowed = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789")
        allowed.insert(charactersIn: "-._~")
        return v.addingPercentEncoding(withAllowedCharacters: allowed) ?? v
    }

    /// The code from the browser's return (`?code&state&iss`), its state and issuer checked; nil
    /// when the sign-in was refused or isn't ours.
    public func code(from callback: URL, attempt: Attempt) -> String? {
        let q = URLComponents(url: callback, resolvingAgainstBaseURL: false)?.queryItems ?? []
        func v(_ k: String) -> String? { q.first { $0.name == k }?.value }
        guard v("state") == attempt.state, let code = v("code"), !code.isEmpty else { return nil }
        if let iss = v("iss"), Address.normalize(iss) != Address.normalize(address.absoluteString) { return nil }
        return code
    }

    func form(_ path: String, _ pairs: [(String, String)]) -> URLRequest {
        var req = URLRequest(url: url(path))
        req.httpMethod = "POST"
        req.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
        req.httpBody = pairs.map { "\($0.0)=\(Self.encode($0.1))" }.joined(separator: "&").data(using: .utf8)
        return req
    }

    func tokens(_ req: URLRequest) async throws -> Tokens {
        let (d, r) = try await send(req)
        let j = (try? JSONSerialization.jsonObject(with: d) as? [String: Any]) ?? [:]
        guard r.statusCode == 200, let access = j["access_token"] as? String else {
            if r.statusCode == 400, j["error"] as? String == "invalid_grant" { throw DriveError(.signedOut, Self.signedOut) }
            throw DriveError(.refused, (j["error_description"] as? String) ?? (j["error"] as? String) ?? "HTTP \(r.statusCode)")
        }
        return Tokens(access: access, refresh: j["refresh_token"] as? String)
    }

    /// The code for tokens; this computer is listed with the person's devices under `deviceName`.
    public func redeem(code: String, redirect: String, attempt: Attempt, deviceName: String) async throws -> Tokens {
        try await tokens(form("/oauth/token", [
            ("grant_type", "authorization_code"), ("client_id", Self.clientID), ("code", code),
            ("redirect_uri", redirect), ("code_verifier", attempt.pkce.verifier),
            ("device_name", deviceName), ("device_kind", "mac"),
        ]))
    }

    /// New tokens (the refresh token rotates: keep the new one). `.signedOut` when OwnWing ended it.
    public func refresh(_ token: String) async throws -> Tokens {
        try await tokens(form("/oauth/token", [("grant_type", "refresh_token"), ("client_id", Self.clientID), ("refresh_token", token)]))
    }

    /// Gives the refresh token back: this computer is signed out of OwnWing.
    public func revoke(_ refresh: String) async {
        _ = try? await send(form("/oauth/revoke", [("client_id", Self.clientID), ("token", refresh)]))
    }

    func api(_ method: String, _ path: String, access: String, body: [String: Any]? = nil) async throws -> [String: Any] {
        var req = URLRequest(url: url(path))
        req.httpMethod = method
        req.setValue("Bearer \(access)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Accept")
        if let body {
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = try JSONSerialization.data(withJSONObject: body)
        }
        let (d, r) = try await send(req)
        let j = (try? JSONSerialization.jsonObject(with: d) as? [String: Any]) ?? [:]
        guard (200..<300).contains(r.statusCode) else {
            if r.statusCode == 401 { throw DriveError(.signedOut, Self.signedOut) }
            throw DriveError(.refused, (j["error"] as? String) ?? "HTTP \(r.statusCode)")
        }
        return j["data"] as? [String: Any] ?? [:]
    }

    /// Files' address, from OwnWing's list of the person's apps.
    public func filesURL(access: String) async throws -> URL {
        let data = try await api("GET", "/api/apps", access: access)
        let apps = data["apps"] as? [[String: Any]] ?? []
        guard let s = apps.first(where: { $0["id"] as? String == "files" })?["url"] as? String, let u = URL(string: s) else {
            throw DriveError(.noFiles, t("drive.error.no_files", "Files isn't on for your account."))
        }
        return u
    }

    /// A five-minute OwnWing token for Files (RFC 8693 token exchange, `audience` = Files' client
    /// id), as the iPhone asks for one.
    public func exchange(access: String, audience: String = "files") async throws -> String {
        try await tokens(form("/oauth/token", [
            ("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("client_id", Self.clientID),
            ("subject_token", access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"),
            ("audience", audience),
        ])).access
    }

    /// Files' session for that token (`POST <files>/api/auth/phone`); `replacing` the session it
    /// renews, which Files then ends.
    public func filesSession(at files: URL, ownwingToken: String, replacing: String? = nil) async throws -> FilesSession {
        var req = URLRequest(url: URL(string: files.absoluteString.trimmingCharacters(in: CharacterSet(charactersIn: "/")) + "/api/auth/phone")!)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let replacing { req.setValue("Bearer \(replacing)", forHTTPHeaderField: "Authorization") }
        req.httpBody = try JSONSerialization.data(withJSONObject: ["token": ownwingToken])
        let (d, r) = try await send(req)
        let j = (try? JSONSerialization.jsonObject(with: d) as? [String: Any]) ?? [:]
        let person = j["person"] as? [String: Any] ?? [:]
        guard r.statusCode == 200, let token = j["token"] as? String, let sub = person["sub"] as? String else {
            if r.statusCode == 401 { throw DriveError(.signedOut, Self.signedOut) }
            throw DriveError(.refused, (j["error"] as? String) ?? "HTTP \(r.statusCode)")
        }
        return FilesSession(token: token, sub: sub, username: person["username"] as? String ?? "")
    }
}

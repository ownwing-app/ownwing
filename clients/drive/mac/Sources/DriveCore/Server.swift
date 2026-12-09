// OwnWing's side of OwnWing Drive: the address, the browser sign-in (code + PKCE at a loopback
// address, RFC 8252), the Files address, the app password, signing out. The server's rules are in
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

    /// Files' WebDAV address, `https://files.example.com/OwnWing/`: macOS names the drive after its last
    /// part, so Finder shows "OwnWing".
    public static func dav(_ files: URL) -> URL {
        files.appendingPathComponent("OwnWing", isDirectory: true)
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

/// The app password OwnWing made for this computer.
public struct AppPassword: Sendable, Equatable {
    public let id: String
    public let username: String
    public let password: String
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

    /// Where the browser goes: a fresh sign-in (`max_age=0`; the app password needs one), the
    /// code sent back to `redirect` (`http://127.0.0.1:<port>/auth/callback`).
    public func authorizeURL(redirect: String, attempt: Attempt) -> URL {
        let pairs = [
            ("response_type", "code"), ("client_id", Self.clientID), ("redirect_uri", redirect),
            ("scope", "openid offline_access"), ("state", attempt.state),
            ("code_challenge", attempt.pkce.challenge), ("code_challenge_method", "S256"), ("max_age", "0"),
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

    /// An app password for Files, read and write, named for this computer (within two minutes of
    /// the sign-in: OwnWing counts that as proof it's them).
    public func makeAppPassword(access: String, name: String) async throws -> AppPassword {
        let data = try await api("POST", "/api/account/app-passwords", access: access, body: ["name": String(name.prefix(60)), "apps": ["files": "write"]])
        guard let password = data["password"] as? String, let username = data["username"] as? String,
              let id = (data["appPassword"] as? [String: Any])?["id"] as? String else {
            throw DriveError(.refused, "HTTP 200")
        }
        return AppPassword(id: id, username: username, password: password)
    }

    /// Revokes this computer's app password.
    public func deleteAppPassword(access: String, id: String) async throws {
        _ = try await api("DELETE", "/api/account/app-passwords", access: access, body: ["id": id])
    }
}

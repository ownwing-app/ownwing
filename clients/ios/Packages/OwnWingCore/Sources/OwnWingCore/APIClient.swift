import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// How a module proves who it is on each request. Files and bearer-token extensions use a bearer token; Photos and
/// cookie-based extensions the same session cookies their web apps use, sent by hand so each
/// module keeps its own and nothing leaks between servers.
public enum Credential: Codable, Equatable, Sendable {
    case bearer(String)
    case cookies([String: String])
}

public enum APIError: Error, LocalizedError, Equatable, Sendable {
    case notConfigured
    case unauthorized(String)
    case server(status: Int, message: String)
    case transport(String)
    case decoding(String)

    public var errorDescription: String? {
        switch self {
        case .notConfigured: return t("ios.core.not_configured", "Add this server's address in Settings.")
        case .unauthorized(let m): return m.isEmpty ? t("ios.core.sign_in_again", "Sign in again.") : m
        case .server(_, let m): return m
        case .transport(let m): return m
        case .decoding(let m): return t("ios.core.bad_shape", "The server answered in an unexpected shape ({detail}).", ["detail": m])
        }
    }

    public var isUnauthorized: Bool {
        if case .unauthorized = self { return true }
        return false
    }
}

/// One HTTP client per module. It owns that module's base URL and credential, adds the right
/// header to every request, keeps cookies the server renews, and turns `{ "error": "…" }`
/// bodies (the shape all three servers use) into `APIError`s.
public actor APIClient {
    public nonisolated let module: ModuleID
    public private(set) var baseURL: URL
    private var credential: Credential?
    /// Short-lived cookies kept in memory only (a module's short unlock, e.g. a 30-minute grant).
    private var volatileCookies: [String: String] = [:]
    private let store: CredentialStore
    private let session: URLSession
    public nonisolated let decoder: JSONDecoder

    public init(module: ModuleID, baseURL: URL, store: CredentialStore, session: URLSession? = nil) {
        self.module = module
        self.baseURL = baseURL
        self.store = store
        self.credential = store.load(module.rawValue)
        self.session = session ?? URLSession(configuration: APIClient.configuration())
        self.decoder = JSONDecoder()
    }

    public static func configuration() -> URLSessionConfiguration {
        let c = URLSessionConfiguration.default
        c.httpShouldSetCookies = false
        c.httpCookieAcceptPolicy = .never
        c.httpCookieStorage = nil
        c.timeoutIntervalForRequest = 30
        return c
    }

    // MARK: credential

    public var isSignedIn: Bool { credential != nil }

    /// What this client sends (the File Provider and Share extensions are handed the same one).
    public func currentCredential() -> Credential? { credential }

    public func setBaseURL(_ url: URL) {
        if url != baseURL { baseURL = url }
    }

    public func setCredential(_ c: Credential?) {
        credential = c
        if c == nil { volatileCookies = [:] }
        store.save(c, for: module.rawValue)
    }

    public func setVolatileCookie(_ name: String, _ value: String?) {
        volatileCookies[name] = value
    }

    public func hasVolatileCookie(_ name: String) -> Bool { volatileCookies[name] != nil }

    /// Headers a request needs to be authorized: for image loaders and video players.
    public func authHeaders() -> [String: String] {
        var h: [String: String] = [:]
        switch credential {
        case .bearer(let t): h["Authorization"] = "Bearer \(t)"
        case .cookies(let jar):
            let all = jar.merging(volatileCookies) { _, new in new }
            if !all.isEmpty { h["Cookie"] = all.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" }.joined(separator: "; ") }
        case nil:
            if !volatileCookies.isEmpty { h["Cookie"] = volatileCookies.map { "\($0.key)=\($0.value)" }.joined(separator: "; ") }
        }
        return h
    }

    public func url(_ path: String, query: [URLQueryItem] = []) -> URL {
        APIClient.join(baseURL, path, query)
    }

    public static func join(_ base: URL, _ path: String, _ query: [URLQueryItem]) -> URL {
        var s = base.absoluteString
        while s.hasSuffix("/") { s.removeLast() }
        let p = path.hasPrefix("/") ? path : "/" + path
        var comps = URLComponents(string: s + p) ?? URLComponents()
        if !query.isEmpty { comps.queryItems = (comps.queryItems ?? []) + query }
        return comps.url ?? base
    }

    // MARK: requests

    @discardableResult
    /// `answerErrors`: return 4xx bodies instead of throwing (an envelope that carries field errors).
    public func raw(_ method: String, _ path: String, query: [URLQueryItem] = [], body: Data? = nil, headers: [String: String] = [:], answerErrors: Bool = false) async throws -> (Data, HTTPURLResponse) {
        var req = URLRequest(url: url(path, query: query))
        req.httpMethod = method
        req.setValue("application/json", forHTTPHeaderField: "Accept")
        if let body {
            req.httpBody = body
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        for (k, v) in authHeaders() { req.setValue(v, forHTTPHeaderField: k) }
        for (k, v) in headers { req.setValue(v, forHTTPHeaderField: k) }

        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await session.data(for: req)
        } catch {
            throw APIError.transport(APIClient.describe(error, host: baseURL.host ?? baseURL.absoluteString))
        }
        guard let http = response as? HTTPURLResponse else { throw APIError.transport(t("ios.core.no_http", "No HTTP response")) }
        keepCookies(from: http)
        if answerErrors && (400..<500).contains(http.statusCode) && !data.isEmpty { return (data, http) }
        if http.statusCode == 401 {
            throw APIError.unauthorized(APIClient.message(in: data) ?? "")
        }
        if !(200..<300).contains(http.statusCode) && http.statusCode != 304 {
            throw APIError.server(status: http.statusCode, message: APIClient.message(in: data) ?? HTTPURLResponse.localizedString(forStatusCode: http.statusCode))
        }
        return (data, http)
    }

    public func get<T: Decodable>(_ path: String, query: [URLQueryItem] = [], as type: T.Type = T.self) async throws -> T {
        let (data, _) = try await raw("GET", path, query: query)
        return try decode(T.self, from: data)
    }

    public func send<T: Decodable>(_ method: String, _ path: String, json: (any Encodable)? = nil, query: [URLQueryItem] = [], as type: T.Type = T.self) async throws -> T {
        let body = try json.map { try JSONEncoder().encode($0) }
        let (data, _) = try await raw(method, path, query: query, body: body ?? (method == "GET" ? nil : Data("{}".utf8)))
        return try decode(T.self, from: data)
    }

    public nonisolated func decode<T: Decodable>(_ type: T.Type, from data: Data) throws -> T {
        if T.self == Empty.self, data.isEmpty { return Empty() as! T }
        do {
            return try decoder.decode(T.self, from: data)
        } catch let DecodingError.keyNotFound(key, ctx) {
            throw APIError.decoding("missing \(APIClient.path(ctx.codingPath + [key]))")
        } catch let DecodingError.typeMismatch(_, ctx) {
            throw APIError.decoding("wrong type at \(APIClient.path(ctx.codingPath))")
        } catch let DecodingError.valueNotFound(_, ctx) {
            throw APIError.decoding("null at \(APIClient.path(ctx.codingPath))")
        } catch {
            throw APIError.decoding(String(describing: error))
        }
    }

    // MARK: helpers

    private func keepCookies(from http: HTTPURLResponse) {
        guard case .cookies(var jar) = credential else { return }
        let fields = http.allHeaderFields.reduce(into: [String: String]()) { acc, kv in
            if let k = kv.key as? String, let v = kv.value as? String { acc[k] = v }
        }
        guard fields.keys.contains(where: { $0.caseInsensitiveCompare("Set-Cookie") == .orderedSame }), let url = http.url else { return }
        var changed = false
        for c in HTTPCookie.cookies(withResponseHeaderFields: fields, for: url) where jar[c.name] != nil {
            if let exp = c.expiresDate, exp < Date() { jar[c.name] = nil } else { jar[c.name] = c.value }
            changed = true
        }
        if changed { setCredential(jar.isEmpty ? nil : .cookies(jar)) }
    }

    /// Reads cookies from a sign-in response (before a credential exists).
    public nonisolated static func cookies(from http: HTTPURLResponse) -> [String: String] {
        let fields = http.allHeaderFields.reduce(into: [String: String]()) { acc, kv in
            if let k = kv.key as? String, let v = kv.value as? String { acc[k] = v }
        }
        guard let url = http.url else { return [:] }
        return HTTPCookie.cookies(withResponseHeaderFields: fields, for: url).reduce(into: [:]) { $0[$1.name] = $1.value }
    }

    public nonisolated static func message(in data: Data) -> String? {
        guard !data.isEmpty, let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
        return obj["error"] as? String
    }

    static func path(_ keys: [CodingKey]) -> String {
        keys.map { $0.intValue.map { "[\($0)]" } ?? $0.stringValue }.joined(separator: ".")
    }

    public static func describe(_ error: Error, host: String) -> String {
        let ns = error as NSError
        if ns.domain == NSURLErrorDomain {
            switch ns.code {
            case NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed: return (AppleDevice.isMac ? t("ios.core.cant_find_host_mac", "Can't find {host}. Check the address, and that this Mac can reach your server.", ["host": host]) : t("ios.core.cant_find_host", "Can't find {host}. Check the address, and that this iPhone can reach your server.", ["host": host]))
            case NSURLErrorCannotConnectToHost, NSURLErrorNetworkConnectionLost: return t("ios.core.host_not_answering", "{host} isn't answering.", ["host": host])
            case NSURLErrorTimedOut: return t("ios.core.host_too_slow", "{host} took too long to answer.", ["host": host])
            case NSURLErrorNotConnectedToInternet: return t("ios.core.offline", "You're offline.")
            case NSURLErrorServerCertificateUntrusted, NSURLErrorServerCertificateHasUnknownRoot, NSURLErrorSecureConnectionFailed:
                return t("ios.core.untrusted_cert", "This device doesn't trust {host}''s certificate yet. Install your server's root certificate and turn on full trust for it.", ["host": host])
            default: break
            }
        }
        return error.localizedDescription
    }
}

/// For endpoints whose answer we don't read.
public struct Empty: Codable, Sendable, Equatable {
    public init() {}
    public init(from decoder: Decoder) throws {}
}

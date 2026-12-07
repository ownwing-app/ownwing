import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// OwnWing (packages/contracts/auth/README.md): the one sign-in for every module.
/// The phone signs in once with the native flow (username, passcode, two-step code) and PKCE
/// (tools/agent/design/sso.md), and keeps a **rotating refresh token** in the
/// keychain (a new one at every use; a copied one is caught and ends the session). Its access token
/// lives in memory; for each module it trades that for a five-minute OwnWing token (token exchange,
/// `amr ["device"]`) and then for the module's own credential (`/api/auth/phone`). The app asks for
/// Face ID before any of this is used.
public actor OwnWingID {
    public static let credentialKey = "ownwingid"
    public private(set) var baseURL: URL
    private let store: CredentialStore
    let session: URLSession
    /// Signs a step-up message with the phone's Secure Enclave key (Face ID first); set by the app.
    var stepUpSigner: (@Sendable (Data) async throws -> Data)?
    /// The last step-up token for OwnWing's own changes, reused while it lives.
    var ownwingStepUp: (token: String, until: Date)?
    /// the access token, in memory only (a relaunch refreshes)
    var access: (token: String, until: Date)?
    /// the one refresh in flight; everyone waits for it (two refreshes with the same token would
    /// look like a copied token to OwnWing and end the session)
    var refreshing: Task<String, Error>?

    public init(baseURL: URL, store: CredentialStore, session: URLSession? = nil) {
        self.baseURL = baseURL
        self.store = store
        self.session = session ?? URLSession(configuration: APIClient.configuration())
    }

    /// The first launch: is `url` an OwnWing server? Its OpenID discovery has to answer and offer the
    /// token exchange the phone connects its apps with. Nothing is kept or sent besides the GET.
    public static func check(_ url: URL, session: URLSession? = nil) async throws {
        let s = session ?? URLSession(configuration: APIClient.configuration())
        let host = url.host ?? url.absoluteString
        var req = URLRequest(url: APIClient.join(url, "/.well-known/openid-configuration", []))
        req.timeoutInterval = 15
        let data: Data, response: URLResponse
        do { (data, response) = try await s.data(for: req) } catch {
            throw APIError.transport(APIClient.describe(error, host: host))
        }
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard status == 200, let c = try? JSONDecoder().decode(OIDCConfiguration.self, from: data), isOwnWingID(c) else {
            throw APIError.server(status: status, message: "\(host) doesn't look like an OwnWing server. Use the address you sign in at in a browser, like ownwing.example.com.")
        }
    }

    /// An OwnWing server's discovery document: the token exchange is how the phone connects each app.
    static func isOwnWingID(_ c: OIDCConfiguration) -> Bool {
        c.grantTypesSupported.contains("urn:ietf:params:oauth:grant-type:token-exchange")
    }

    public var isSignedIn: Bool { credential != nil }

    /// What the keychain holds: the refresh token (`hrt_…`). Anything else there signs nothing in.
    var credential: String? { OwnWingID.refreshToken(in: store) }

    static func refreshToken(in store: CredentialStore) -> String? {
        if case .bearer(let t) = store.load(OwnWingID.credentialKey), t.hasPrefix("hrt_") { return t }
        return nil
    }

    /// Whether this phone holds an OwnWing session (a refresh token), read at launch.
    public static func hasSession(in store: CredentialStore) -> Bool { refreshToken(in: store) != nil }

    /// Launch: anything in OwnWing's keychain slot that isn't a refresh token (a token from an
    /// older build) is deleted. True when something was, so the app signs out everywhere and
    /// shows the sign-in screen.
    public static func clearUnusable(in store: CredentialStore) -> Bool {
        guard store.load(OwnWingID.credentialKey) != nil, refreshToken(in: store) == nil else { return false }
        store.save(nil, for: OwnWingID.credentialKey)
        return true
    }

    /// The phone app's client id and the address its codes are bound to (never opened).
    public static let clientID = "ownwing-ios"
    public static let redirectURI = "ownwing://auth/callback"

    public func setBaseURL(_ url: URL) { baseURL = url }

    struct Envelope<T: Decodable>: Decodable { let ok: Bool; let data: T?; let error: String?; let mfa: String? }

    /// This person turned on two-step codes, so a passcode sign-in also needs the
    /// 6-digit code from their authenticator app (or the one they sent was wrong). Ask, then call
    /// `signIn` again with `totp`.
    public struct CodeRequired: Error, LocalizedError, Equatable, Sendable {
        public let message: String
        public var errorDescription: String? { message }
    }

    /// The phone's view of OwnWing (`packages/contracts/auth/account.json`): every signed-in app and
    /// browser, which one is this, and the passkeys with the devices each has signed in on.
    /// Decoded leniently, as every model here: a field left out is nil.
    public struct Account: Decodable, Sendable, Equatable {
        public let deviceId: String
        public let devices: [Device]
        public let passkeys: Int
        public let browsers: [Browser]?
        public let passkeyList: [Passkey]?
        /// Who is signed in on this phone (ADR 0006), and the apps they have.
        public let user: Person?
        public let apps: [AppAccess]?
        public let admin: Bool?
        /// two-step codes are on for this person
        public let mfa: Bool?
        /// their language for every app, a BCP 47 tag; nil = automatic (the phone follows its own
        /// language). packages/contracts/auth/README.md § Languages.
        public let locale: String?
        public var this: Device? { devices.first { $0.id == deviceId } }
        public var others: [Device] { devices.filter { $0.id != deviceId } }
    }

    /// An OwnWing person (ADR 0006): `sub` is "owner" or `u_…`; `kind` admin, member, child or guest.
    public struct Person: Codable, Sendable, Equatable {
        public let sub: String
        public let username: String
        public let name: String
        public let kind: String
        public var isOwner: Bool { sub == "owner" }
    }

    /// An app this person may open, and what they may do in it.
    public struct AppAccess: Decodable, Sendable, Equatable {
        public let id: String
        public let name: String
        public let detail: String
        public let url: String
        public let scopes: [String]
        /// OwnWing's own app (not an extension); absent on an older server: by id.
        public let core: Bool?
        public var isCore: Bool { core ?? OwnWingID.isCoreApp(id) }
        public func can(_ scope: String) -> Bool { scopes.contains(scope) }
    }

    /// What a browser, an app or a passkey is on: iphone, ipad, mac, windows, android, linux,
    /// chromeos or other.
    public enum Kind {
        public static func name(_ kind: String?) -> String {
            switch kind {
            case "iphone": "iPhone"
            case "ipad": "iPad"
            case "mac": "Mac"
            case "windows": t("ios.core.windows_pc", "Windows PC")
            case "android": "Android"
            case "linux": "Linux"
            case "chromeos": t("ios.core.chromebook", "Chromebook")
            default: t("ios.core.a_device", "a device")
            }
        }
        public static func symbol(_ kind: String?) -> String {
            switch kind {
            case "iphone": "iphone"
            case "ipad": "ipad"
            case "mac": "laptopcomputer"
            case "android": "smartphone"
            case "windows", "linux", "chromeos": "desktopcomputer"
            default: "globe"
            }
        }
        /// The built-in unlock a passkey uses there.
        public static func unlock(_ kind: String?) -> String {
            switch kind {
            case "iphone", "ipad": "Face ID"
            case "mac": "Touch ID"
            case "windows": "Windows Hello"
            case "android": t("ios.core.fingerprint", "Fingerprint")
            default: t("ios.core.passkey", "Passkey")
            }
        }
    }

    /// A browser signed in to OwnWing.
    public struct Browser: Decodable, Sendable, Identifiable, Equatable {
        public let id: String
        public let device: String
        public let browser: String
        /// "passkey" or "passcode"
        public let amr: String
        public let createdAt: Double
        public let expiresAt: Double
        public let lastUsedAt: Double?
        public var title: String { "\(browser) on \(Kind.name(device))" }
    }

    /// A passkey: made on `device`, signed in on each of `usedOn` (a synced one reaches every Apple device).
    public struct Passkey: Decodable, Sendable, Identifiable, Equatable {
        public let id: String
        public let name: String
        public let synced: Bool
        public let createdAt: Double
        public let lastUsedAt: Double?
        public let device: String
        public let usedOn: [UsedOn]
        public struct UsedOn: Decodable, Sendable, Equatable { public let device: String; public let lastUsedAt: Double }
        /// Where it was made, then where it signed in, latest first.
        public var devices: [(device: String, lastUsedAt: Double?)] {
            var out: [(device: String, lastUsedAt: Double?)] = usedOn.map { ($0.device, $0.lastUsedAt) }
            if !usedOn.contains(where: { $0.device == device }) { out.append((device, nil)) }
            return out
        }
    }

    /// The OwnWing app signed in on an iPhone, an iPad or a Mac.
    public struct Device: Decodable, Sendable, Identifiable, Equatable {
        public let id: String
        public let name: String
        /// iphone, ipad or mac
        public let kind: String?
        public let createdAt: Double
        public let expiresAt: Double
        public let lastUsedAt: Double?
        /// what opens the app on it, as it reported: faceid, touchid, opticid or passcode
        public let unlock: String?
        public let faceSignIn: Bool?
        /// it has a step-up key at OwnWing (Face ID confirmations)
        public let stepUp: Bool?
    }

    // MARK: transport

    /// What OwnWing's token endpoint answered when it wasn't tokens.
    enum TokenFailure: Error {
        case oauth(OAuthError, status: Int)
        /// not an OAuth answer at all
        case notOAuth(status: Int)
    }

    /// `POST /oauth/token` (form), as the phone app (a public client).
    func oauth(_ params: [String: String]) async throws -> TokenResponse {
        var req = URLRequest(url: APIClient.join(baseURL, "/oauth/token", []))
        req.httpMethod = "POST"
        req.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
        var all = params
        all["client_id"] = OwnWingID.clientID
        req.httpBody = Data(OwnWingID.formEncode(all).utf8)
        let data: Data, response: URLResponse
        do { (data, response) = try await session.data(for: req) } catch {
            throw APIError.transport(APIClient.describe(error, host: baseURL.host ?? "OwnWing"))
        }
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        if status == 200, let t = try? JSONDecoder().decode(TokenResponse.self, from: data) { return t }
        if let e = try? JSONDecoder().decode(OAuthError.self, from: data) { throw TokenFailure.oauth(e, status: status) }
        throw TokenFailure.notOAuth(status: status)
    }

    static func formEncode(_ p: [String: String]) -> String {
        var allowed = CharacterSet.alphanumerics
        allowed.insert(charactersIn: "-._~")
        return p.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value.addingPercentEncoding(withAllowedCharacters: allowed) ?? "")" }.joined(separator: "&")
    }

    /// Keeps what a grant gave: the new refresh token in the keychain (first, so a crash right
    /// after can't strand the phone with a spent one), the access token in memory.
    private func keep(_ t: TokenResponse) {
        if let r = t.refreshToken { store.save(.bearer(r), for: OwnWingID.credentialKey) }
        access = (t.accessToken, Date().addingTimeInterval(TimeInterval(t.expiresIn)))
    }

    /// OwnWing says this phone is signed out (revoked on the web, expired, or a copied
    /// refresh token was caught).
    private func signedOut(_ message: String? = nil) -> APIError {
        store.save(nil, for: OwnWingID.credentialKey)
        access = nil
        return APIError.unauthorized(message ?? (AppleDevice.isMac ? t("ios.core.signed_out_phone_mac", "This Mac was signed out of OwnWing. Sign in again.") : t("ios.core.signed_out_phone", "This iPhone was signed out of OwnWing. Sign in again.")))
    }

    /// A bearer for OwnWing's API: a live access token, refreshed as needed.
    func bearer() async throws -> String {
        guard credential != nil else { throw APIError.unauthorized(t("ios.core.sign_in", "Sign in to OwnWing.")) }
        if let a = access, a.until > Date().addingTimeInterval(30) { return a.token }
        return try await refresh()
    }

    /// A new access token (and refresh token); one at a time.
    @discardableResult
    func refresh() async throws -> String {
        if let t = refreshing { return try await t.value }
        let task = Task { try await self.rotate() }
        refreshing = task
        defer { refreshing = nil }
        return try await task.value
    }

    private func rotate() async throws -> String {
        guard let rt = credential else { throw APIError.unauthorized(t("ios.core.sign_in", "Sign in to OwnWing.")) }
        do {
            let t = try await oauth(["grant_type": "refresh_token", "refresh_token": rt])
            keep(t)
            return t.accessToken
        } catch TokenFailure.oauth(let e, _) where e.error == "invalid_grant" || e.error == "invalid_client" {
            throw signedOut()
        } catch TokenFailure.oauth(let e, let status) {
            throw APIError.server(status: status, message: e.errorDescription ?? e.error)
        } catch TokenFailure.notOAuth(let status) {
            throw APIError.server(status: status, message: t("ios.core.id_answered", "OwnWing answered {status}.", ["status": status]))
        }
    }

    /// One sign-in flow request (`/api/flows/<slug>`), OwnWing's `{ok,data}` envelope.
    func flow(_ slug: String, _ body: [String: Any], bearer token: String? = nil) async throws -> FlowChallenge {
        var req = URLRequest(url: APIClient.join(baseURL, "/api/flows/\(slug)", []))
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let token { req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        req.httpBody = try JSONSerialization.data(withJSONObject: body)
        let data: Data, response: URLResponse
        do { (data, response) = try await session.data(for: req) } catch {
            throw APIError.transport(APIClient.describe(error, host: baseURL.host ?? "OwnWing"))
        }
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        let env = try? JSONDecoder().decode(Envelope<FlowChallenge>.self, from: data)
        if let d = env?.data, env?.ok == true { return d }
        let message = env?.error ?? APIClient.message(in: data) ?? t("ios.core.id_answered", "OwnWing answered {status}.", ["status": status])
        if status == 401, env?.mfa == "totp" { throw CodeRequired(message: message) }
        throw status == 401 ? APIError.unauthorized(message) : APIError.server(status: status, message: message)
    }

    // MARK: signing in and out

    /// Once per phone: the native flow (username, passcode, and the two-step code for someone who
    /// has it: without `totp` they get `CodeRequired`), then the code for tokens with PKCE.
    /// `stepUpKey`: the phone's Secure Enclave public key (X9.63), registered with this passcode for
    /// step-up (`OwnWingIDStepUp.swift`).
    public func signIn(username: String?, passcode: String, deviceName: String, deviceKind: String, totp: String? = nil, stepUpKey: Data? = nil) async throws {
        // not `unauthorized`: nothing was refused, so a passcode kept behind Face ID stays
        guard let username, !username.isEmpty else { throw APIError.server(status: 400, message: t("ios.core.enter_username", "Enter your username.")) }
        let pkce = PKCE()
        var start: [String: Any] = ["clientId": OwnWingID.clientID, "redirectUri": OwnWingID.redirectURI, "codeChallenge": pkce.challenge, "codeChallengeMethod": "S256", "deviceName": deviceName, "deviceKind": deviceKind]
        if let stepUpKey { start["stepUpKey"] = OwnWingID.base64url(stepUpKey) }
        let first = try await flow("native", start)
        var c = try await flow("native", ["id": first.id, "stage": "identification", "username": username])
        c = try await flow("native", ["id": c.id, "stage": "passcode", "passcode": passcode])
        if c.stage == .totp {
            guard let totp, !totp.isEmpty else { throw CodeRequired(message: t("ios.core.enter_totp", "Enter the 6-digit code from your authenticator app.")) }
            c = try await flow("native", ["id": c.id, "stage": "totp", "code": totp.filter { !$0.isWhitespace }])
        }
        guard c.stage == .done, let code = c.code else { throw APIError.decoding("the sign-in didn't finish (\(c.stage.rawValue))") }
        do {
            let t = try await oauth(["grant_type": "authorization_code", "code": code, "redirect_uri": OwnWingID.redirectURI, "code_verifier": pkce.verifier])
            guard t.refreshToken != nil else { throw APIError.decoding("no refresh token") }
            keep(t)
        } catch TokenFailure.oauth(let e, let status) {
            throw APIError.server(status: status, message: e.errorDescription ?? e.error)
        } catch TokenFailure.notOAuth(let status) {
            throw APIError.server(status: status, message: t("ios.core.id_answered", "OwnWing answered {status}.", ["status": status]))
        }
    }

    /// A five-minute OwnWing token for one module (client id = module id): the access token
    /// exchanged (RFC 8693), `amr ["device"]`, as the modules' `/api/auth/phone` expects.
    public func token(for module: ModuleID) async throws -> String {
        let bearer = try await bearer()
        func exchange(_ access: String) async throws -> TokenResponse {
            try await oauth(["grant_type": "urn:ietf:params:oauth:grant-type:token-exchange", "subject_token": access, "subject_token_type": "urn:ietf:params:oauth:token-type:access_token", "audience": ServerSettings.clientID(for: module)])
        }
        do {
            do {
                return try await exchange(bearer).accessToken
            } catch TokenFailure.oauth(let e, _) where e.error == "invalid_grant" {
                // the access token is gone (OwnWing restarted, or it just ran out): refresh once
                return try await exchange(try await refresh()).accessToken
            }
        } catch TokenFailure.oauth(let e, let status) {
            if e.error == "invalid_grant" { throw signedOut() }
            throw APIError.server(status: status, message: e.errorDescription ?? e.error)
        } catch TokenFailure.notOAuth(let status) {
            throw APIError.server(status: status, message: t("ios.core.id_answered", "OwnWing answered {status}.", ["status": status]))
        }
    }

    /// Every signed-in phone; also tells OwnWing how this one opens (`unlock`: faceid, touchid,
    /// opticid or passcode) and whether Face ID signs it in again, for the account page.
    public func account(unlock: String? = nil, faceSignIn: Bool? = nil) async throws -> Account {
        var body: [String: Any] = [:]
        if let unlock { body["unlock"] = unlock }
        if let faceSignIn { body["faceSignIn"] = faceSignIn }
        return try await call("POST", "/api/account", body: body, as: Account.self)
    }

    /// Signs an app or a browser out (another one, or this phone).
    public func revoke(_ id: String) async throws {
        struct Ok: Decodable {}
        _ = try await call("DELETE", "/api/devices", body: ["id": id], as: Ok.self)
    }

    /// Checks the OwnWing passcode without signing in again (before keeping it behind Face ID).
    /// A wrong passcode is a 403; the phone stays signed in.
    public func verify(passcode: String) async throws {
        struct Ok: Decodable {}
        _ = try await call("POST", "/api/account/verify", body: ["passcode": passcode], as: Ok.self)
    }

    /// Signs this phone out of OwnWing: its refresh token is given back (RFC 7009), which ends
    /// its session there and every token it had.
    public func signOut() async {
        if let cred = credential {
            var req = URLRequest(url: APIClient.join(baseURL, "/oauth/revoke", []))
            req.httpMethod = "POST"
            req.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
            req.httpBody = Data(OwnWingID.formEncode(["client_id": OwnWingID.clientID, "token": cred, "token_type_hint": "refresh_token"]).utf8)
            _ = try? await session.data(for: req)
        }
        store.save(nil, for: OwnWingID.credentialKey)
        access = nil
        ownwingStepUp = nil
    }
}

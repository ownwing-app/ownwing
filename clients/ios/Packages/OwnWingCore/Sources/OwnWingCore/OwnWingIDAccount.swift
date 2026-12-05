import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// The phone's side of the account page and the people manager (packages/contracts/auth/README.md): the same
/// routes the web uses, with the device token as `Authorization: Bearer`. Admin changes need
/// `confirmed` (the app checked Face ID just now), as a module's step-up.
extension OwnWingID {
    /// What an admin sees about a person (`/api/admin/people`).
    public struct AdminPerson: Decodable, Sendable, Identifiable, Equatable {
        public let sub: String
        public let username: String
        public let name: String
        public let kind: String
        public let status: String
        public let apps: [String: String]
        public let access: [AppAccess]
        public let createdAt: Double
        public let hasPasscode: Bool
        public let passkeys: Int
        public let devices: Int
        public let owner: Bool
        public let setup: SetupInfo?
        /// two-step codes on, and the groups they are in
        public let mfa: Bool?
        public let groups: [String]?
        public struct SetupInfo: Decodable, Sendable, Equatable { public let purpose: String; public let expiresAt: Double }
        public var id: String { sub }
        public var person: Person { Person(sub: sub, username: username, name: name, kind: kind) }
    }

    /// The apps people can be given, what each can do, and the roles (`/api/admin/roles`).
    public struct Catalog: Decodable, Sendable, Equatable {
        public let apps: [CatalogApp]
        public let roles: [Role]
        public func roles(for app: String) -> [Role] { roles.filter { $0.app == app } }
    }

    public struct CatalogApp: Decodable, Sendable, Equatable, Identifiable {
        public let id: String
        public let name: String
        public let detail: String
        public let ready: Bool
        public let scopes: [Scope]
        /// the role a new account of each kind (admin, member, child, guest) gets
        public let defaults: [String: String]?
        public struct Scope: Decodable, Sendable, Equatable { public let id: String; public let label: String; public let adminOnly: Bool }
    }

    /// Turning on two-step codes (`POST /api/account/totp`): the key for an authenticator app, and
    /// the `otpauth://` link that adds it (Passwords on an iPhone). It counts once its first code
    /// is confirmed.
    public struct TwoStepSetup: Decodable, Sendable, Equatable {
        public let secret: String
        public let uri: String
        /// The key in groups of four, as the web shows it to type.
        public var groupedSecret: String {
            stride(from: 0, to: secret.count, by: 4).map { i in
                let a = secret.index(secret.startIndex, offsetBy: i)
                return String(secret[a..<(secret.index(a, offsetBy: 4, limitedBy: secret.endIndex) ?? secret.endIndex)])
            }.joined(separator: " ")
        }
    }

    public struct Role: Decodable, Sendable, Equatable, Identifiable {
        public let id: String
        public let app: String
        public let name: String
        public let scopes: [String]
        public let builtin: Bool
    }

    /// A person and the one-time link that lets them choose a passcode (invite or reset).
    public struct SetupLink: Decodable, Sendable, Equatable {
        public let person: AdminPerson
        public let setupLink: String
        public let expiresAt: Double
    }

    /// One line of the audit log.
    public struct AuditEvent: Decodable, Sendable, Equatable, Identifiable {
        public let at: Double
        public let event: String
        public let actor: String?
        public let subject: String?
        public let ip: String?
        public let detail: [String: Scalar]?
        public var id: String { "\(at)-\(event)-\(subject ?? "")-\(actor ?? "")" }
    }

    /// A JSON value in an audit line's detail, enough to put it in words.
    public enum Scalar: Decodable, Sendable, Equatable {
        case text(String), number(Double), flag(Bool), other
        public init(from decoder: Decoder) throws {
            let c = try decoder.singleValueContainer()
            if let b = try? c.decode(Bool.self) { self = .flag(b) }
            else if let n = try? c.decode(Double.self) { self = .number(n) }
            else if let s = try? c.decode(String.self) { self = .text(s) }
            else { self = .other }
        }
        public var string: String? {
            switch self {
            case .text(let s): s
            case .number(let n): n == n.rounded() ? String(Int(n)) : String(n)
            case .flag(let b): String(b)
            case .other: nil
            }
        }
        public var truthy: Bool {
            switch self {
            case .flag(let b): b
            case .text(let s): !s.isEmpty
            case .number(let n): n != 0
            case .other: false
            }
        }
    }

    // --- your account ---

    /// Your own sign-ins and changes, newest first.
    public func activity(limit: Int = 20) async throws -> [AuditEvent] {
        struct R: Decodable { let events: [AuditEvent] }
        return try await call("GET", "/api/account/activity?limit=\(limit)", as: R.self).events
    }

    /// A new passcode; the current one is checked with the same brakes as signing in.
    public func changePasscode(current: String, new: String) async throws {
        struct Ok: Decodable {}
        _ = try await call("POST", "/api/account/passcode", body: ["current": current, "passcode": new], as: Ok.self)
    }

    /// Signs out every app and browser of yours but this phone; returns how many.
    @discardableResult
    public func signOutOthers() async throws -> Int {
        struct R: Decodable { let count: Int }
        return try await call("DELETE", "/api/devices", body: ["id": "others"], as: R.self).count
    }

    // --- two-step codes (packages/contracts/auth/README.md § Policies, two-step codes) ---

    /// A new key for their authenticator app; nothing changes until `confirmTwoStep`.
    public func beginTwoStep() async throws -> TwoStepSetup {
        try await call("POST", "/api/account/totp", body: [:], as: TwoStepSetup.self)
    }

    /// The first 6-digit code from their app: from now on a passcode sign-in asks for one.
    public func confirmTwoStep(code: String) async throws {
        struct R: Decodable { let enabled: Bool }
        _ = try await call("POST", "/api/account/totp/confirm", body: ["code": code.filter { !$0.isWhitespace }], as: R.self)
    }

    /// Turns them off: Face ID just now (`confirmed`), and never for a child.
    public func turnOffTwoStep(confirmed: Bool) async throws {
        struct R: Decodable { let enabled: Bool }
        _ = try await call("DELETE", "/api/account/totp", confirmed: confirmed, as: R.self)
    }

    // --- light or dark, for every app (packages/contracts/auth/README.md) ---

    /// This person's light or dark for the whole suite: "system", "light" or "dark".
    public func theme() async throws -> String {
        struct R: Decodable { let theme: String }
        return try await call("GET", "/api/prefs", as: R.self).theme
    }

    /// Sets it for every app (OwnWing ID tells the web apps too).
    public func setTheme(_ theme: String) async throws {
        struct R: Decodable { let theme: String }
        _ = try await call("PUT", "/api/prefs", body: ["theme": theme], as: R.self)
    }

    /// This person's language for every app (a BCP 47 tag), nil for automatic.
    public func locale() async throws -> String? {
        struct R: Decodable { let locale: String? }
        return try await call("GET", "/api/prefs", as: R.self).locale
    }

    /// Sets it for every app ("" = automatic); OwnWing ID tells the web apps too.
    public func setLocale(_ locale: String) async throws {
        struct R: Decodable { let locale: String? }
        _ = try await call("PUT", "/api/prefs", body: ["locale": locale], as: R.self)
    }

    // --- people (admins) ---

    public func people() async throws -> [AdminPerson] {
        struct R: Decodable { let people: [AdminPerson] }
        return try await call("GET", "/api/admin/people", as: R.self).people
    }

    public func catalog() async throws -> Catalog {
        try await call("GET", "/api/admin/roles", as: Catalog.self)
    }

    public func invite(name: String, username: String, kind: String, apps: [String: String], confirmed: Bool) async throws -> SetupLink {
        try await call("POST", "/api/admin/people", body: ["name": name, "username": username, "kind": kind, "apps": apps], confirmed: confirmed, as: SetupLink.self)
    }

    /// `groups`: exactly the groups they are in from now on.
    public func edit(_ sub: String, kind: String? = nil, apps: [String: String]? = nil, groups: [String]? = nil, confirmed: Bool) async throws -> AdminPerson {
        struct R: Decodable { let person: AdminPerson }
        var body: [String: Any] = [:]
        if let kind { body["kind"] = kind }
        if let apps { body["apps"] = apps }
        if let groups { body["groups"] = groups }
        return try await call("PATCH", "/api/admin/people/\(sub)", body: body, confirmed: confirmed, as: R.self).person
    }

    public func pause(_ sub: String, confirmed: Bool) async throws -> AdminPerson {
        struct R: Decodable { let person: AdminPerson }
        return try await call("POST", "/api/admin/people/\(sub)/suspend", body: [:], confirmed: confirmed, as: R.self).person
    }

    public func resume(_ sub: String, confirmed: Bool) async throws -> AdminPerson {
        struct R: Decodable { let person: AdminPerson }
        return try await call("POST", "/api/admin/people/\(sub)/resume", body: [:], confirmed: confirmed, as: R.self).person
    }

    /// A new one-time link for them to choose a passcode; `signOutEverywhere` also ends their sessions,
    /// `forgetTotp` turns their two-step codes off (a lost authenticator).
    public func newSignInLink(_ sub: String, signOutEverywhere: Bool, forgetTotp: Bool = false, confirmed: Bool) async throws -> SetupLink {
        try await call("POST", "/api/admin/people/\(sub)/reset", body: ["signOutEverywhere": signOutEverywhere, "forgetTotp": forgetTotp], confirmed: confirmed, as: SetupLink.self)
    }

    /// The groups: each gives its members app roles on top of their own.
    public func groups() async throws -> [Group] {
        struct R: Decodable { let groups: [Group] }
        return try await call("GET", "/api/admin/groups", as: R.self).groups
    }

    /// A new group (`id` nil) or a change to one: its name, the role it gives in each app, and
    /// exactly who is in it. Everyone whose access changes is signed in again everywhere.
    public func saveGroup(_ id: String?, name: String, apps: [String: String], members: [String], confirmed: Bool) async throws -> Group {
        struct R: Decodable { let group: Group }
        let body: [String: Any] = ["name": name, "apps": apps, "members": members]
        if let id { return try await call("PUT", "/api/admin/groups/\(id)", body: body, confirmed: confirmed, as: R.self).group }
        return try await call("POST", "/api/admin/groups", body: body, confirmed: confirmed, as: R.self).group
    }

    public func deleteGroup(_ id: String, confirmed: Bool) async throws {
        struct Ok: Decodable {}
        _ = try await call("DELETE", "/api/admin/groups/\(id)", confirmed: confirmed, as: Ok.self)
    }

    // --- single sign-on (admins): applications, protected sites, roles ---

    /// Every application that signs people in through OwnWing ID, and the protected sites.
    public func applications() async throws -> [Application] {
        struct R: Decodable { let apps: [Application] }
        return try await call("GET", "/api/admin/apps", as: R.self).apps
    }

    /// Only the fields that changed (`redirectUris`, `consent`, `enabled`, `allow`…; `eventsUrl`
    /// NSNull to clear it), as the web's page sends them.
    public func editApplication(_ id: String, _ changes: [String: Any], confirmed: Bool) async throws -> Application {
        struct R: Decodable { let app: Application }
        return try await call("PATCH", "/api/admin/apps/\(id)", body: changes, confirmed: confirmed, as: R.self).app
    }

    /// A new client secret for a web app (shown once), or none again (`remove`).
    public func clientSecret(_ id: String, remove: Bool, confirmed: Bool) async throws -> ClientSecret {
        try await call("POST", "/api/admin/apps/\(id)/secret", body: ["remove": remove], confirmed: confirmed, as: ClientSecret.self)
    }

    /// A new protected site: its id, name and host (admins may open it until its allow list says more).
    public func protectSite(id: String, name: String, host: String, confirmed: Bool) async throws -> Application {
        struct R: Decodable { let app: Application }
        return try await call("POST", "/api/admin/apps", body: ["id": id, "name": name, "host": host], confirmed: confirmed, as: R.self).app
    }

    public func removeSite(_ id: String, confirmed: Bool) async throws {
        struct Ok: Decodable {}
        _ = try await call("DELETE", "/api/admin/apps/\(id)", confirmed: confirmed, as: Ok.self)
    }

    /// A new role for `app` (`id` nil), or a change to one of yours (presets are fixed).
    public func saveRole(_ id: String?, app: String, name: String, scopes: [String], confirmed: Bool) async throws -> Role {
        struct R: Decodable { let role: Role }
        if let id { return try await call("PUT", "/api/admin/roles/\(id)", body: ["name": name, "scopes": scopes], confirmed: confirmed, as: R.self).role }
        return try await call("POST", "/api/admin/roles", body: ["app": app, "name": name, "scopes": scopes], confirmed: confirmed, as: R.self).role
    }

    public func deleteRole(_ id: String, confirmed: Bool) async throws {
        struct Ok: Decodable {}
        _ = try await call("DELETE", "/api/admin/roles/\(id)", confirmed: confirmed, as: Ok.self)
    }


    /// Everything that happened at OwnWing ID, newest first (for one person with `sub`).
    public func audit(sub: String? = nil, before: Double? = nil, limit: Int = 60) async throws -> [AuditEvent] {
        struct R: Decodable { let events: [AuditEvent] }
        var q = ["limit=\(limit)"]
        if let sub { q.append("sub=\(sub)") }
        if let before { q.append("before=\(Int(before))") }
        return try await call("GET", "/api/admin/audit?\(q.joined(separator: "&"))", as: R.self).events
    }

    // --- transport ---

    /// OwnWing ID's account and admin API with this phone's bearer; a 401 refreshes once and retries
    /// (the access token may be gone after an OwnWing ID restart).
    func call<T: Decodable>(_ method: String, _ pathAndQuery: String, body: [String: Any]? = nil, confirmed: Bool = false, as: T.Type) async throws -> T {
        do {
            return try await send(method, pathAndQuery, body: body, confirmed: confirmed, bearer: try await bearer(), as: T.self)
        } catch let e as APIError where e.isUnauthorized && credential?.hasPrefix("hrt_") == true {
            return try await send(method, pathAndQuery, body: body, confirmed: confirmed, bearer: try await refresh(), as: T.self)
        }
    }

    private func send<T: Decodable>(_ method: String, _ pathAndQuery: String, body: [String: Any]?, confirmed: Bool, bearer: String, as: T.Type) async throws -> T {
        guard let url = URL(string: pathAndQuery, relativeTo: baseURL)?.absoluteURL else { throw APIError.server(status: 0, message: t("ios.core.bad_address", "Bad address.")) }
        var req = URLRequest(url: url)
        req.httpMethod = method
        req.setValue("Bearer \(bearer)", forHTTPHeaderField: "Authorization")
        if confirmed {
            // a step-up token: Face ID with the phone's key, which OwnWing ID checks
            if let t = await ownwingStepUpToken() { req.setValue(t, forHTTPHeaderField: "X-OwnWing-Step-Up") }
        }
        if let body {
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = try JSONSerialization.data(withJSONObject: body)
        }
        let data: Data, response: URLResponse
        do { (data, response) = try await session.data(for: req) } catch {
            throw APIError.transport(APIClient.describe(error, host: baseURL.host ?? "OwnWing ID"))
        }
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        let env = try? JSONDecoder().decode(Envelope<T>.self, from: data)
        if let d = env?.data, env?.ok == true { return d }
        let message = env?.error ?? APIClient.message(in: data) ?? t("ios.core.id_answered", "OwnWing ID answered {status}.", ["status": status])
        throw status == 401 ? APIError.unauthorized(message) : APIError.server(status: status, message: message)
    }
}

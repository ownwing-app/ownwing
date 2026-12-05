import Foundation

/// OwnWing ID's OpenID Connect provider (tools/agent/design/sso.md, packages/contracts/auth/README.md § OpenID
/// Connect): the shapes the phone speaks (discovery, tokens, the sign-in flows) and the admin's
/// applications and groups.
extension OwnWingID {
    /// `GET /.well-known/openid-configuration`.
    public struct OIDCConfiguration: Decodable, Sendable, Equatable {
        public let issuer: String
        public let authorizationEndpoint: String
        public let tokenEndpoint: String
        public let userinfoEndpoint: String
        public let jwksUri: String
        public let revocationEndpoint: String
        public let endSessionEndpoint: String
        public let grantTypesSupported: [String]
        public let codeChallengeMethodsSupported: [String]
        public let scopesSupported: [String]

        enum CodingKeys: String, CodingKey {
            case issuer
            case authorizationEndpoint = "authorization_endpoint"
            case tokenEndpoint = "token_endpoint"
            case userinfoEndpoint = "userinfo_endpoint"
            case jwksUri = "jwks_uri"
            case revocationEndpoint = "revocation_endpoint"
            case endSessionEndpoint = "end_session_endpoint"
            case grantTypesSupported = "grant_types_supported"
            case codeChallengeMethodsSupported = "code_challenge_methods_supported"
            case scopesSupported = "scopes_supported"
        }
    }

    /// `POST /oauth/token`: a code or a refresh token traded in (`refreshToken` is a new one each
    /// time: keep only the latest), or a token exchange for one module (`issuedTokenType` set and
    /// `accessToken` is that module's five-minute OwnWing token).
    public struct TokenResponse: Decodable, Sendable, Equatable {
        public let accessToken: String
        public let tokenType: String
        public let expiresIn: Int
        public let idToken: String?
        public let refreshToken: String?
        public let scope: String?
        public let issuedTokenType: String?

        enum CodingKeys: String, CodingKey {
            case accessToken = "access_token"
            case tokenType = "token_type"
            case expiresIn = "expires_in"
            case idToken = "id_token"
            case refreshToken = "refresh_token"
            case scope
            case issuedTokenType = "issued_token_type"
        }
    }

    /// An OAuth error (RFC 6749 §5.2). `invalid_grant` on a refresh: the session is over (signed out
    /// on the web, or a copied token was caught); sign in again.
    public struct OAuthError: Decodable, Error, LocalizedError, Sendable, Equatable {
        public let error: String
        public let errorDescription: String?

        enum CodingKeys: String, CodingKey {
            case error
            case errorDescription = "error_description"
        }

        public var isSignedOut: Bool { error == "invalid_grant" }
        public var isDenied: Bool { error == "access_denied" }
    }

    /// One challenge of a sign-in flow (`POST /api/flows/<slug>`): answer `stage`, show what it
    /// carries. `done` in the native flow carries the authorization code for `/oauth/token`.
    public struct FlowChallenge: Decodable, Sendable, Equatable {
        public enum Stage: String, Decodable, Sendable {
            case identification, passcode, passkey, totp, bio, done, unknown
            public init(from decoder: Decoder) throws {
                self = Stage(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
            }
        }

        public let id: String
        public let flow: String
        public let stage: Stage
        /// identification: a passkey may be used instead (web only)
        public let passkey: Bool?
        /// passcode: the username it is for
        public let username: String?
        /// done (native): the code and the address it is bound to
        public let code: String?
        public let redirectUri: String?
        public let user: Person?
        /// bio (step-up): what the phone's key signs (UTF-8), and for whom
        public let challenge: String?
        public let message: String?
        public let audience: String?
        /// done (step-up): the 60-second OwnWing token with `acr` and a fresh `auth_time`
        public let token: String?
        public let expiresIn: Int?
        public let acr: String?
    }

    /// An application registered at OwnWing ID, as admins see it (`/api/admin/apps`).
    public struct Application: Decodable, Sendable, Equatable, Identifiable {
        public let id: String
        public let name: String
        /// "web", "native" or "proxy"
        public let kind: String
        public let redirectUris: [String]
        public let postLogoutUris: [String]
        /// "none" (PKCE only) or "secret"
        public let clientAuth: String
        public let hasSecret: Bool
        public let idTokenSeconds: Int
        public let accessTokenSeconds: Int
        public let refreshIdleDays: Int
        public let refreshMaxDays: Int
        /// "implicit" or "explicit"
        public let consent: String
        public let multiUser: Bool
        public let eventsUrl: String?
        public let sessionLogout: Bool
        public let enabled: Bool
        /// people who can use it (web, proxy), or signed-in devices (the phone app)
        public let people: Int
        /// "proxy" (a protected site behind Nginx Proxy Manager): its host, who may open it, and the
        /// snippet its proxy host needs
        public let host: String?
        public let allow: Allow?
        public let npmSnippet: String?
        /// when an admin last changed it (ms)
        public let updatedAt: Double?
        /// named in the configuration or a manifest: a protected site that can't be removed here
        public let builtin: Bool?
        /// what its scopes let people do, in the app's own words
        public let scopes: [Scope]?
        public struct Allow: Codable, Sendable, Equatable {
            public var admins: Bool
            public var groups: [String]
            public var people: [String]
            public init(admins: Bool, groups: [String], people: [String]) { self.admins = admins; self.groups = groups; self.people = people }
        }
        public struct Scope: Decodable, Sendable, Equatable { public let id: String; public let label: String }
    }

    /// `POST /api/admin/apps/<id>/secret`: the app as it now is, and its new client secret, shown
    /// once (nil when it was removed).
    public struct ClientSecret: Decodable, Sendable, Equatable {
        public let app: Application?
        public let secret: String?
    }

    /// A group: its members get these app roles on top of their own (`/api/admin/groups`).
    public struct Group: Decodable, Sendable, Equatable, Identifiable {
        public let id: String
        public let name: String
        /// app id → role id
        public let apps: [String: String]
        public let members: [String]
        public let createdAt: Double
    }
}

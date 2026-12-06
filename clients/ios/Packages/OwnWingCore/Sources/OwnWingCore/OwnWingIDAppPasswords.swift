import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// App passwords and the setup profile (packages/contracts/auth/README.md § App passwords): for the sync
/// clients OwnWing doesn't write (the iPhone's own Calendar, Reminders and Contacts, a Mac,
/// Thunderbird). The same routes as the web's Sign-in & security › App passwords; making one, or a
/// setup profile, needs Face ID just now (`confirmed`).
extension OwnWingID {
    /// One app password, as listed (never its letters, which are shown once).
    public struct AppPassword: Decodable, Sendable, Equatable, Identifiable {
        public let id: String
        public let name: String
        /// app id (`calendar`, `reminders`, `contacts`, `files`) → "read" or "write"
        public let apps: [String: String]
        public let createdAt: Double
        public let lastUsedAt: Double?
        public let lastAddress: String?

        /// The apps it opens, in the order every screen shows them.
        public var appIDs: [String] { AppPasswordApps.all.filter { apps[$0] != nil } }
        public func readOnly(_ app: String) -> Bool { apps[app] == "read" }
    }

    /// `GET /api/account/app-passwords`: theirs, newest first, and the apps they may choose.
    public struct AppPasswordList: Decodable, Sendable, Equatable {
        public let passwords: [AppPassword]
        public let apps: [String]
        public let username: String
    }

    /// A new one: its letters, shown this once.
    public struct NewAppPassword: Decodable, Sendable, Equatable {
        public let password: String
        public let username: String
        public let appPassword: AppPassword
    }

    /// A setup profile made: the address Safari opens (once, for five minutes).
    public struct SetupProfile: Decodable, Sendable, Equatable {
        public let url: String
        public let expiresAt: Double
        public let appPassword: AppPassword
    }

    public func appPasswords() async throws -> AppPasswordList {
        try await call("GET", "/api/account/app-passwords", as: AppPasswordList.self)
    }

    /// `apps`: app id → "read" or "write".
    public func createAppPassword(name: String, apps: [String: String], confirmed: Bool) async throws -> NewAppPassword {
        try await call("POST", "/api/account/app-passwords", body: ["name": name, "apps": apps], confirmed: confirmed, as: NewAppPassword.self)
    }

    public func revokeAppPassword(_ id: String) async throws {
        struct R: Decodable { let count: Int }
        _ = try await call("DELETE", "/api/account/app-passwords", body: ["id": id], as: R.self)
    }

    /// Revokes every one of theirs; how many.
    public func revokeAllAppPasswords() async throws -> Int {
        struct R: Decodable { let count: Int }
        return try await call("DELETE", "/api/account/app-passwords", body: ["id": "all"], as: R.self).count
    }

    /// A fresh app password for Calendar, Reminders and Contacts in a profile for this device.
    public func setupProfile(name: String, device: String, confirmed: Bool) async throws -> SetupProfile {
        try await call("POST", "/api/account/app-passwords/profile", body: ["name": name, "device": device], confirmed: confirmed, as: SetupProfile.self)
    }
}

/// The apps an app password can open, in order.
public enum AppPasswordApps {
    public static let all = ["calendar", "reminders", "contacts", "files"]
    /// The ones a setup profile carries.
    public static let profile = ["calendar", "reminders", "contacts"]
}

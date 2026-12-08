import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// Connected agents (packages/contracts/auth/README.md § Coding agents): the coding agents (Claude Code, any
/// MCP client) that use this person's apps through OwnWing's MCP server. The same routes as the web's
/// Sign-in & security › Connected agents; changing what one may do needs Face ID just now
/// (`confirmed`); disconnecting doesn't.
extension OwnWingID {
    /// What an agent did last, as an app or the gateway recorded it.
    public struct AgentAction: Decodable, Sendable, Equatable {
        public let at: Double
        public let app: String
        public let tool: String
        public let targets: [String]?
        public let result: String
    }

    /// One connected agent.
    public struct Agent: Decodable, Sendable, Equatable, Identifiable {
        public let id: String
        public let name: String
        /// where it runs: its loopback host ("127.0.0.1") or its own scheme ("cursor:")
        public let host: String
        public let loopback: Bool?
        /// it signs in through OwnWing's code page: it runs on another computer than the browser
        public let remote: Bool?
        public let clientUri: String?
        /// app id → "read" or "write"
        public let apps: [String: String]
        public let admin: Bool
        /// what its tokens carry: `mcp`, `<app>:read` / `<app>:write`, `id:admin`
        public let scopes: [String]
        public let createdAt: Double
        public let connectedAt: Double?
        public let lastUsedAt: Double?
        public let lastAction: AgentAction?

        public func readOnly(_ app: String) -> Bool { apps[app] == "read" }
    }

    /// An app a person may give an agent (the apps they can open, extensions included).
    public struct AgentApp: Decodable, Sendable, Equatable, Identifiable {
        public let id: String
        public let name: String
        public let detail: String?
        public let icon: String?
        public let color: String?
    }

    /// `GET /api/account/agents`.
    public struct AgentList: Decodable, Sendable, Equatable {
        public let agents: [Agent]
        public let apps: [AgentApp]
        public let canAdmin: Bool
    }

    public func agents() async throws -> AgentList {
        try await call("GET", "/api/account/agents", as: AgentList.self)
    }

    /// `apps`: app id → "read" or "write" (an app left out is off).
    public func setAgent(_ id: String, apps: [String: String], admin: Bool, confirmed: Bool) async throws -> Agent {
        struct R: Decodable { let agent: Agent }
        return try await call("PATCH", "/api/account/agents/\(id)", body: ["apps": apps, "admin": admin], confirmed: confirmed, as: R.self).agent
    }

    /// Disconnects it: its tokens end at once.
    public func disconnectAgent(_ id: String) async throws {
        struct R: Decodable {}
        _ = try await call("DELETE", "/api/account/agents/\(id)", as: R.self)
    }
}

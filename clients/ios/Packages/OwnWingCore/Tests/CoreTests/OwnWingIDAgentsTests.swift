import XCTest
@testable import OwnWingCore

/// Connected agents (packages/contracts/auth/agents.json, made by OwnWing's `dump_fixtures_agents`): the
/// list with its last action, an edit, and what the consent page and the gateway read.
final class OwnWingIDAgentsTests: XCTestCase {
    struct Envelope<T: Decodable>: Decodable { let data: T }
    struct Edited: Decodable { let agent: OwnWingID.Agent }
    struct Consent: Decodable { let agent: OwnWingID.Agent; let apps: [OwnWingID.AgentApp]; let canAdmin: Bool; let connected: Bool }
    struct Registered: Decodable { let client_id: String; let token_endpoint_auth_method: String; let redirect_uris: [String] }
    struct Act: Decodable { let sub: String; let name: String }
    struct Introspected: Decodable { let active: Bool; let sub: String; let scope: String; let aud: String; let act: Act }
    struct All: Decodable {
        let register: Registered
        let consent: Envelope<Consent>
        let list: Envelope<OwnWingID.AgentList>
        let edited: Envelope<Edited>
        let introspect: Introspected
    }

    func testAgentsDecode() throws {
        let a = try JSONDecoder().decode(All.self, from: Fixtures.data("auth", "agents.json"))
        XCTAssertTrue(a.register.client_id.hasPrefix("ag_"))
        XCTAssertEqual(a.register.token_endpoint_auth_method, "none")

        let pending = a.consent.data
        XCTAssertFalse(pending.connected)
        XCTAssertTrue(pending.agent.scopes == ["mcp"] && pending.agent.apps.isEmpty)
        XCTAssertEqual(pending.agent.host, "127.0.0.1")
        XCTAssertEqual(pending.agent.loopback, true)
        XCTAssertEqual(pending.agent.remote, false)
        XCTAssertTrue(pending.canAdmin)
        XCTAssertEqual(pending.apps.map(\.id), ["photos", "notes", "calendar", "reminders", "contacts", "sample-notes"])

        let list = a.list.data
        XCTAssertEqual(list.agents.count, 1)
        let agent = try XCTUnwrap(list.agents.first)
        XCTAssertEqual(agent.name, "Claude Code")
        XCTAssertEqual(agent.scopes, ["mcp", "photos:write", "sample-notes:read", "id:admin"])
        XCTAssertTrue(agent.readOnly("sample-notes"))
        XCTAssertFalse(agent.readOnly("photos"))
        XCTAssertTrue(agent.admin)
        XCTAssertNotNil(agent.connectedAt)
        XCTAssertEqual(agent.lastAction?.tool, "create_album")
        XCTAssertEqual(agent.lastAction?.app, "photos")
        XCTAssertEqual(agent.lastAction?.targets ?? [], ["album:42"])

        XCTAssertEqual(a.edited.data.agent.scopes, ["mcp", "photos:read"])
        XCTAssertFalse(a.edited.data.agent.admin)

        XCTAssertTrue(a.introspect.active)
        XCTAssertEqual(a.introspect.aud, "https://mcp.example.com")
        XCTAssertEqual(a.introspect.act.sub, "agent:\(agent.id)")
    }
}

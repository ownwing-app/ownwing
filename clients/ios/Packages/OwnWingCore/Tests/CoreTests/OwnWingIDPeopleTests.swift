import XCTest
@testable import OwnWingCore

/// The people manager and account activity on the phone decode what OwnWing ID sends
/// (packages/contracts/auth/{people,catalog,activity}.json, made by the real server) and word it as the web does.
final class OwnWingIDPeopleTests: XCTestCase {
    struct Envelope<T: Decodable>: Decodable { let data: T }

    func testPeopleFixtureDecodes() throws {
        struct R: Decodable { let people: [OwnWingID.AdminPerson] }
        let people = try JSONDecoder().decode(Envelope<R>.self, from: Fixtures.data("auth", "people.json")).data.people
        let owner = try XCTUnwrap(people.first { $0.owner })
        XCTAssertFalse(owner.username.isEmpty)
        XCTAssertEqual([owner.kind, owner.status], ["admin", "active"])
        XCTAssertTrue(owner.hasPasscode)
        let sara = try XCTUnwrap(people.first { $0.username == "sam" })
        XCTAssertEqual(sara.status, "invited")
        XCTAssertEqual(sara.apps["photos"], "photos.library")
        XCTAssertEqual(sara.setup?.purpose, "invite")
        XCTAssertFalse(sara.hasPasscode)
        XCTAssertEqual(people.first { $0.username == "robin" }?.kind, "child")
    }

    func testCatalogFixtureDecodes() throws {
        let c = try JSONDecoder().decode(Envelope<OwnWingID.Catalog>.self, from: Fixtures.data("auth", "catalog.json")).data
        XCTAssertEqual(Set(c.apps.map(\.id)), ["sample-notes", "photos", "files"])
        XCTAssertFalse(c.roles(for: "photos").isEmpty)
        XCTAssertTrue(c.roles.allSatisfy { r in c.apps.contains { $0.id == r.app } })
        // an extension's (Sample Notes, the fixtures' fictional one): an admin-only role
        let sample = try XCTUnwrap(c.apps.first { $0.id == "sample-notes" })
        XCTAssertTrue(sample.scopes.contains { $0.id == "export" && $0.adminOnly })
        XCTAssertFalse(sample.scopes.contains { $0.id == "view" && $0.adminOnly })
    }

    func testActivityIsWordedLikeTheWeb() throws {
        struct R: Decodable { let events: [OwnWingID.AuditEvent] }
        let events = try JSONDecoder().decode(Envelope<R>.self, from: Fixtures.data("auth", "activity.json")).data.events
        let names = ["owner": "You"]
        let texts = events.map { OwnWingID.describe($0, names: names, unknown: "Someone").text }
        XCTAssertTrue(texts.contains("You set up OwnWing"))
        XCTAssertTrue(texts.contains("You signed in with a passcode"))
        XCTAssertTrue(texts.contains("You invited Someone"))
        // the wording rules the web's `describe` follows
        let failed = OwnWingID.AuditEvent(at: 0, event: "signin.failed", actor: nil, subject: "owner", ip: nil, detail: nil)
        XCTAssertEqual(OwnWingID.describe(failed, names: names).text, "A wrong passcode for your account")
        let reset = OwnWingID.AuditEvent(at: 0, event: "admin.reset", actor: "owner", subject: "u_x", ip: nil, detail: ["signOutEverywhere": .flag(true)])
        XCTAssertEqual(OwnWingID.describe(reset, names: ["owner": "You", "u_x": "Sara"]).text, "You made a new sign-in link for Sara and signed them out everywhere")
        XCTAssertEqual(OwnWingID.describe(reset, names: [:]).tone, .admin)
    }
}

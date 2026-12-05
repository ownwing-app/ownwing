import XCTest
@testable import OwnWingCore

/// App passwords (packages/contracts/auth/app-passwords.json, made by OwnWing ID's `dump_fixtures_app_passwords`):
/// the list, a new one shown once, a setup profile, and the apps' internal check.
final class OwnWingIDAppPasswordsTests: XCTestCase {
    struct Envelope<T: Decodable>: Decodable { let data: T }
    struct Verified: Decodable { let sub: String; let username: String; let scopes: [String] }
    struct Refused: Decodable { let error: String; let retryAfter: Int? }
    struct Verify: Decodable { let ok: Verified; let invalid: Refused; let limited: Refused }
    struct Count: Decodable { let count: Int }
    struct All: Decodable {
        let list: Envelope<OwnWingID.AppPasswordList>
        let created: Envelope<OwnWingID.NewAppPassword>
        let profile: Envelope<OwnWingID.SetupProfile>
        let revoked: Envelope<Count>
        let verify: Verify
    }

    func testAppPasswordsDecode() throws {
        let a = try JSONDecoder().decode(All.self, from: Fixtures.data("auth", "app-passwords.json"))
        let list = a.list.data
        XCTAssertEqual(list.apps, ["calendar", "reminders", "contacts"])
        XCTAssertEqual(list.passwords.count, 2)
        let phone = try XCTUnwrap(list.passwords.first { $0.id == a.created.data.appPassword.id })
        XCTAssertEqual(phone.appIDs, ["calendar", "reminders", "contacts"])
        XCTAssertTrue(phone.readOnly("reminders"))
        XCTAssertFalse(phone.readOnly("calendar"))
        XCTAssertEqual(phone.lastAddress, "192.0.2.7")
        XCTAssertNotNil(phone.lastUsedAt)
        XCTAssertNil(list.passwords.first { $0.id != phone.id }?.lastUsedAt)

        let made = a.created.data
        XCTAssertEqual(made.password.split(separator: "-").map(\.count), [4, 4, 4, 4])
        XCTAssertEqual(made.username, list.username)

        let profile = a.profile.data
        XCTAssertTrue(profile.url.contains("/api/account/app-passwords/profile/"))
        XCTAssertEqual(profile.appPassword.apps, ["calendar": "write", "reminders": "write", "contacts": "write"])
        XCTAssertEqual(a.revoked.data.count, 2)

        XCTAssertEqual(a.verify.ok.scopes, ["calendar:write"])
        XCTAssertEqual(a.verify.ok.username, list.username)
        XCTAssertEqual(a.verify.invalid.error, "invalid")
        XCTAssertEqual(a.verify.limited.error, "rate_limited")
        XCTAssertGreaterThan(a.verify.limited.retryAfter ?? 0, 0)
        XCTAssertEqual(AppPasswordApps.profile, Array(AppPasswordApps.all.prefix(3)))
    }
}

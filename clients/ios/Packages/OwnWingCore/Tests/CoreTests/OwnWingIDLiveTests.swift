import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import OwnWingCore

/// The phone's OwnWing ID client against a real OwnWing ID (skipped unless `OWNWING_ID_LIVE_URL` is
/// set, e.g. a local `ownwing-id`; `OWNWING_ID_LIVE_USERNAME` (default `owner`) / `OWNWING_ID_LIVE_PASSCODE`). Signs in with the
/// native flow, exchanges, refreshes, reads the account, steps up with the passcode, and catches a
/// copied refresh token.
final class OwnWingIDLiveTests: XCTestCase {
    func testAgainstARealServer() async throws {
        let env = ProcessInfo.processInfo.environment
        guard let raw = env["OWNWING_ID_LIVE_URL"], let url = URL(string: raw), let passcode = env["OWNWING_ID_LIVE_PASSCODE"] else {
            throw XCTSkip("set OWNWING_ID_LIVE_URL and OWNWING_ID_LIVE_PASSCODE")
        }
        let store = MemoryCredentialStore([:])
        let id = OwnWingID(baseURL: url, store: store)
        try await id.signIn(username: env["OWNWING_ID_LIVE_USERNAME"] ?? "owner", passcode: passcode, deviceName: "Live test", deviceKind: "iphone")
        let first = await id.credential
        XCTAssertTrue(first?.hasPrefix("hrt_") ?? false)
        let token = try await id.token(for: .photos)
        XCTAssertEqual(token.split(separator: ".").count, 3)
        let account = try await id.account(unlock: "faceid")
        XCTAssertEqual(account.this?.unlock, "faceid")
        // a relaunch: the access token is gone, the refresh token rotates
        let again = OwnWingID(baseURL: url, store: store)
        _ = try await again.token(for: .photos)
        let second = await again.credential
        XCTAssertNotEqual(second, first)
        try await again.verify(passcode: passcode)
        let stepUp = try await again.stepUp(audience: OwnWingID.ownwingAudience, passcode: passcode)
        XCTAssertEqual(stepUp.split(separator: ".").count, 3)
        // a copy of the old refresh token, within 30 s: taken as a retry (a phone that lost the answer)…
        let thief = OwnWingID(baseURL: url, store: MemoryCredentialStore([OwnWingID.credentialKey: .bearer(first!)]))
        _ = try await thief.token(for: .photos)
        // …so the phone's own token is now a spent one: reuse. The session ends, for both copies.
        let relaunch = OwnWingID(baseURL: url, store: store)
        do { _ = try await relaunch.token(for: .photos); XCTFail("reuse") } catch let e as APIError { XCTAssertTrue(e.isUnauthorized) }
        do { _ = try await thief.token(for: .photos); XCTFail("the copy is out too") } catch let e as APIError { XCTAssertTrue(e.isUnauthorized) }
        let out = await relaunch.isSignedIn
        XCTAssertFalse(out)
    }
}

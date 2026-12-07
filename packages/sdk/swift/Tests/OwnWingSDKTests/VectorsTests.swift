import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import XCTest
@testable import OwnWingSDK

/// packages/contracts/auth/vectors.json: every implementation runs them.
final class VectorsTests: XCTestCase {
    struct Case: Decodable { let name: String; let token: String; let audience: String; let nonce: String?; let now: Int64; let valid: Bool }
    struct Vectors: Decodable { let issuer: String; let publicKey: String; let cases: [Case]; let events: [Case] }

    let v: Vectors = {
        let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../../contracts/auth/vectors.json")
        return try! JSONDecoder().decode(Vectors.self, from: Data(contentsOf: url))
    }()

    func check(_ c: Case, spent: SpentTokenIDs = SpentTokenIDs()) throws -> OwnWingToken.Claims {
        try OwnWingToken.verify(c.token, publicKey: v.publicKey, issuer: v.issuer, audience: c.audience, nonce: c.nonce, now: c.now, spent: spent)
    }

    func find(_ name: String) -> Case { v.cases.first { $0.name == name }! }

    func testSignInTokens() {
        XCTAssertGreaterThan(v.cases.count, 20)
        for c in v.cases {
            let r = Result { try check(c) }
            XCTAssertEqual((try? r.get()) != nil, c.valid, "\(c.name): \(r)")
        }
    }

    func testEvents() throws {
        for e in v.events {
            let spent = SpentTokenIDs()
            let r = Result { try OwnWingEvent.verify(e.token, publicKey: v.publicKey, issuer: v.issuer, audience: e.audience, now: e.now, spent: spent) }
            XCTAssertEqual((try? r.get()) != nil, e.valid, "\(e.name): \(r)")
            guard let event = try? r.get() else { continue }
            switch e.name {
            case "revoke": XCTAssertEqual(event, .revoke(sub: "u_abcdefgh23"))
            default: XCTAssertEqual(event, .prefs(sub: "u_abcdefgh23", theme: "dark"))
            }
            XCTAssertThrowsError(try OwnWingEvent.verify(e.token, publicKey: v.publicKey, issuer: v.issuer, audience: e.audience, now: e.now, spent: spent), "single use")
        }
    }

    func testSingleUseScopesAndDecode() throws {
        let spent = SpentTokenIDs()
        let web = find("web token, right nonce")
        _ = try check(web, spent: spent)
        XCTAssertThrowsError(try check(web, spent: spent)) { XCTAssertEqual($0 as? OwnWingToken.Refusal, .replayed) }

        let themed = try check(find("member with a theme"))
        XCTAssertEqual(themed.theme, "dark")
        XCTAssertTrue(themed.can("library"))
        XCTAssertFalse(themed.can("purge"))
        // decoding without the key gives the same claims (for display on the phone)
        XCTAssertEqual(try OwnWingToken.decode(find("member with a theme").token), themed)
        XCTAssertThrowsError(try OwnWingToken.decode("not.a-token"))
    }

    func testStepUp() throws {
        let c = find("step-up token (acr, fresh auth_time)")
        let claims = try check(c)
        XCTAssertTrue(StepUp.isFresh(claims, now: c.now))
        XCTAssertTrue(StepUp.isFresh(claims, now: c.now, sessionSub: claims.sub))
        XCTAssertFalse(StepUp.isFresh(claims, now: c.now, sessionSub: "u_zzzzzzzzzz"))
        XCTAssertFalse(StepUp.isFresh(claims, now: claims.authTime + 61))
        let device = try check(find("device token"))
        XCTAssertFalse(StepUp.isFresh(device, now: device.iat), "no acr, never fresh")

        XCTAssertEqual(StepUp.message(challenge: "c", deviceID: "d_1", audience: "pomodoro"), "ownwing-stepup:v1\nc\nd_1\npomodoro")
        var req = URLRequest(url: URL(string: "https://pomodoro.example.com/api/danger")!)
        req.setStepUp("tok")
        XCTAssertEqual(req.value(forHTTPHeaderField: "X-OwnWing-Step-Up"), "tok")

        let ex = try OwnWingExchange.request(base: URL(string: "https://pomodoro.example.com")!, ownwingToken: "t", deviceName: "Sam's iPhone")
        XCTAssertEqual(ex.url?.absoluteString, "https://pomodoro.example.com/api/auth/phone")
        XCTAssertEqual(ex.httpMethod, "POST")
        XCTAssertEqual(String(data: ex.httpBody!, encoding: .utf8), #"{"deviceName":"Sam's iPhone","token":"t"}"#)
    }

    func testBase64URL() {
        XCTAssertEqual(Base64URL.decode("-__-AA"), Data([0xfb, 0xff, 0xfe, 0x00]))
        XCTAssertNil(Base64URL.decode("AA=="), "padding is refused")
        XCTAssertNil(Base64URL.decode("AB"), "non-canonical")
    }
}

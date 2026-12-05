import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import OwnWingCore

/// OwnWing ID (tools/agent/design/sso.md): the phone decodes what the real server answers
/// (packages/contracts/auth/{openid-configuration,token,flow,applications,groups,app-secret,totp}.json, made by its
/// `dump_fixtures` test) and asks for the two-step code when a passcode sign-in needs it.
final class OwnWingIDOIDCTests: XCTestCase {
    struct Envelope<T: Decodable>: Decodable { let data: T }

    func testDiscoveryDecodes() throws {
        let c = try JSONDecoder().decode(OwnWingID.OIDCConfiguration.self, from: Fixtures.data("auth", "openid-configuration.json"))
        XCTAssertTrue(c.issuer.hasPrefix("https://"))
        XCTAssertEqual(c.tokenEndpoint, c.issuer + "/oauth/token")
        XCTAssertTrue(OwnWingID.isOwnWingID(c), "the first launch takes this server")
        XCTAssertEqual(c.codeChallengeMethodsSupported, ["S256"])
        XCTAssertTrue(c.grantTypesSupported.contains("urn:ietf:params:oauth:grant-type:token-exchange"))
        XCTAssertTrue(c.scopesSupported.contains("offline_access"))
    }

    func testTokensDecode() throws {
        struct All: Decodable { let code: OwnWingID.TokenResponse; let exchange: OwnWingID.TokenResponse; let denied: OwnWingID.OAuthError; let error: OwnWingID.OAuthError }
        let t = try JSONDecoder().decode(All.self, from: Fixtures.data("auth", "token.json"))
        XCTAssertEqual(t.code.tokenType, "Bearer")
        XCTAssertTrue(t.code.accessToken.hasPrefix("hat_"))
        XCTAssertTrue(t.code.refreshToken?.hasPrefix("hrt_") ?? false)
        XCTAssertEqual(t.code.scope, "openid offline_access")
        XCTAssertNotNil(t.code.idToken)
        // a module's OwnWing token by exchange: five minutes, no refresh token
        XCTAssertEqual(t.exchange.issuedTokenType, "urn:ietf:params:oauth:token-type:jwt")
        XCTAssertEqual(t.exchange.expiresIn, 300)
        XCTAssertNil(t.exchange.refreshToken)
        XCTAssertTrue(t.denied.isDenied)
        XCTAssertTrue(t.denied.errorDescription?.hasPrefix("You don't have this app.") ?? false, "the server's own words")
        XCTAssertTrue(t.error.isSignedOut)
    }

    func testNativeFlowDecodes() throws {
        struct Answer: Decodable { let ok: Bool; let data: OwnWingID.FlowChallenge?; let error: String?; let mfa: String? }
        struct Flow: Decodable { let identification: Answer; let passcode: Answer; let totp: Answer; let wrongCode: Answer; let done: Answer }
        let f = try JSONDecoder().decode(Flow.self, from: Fixtures.data("auth", "flow.json"))
        XCTAssertEqual(f.identification.data?.stage, .identification)
        XCTAssertEqual(f.identification.data?.flow, "native")
        XCTAssertEqual(f.identification.data?.passkey, false)
        XCTAssertEqual(f.passcode.data?.stage, .passcode)
        XCTAssertEqual(f.passcode.data?.username, "sam")
        XCTAssertEqual(f.totp.data?.stage, .totp)
        XCTAssertEqual(f.wrongCode.mfa, "totp")
        XCTAssertFalse(f.wrongCode.ok)
        let done = try XCTUnwrap(f.done.data)
        XCTAssertEqual(done.stage, .done)
        XCTAssertTrue(done.code?.hasPrefix("hac_") ?? false)
        XCTAssertEqual(done.redirectUri, "ownwing://auth/callback")
        XCTAssertEqual(done.user?.username, "sam")
        // every answer of one flow carries its id
        XCTAssertEqual(Set([f.identification, f.passcode, f.totp, f.done].compactMap { $0.data?.id }).count, 1)
    }

    func testApplicationsAndGroupsDecode() throws {
        struct A: Decodable { let apps: [OwnWingID.Application] }
        let apps = try JSONDecoder().decode(Envelope<A>.self, from: Fixtures.data("auth", "applications.json")).data.apps
        let phone = try XCTUnwrap(apps.first { $0.id == "ownwing-ios" })
        XCTAssertEqual(phone.kind, "native")
        XCTAssertEqual(phone.refreshMaxDays, 180)
        let photos = try XCTUnwrap(apps.first { $0.id == "photos" })
        XCTAssertEqual(photos.redirectUris.count, 1)
        XCTAssertTrue(photos.redirectUris.first?.hasSuffix("/auth/callback") ?? false)
        XCTAssertTrue(photos.enabled && photos.multiUser)
        XCTAssertFalse(photos.hasSecret)
        XCTAssertLessThanOrEqual(photos.idTokenSeconds, 300)
        XCTAssertNil(photos.host)
        // a protected site behind NPM (the outpost)
        let uptime = try XCTUnwrap(apps.first { $0.id == "status" })
        XCTAssertEqual(uptime.kind, "proxy")
        let host = try XCTUnwrap(uptime.host)
        XCTAssertEqual(uptime.allow?.admins, true)
        XCTAssertTrue(uptime.npmSnippet?.contains("auth_request /.ownwing-auth/check;") ?? false)
        XCTAssertEqual(uptime.redirectUris, ["https://\(host)/.ownwing-auth/callback"])
        // what the application and site pages show: when it changed, its scopes, whether it's built in
        XCTAssertNotNil(photos.updatedAt)
        XCTAssertEqual(photos.builtin, true)
        XCTAssertTrue(photos.scopes?.contains { $0.id == "library" } ?? false)
        struct G: Decodable { let groups: [OwnWingID.Group] }
        let groups = try JSONDecoder().decode(Envelope<G>.self, from: Fixtures.data("auth", "groups.json")).data.groups
        XCTAssertEqual(groups.first?.name, "Family")
        XCTAssertEqual(groups.first?.apps["photos"], "photos.library")
        XCTAssertEqual(groups.first?.members.count, 1)
    }

    /// A client secret is shown once, then the app needs it; removing it answers no secret.
    func testClientSecretDecodes() throws {
        struct S: Decodable { let given: Envelope<OwnWingID.ClientSecret>; let removed: Envelope<OwnWingID.ClientSecret> }
        let s = try JSONDecoder().decode(S.self, from: Fixtures.data("auth", "app-secret.json"))
        XCTAssertTrue(s.given.data.secret?.isEmpty == false)
        XCTAssertEqual(s.given.data.app?.hasSecret, true)
        XCTAssertEqual(s.given.data.app?.clientAuth, "secret")
        XCTAssertNil(s.removed.data.secret)
        XCTAssertEqual(s.removed.data.app?.hasSecret, false)
    }

    /// Turning on two-step codes on the phone: the key, its otpauth link, then the first code.
    func testTwoStepSetupDecodes() throws {
        struct On: Decodable { let enabled: Bool }
        struct T: Decodable { let begin: Envelope<OwnWingID.TwoStepSetup>; let confirm: Envelope<On>; let status: Envelope<On> }
        let t = try JSONDecoder().decode(T.self, from: Fixtures.data("auth", "totp.json"))
        let setup = t.begin.data
        XCTAssertTrue(setup.uri.hasPrefix("otpauth://totp/OwnWing:"))
        XCTAssertTrue(setup.uri.contains("secret=\(setup.secret)"))
        XCTAssertEqual(setup.groupedSecret.replacingOccurrences(of: " ", with: ""), setup.secret)
        XCTAssertEqual(setup.groupedSecret.split(separator: " ").first?.count, 4)
        XCTAssertTrue(t.confirm.data.enabled)
        XCTAssertTrue(t.status.data.enabled)
    }

    func testCatalogSaysWhatNewAccountsGet() throws {
        let c = try JSONDecoder().decode(Envelope<OwnWingID.Catalog>.self, from: Fixtures.data("auth", "catalog.json")).data
        let photos = try XCTUnwrap(c.apps.first { $0.id == "photos" })
        XCTAssertEqual(photos.defaults?["child"], "photos.child")
        XCTAssertTrue(c.roles.contains { $0.id == photos.defaults?["member"] })
    }

    func testTwoStepCodesGroupsAndStepUpOnTheAccountAndPeople() throws {
        let a = try JSONDecoder().decode(Envelope<OwnWingID.Account>.self, from: Fixtures.data("auth", "account.json")).data
        XCTAssertEqual(a.mfa, false)
        XCTAssertEqual(a.locale, "fr")
        XCTAssertEqual(a.this?.stepUp, true)
        struct P: Decodable { let people: [OwnWingID.AdminPerson] }
        let people = try JSONDecoder().decode(Envelope<P>.self, from: Fixtures.data("auth", "people.json")).data.people
        XCTAssertEqual(people.first { $0.owner }?.mfa, true)
        XCTAssertEqual(people.first { $0.username == "sam" }?.groups, ["g_family01"])
    }

    func testActivityOfSignInsAndAppsIsWordedLikeTheWeb() {
        let names = ["owner": "You", "u_x": "Sara"]
        let e = { (event: String, actor: String?, subject: String?, detail: [String: OwnWingID.Scalar]?) in OwnWingID.AuditEvent(at: 0, event: event, actor: actor, subject: subject, ip: nil, detail: detail) }
        XCTAssertEqual(OwnWingID.describe(e("signin.locked", nil, "owner", ["seconds": .number(240)]), names: names).text, "Your account was locked for 4 min after wrong tries")
        XCTAssertEqual(OwnWingID.describe(e("signin.failed", nil, "u_x", ["method": .text("totp")]), names: names).text, "A wrong code for Sara")
        XCTAssertEqual(OwnWingID.describe(e("account.totp.on", "owner", nil, nil), names: names).text, "You turned on two-step codes")
        XCTAssertEqual(OwnWingID.describe(e("token.reuse", nil, "u_x", nil), names: names).text, "A copied sign-in was caught for Sara; that device was signed out")
        XCTAssertEqual(OwnWingID.describe(e("admin.app", "owner", "photos", nil), names: names).text, "You changed Photos")
        XCTAssertEqual(OwnWingID.describe(e("admin.group", "owner", "g_1", ["name": .text("Family")]), names: names).tone, .admin)
        XCTAssertEqual(OwnWingID.describe(e("app.signin", "u_x", nil, ["app": .text("files")]), names: names).text, "Sara opened Files")
        XCTAssertEqual(OwnWingID.describe(e("stepup", "owner", nil, ["method": .text("bio")]), names: names).text, "You confirmed with quick sign-in on a phone")
        XCTAssertEqual(OwnWingID.describe(e("stepup.failed", "u_x", nil, nil), names: names).text, "A quick sign-in confirmation from Sara's phone was refused")
        XCTAssertEqual(OwnWingID.describe(e("site.signin", "u_x", "uptime", ["host": .text("uptime.example.com")]), names: names).text, "Sara opened the protected site uptime.example.com")
    }

    // MARK: two-step codes on the phone's passcode sign-in

    /// The real server's token answers (packages/contracts/auth/token.json).
    static func tokenAnswers() throws -> (code: Data, exchange: Data, denied: Data, error: Data) {
        let all = try JSONSerialization.jsonObject(with: Fixtures.data("auth", "token.json")) as! [String: Any]
        let d = { (k: String) in try JSONSerialization.data(withJSONObject: all[k]!) }
        return (try d("code"), try d("exchange"), try d("denied"), try d("error"))
    }

    /// OwnWing ID: every grant answers as the real one did (`token.json`).
    static func server() throws -> @Sendable (String, [String: String]) -> (Int, Data) {
        let t = try tokenAnswers()
        return { path, form in
            if path == "/oauth/revoke" { return (200, Data("{}".utf8)) }
            switch form["grant_type"] {
            case "urn:ietf:params:oauth:grant-type:token-exchange": return (200, t.exchange)
            default: return (200, t.code)
            }
        }
    }

    /// `credential`: the refresh token the keychain holds (nil: signed out).
    func ownwingID(signedIn: Bool = false, credential: String? = nil, server: (@Sendable (String, [String: String]) -> (Int, Data))? = nil) -> OwnWingID {
        let config = APIClient.configuration()
        config.protocolClasses = [OwnWingIDStub.self]
        let handler = server ?? (try? Self.server())
        OwnWingIDStub.lock.withLock { OwnWingIDStub.bodies = []; OwnWingIDStub.headers = []; OwnWingIDStub.queue = []; OwnWingIDStub.forms = []; OwnWingIDStub.oauth = handler }
        let cred = credential ?? (signedIn ? "hrt_abcdefghijkl_\(String(repeating: "x", count: 43))" : nil)
        return OwnWingID(baseURL: URL(string: "https://auth.test")!, store: MemoryCredentialStore(cred.map { [OwnWingID.credentialKey: .bearer($0)] } ?? [:]), session: URLSession(configuration: config))
    }

    var forms: [(path: String, form: [String: String])] { OwnWingIDStub.lock.withLock { OwnWingIDStub.forms } }

    // MARK: step-up

    /// The real server's step-up answers, one by one.
    func stepUpFixture() throws -> (bio: Data, passcode: Data, done: Data, token: String) {
        let all = try JSONSerialization.jsonObject(with: Fixtures.data("auth", "stepup.json")) as! [String: Any]
        let d = { (k: String) in try JSONSerialization.data(withJSONObject: all[k]!) }
        let token = ((all["done"] as! [String: Any])["data"] as! [String: Any])["token"] as! String
        return (try d("bio"), try d("passcode"), try d("done"), token)
    }

    func testStepUpFixtureDecodes() throws {
        struct Answer: Decodable { let data: OwnWingID.FlowChallenge }
        struct S: Decodable { let bio: Answer; let passcode: Answer; let done: Answer }
        let s = try JSONDecoder().decode(S.self, from: Fixtures.data("auth", "stepup.json"))
        XCTAssertEqual(s.bio.data.stage, .bio)
        XCTAssertTrue(s.bio.data.message?.hasPrefix("ownwing-stepup:v1\n") ?? false)
        XCTAssertEqual(s.bio.data.audience, "sample-notes")
        XCTAssertEqual(s.passcode.data.stage, .passcode)
        XCTAssertEqual(s.done.data.acr, "bio")
        XCTAssertEqual(s.done.data.expiresIn, 60)
        // the token's payload: acr, a fresh auth_time, the phone's session
        let parts = try XCTUnwrap(s.done.data.token).split(separator: ".")
        var b64 = String(parts[1]).replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
        while b64.count % 4 != 0 { b64 += "=" }
        let claims = try JSONSerialization.jsonObject(with: XCTUnwrap(Data(base64Encoded: b64))) as! [String: Any]
        XCTAssertEqual(claims["acr"] as? String, "bio")
        XCTAssertEqual(claims["amr"] as? [String], ["device"])
        XCTAssertEqual(claims["auth_time"] as? Int, claims["iat"] as? Int)
        XCTAssertTrue((claims["sid"] as? String)?.hasPrefix("d_") ?? false)
    }

    func testStepUpSignsTheServersMessage() async throws {
        let f = try stepUpFixture()
        let id = ownwingID(signedIn: true)
        OwnWingIDStub.then(200, f.bio)
        OwnWingIDStub.then(200, f.done)
        let token = try await id.stepUp(audience: "sample-notes") { message in
            XCTAssertTrue(String(decoding: message, as: UTF8.self).hasPrefix("ownwing-stepup:v1\n"))
            return Data([0x30, 0x45, 0xff])
        }
        XCTAssertEqual(token, f.token)
        let (bodies, headers) = OwnWingIDStub.lock.withLock { (OwnWingIDStub.bodies, OwnWingIDStub.headers) }
        XCTAssertEqual(bodies.first?["audience"] as? String, "sample-notes")
        XCTAssertEqual(bodies.last?["stage"] as? String, "bio")
        XCTAssertEqual(bodies.last?["signature"] as? String, "MEX_")
        XCTAssertTrue(headers.first?["Authorization"]?.hasPrefix("Bearer hat_") ?? false, "the access token, after a refresh")
        // no key on this phone: the passcode instead
        OwnWingIDStub.then(200, f.passcode)
        do {
            _ = try await id.stepUp(audience: "sample-notes") { _ in Data() }
            XCTFail("needs the passcode")
        } catch is OwnWingID.StepUpNeedsPasscode {}
    }

    func testAdminChangesCarryAStepUpToken() async throws {
        let f = try stepUpFixture()
        let id = ownwingID(signedIn: true)
        await id.setStepUpSigner { _ in Data([1, 2, 3]) }
        let people = try JSONSerialization.jsonObject(with: Fixtures.data("auth", "people.json")) as! [String: Any]
        let person = ((people["data"] as! [String: Any])["people"] as! [[String: Any]])[1]
        OwnWingIDStub.then(200, f.bio)
        OwnWingIDStub.then(200, f.done)
        OwnWingIDStub.answer(200, String(decoding: try JSONSerialization.data(withJSONObject: ["ok": true, "data": ["person": person]]), as: UTF8.self))
        _ = try await id.pause(person["sub"] as! String, confirmed: true)
        _ = try await id.resume(person["sub"] as! String, confirmed: true)
        let headers = OwnWingIDStub.lock.withLock { OwnWingIDStub.headers }
        // the step-up ran once (two requests), then both changes carried its token
        XCTAssertEqual(headers.count, 4)
        // a header's name is case-blind; Foundation on Linux sends it as X-Ownwing-Step-Up
        let stepUp = { (h: [String: String]) in h.first { $0.key.caseInsensitiveCompare("X-OwnWing-Step-Up") == .orderedSame }?.value }
        XCTAssertEqual(stepUp(headers[2]), f.token)
        XCTAssertEqual(stepUp(headers[3]), f.token, "reused while it lives")
    }

    // MARK: signing in, refreshing, exchanging

    func testPKCEMatchesRFC7636() {
        XCTAssertEqual(PKCE(verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM")
        XCTAssertEqual(OwnWingID.base64url(PKCE.sha256(Data())), "47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU")
        XCTAssertEqual(OwnWingID.base64url(PKCE.sha256(Data(String(repeating: "a", count: 1000).utf8))), "Qe3s5C1j6Nm_UVqbppMuHCDLyfWl0TRkWttdsblzfqM")
        let p = PKCE()
        XCTAssertEqual(p.verifier.count, 43)
        XCTAssertNotEqual(p.verifier, PKCE().verifier)
    }

    /// The native flow's answers, in order (packages/contracts/auth/flow.json).
    func queueNativeFlow(code: Bool) throws {
        let all = try JSONSerialization.jsonObject(with: Fixtures.data("auth", "flow.json")) as! [String: Any]
        for k in ["identification", "passcode", "totp"] + (code ? ["done"] : []) {
            OwnWingIDStub.then(200, try JSONSerialization.data(withJSONObject: all[k]!))
        }
    }

    func testSignInIsTheNativeFlowWithPKCE() async throws {
        let id = ownwingID()
        try queueNativeFlow(code: false)
        do {
            try await id.signIn(username: "sara", passcode: "blue-kite-42", deviceName: "iPhone", deviceKind: "iphone")
            XCTFail("Sara has two-step codes")
        } catch let e as OwnWingID.CodeRequired {
            XCTAssertEqual(e.message, "Enter the 6-digit code from your authenticator app.")
        }
        let signedOut = await id.isSignedIn
        XCTAssertFalse(signedOut)
        // again, with the code
        OwnWingIDStub.lock.withLock { OwnWingIDStub.bodies = [] }
        try queueNativeFlow(code: true)
        try await id.signIn(username: "sara", passcode: "blue-kite-42", deviceName: "iPhone", deviceKind: "iphone", totp: "123 456", stepUpKey: Data([4, 1, 2]))
        let bodies = OwnWingIDStub.lock.withLock { OwnWingIDStub.bodies }
        XCTAssertEqual(bodies[0]["clientId"] as? String, "ownwing-ios")
        XCTAssertEqual(bodies[0]["codeChallengeMethod"] as? String, "S256")
        XCTAssertEqual(bodies[0]["stepUpKey"] as? String, "BAEC")
        XCTAssertEqual(bodies[1]["username"] as? String, "sara")
        XCTAssertEqual(bodies[2]["passcode"] as? String, "blue-kite-42")
        XCTAssertEqual(bodies[3]["code"] as? String, "123456")
        // the code for tokens, with the verifier behind the challenge
        let grant = try XCTUnwrap(forms.last { $0.form["grant_type"] == "authorization_code" }).form
        XCTAssertEqual(grant["client_id"], "ownwing-ios")
        XCTAssertEqual(grant["redirect_uri"], "ownwing://auth/callback")
        XCTAssertEqual(PKCE(verifier: try XCTUnwrap(grant["code_verifier"])).challenge, bodies[0]["codeChallenge"] as? String)
        let signedIn = await id.isSignedIn
        XCTAssertTrue(signedIn)
        let kept = await id.credential
        XCTAssertTrue(kept?.hasPrefix("hrt_") ?? false, "the refresh token, in the keychain")
        // a module's token: the access token exchanged, no refresh needed
        let token = try await id.token(for: .photos)
        XCTAssertTrue(token.hasPrefix("eyJ"))
        let exchange = try XCTUnwrap(forms.last)
        XCTAssertEqual(exchange.form["audience"], "photos")
        XCTAssertTrue(exchange.form["subject_token"]?.hasPrefix("hat_") ?? false)
        XCTAssertEqual(forms.filter { $0.form["grant_type"] == "refresh_token" }.count, 0)
        // signing out gives the refresh token back
        await id.signOut()
        XCTAssertEqual(forms.last?.path, "/oauth/revoke")
        XCTAssertEqual(forms.last?.form["token"], kept)
        let after = await id.isSignedIn
        XCTAssertFalse(after)
    }

    func testOneRefreshAtATime() async throws {
        let id = ownwingID(signedIn: true)
        // after a relaunch: no access token yet; two modules ask at once
        async let a = id.token(for: .photos)
        async let b = id.token(for: .files)
        _ = try await (a, b)
        XCTAssertEqual(forms.filter { $0.form["grant_type"] == "refresh_token" }.count, 1, "two refreshes with one token would look like a copied token")
        XCTAssertEqual(forms.filter { $0.form["grant_type"]?.hasSuffix("token-exchange") == true }.count, 2)
        // the new refresh token replaced the old one
        let kept = await id.credential
        XCTAssertNotEqual(kept, "hrt_abcdefghijkl_\(String(repeating: "x", count: 43))")
    }

    func testARefusedRefreshSignsThePhoneOut() async throws {
        let err = try Self.tokenAnswers().error
        let id = ownwingID(signedIn: true, server: { _, _ in (400, err) })
        do {
            _ = try await id.token(for: .photos)
            XCTFail("signed out")
        } catch let e as APIError {
            XCTAssertTrue(e.isUnauthorized)
        }
        let signedIn = await id.isSignedIn
        XCTAssertFalse(signedIn, "the spent refresh token is dropped")
    }

    func testAnythingButARefreshTokenSignsNothingInAndIsDeleted() async throws {
        // what an older build left in the keychain, and a module's cookies in the wrong slot
        for left in [Credential.bearer("hid_" + String(repeating: "a", count: 43)), .cookies(["dash_session": "x"])] {
            let store = MemoryCredentialStore([OwnWingID.credentialKey: left, ModuleID.photos.rawValue: .bearer("photos-session")])
            XCTAssertFalse(OwnWingID.hasSession(in: store), "launch shows the sign-in screen")
            let id = OwnWingID(baseURL: URL(string: "https://auth.test")!, store: store)
            let signedIn = await id.isSignedIn
            XCTAssertFalse(signedIn)
            do {
                _ = try await id.token(for: .photos)
                XCTFail("nothing to trade")
            } catch let e as APIError {
                XCTAssertTrue(e.isUnauthorized)
            }
            XCTAssertTrue(OwnWingID.clearUnusable(in: store))
            XCTAssertNil(store.load(OwnWingID.credentialKey), "deleted from the keychain")
            XCTAssertFalse(OwnWingID.clearUnusable(in: store), "once")
            XCTAssertNotNil(store.load(ModuleID.photos.rawValue), "module sessions are the app's to sign out")
        }
        let kept = MemoryCredentialStore([OwnWingID.credentialKey: .bearer("hrt_abcdefghijkl_\(String(repeating: "x", count: 43))")])
        XCTAssertFalse(OwnWingID.clearUnusable(in: kept), "a refresh token stays")
        XCTAssertTrue(OwnWingID.hasSession(in: kept))
        XCTAssertFalse(OwnWingID.clearUnusable(in: MemoryCredentialStore()), "nothing to delete")
    }

    func testAMissingUsernameIsNotARefusal() async throws {
        do {
            try await ownwingID().signIn(username: nil, passcode: "kept", deviceName: "iPhone", deviceKind: "iphone")
            XCTFail("needs a username")
        } catch let e as APIError {
            // a refusal would make the sign-in screen forget the passcode kept behind Face ID
            XCTAssertFalse(e.isUnauthorized)
            XCTAssertEqual(e.errorDescription, "Enter your username.")
        }
        XCTAssertTrue(OwnWingIDStub.lock.withLock { OwnWingIDStub.bodies.isEmpty }, "nothing sent")
    }

    func testAWrongPasscodeIsAPlain401() async throws {
        let id = ownwingID()
        let all = try JSONSerialization.jsonObject(with: Fixtures.data("auth", "flow.json")) as! [String: Any]
        OwnWingIDStub.then(200, try JSONSerialization.data(withJSONObject: all["identification"]!))
        OwnWingIDStub.then(200, try JSONSerialization.data(withJSONObject: all["passcode"]!))
        OwnWingIDStub.answer(401, #"{"ok":false,"error":"That username or passcode is not right."}"#)
        do {
            try await id.signIn(username: "sara", passcode: "nope", deviceName: "iPhone", deviceKind: "iphone")
            XCTFail("wrong passcode")
        } catch let e as APIError {
            XCTAssertTrue(e.isUnauthorized)
            XCTAssertEqual(e.errorDescription, "That username or passcode is not right.")
        }
    }
}

/// Answers OwnWing ID requests with a canned body and records what was sent.
final class OwnWingIDStub: URLProtocol, @unchecked Sendable {
    nonisolated(unsafe) static var bodies: [[String: Any]] = []
    nonisolated(unsafe) static var headers: [[String: String]] = []
    nonisolated(unsafe) static var reply: (Int, Data) = (200, Data("{}".utf8))
    /// answered in order before `reply`
    nonisolated(unsafe) static var queue: [(Int, Data)] = []
    /// `/oauth/*` (form bodies): path and form → answer; recorded in `forms`, not `bodies`
    nonisolated(unsafe) static var oauth: (@Sendable (String, [String: String]) -> (Int, Data))?
    nonisolated(unsafe) static var forms: [(path: String, form: [String: String])] = []
    static let lock = NSLock()

    static func answer(_ status: Int, _ body: String) {
        lock.withLock { reply = (status, Data(body.utf8)) }
    }

    static func then(_ status: Int, _ body: Data) {
        lock.withLock { queue.append((status, body)) }
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        var body = request.httpBody
        if body == nil, let s = request.httpBodyStream {
            s.open()
            var d = Data()
            var buf = [UInt8](repeating: 0, count: 4096)
            while s.hasBytesAvailable { let n = s.read(&buf, maxLength: buf.count); if n <= 0 { break }; d.append(buf, count: n) }
            s.close()
            body = d
        }
        let path = request.url!.path
        if path.hasPrefix("/oauth/"), let handler = OwnWingIDStub.lock.withLock({ OwnWingIDStub.oauth }) {
            let raw = body.map { String(decoding: $0, as: UTF8.self) } ?? ""
            var form: [String: String] = [:]
            for pair in raw.split(separator: "&") {
                let kv = pair.split(separator: "=", maxSplits: 1).map { String($0).removingPercentEncoding ?? String($0) }
                form[kv[0]] = kv.count > 1 ? kv[1] : ""
            }
            OwnWingIDStub.lock.withLock { OwnWingIDStub.forms.append((path, form)) }
            let (status, data) = handler(path, form)
            let res = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: "HTTP/1.1", headerFields: ["Content-Type": "application/json"])!
            client?.urlProtocol(self, didReceive: res, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: data)
            client?.urlProtocolDidFinishLoading(self)
            return
        }
        let json = body.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] } ?? [:]
        let (status, data) = OwnWingIDStub.lock.withLock {
            OwnWingIDStub.bodies.append(json)
            OwnWingIDStub.headers.append(request.allHTTPHeaderFields ?? [:])
            return OwnWingIDStub.queue.isEmpty ? OwnWingIDStub.reply : OwnWingIDStub.queue.removeFirst()
        }
        let res = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: "HTTP/1.1", headerFields: ["Content-Type": "application/json"])!
        client?.urlProtocol(self, didReceive: res, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: data)
        client?.urlProtocolDidFinishLoading(self)
    }

    override func stopLoading() {}
}

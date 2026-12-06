import XCTest
@testable import OwnWingCore

/// Several people on one iPhone: the list, the open one, keychain names, and the one-time move of
/// a phone signed in before there were accounts.
final class AccountsTests: XCTestCase {
    func defaults() -> UserDefaults {
        let name = "accounts-\(UUID().uuidString)"
        let d = UserDefaults(suiteName: name)!
        d.removePersistentDomain(forName: name)
        return d
    }

    func testTheListAndTheOpenOne() {
        var a = PhoneAccounts()
        XCTAssertNil(a.open)
        a.signedIn(PhoneAccount(sub: "owner", username: "alice", name: "Alice"), at: Date(timeIntervalSince1970: 1))
        a.signedIn(PhoneAccount(sub: "u_bob", username: "bob", name: "Bob"), at: Date(timeIntervalSince1970: 2))
        XCTAssertEqual(a.current, "u_bob", "the one just added opens")
        XCTAssertEqual(a.others.map(\.sub), ["owner"])
        XCTAssertTrue(a.use("owner", at: Date(timeIntervalSince1970: 3)))
        XCTAssertFalse(a.use("u_nobody"))
        XCTAssertEqual(a.current, "owner")
        // the same person signing in again stays one account
        a.signedIn(PhoneAccount(sub: "u_bob", username: "bob", name: "Bob B."), at: Date(timeIntervalSince1970: 4))
        XCTAssertEqual(a.all.count, 2)
        XCTAssertEqual(a.open?.name, "Bob B.")
        a.update(sub: "owner", username: "alice", name: "Alice A.")
        XCTAssertEqual(a.others.first?.name, "Alice A.")
        // signing out removes only that one; the one used last opens
        a.signedIn(PhoneAccount(sub: "u_cy", username: "cy", name: "Cy"), at: Date(timeIntervalSince1970: 5))
        a.remove("u_cy")
        XCTAssertEqual(a.current, "u_bob")
        a.remove("owner")
        XCTAssertEqual(a.current, "u_bob", "removing another leaves the open one")
        a.remove("u_bob")
        XCTAssertNil(a.current)
        XCTAssertTrue(a.all.isEmpty)
    }

    func testKeptInDefaults() {
        let d = defaults()
        var a = PhoneAccounts()
        a.signedIn(PhoneAccount(sub: "owner", username: "alice", name: "Alice"))
        AccountStorage.save(a, d)
        XCTAssertEqual(AccountStorage.load(d), a)
        XCTAssertEqual(PhoneAccounts(all: a.all, current: "u_gone").current, nil, "a current that isn't listed is nobody")
    }

    func testEachAccountsKeychainNames() {
        let base = MemoryCredentialStore()
        let alice = ScopedCredentialStore(base, account: "owner")
        let bob = ScopedCredentialStore(base, account: "u_bob")
        alice.save(.bearer("hrt_a"), for: OwnWingID.credentialKey)
        bob.save(.bearer("hrt_b"), for: OwnWingID.credentialKey)
        bob.save(.cookies(["s": "1"]), for: "photos")
        XCTAssertEqual(base.load("owner/ownwingid"), .bearer("hrt_a"))
        XCTAssertEqual(base.load("u_bob/photos"), .cookies(["s": "1"]))
        XCTAssertNil(alice.load("photos"))
        XCTAssertEqual(AccountScope.key("stepup", account: "u_bob"), "u_bob/stepup")
        // a new sign-in writes under `adding` until OwnWing ID says whose it is, then moves
        let new = ScopedCredentialStore(base, account: AccountScope.adding)
        new.save(.bearer("hrt_c"), for: OwnWingID.credentialKey)
        AccountStorage.move([OwnWingID.credentialKey, "photos"], from: AccountScope.adding, to: "u_cy", in: base)
        new.account = "u_cy"
        XCTAssertEqual(new.load(OwnWingID.credentialKey), .bearer("hrt_c"))
        XCTAssertNil(base.load("+adding/ownwingid"))
        XCTAssertNil(new.load("photos"), "nothing invented for a key it didn't have")
    }

    /// A phone signed in before accounts: its items move under the kept person's sub, once.
    func testTheOneAccountFromBeforeMovesOnce() throws {
        let d = defaults()
        let base = MemoryCredentialStore([OwnWingID.credentialKey: .bearer("hrt_x"), "files": .bearer("f")])
        let person = OwnWingID.Person(sub: "owner", username: "alice", name: "Alice", kind: "admin")
        d.set(try JSONEncoder().encode(person), forKey: "ownwingid.person")
        d.set(["photos"], forKey: "ownwingid.apps")
        let r = try XCTUnwrap(AccountStorage.adoptSingle(store: base, defaults: d, credentials: [OwnWingID.credentialKey, "photos", "files"], settings: ["ownwingid.person", "ownwingid.apps"], personKey: "ownwingid.person"))
        XCTAssertEqual(r.scope, "owner")
        XCTAssertEqual(r.accounts.open?.username, "alice")
        XCTAssertEqual(base.load("owner/ownwingid"), .bearer("hrt_x"))
        XCTAssertEqual(base.load("owner/files"), .bearer("f"))
        XCTAssertNil(base.load(OwnWingID.credentialKey))
        XCTAssertEqual(d.stringArray(forKey: "owner/ownwingid.apps"), ["photos"])
        XCTAssertNil(d.object(forKey: "ownwingid.apps"))
        XCTAssertEqual(AccountStorage.load(d), r.accounts)
        XCTAssertNil(AccountStorage.adoptSingle(store: base, defaults: d, credentials: [OwnWingID.credentialKey], settings: [], personKey: "ownwingid.person"), "once")
    }

    func testNothingToMoveWithoutASession() {
        XCTAssertNil(AccountStorage.adoptSingle(store: MemoryCredentialStore(), defaults: defaults(), credentials: [OwnWingID.credentialKey], settings: [], personKey: "p"))
        // signed in, but nobody kept: it waits under `adding` for OwnWing ID to say whose it is
        let base = MemoryCredentialStore([OwnWingID.credentialKey: .bearer("hrt_y")])
        let r = AccountStorage.adoptSingle(store: base, defaults: defaults(), credentials: [OwnWingID.credentialKey], settings: [], personKey: "p")
        XCTAssertEqual(r?.scope, AccountScope.adding)
        XCTAssertNil(r?.accounts.current)
        XCTAssertEqual(base.load("+adding/ownwingid"), .bearer("hrt_y"))
    }
}

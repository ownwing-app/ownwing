import XCTest
@testable import OwnWingCore

final class OwnWingCoreTests: XCTestCase {
    /// The `account` grant's answer (packages/contracts/auth/README.md), as apps/auth/server/src/devices.rs
    /// writes it: old phones have no unlock or faceSignIn, a new one has never been used.
    func testOwnWingIDAccountDecodes() throws {
        let json = """
        {"deviceId":"abc","passkeys":2,"devices":[
          {"id":"abc","name":"iPhone","createdAt":1796000000000,"expiresAt":1811000000000,"lastUsedAt":1796500000000,"unlock":"faceid","faceSignIn":true},
          {"id":"old","name":"OwnWing on iPad","createdAt":1795000000000,"expiresAt":1810000000000,"lastUsedAt":null,"unlock":null,"faceSignIn":false}
        ]}
        """
        let a = try JSONDecoder().decode(OwnWingID.Account.self, from: Data(json.utf8))
        XCTAssertEqual(a.this?.unlock, "faceid")
        XCTAssertEqual(a.this?.faceSignIn, true)
        XCTAssertEqual(a.others.map(\.id), ["old"])
        XCTAssertNil(a.others.first?.lastUsedAt)
        XCTAssertEqual(a.passkeys, 2)
    }

    /// The full answer, with browsers and passkeys (packages/contracts/auth/account.json).
    func testOwnWingIDAccountFixtureDecodes() throws {
        struct Envelope: Decodable { let data: OwnWingID.Account }
        let a = try JSONDecoder().decode(Envelope.self, from: Fixtures.data("auth", "account.json")).data
        XCTAssertEqual(a.this?.kind, "iphone")
        XCTAssertEqual(a.others.first?.kind, "ipad")
        XCTAssertEqual(a.browsers?.map(\.title), ["Safari on Mac", "Chrome on Windows PC"])
        XCTAssertNil(a.browsers?.last?.lastUsedAt)
        let synced = try XCTUnwrap(a.passkeyList?.first)
        XCTAssertEqual(synced.devices.map(\.device), ["mac", "iphone"])
        // made on Windows, never used: the device it was made on still shows
        XCTAssertEqual(a.passkeyList?.last?.devices.map(\.device), ["windows"])
        XCTAssertEqual(OwnWingID.Kind.unlock("mac"), "Touch ID")
        // who is signed in, and the apps they have (ADR 0006)
        XCTAssertEqual(a.user?.username, "sam")
        XCTAssertEqual(a.user?.isOwner, false)
        XCTAssertEqual(a.apps?.map(\.id), ["photos"])
        XCTAssertEqual(a.apps?.first?.can("purge"), true)
        XCTAssertEqual(a.admin, false)
    }

    func testJoin() {
        let base = URL(string: "https://photos.example.com/")!
        XCTAssertEqual(APIClient.join(base, "/api/x", [.init(name: "q", value: "a b")]).absoluteString, "https://photos.example.com/api/x?q=a%20b")
        XCTAssertEqual(APIClient.join(URL(string: "http://h:8080")!, "t/k/s", []).absoluteString, "http://h:8080/t/k/s")
    }

    func testNormalize() {
        XCTAssertEqual(ServerSettings.normalize(" ownwing.example.com/ ")?.absoluteString, "https://ownwing.example.com")
        XCTAssertEqual(ServerSettings.normalize("http://10.0.0.5:8080")?.absoluteString, "http://10.0.0.5:8080")
        XCTAssertNil(ServerSettings.normalize("ftp://ownwing.example.com"))
        XCTAssertNil(ServerSettings.normalize(""))
    }

    /// No address is built in: OwnWing gives each module's, one typed in Settings wins, and a
    /// module OwnWing doesn't list has none ("not set up on this server").
    func testServerAddresses() throws {
        let d = try XCTUnwrap(UserDefaults(suiteName: "ownwing.tests.\(UUID().uuidString)"))
        XCTAssertNil(ServerSettings.ownwingID(defaults: d))
        for m in ModuleID.allCases { XCTAssertNil(ServerSettings.url(for: m, defaults: d)) }
        ServerSettings.setOwnWingID(URL(string: "https://ownwing.example.com"), defaults: d)
        XCTAssertEqual(ServerSettings.ownwingID(defaults: d)?.host, "ownwing.example.com")

        // an extension's id (no native module) is ignored here; its address is kept with the list
        let changed = ServerSettings.setDiscovered([(id: "photos", url: "https://photos.example.com/"), (id: "sample-notes", url: "https://sample-notes.example.com"), (id: "files", url: "")], defaults: d)
        XCTAssertEqual(changed, [.photos])
        XCTAssertEqual(ServerSettings.url(for: .photos, defaults: d)?.absoluteString, "https://photos.example.com")
        XCTAssertNil(ServerSettings.url(for: .files, defaults: d))

        ServerSettings.setURL(URL(string: "http://10.0.0.5:8080"), for: .photos, defaults: d)
        XCTAssertEqual(ServerSettings.url(for: .photos, defaults: d)?.absoluteString, "http://10.0.0.5:8080")
        // the same list again: nothing moves; the typed address still wins
        XCTAssertEqual(ServerSettings.setDiscovered([(id: "photos", url: "https://photos.example.com")], defaults: d), [])
        ServerSettings.setURL(nil, for: .photos, defaults: d)
        XCTAssertEqual(ServerSettings.url(for: .photos, defaults: d)?.host, "photos.example.com")
        // OwnWing stops listing it
        XCTAssertEqual(ServerSettings.setDiscovered([], defaults: d), [.photos])
        XCTAssertNil(ServerSettings.url(for: .photos, defaults: d))

        // the audience is the module's id on this install: its own until OwnWing lists it,
        // then the one OwnWing lists
        XCTAssertEqual(ServerSettings.clientID(for: .photos, defaults: d), "photos")
        ServerSettings.setDiscovered([(id: "photos", url: "https://photos.example.com"), (id: "files", url: "https://files.example.com")], defaults: d)
        XCTAssertEqual(ServerSettings.clientID(for: .photos, defaults: d), "photos")
        XCTAssertEqual(ServerSettings.url(for: .photos, defaults: d)?.host, "photos.example.com")
        XCTAssertEqual(ServerSettings.clientID(for: .files, defaults: d), "files")
        XCTAssertEqual([ModuleID(appID: "photos"), ModuleID(appID: "photos"), ModuleID(appID: "files"), ModuleID(appID: "sample-notes")], [.photos, .photos, .files, nil])
    }

    /// `GET /api/apps` (tools/agent/design/extensions.md § Launcher): bare or in the `{ok, data}` envelope,
    /// icon and colour optional.
    func testAppDirectoryDecodes() throws {
        let bare = ##"{"apps":[{"id":"photos","name":"Photos","url":"https://photos.example.com","icon":"https://photos.example.com/icon.svg","color":"#FF7FA8"},{"id":"sample-notes","url":"https://sample-notes.example.com"}]}"##
        let apps = try XCTUnwrap(OwnWingID.decodeApps(Data(bare.utf8)))
        XCTAssertEqual(apps.map(\.id), ["photos", "sample-notes"])
        XCTAssertEqual(apps[0].color, "#FF7FA8")
        XCTAssertEqual(apps[1].name, "sample-notes")
        XCTAssertNil(apps[1].icon)
        // an older server sends no `core`: the id decides
        XCTAssertEqual(apps.map(\.core), [true, false])
        let flagged = #"{"apps":[{"id":"photos","url":"https://p.example.com","core":false},{"id":"sample-notes","url":"https://s.example.com","core":true}]}"#
        XCTAssertEqual(OwnWingID.decodeApps(Data(flagged.utf8))?.map(\.core), [false, true])
        let wrapped = #"{"ok":true,"data":{"apps":[{"id":"files","name":"Files","url":"https://files.example.com"}]}}"#
        XCTAssertEqual(OwnWingID.decodeApps(Data(wrapped.utf8))?.first?.name, "Files")
        XCTAssertNil(OwnWingID.decodeApps(Data(#"{"error":"nope"}"#.utf8)))
        // an adaptive extension names its first screen (packages/contracts/ui/README.md); a bad `ui` is only dropped
        XCTAssertNil(apps[1].ui)
        let fixture = try XCTUnwrap(OwnWingID.decodeApps(try Fixtures.data("auth", "apps.json")))
        XCTAssertEqual(fixture.map(\.ui?.entry), [nil, "/api/ui/home"])
        // what each speaks besides English; absent: not known
        XCTAssertEqual(fixture.map(\.languages), [["fr", "pt-BR"], ["fr"]])
        XCTAssertNil(apps[0].languages)
        XCTAssertEqual(fixture.map(\.ui?.accessory), [nil, "/api/ui/accessory"])
        XCTAssertEqual(fixture.map(\.health), [nil, Health.Request(path: "/api/health", read: [.steps, .workouts])])
        // revision 4: `ui.live`, the live document's path, as the fixture has it (or nil)
        let raw = try JSONSerialization.jsonObject(with: try Fixtures.data("auth", "apps.json")) as? [String: Any]
        let rawApps = (raw?["apps"] as? [[String: Any]]) ?? ((raw?["data"] as? [String: Any])?["apps"] as? [[String: Any]]) ?? []
        XCTAssertEqual(fixture.map(\.ui?.live), rawApps.map { ($0["ui"] as? [String: Any])?["live"] as? String })
        let live = #"{"apps":[{"id":"sample-notes","url":"https://s.example.com","ui":{"entry":"/api/ui/home","live":"/api/ui/live"}},{"id":"b","url":"https://b.example.com","ui":{"entry":"/x","live":7}}]}"#
        XCTAssertEqual(try XCTUnwrap(OwnWingID.decodeApps(Data(live.utf8))).map(\.ui), [.init(entry: "/api/ui/home", live: "/api/ui/live"), .init(entry: "/x")])
        // an extension's own mark: an absolute PNG address, absent when it has none
        XCTAssertTrue(fixture.compactMap(\.mark).allSatisfy { $0.hasPrefix("https://") })
        let marked = #"{"apps":[{"id":"sample-notes","url":"https://s.example.com","mark":"https://ownwing.example.com/api/apps/sample-notes/mark.png"},{"id":"other","url":"https://o.example.com","mark":""}]}"#
        XCTAssertEqual(try XCTUnwrap(OwnWingID.decodeApps(Data(marked.utf8))).map(\.mark), ["https://ownwing.example.com/api/apps/sample-notes/mark.png", nil])
        XCTAssertNil(apps[0].mark)
        let odd = #"{"apps":[{"id":"sample-notes","url":"https://s.example.com","ui":"yes"}]}"#
        XCTAssertNil(try XCTUnwrap(OwnWingID.decodeApps(Data(odd.utf8))).first?.ui)
    }

    func testFormat() {
        XCTAssertEqual(Format.duration(5400), "1h 30m")
        XCTAssertEqual(Format.duration(59), "59s")
        XCTAssertEqual(Format.bytes(1_500_000_000), "1.5 GB")
        XCTAssertEqual(Format.bytes(0), "0 bytes")
        XCTAssertEqual(Format.moneyShort(1_234_500), "$12.3k")
        XCTAssertTrue(Format.money(123456).contains("1,234.56"))
    }

    func testFlexDouble() throws {
        struct Box: Decodable { let a: FlexDouble; let b: FlexDouble }
        let b = try JSONDecoder().decode(Box.self, from: Data(#"{"a":"120.00","b":1.5}"#.utf8))
        XCTAssertEqual(b.a.value, 120)
        XCTAssertEqual(b.b.value, 1.5)
    }

    func testCredentialRoundTrip() throws {
        let store = MemoryCredentialStore()
        store.save(.cookies(["photos_session": "abc"]), for: "photos")
        XCTAssertEqual(store.load("photos"), .cookies(["photos_session": "abc"]))
        let data = try JSONEncoder().encode(Credential.bearer("fsk_x"))
        XCTAssertEqual(try JSONDecoder().decode(Credential.self, from: data), .bearer("fsk_x"))
    }

    func testAuthHeaders() async {
        let c = APIClient(module: ModuleID(rawValue: "example"), baseURL: URL(string: "https://d")!, store: MemoryCredentialStore(["example": .cookies(["dash_session": "s"])]))
        await c.setVolatileCookie("dash_unlock", "u")
        let h = await c.authHeaders()
        XCTAssertEqual(h["Cookie"], "dash_session=s; dash_unlock=u")
    }

    /// The core modules keep the ids a phone already stores (keychain, `server.photos`, …); an
    /// extension's module joins the catalogue only once registered, in its manifest's order.
    func testModuleCatalog() {
        XCTAssertEqual([ModuleID.photos, .files].map(\.rawValue), ["photos", "files"])
        XCTAssertEqual(ServerSettings.key(.photos), "server.photos")
        XCTAssertNil(ModuleID(appID: "example-ext"))
        let ext = ModuleID(rawValue: "example-ext")
        ModuleCatalog.register(ModuleInfo(id: ext, title: "Example", subtitle: "A demo", symbol: "star", appIDs: ["example-ext"], order: 15))
        XCTAssertEqual(ModuleID(appID: "example-ext"), ext)
        XCTAssertEqual(ext.title, "Example")
        XCTAssertEqual(Array(ModuleID.allCases.prefix(3)), [.photos, ext, .files])
        XCTAssertEqual(OwnWingID.appName("example-ext"), "Example")
        XCTAssertEqual(OwnWingID.appName("photos"), "Photos")
    }
}

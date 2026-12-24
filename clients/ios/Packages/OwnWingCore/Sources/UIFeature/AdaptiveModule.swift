import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// An extension that describes its screens as data (packages/contracts/ui/README.md): the phone signs in to
/// it as it would to a compiled module (`/api/auth/phone`, a five-minute OwnWing token for a
/// session) and draws what it sends. One instance per extension whose `/api/apps` entry has `ui`
/// and that has no compiled module in this build (a compiled module wins on the iPhone, § 1).
@MainActor
public final class AdaptiveModule {
    public let appID: String
    public let name: String
    public let color: UInt32?
    /// the path of its first screen (`ui.entry`)
    public private(set) var entry: String
    /// the path of the accessory document drawn on every screen (`ui.accessory`, revision 3), if it has one
    public let accessory: String?
    /// the path of the live document (`ui.live`, revision 4): the activity shown outside the app and its alerts (§ 2.2)
    public let live: String?
    /// the languages it speaks besides English (`languages` in `/api/apps`): its screens are in the person's, or in English
    public let languages: [String]
    /// a screen to open on top of the entry the next time the module is drawn (a tap on its live activity or alert)
    public private(set) var pendingOpen: String?
    public let client: APIClient
    public let context: AdaptiveContext
    public private(set) var unauthorized = false
    private let cacheRoot: URL?
    private let person: String

    /// `person`: whose offline screens these are (the account's `sub`); `renew` trades a fresh OwnWing
    /// token for a new session (the app gives it), true when it worked.
    public init(appID: String, name: String, color: UInt32?, entry: String, accessory: String? = nil, live: String? = nil, languages: [String] = [], client: APIClient, person: String, cacheRoot: URL? = AdaptiveModule.defaultCacheRoot, transport: AdaptiveTransport? = nil, stepUp: (@Sendable (String) async throws -> String)? = nil, renew: @escaping @Sendable () async -> Bool) {
        self.appID = appID; self.name = name; self.color = color; self.entry = entry; self.accessory = accessory; self.live = live; self.languages = languages; self.client = client; self.person = person; self.cacheRoot = cacheRoot
        let transport = transport ?? ClientTransport(client: client, languages: languages, renew: renew)
        let cache = cacheRoot.map { UIScreenCache(root: $0, person: person, ext: appID) }
        let persist = cacheRoot.map { UIPersistStore(root: $0, person: person, ext: appID) }
        context = AdaptiveContext(appID: appID, appName: name, accent: color.map { ModuleStyle($0).paint } ?? Palette.accent, languages: languages, transport: transport, cache: cache, persist: persist, stepUp: stepUp ?? { reason in
            try await OwnWingStepUp.token(for: ModuleID(rawValue: appID), reason: reason)
        })
        context.unauthorized = { [weak self] in self?.unauthorized = true }
    }

    /// `Application Support/ownwing-ui`: private to the app, kept out of backups' reach by the platform's protection.
    public nonisolated static var defaultCacheRoot: URL? {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first?.appendingPathComponent("ownwing-ui", isDirectory: true)
    }

    /// Trades OwnWing's token for the extension's own session (§ 1).
    public func signIn(ownwingToken: String, deviceName: String) async throws {
        struct Body: Encodable { let token: String; let deviceName: String }
        struct Session: Decodable { let session: String }
        let (data, _) = try await client.raw("POST", "/api/auth/phone", body: JSONEncoder().encode(Body(token: ownwingToken, deviceName: deviceName)), headers: ["X-OwnWing-UI": "1"])
        let s = try client.decode(Session.self, from: data)
        await client.setCredential(.bearer(s.session))
        unauthorized = false
        context.markSignedIn()
    }

    /// Ends the session on the server and forgets it, the person's offline screens and the state their screens kept (§ 7).
    public func signOut() async {
        _ = try? await client.raw("POST", "/api/logout", body: Data("{}".utf8), headers: ["X-OwnWing-UI": "1"])
        await client.setCredential(nil)
        if let cacheRoot { UIScreenCache.removeAll(root: cacheRoot, person: person) }
    }

    public func rootView() -> AnyView { AnyView(AdaptiveRootView(module: self).room(color.map(ModuleStyle.init) ?? .ownwing)) }

    /// Opens `path` (a screen of this extension) on top of its entry: now when its screens are drawn, else when they are.
    public func open(path: String) {
        guard UIPath.isValid(path) else { return }
        pendingOpen = path == entry ? nil : path
        NotificationCenter.default.post(name: AdaptiveModule.openNotification, object: appID)
    }

    /// The screen to push, once.
    func takePendingOpen() -> String? {
        defer { pendingOpen = nil }
        return pendingOpen
    }

    static let openNotification = Notification.Name("app.ownwing.adaptive.open")

    /// A fake extension for the simulator's dev routes (`ui/<example>`): the contracts' examples and
    /// made-up data, no server and no sign-in. `route` is the screen it opens at.
    public static func dev(examples: [String: JSON], route: String, accessory: String? = nil, appID: String = "ui-demo", name: String = "UI examples") -> AdaptiveModule {
        let client = APIClient(module: ModuleID(rawValue: appID), baseURL: URL(string: "http://127.0.0.1:9")!, store: MemoryCredentialStore([:]))
        // the simulator has no Secure Enclave: a step-up is granted
        let m = AdaptiveModule(appID: appID, name: name, color: 0x3B6CFF, entry: route, accessory: accessory, client: client, person: "dev", cacheRoot: nil, transport: UIFakeServer(examples: examples), stepUp: { _ in "dev" }) { false }
        m.context.dev = true
        return m
    }
}

extension AdaptiveContext {
    func markSignedIn() { clearSignedOut() }
}

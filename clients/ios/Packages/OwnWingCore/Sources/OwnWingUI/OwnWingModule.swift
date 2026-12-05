import SwiftUI
import OwnWingCore

/// A native module an extension ships for the iPhone app (tools/agent/design/extensions.md § On the
/// iPhone). The extension's `clients/ios/` Swift package has one type conforming to this;
/// clients/ios/scripts/extensions.sh lists it in the app (clients/ios/OwnWing/App/Extensions.swift) when the
/// extension's manifest names it, and the app's hub, launcher, sign-in and reconnects treat it
/// like any other module. The app holds one instance per server address: when the module's address
/// or session changes, it makes a new one.
@MainActor public protocol OwnWingModule: AnyObject {
    /// Its id (the keychain and settings key), name, the application ids OwnWing ID lists it
    /// under and its place in the hub: the manifest's `id`, `name`, `launcher.order`.
    static var info: ModuleInfo { get }
    /// Its mark and colours.
    static var look: ModuleLook { get }

    /// The bundle holding the extension's translations, `Locales/<code>.json` (its package's
    /// resources, `Bundle.module`): `register()` hands it to `I18n.register(bundle:)`. Nil: none.
    static var catalogBundle: Bundle? { get }

    /// Whether its root view opens at its own settings when the environment's `moduleEntry` is
    /// `.settings` (Settings › Apps › <app> then offers "<app> Settings"). Default: no.
    static var hasSettings: Bool { get }

    /// A module talking to its server through `client` (its address and credential).
    init(client: APIClient)

    /// Trades a five-minute OwnWing token (OwnWing ID's token exchange, audience = its client id) for
    /// its own session. `deviceName` names this phone where the server lists sessions.
    func signIn(ownwingToken: String, deviceName: String) async throws
    /// Ends its session on the server and forgets the credential.
    func signOut() async

    /// Its main screen got a 401: its own session ended, and the app reconnects it.
    var unauthorized: Bool { get }
    /// What needs the person, for the hub's "Needs you" row (worst first is the hub's job).
    var needsYou: [ModuleNeed] { get }
    /// Reloads what its hub card shows (the hub opening, pull to refresh).
    func refresh() async

    /// The module full screen.
    func rootView() -> AnyView
    /// Its card on the hub, once connected.
    func hubCard() -> AnyView

    /// Debug builds launched by clients/ios/scripts/dev-sim.sh: a session on a dev server from the launch
    /// environment (`OWNWING_DEV_<ID>_URL` and the like), or nil. Release builds never ask.
    static func devSession(_ env: [String: String]) -> (url: URL, credential: Credential)?
}

public extension OwnWingModule {
    static func devSession(_ env: [String: String]) -> (url: URL, credential: Credential)? { nil }
    static var catalogBundle: Bundle? { nil }
    static var hasSettings: Bool { false }
    var needsYou: [ModuleNeed] { [] }
    func refresh() async {}

    /// Makes the module known to the catalogue (hub order, app ids) and its look to the app.
    static func register() {
        if let bundle = catalogBundle { I18n.register(bundle: bundle) }  // first: `info` may speak
        ModuleCatalog.register(info)
        ModuleLook.register(look, for: info.id)
    }
}

/// One thing a module says needs the person (an alert, a deadline); a tap opens the module.
public struct ModuleNeed: Identifiable, Sendable {
    public let id: String
    public let text: String
    public let severe: Bool
    public init(id: String, text: String, severe: Bool) { self.id = id; self.text = text; self.severe = severe }
}

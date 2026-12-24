import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import __Type__Core

public extension ModuleID {
    /// __Name__'s module: its id in the manifest, OwnWing's client id, this phone's keychain key.
    static let __camel__ = ModuleID(rawValue: "__id__")
}

public extension AppMark.Kind {
    /// The logo: its colour, and the drawing `docs/brand/system/assets.mjs` writes from .agents/brand/mark.mjs.
    static let __camel__ = AppMark.Kind(id: "__id__", color: 0x__Accent__, drawing: .__camel__)
}

/// __Name__ as an OwnWing module (the manifest's `ios.module`): what the app's Home, launcher and
/// sign-in need of it. Keep `info` and `look` in step with ownwing-extension.json.
@MainActor public final class __Type__Module: OwnWingModule {
    public static var catalogBundle: Bundle? { Bundle.module }
    public static var info: ModuleInfo {
        ModuleInfo(id: .__camel__, title: "__Name__", subtitle: t("__key__.ios.subtitle", "__Description__"), symbol: "timer", appIDs: ["__id__"], order: __Order__)
    }
    /// Its room, buttons and links all come from the logo's colour.
    public static let look = ModuleLook(mark: .__camel__)

    public let model: __Type__Model

    public init(client: APIClient) { model = __Type__Model(api: __Type__API(client: client)) }

    public func signIn(ownwingToken: String, deviceName: String) async throws {
        try await model.api.signIn(ownwingToken: ownwingToken, deviceName: deviceName)
    }
    public func signOut() async { await model.api.signOut() }

    public var unauthorized: Bool { model.state.error?.isUnauthorized ?? false }

    public func rootView() -> AnyView { AnyView(__Type__RootView(model: model)) }

    /// Debug builds from clients/ios/scripts/dev-sim.sh: `OWNWING_DEV___ENV___URL` and `OWNWING_DEV___ENV___SESSION`
    /// (a session from `POST /api/auth/phone` on a dev server).
    public static func devSession(_ env: [String: String]) -> (url: URL, credential: Credential)? {
        guard let u = env["OWNWING_DEV___ENV___URL"].flatMap(URL.init(string:)), let s = env["OWNWING_DEV___ENV___SESSION"], !s.isEmpty else { return nil }
        return (u, .bearer(s))
    }
}

/// What the screens show: the timer and the tasks, as the server last answered (every write answers the new state).
@MainActor @Observable
public final class __Type__Model {
    public let api: __Type__API
    public private(set) var state: Loadable<Snapshot> = .idle
    /// A change that didn't go through, for the alert.
    public var actionError: String?

    public init(api: __Type__API) { self.api = api }

    public func load() async {
        state.start()
        do { state.finish(try await api.state()) } catch { state.fail(error) }
    }

    public func addTask(title: String, estimate: Int) async throws {
        state.finish(try await api.addTask(title: title, estimate: estimate))
    }

    public func timer(_ op: TimerOp) async { await change { try await self.api.timer(op) } }
    public func complete(_ task: TaskItem) async { await change { try await self.api.complete(id: task.id, !task.completed) } }
    public func remove(_ task: TaskItem) async { await change { try await self.api.remove(id: task.id) } }

    func change(_ write: () async throws -> Snapshot) async {
        do { state.finish(try await write()) } catch { actionError = error.localizedDescription }
    }
}

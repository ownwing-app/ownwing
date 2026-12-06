import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import __Type__Core

public extension ModuleID {
    /// __Name__'s module: its id in the manifest, OwnWing ID's client id, this phone's keychain key.
    static let __camel__ = ModuleID(rawValue: "__id__")
}

public extension AppMark.Kind {
    /// The launcher mark, drawn natively from the same geometry as icon.svg (the OwnWing icon
    /// style: .claude/skills/ownwing-icons). A placeholder list (three rows, the first pale) until
    /// you draw your own; keep this and icon.svg the same drawing.
    static let __camel__ = AppMark.Kind(id: "__id__", top: Color(hex: 0x__TOP__), bottom: Color(hex: 0x__BOTTOM__), pale: Color(hex: 0x__PALE__)) { k, ink in
        AnyView(ZStack {
            AppMark.path(k) { p in p.move(42, 60); p.line(98, 60); p.move(42, 82); p.line(98, 82) }
                .stroke(ink.glyph, style: StrokeStyle(lineWidth: 10 * k, lineCap: .round))
            AppMark.path(k) { p in p.circle(24, 60, 6.5); p.circle(24, 82, 6.5) }.fill(ink.glyph)
            AppMark.path(k) { p in p.move(42, 38); p.line(98, 38) }
                .stroke(ink.pale, style: StrokeStyle(lineWidth: 10 * k, lineCap: .round))
            AppMark.path(k) { $0.circle(24, 38, 6.5) }.fill(ink.pale)
        })
    }
}

/// __Name__ as an OwnWing module (the manifest's `ios.module`): what the app's Home, launcher and
/// sign-in need of it. Keep `info` and `look` in step with ownwing-extension.json.
@MainActor public final class __Type__Module: OwnWingModule {
    public static var catalogBundle: Bundle? { Bundle.module }
    public static var info: ModuleInfo {
        ModuleInfo(id: .__camel__, title: "__Name__", subtitle: t("__key__.ios.subtitle", "__Description__"), symbol: "timer", appIDs: ["__id__"], order: __Order__)
    }
    public static let look = ModuleLook(mark: .__camel__, style: ModuleStyle(accent: Color(hex: 0x__Accent__), accent2: Color(hex: 0x__BOTTOM__), accentInk: .white, accentSoft: Color(light: 0x__PALE__, dark: 0x__SoftDark__)))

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

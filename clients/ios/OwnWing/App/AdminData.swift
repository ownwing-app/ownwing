import SwiftUI
import OwnWingCore
import OwnWingUI

/// What Settings' admin pages read (Groups, Single sign-on), as the web's `useAdmin` and `useSso`:
/// the people, the apps' roles, the groups and the applications. One per Settings sheet, shared
/// by every admin page in it, reloaded when a page opens and after each change.
@MainActor @Observable
final class AdminData {
    var people: [OwnWingID.AdminPerson] = []
    var catalog: OwnWingID.Catalog?
    var groups: [OwnWingID.Group] = []
    var apps: [OwnWingID.Application] = []
    var loading = true
    var error: String?
    /// Has answered at least once (a page shows "Asking OwnWing ID…" until then).
    var loaded = false

    func load(_ app: AppModel) async {
        loading = true
        do {
            async let ps = app.ownwingID.people()
            async let c = app.ownwingID.catalog()
            async let gs = app.ownwingID.groups()
            async let a = app.ownwingID.applications()
            (people, catalog, groups, apps) = try await (ps, c, gs, a)
            error = nil
        } catch {
            self.error = Loadable<Int>.apiError(error).localizedDescription
        }
        #if DEBUG
        // the dev servers have no OwnWing ID: the contract's samples (dev-sim.sh passes them)
        if app.devMode {
            struct P: Decodable { let people: [OwnWingID.AdminPerson] }
            struct G: Decodable { let groups: [OwnWingID.Group] }
            struct A: Decodable { let apps: [OwnWingID.Application] }
            if people.isEmpty { people = DevFixture.data("OWNWING_DEV_PEOPLE", P.self)?.people ?? [] }
            if catalog == nil { catalog = DevFixture.data("OWNWING_DEV_CATALOG", OwnWingID.Catalog.self) }
            if groups.isEmpty { groups = DevFixture.data("OWNWING_DEV_GROUPS", G.self)?.groups ?? [] }
            if apps.isEmpty { apps = DevFixture.data("OWNWING_DEV_SSO", A.self)?.apps ?? [] }
            error = nil
        }
        #endif
        loading = false
        loaded = true
    }

    /// An app's name: its application's, else the catalog's, else its id.
    func appName(_ id: String) -> String {
        apps.first { $0.id == id }?.name ?? catalog?.apps.first { $0.id == id }?.name ?? id
    }

    /// A role's name in words (a preset's in the phone's language).
    func roleName(_ id: String) -> String {
        OwnWingID.coreText(catalog?.roles.first { $0.id == id }?.name ?? "?")
    }
}

#if DEBUG
/// A contract sample `clients/ios/scripts/dev-sim.sh` passes in an `OWNWING_DEV_*` variable, for Settings'
/// pages in dev mode (no OwnWing ID there).
enum DevFixture {
    /// The sample's `{ok, data}` envelope opened.
    static func data<T: Decodable>(_ variable: String, _ type: T.Type) -> T? {
        decode(variable, Envelope<T>.self)?.data
    }

    struct Envelope<T: Decodable>: Decodable { let data: T }

    static func decode<T: Decodable>(_ variable: String, _ type: T.Type) -> T? {
        guard let json = ProcessInfo.processInfo.environment[variable] else { return nil }
        return try? JSONDecoder().decode(T.self, from: Data(json.utf8))
    }

    /// The dev route ends with this (`settings/two-step/setup`): a page opens its sheet for screenshots.
    static func route(endsWith suffix: String) -> Bool {
        ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasSuffix(suffix) == true
    }
}
#endif

/// An application's mark: a module's own, OwnWing's for the phone app, a protected site's globe, or
/// an app this iPhone has no module for as a tile of its colour with its initial (the web shows its
/// SVG icon; the phone draws no SVG).
struct ApplicationMark: View {
    let id: String
    let name: String
    var kind = "web"
    var size: CGFloat = 29
    @Environment(AppModel.self) private var app

    var body: some View {
        if kind == "proxy" {
            ZStack {
                RoundedRectangle(cornerRadius: size * 28 / 120, style: .continuous).fill(AppMark.Kind.plain.gradient)
                Image(systemName: "globe").font(.system(size: size * 0.52, weight: .semibold)).foregroundStyle(.white)
            }
            .frame(width: size, height: size)
            .accessibilityHidden(true)
        } else if kind == "native" {
            OwnWingMark(size: size)
        } else if let m = ModuleID(appID: id) {
            AppMark(m.mark, size: size)
        } else {
            AppMark(.monogram(id: id, name: name, color: app.directory.first { $0.id == id }?.color.flatMap(Color.init(css:))), size: size)
        }
    }
}

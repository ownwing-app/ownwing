import SwiftUI
import OwnWingCore
import OwnWingUI
import NotesCore

/// Notes in the OwnWing app: a core module (its id, name and look are in `ModuleCatalog.core` and
/// `ModuleLook.core`) that the app holds through the same `OwnWingModule` door as an extension's,
/// so sign-in, reconnects, its tile on Home and the module screen need no Notes-only code in the app.
@MainActor
public final class NotesModule: OwnWingModule {
    public static var info: ModuleInfo { ModuleCatalog.core.first { $0.id == .notes }! }
    public static var look: ModuleLook { ModuleLook.of(.notes) }
    public static var hasSettings: Bool { true }

    public let model: NotesModel

    public required init(client: APIClient) {
        model = NotesModel(api: NotesAPI(client: client))
    }

    public func signIn(ownwingToken: String, deviceName: String) async throws {
        try await model.api.signIn(ownwingToken: ownwingToken, deviceName: deviceName)
    }

    public func signOut() async {
        await model.api.signOut()
        // the next person on this phone gets none of this one's unsent edits
        await model.outbox.clear()
    }

    public var unauthorized: Bool { model.unauthorized }

    public func rootView() -> AnyView { AnyView(NotesApp(model: model)) }

    /// Notes' dev server (apps/notes/scripts/dev-server.sh) and a session from its dev-signin.mjs:
    /// `OWNWING_DEV_NOTES_URL` and `OWNWING_DEV_NOTES_TOKEN` (the cookie line or its value).
    public static func devSession(_ env: [String: String]) -> (url: URL, credential: Credential)? {
        guard let u = env["OWNWING_DEV_NOTES_URL"].flatMap(URL.init(string:)), let token = env["OWNWING_DEV_NOTES_TOKEN"], !token.isEmpty else { return nil }
        let value = token.split(separator: "=", maxSplits: 1).last.map(String.init) ?? token
        return (u, .bearer(value))
    }
}

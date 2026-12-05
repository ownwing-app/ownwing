import SwiftUI
import OwnWingCore
import OwnWingUI
import NotesCore

/// Notes in the OwnWing app: a core module (its id, name and look are in `ModuleCatalog.core` and
/// `ModuleLook.core`) that the app holds through the same `OwnWingModule` door as an extension's,
/// so sign-in, reconnects, the hub card and the module screen need no Notes-only code in the app.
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

    public func refresh() async { await model.refreshHub() }

    public func rootView() -> AnyView { AnyView(NotesApp(model: model)) }
    public func hubCard() -> AnyView { AnyView(NotesHubCard(model: model)) }

    /// Notes' dev server (apps/notes/scripts/dev-server.sh) and a session from its dev-signin.mjs:
    /// `OWNWING_DEV_NOTES_URL` and `OWNWING_DEV_NOTES_TOKEN` (the cookie line or its value).
    public static func devSession(_ env: [String: String]) -> (url: URL, credential: Credential)? {
        guard let u = env["OWNWING_DEV_NOTES_URL"].flatMap(URL.init(string:)), let token = env["OWNWING_DEV_NOTES_TOKEN"], !token.isEmpty else { return nil }
        let value = token.split(separator: "=", maxSplits: 1).last.map(String.init) ?? token
        return (u, .bearer(value))
    }
}

/// Notes' card on the hub: the notes changed lately, and a quick note.
public struct NotesHubCard: View {
    let model: NotesModel
    @State private var quick = false
    public init(model: NotesModel) { self.model = model }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                AppMark(.notes, size: 30)
                Text(t("ios.notes.app", "Notes")).font(.system(size: 17, weight: .semibold)).foregroundStyle(Palette.label)
                Spacer()
                Button { quick = true } label: {
                    Label(t("ios.notes.quick", "Quick note"), systemImage: "square.and.pencil")
                        .font(.system(size: 13, weight: .semibold))
                        .padding(.horizontal, 10).frame(height: 28)
                        .background(NotesTokens.accentSoft, in: Capsule())
                        .foregroundStyle(NotesTokens.accentText)
                }
                .buttonStyle(.plain)
            }
            let recent = (model.list(.view(.recent)).value ?? []).prefix(3)
            if recent.isEmpty {
                Text(model.me.error != nil ? t("ios.notes.hub.down", "Notes isn't answering right now.") : t("ios.notes.hub.idle", "Your notes, on your server."))
                    .font(.subheadline).foregroundStyle(Palette.label2)
            } else {
                VStack(spacing: 8) {
                    ForEach(Array(recent)) { n in
                        HStack(spacing: 10) {
                            Image(systemName: n.locked ? "lock.fill" : "note.text").foregroundStyle(NotesTokens.accentText).frame(width: 22)
                            Text(n.title.isEmpty ? t("ios.notes.untitled", "New note") : n.title).font(.subheadline.weight(.medium)).foregroundStyle(Palette.label).lineLimit(1)
                            Spacer()
                            Text(NotesFormat.when(n.updated)).font(.caption).foregroundStyle(Palette.label2)
                        }
                    }
                }
            }
            if model.pendingCount > 0 {
                Label(t("ios.notes.outbox.waiting", "{n, plural, one {# change} other {# changes}} waiting for your server", ["n": model.pendingCount]), systemImage: "icloud.slash")
                    .font(.caption).foregroundStyle(Palette.label2)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
        .sheet(isPresented: $quick) { QuickNoteSheet().environment(model) }
        .task { await model.refreshHub() }
    }
}

public extension NotesModel {
    /// The hub's pull to refresh: who, the recent notes, and the edits waiting to be sent.
    func refreshHub() async {
        if me.value == nil { await loadMe() }
        await flush()
        await load(.view(.recent))
        if headers.isEmpty { headers = await api.client.authHeaders() }
        if baseURL == nil { baseURL = await api.client.baseURL }
    }
}

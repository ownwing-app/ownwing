import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// Files' card on the Home hub: how full the drive is, and the files touched lately.
public struct FilesHubCard: View {
    let model: FilesModel
    public init(model: FilesModel) { self.model = model }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                AppMark(.files, size: 30)
                Text(t("ios.files.app", "Files")).font(.system(size: 17, weight: .semibold)).foregroundStyle(FilesTokens.ink)
                Spacer()
                if let s = model.me.value?.storage {
                    Text(FilesFormat.bytes(s.used)).font(.system(size: 13, weight: .medium)).monospacedDigit()
                        .foregroundStyle(Iris.text)
                        .padding(.horizontal, 10).frame(height: 26).background(Iris.soft, in: Capsule())
                }
            }
            if let s = model.me.value?.storage {
                let line = FilesRules.storageLine(s)
                StorageMeter(files: s.used, trash: s.trash, of: line.of)
            }
            let recent = (model.recent.value ?? []).prefix(3)
            if recent.isEmpty {
                Text(model.me.error != nil ? t("ios.files.hub.down", "Files isn't answering right now.") : t("ios.files.hub.idle", "Your files, on your server."))
                    .font(.subheadline).foregroundStyle(FilesTokens.ink3)
            } else {
                VStack(spacing: 8) {
                    ForEach(Array(recent)) { n in
                        HStack(spacing: 10) {
                            Glyph(node: n, size: 30)
                            Text(n.name).font(.subheadline.weight(.medium)).foregroundStyle(FilesTokens.ink).lineLimit(1)
                            Spacer()
                            Text(FilesFormat.when(n.modified)).font(.caption).foregroundStyle(FilesTokens.ink3)
                        }
                    }
                }
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(FilesTokens.surface, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
        .environment(model)
        .task {
            if model.me.value == nil { await model.loadMe() }
            await model.loadRecent()
            if model.headers.isEmpty { model.headers = await model.api.client.authHeaders() }
        }
    }
}

public extension FilesModel {
    /// The hub's pull to refresh.
    func refreshHub() async {
        async let m: Void = loadMe()
        async let r: Void = loadRecent()
        _ = await (m, r)
    }

    /// The main screen answered 401: Files' own session ended (OwnWing ID reconnects it).
    var unauthorized: Bool { me.error?.isUnauthorized ?? false }
}

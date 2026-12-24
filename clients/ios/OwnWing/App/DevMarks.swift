import SwiftUI
import OwnWingCore
import OwnWingUI

/// Every app mark at the sizes the skill checks (`OWNWING_DEV_ROUTE=marks`, Debug builds only), with
/// every quiet page's scene and the launcher's grid over it, without a signed-in dev server.
struct DevMarks: View {
    static var shown: Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] == "marks"
        #else
        false
        #endif
    }

    @Environment(\.colorScheme) private var scheme

    var kinds: [(String, AppMark.Kind)] {
        [(t("ios.app.marks.ownwing", "OwnWing"), .home)] + ModuleID.allCases.map { ($0.title, $0.mark) } + [(t("ios.app.marks.none", "No mark"), .plain)]
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 4), spacing: 8) {
                    ForEach(Drawing.scenes.indices, id: \.self) { i in
                        DrawingView(Drawing.scenes[i]).padding(.horizontal, 6).padding(.top, 8)
                            .background(scheme == .dark ? Brand.dusk : Brand.blueSoft, in: RoundedRectangle(cornerRadius: 12))
                    }
                }
                AppLauncher(apps: OwnWingApps(entries: ModuleID.allCases.map { OwnWingAppEntry(id: $0.rawValue, title: $0.title, subtitle: $0.subtitle, mark: $0.mark) }, current: nil) { _ in })
                    .padding(.horizontal, -20)
                ForEach(kinds, id: \.1.id) { title, kind in
                    HStack(alignment: .center, spacing: 14) {
                        AppMark(kind, size: 72)
                        AppMark(kind, size: 44)
                        AppMark(kind, size: 34)
                        AppMark(kind, size: 16)
                        Text(title).font(.system(size: 13, weight: .medium)).foregroundStyle(.secondary).lineLimit(1)
                    }
                }
            }
            .padding(.horizontal, 20)
        }
    }
}

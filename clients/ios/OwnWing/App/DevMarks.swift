import SwiftUI
import OwnWingCore
import OwnWingUI

/// Every app mark at the sizes the skill checks (`OWNWING_DEV_ROUTE=marks`, Debug builds only), with
/// the launcher's grid under it: a look at `AppMark` without a signed-in dev server
/// (.claude/skills/ownwing-icons).
struct DevMarks: View {
    static var shown: Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] == "marks"
        #else
        false
        #endif
    }

    var kinds: [(String, AppMark.Kind)] {
        [(t("ios.app.marks.ownwing", "OwnWing"), .home)] + ModuleID.allCases.map { ($0.title, $0.mark) } + [(t("ios.app.marks.none", "No mark"), .plain)]
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                AppLauncher(apps: OwnWingApps(entries: ModuleID.allCases.map { OwnWingAppEntry(id: $0.rawValue, title: $0.title, subtitle: $0.subtitle, mark: $0.mark) }, current: nil) { _ in })
                    .padding(.horizontal, -20)
                ForEach(kinds, id: \.1.id) { title, kind in
                    HStack(alignment: .center, spacing: 14) {
                        AppMark(kind, size: 72)
                        AppMark(kind, size: 44)
                        AppMark(kind, size: 29)
                        AppMark(kind, size: 16)
                        Text(title).font(.system(size: Metrics.type(13), weight: .medium)).foregroundStyle(.secondary).lineLimit(1)
                    }
                }
            }
            .padding(.horizontal, 20)
        }
    }
}

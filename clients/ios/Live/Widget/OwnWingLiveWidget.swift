import SwiftUI
import WidgetKit
import ActivityKit
import UICore

/// OwnWing's Live Activities (packages/contracts/ui/README.md § 2.2): whatever an extension's live document says runs
/// now, on the Lock Screen and in the Dynamic Island. The app starts, updates and ends them (`LiveCenter`); this
/// extension only draws them, and its buttons run `OwnWingLiveControlIntent` in the app's process.
@main
struct OwnWingLiveWidgets: WidgetBundle {
    var body: some Widget {
        OwnWingLiveActivity()
    }
}

struct OwnWingLiveActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: OwnWingLiveAttributes.self) { context in
            let model = OwnWingLiveModel(ext: context.attributes.ext, state: context.state)
            OwnWingLiveLockScreen(model: model)
                .activitySystemActionForegroundColor(model.tint)
                .widgetURL(OwnWingLiveLink.url(ext: context.attributes.ext, path: context.state.activity.open))
        } dynamicIsland: { context in
            let model = OwnWingLiveModel(ext: context.attributes.ext, state: context.state)
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) { OwnWingLiveIsland.ExpandedLeading(model: model) }
                DynamicIslandExpandedRegion(.trailing) { OwnWingLiveIsland.ExpandedTrailing(model: model) }
                DynamicIslandExpandedRegion(.bottom) { OwnWingLiveIsland.ExpandedBottom(model: model) }
            } compactLeading: {
                OwnWingLiveIsland.CompactLeading(model: model)
            } compactTrailing: {
                OwnWingLiveIsland.CompactTrailing(model: model)
            } minimal: {
                OwnWingLiveIsland.Minimal(model: model)
            }
            .keylineTint(model.tint)
            .widgetURL(OwnWingLiveLink.url(ext: context.attributes.ext, path: context.state.activity.open))
        }
    }
}

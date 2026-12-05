import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// `timer` (packages/contracts/ui/README.md § 4.7): a counter that ticks on the device. It is never accumulated: every tick
/// reads the clock again and recomputes the text from `since`/`until` and `base`, so there is no drift to correct,
/// and a data refresh or a `set` is picked up at the next tick. Ticks fall on the wall clock's whole seconds
/// (`TimelineView(.periodic)` from a whole second), so every timer on a screen changes together; a timer that isn't
/// visible doesn't tick (TimelineView pauses off screen and in the background), and a timer that can't change
/// (paused, finished, nothing to count from) is plain text with no timeline at all. One element for VoiceOver,
/// never announced at each tick: its value is read when it is focused (and kept while it is).
struct UITimerBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @AccessibilityFocusState private var focused: Bool
    @State private var frozen: String?

    /// the inputs, read again at every tick
    private func inputs() -> (spec: UITimerSpec, format: String) {
        let zone = ctx.screen.env.snapshot.timeZone
        let countdown = block["until"] != nil
        let at = UITimerSpec.epoch(ctx.prop(block, countdown ? "until" : "since"), timeZone: zone)
        let running = ctx.bool(block, "running", true)
        let base = ctx.number(block, "base") ?? 0
        var format = ctx.text(block, "format") ?? "auto"
        if !UIDuration.formats.contains(format) { format = "auto" }
        return (UITimerSpec(countdown: countdown, at: at, running: running, base: base), format)
    }

    private static func clock() -> Double { Date().timeIntervalSince1970 * 1000 }

    var body: some View {
        let (spec, format) = inputs()
        let now = Self.clock()
        if spec.nextChange(now: now, format: format) == nil {
            face(spec, format, now: now)
        } else {
            TimelineView(.periodic(from: Date(timeIntervalSinceReferenceDate: 0), by: 1)) { _ in
                // read again at the tick: the clock and the expressions
                let (s, f) = inputs()
                face(s, f, now: Self.clock())
            }
        }
    }

    @ViewBuilder private func face(_ spec: UITimerSpec, _ format: String, now: Double) -> some View {
        let locale = ctx.screen.env.snapshot.locale
        let text = spec.text(now: now, format: format, locale: locale) ?? ""
        let weight = UIStyle.weight(ctx.text(block, "weight"))
        let align = ctx.text(block, "align") ?? "start"
        let spoken = UIDuration.spoken(spec.shownMillis(now: now, format: format), locale: locale)
        let value = spec.running ? spoken : spoken + ", " + t("ios.ui.timer_paused", "Paused")
        Text(verbatim: text)
            .font(ctx.font(block).monospacedDigit())
            .fontWeight(weight)
            .foregroundStyle(ctx.textColor(block["color"]) ?? ctx.defaultInk)
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: UIStyle.frameAlignment(align))
            .fixedSize(horizontal: false, vertical: true)
            // one element, read when it is focused: the label, then the spelled-out duration (or "paused")
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(ctx.prop(block, "a11y")["label"].string ?? "")
            .accessibilityValue(focused ? (frozen ?? value) : value)
            .accessibilityFocused($focused)
            .onChange(of: focused) { _, isOn in frozen = isOn ? value : nil }
    }
}

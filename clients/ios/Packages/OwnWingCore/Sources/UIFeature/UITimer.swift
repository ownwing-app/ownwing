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
        let align = ctx.text(block, "align") ?? "start"
        let spoken = UIDuration.spoken(spec.shownMillis(now: now, format: format), locale: locale)
        let value = spec.running ? spoken : spoken + ", " + t("ios.ui.timer_paused", "Paused")
        // revision 4: `size` fixes the digits' size (8–400 points, Dynamic Type doesn't scale it); wider than the block they shrink, never below 30 %
        let size = ctx.number(block, "size").flatMap { $0.isFinite ? min(400, max(8, $0)) : nil }
        let weight = size != nil || UIStyle.isDisplay(ctx.text(block, "style")) ? nil : UIStyle.weight(ctx.text(block, "weight"))
        let font = size.map { Font.display(fixed: CGFloat($0)) } ?? ctx.font(block)
        let digits = Text(verbatim: text)
            .font(font.monospacedDigit())
            .fontWeight(weight)
            .foregroundStyle(ctx.textColor(block["color"]) ?? ctx.defaultInk)
            .lineLimit(1)
            .minimumScaleFactor(0.3)
        Group {
            if case .map(let ring)? = block["ring"] {
                UITimerRingView(ring: ring, ctx: ctx, block: block, fraction: UITimerRing.fraction(spec, now: now, total: ctx.eval(ring["total"]).number,
                                                                                                show: UITimerRing.Show(rawValue: ctx.text(ring["show"]) ?? "remaining") ?? .remaining)) {
                    digits
                }
            } else {
                digits
                    .frame(maxWidth: .infinity, alignment: UIStyle.frameAlignment(align))
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        // one element, read when it is focused: the label, then the spelled-out duration (or "paused")
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(ctx.prop(block, "a11y")["label"].string ?? "")
        .accessibilityValue(focused ? (frozen ?? value) : value)
        .accessibilityFocused($focused)
        .onChange(of: focused) { _, isOn in frozen = isOn ? value : nil }
    }
}

/// A timer's ring (§ 4.7, revision 4): a track and an arc from 12 o'clock clockwise with round caps, the digits in the
/// middle. The block is square: its `width` or `height` when given, else the smaller of the space offered and 280 points.
struct UITimerRingView<Digits: View>: View {
    let ring: JSONMap
    let ctx: UICtx
    let block: UIBlock
    let fraction: Double
    @ViewBuilder let digits: () -> Digits
    @Environment(\.colorScheme) private var scheme
    @Environment(\.layoutDirection) private var direction

    var body: some View {
        let width = CGFloat(UITimerRing.strokeWidth(ctx.eval(ring["width"]).number))
        let fixed = ctx.size(block, "width").points ?? ctx.size(block, "height").points
        let track = ctx.color(ring["track"]) ?? UIStyle.color("surface3", accent: ctx.accent) ?? Palette.card2
        let fill = ctx.fill(ring["color"]) ?? .color("accent")
        let shape = ZStack {
            Circle().inset(by: width / 2).stroke(track, lineWidth: width)
            GeometryReader { geo in
                Circle().inset(by: width / 2)
                    .trim(from: 0, to: CGFloat(fraction))
                    .stroke(UIFillResolver(accent: ctx.accent, scheme: scheme).style(fill, width: geo.size.width, height: geo.size.height, rtl: direction == .rightToLeft),
                            style: StrokeStyle(lineWidth: width, lineCap: .round))
                    // from 12 o'clock, clockwise (a clock's hands turn the same way in right-to-left)
                    .rotationEffect(.degrees(-90))
                    .environment(\.layoutDirection, .leftToRight)
            }
            .opacity(fraction > 0 ? 1 : 0)
            digits()
                .padding(.horizontal, width + 12)
        }
        if let fixed {
            shape.frame(width: fixed, height: fixed)
        } else {
            shape.aspectRatio(1, contentMode: .fit).frame(maxWidth: 280, maxHeight: 280)
                .frame(maxWidth: .infinity)
        }
    }
}

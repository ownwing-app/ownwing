import SwiftUI
import OwnWingUI
import PhotosCore
import OwnWingCore

/// Fast scrolling through a long library, like Photos: a handle on the right edge that shows while
/// you scroll; drag it to fly through the years, with the month and year beside your finger and a
/// tick on every new month. Tap the track to jump.
struct TimelineScrubber: View {
    /// 0…1 of the way down
    let fraction: CGFloat
    /// "April 2026" for where the screen is now (nil: an undated list, no label)
    let label: String?
    /// show the handle (recent scrolling)
    let active: Bool
    let jump: (CGFloat) -> Void
    @State private var dragging = false
    @Environment(\.photos) private var style
    @Environment(\.ownwingReducedMotion) private var reduced

    var body: some View {
        GeometryReader { g in
            let track = max(1, g.size.height - 44)
            let y = min(max(0, fraction), 1) * track
            ZStack(alignment: .topTrailing) {
                Color.clear
                if active || dragging {
                    HStack(spacing: 10) {
                        if dragging, let label {
                            Text(label)
                                .font(.system(size: Metrics.type(15), weight: .semibold)).monospacedDigit()
                                .foregroundStyle(PhotosTokens.ink)
                                .padding(.horizontal, 14).frame(height: 36)
                                .glassEffect(.regular, in: Capsule())
                                .transition(.opacity.combined(with: .scale(scale: 0.9, anchor: .trailing)))
                                .contentTransition(.numericText())
                        }
                        handle
                    }
                    .offset(y: y)
                    .transition(.opacity.combined(with: .move(edge: .trailing)))
                }
            }
            .contentShape(Rectangle().size(width: 60, height: g.size.height).offset(x: g.size.width - 60))
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { v in
                    if !dragging { withAnimation(reduced ? nil : .spring(response: 0.25, dampingFraction: 0.9)) { dragging = true }; Haptics.impact(.soft) }
                    jump(min(max(0, (v.location.y - 22) / track), 1))
                }
                .onEnded { _ in withAnimation(reduced ? nil : .easeOut(duration: 0.25)) { dragging = false } })
        }
        .frame(width: dragging ? nil : 60)
        .frame(maxWidth: .infinity, alignment: .trailing)
        .ownwingSensory(.selection, trigger: dragging ? label : nil)
        .animation(reduced ? nil : .easeOut(duration: 0.2), value: active)
        .accessibilityElement()
        .accessibilityLabel(t("ios.photos.scroll_through_the_library", "Scroll through the library"))
        .accessibilityValue(label ?? "")
        .accessibilityAdjustableAction { dir in
            jump(min(max(0, fraction + (dir == .increment ? 0.05 : -0.05)), 1))
        }
    }

    var handle: some View {
        VStack(spacing: 2) {
            Image(systemName: "chevron.up").font(.system(size: Metrics.type(9), weight: .bold))
            Image(systemName: "chevron.down").font(.system(size: Metrics.type(9), weight: .bold))
        }
        .foregroundStyle(dragging ? style.accent.ink : PhotosTokens.ink2)
        .frame(width: 30, height: 44)
        .background(dragging ? AnyShapeStyle(style.accent.accent) : AnyShapeStyle(.regularMaterial), in: Capsule())
        .shadow(color: .black.opacity(0.18), radius: 6, y: 2)
        .padding(.trailing, 6)
        .scaleEffect(dragging ? 1.08 : 1)
    }
}

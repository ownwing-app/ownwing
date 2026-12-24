import SwiftUI

/// One animations setting for the whole app (Home › Settings › Animations, also in Photos'
/// settings): full by default, and reduced either by the owner or by the iPhone's Reduce Motion.
/// Reduced means no movement at all: changes happen at once (modules may cross-fade).
public enum OwnWingMotion {
    public static let key = "ownwing.motion" // "full" | "reduced"

    /// Something landed: a piece in its place, a bird on its floor.
    public static let landing = Animation.spring(duration: 0.5, bounce: 0.42)
    /// Everything else that moves.
    public static let everyday = Animation.spring(duration: 0.35, bounce: 0.15)

    /// No motion of its own under a UI test: XCUITest waits for a still screen.
    public static let still = ProcessInfo.processInfo.environment["OWNWING_DEV_STILL"] == "1"

    /// Applied once at the app's root: with motion reduced, every SwiftUI animation in the
    /// subtree is dropped, and `\.ownwingReducedMotion` tells views to skip their own loops.
    public struct Root: ViewModifier {
        @AppStorage(OwnWingMotion.key) private var raw = "full"
        @Environment(\.accessibilityReduceMotion) private var system
        public init() {}
        public func body(content: Content) -> some View {
            let reduced = raw == "reduced" || system
            content
                .environment(\.ownwingReducedMotion, reduced)
                .transaction { t in if reduced { t.animation = nil } }
        }
    }
}

private struct ReducedMotionKey: EnvironmentKey { static let defaultValue = false }
public extension EnvironmentValues {
    /// true when animations are off (the owner's choice or iOS Reduce Motion)
    var ownwingReducedMotion: Bool {
        get { self[ReducedMotionKey.self] }
        set { self[ReducedMotionKey.self] = newValue }
    }
}

public extension View {
    func ownwingMotion() -> some View { modifier(OwnWingMotion.Root()) }
}

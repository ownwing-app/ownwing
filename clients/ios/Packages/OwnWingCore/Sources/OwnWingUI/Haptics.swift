import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Every haptic in the app goes through here, so one switch (Home › Settings › Haptics) turns them
/// all off. On by default. Use `Haptics.tap()` / `.selection()` / `.success()` from code, and
/// `.ownwingSensory(_:trigger:)` instead of `.sensoryFeedback` on views.
@MainActor
public enum Haptics {
    public static let key = "ownwing.haptics" // true | false
    public static var enabled: Bool { UserDefaults.standard.object(forKey: key) as? Bool ?? true }

    #if canImport(UIKit)
    public static func impact(_ style: UIImpactFeedbackGenerator.FeedbackStyle = .light, intensity: CGFloat = 1) {
        guard enabled else { return }
        UIImpactFeedbackGenerator(style: style).impactOccurred(intensity: intensity)
    }
    public static func notify(_ type: UINotificationFeedbackGenerator.FeedbackType) {
        guard enabled else { return }
        UINotificationFeedbackGenerator().notificationOccurred(type)
    }
    #else
    // A Mac answers a click with the click itself: no haptics outside the trackpad's own
    public enum ImpactStyle { case light, medium, heavy, soft, rigid }
    public enum FeedbackType { case success, warning, error }
    public static func impact(_ style: ImpactStyle = .light, intensity: CGFloat = 1) {}
    public static func notify(_ type: FeedbackType) {}
    #endif
    /// a light tap: buttons that change something small
    public static func tap() { impact(.light) }
    /// a soft tick: moving through values (tabs, segments, scrubbing, pages)
    public static func selection() {
        guard enabled else { return }
        #if canImport(UIKit)
        UISelectionFeedbackGenerator().selectionChanged()
        #endif
    }
    public static func success() { notify(.success) }
    public static func warning() { notify(.warning) }
    public static func error() { notify(.error) }
    /// something landed: a card opened, a sheet snapped, a long press began
    public static func thud() { impact(.medium, intensity: 0.8) }
}

public extension View {
    /// `.sensoryFeedback` that respects the Haptics switch.
    func ownwingSensory<T: Equatable>(_ feedback: SensoryFeedback, trigger: T) -> some View {
        sensoryFeedback(trigger: trigger) { _, _ in Haptics.enabled ? feedback : nil }
    }
}

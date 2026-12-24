import SwiftUI
import UIKit

public extension View {
    /// What can be done with the page's own things (chosen files, a list's tools), in the place and the shape of the
    /// floating bar, which steps aside while it shows.
    func inkBar<Tools: View>(_ shown: Bool = true, @ViewBuilder _ tools: () -> Tools) -> some View {
        modifier(InkBar(shown: shown, tools: tools()))
    }
}

private struct InkBar<Tools: View>: ViewModifier {
    let shown: Bool
    let tools: Tools

    func body(content: Content) -> some View {
        content
            .hidesRoomBar(shown)
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if shown {
                    HStack(spacing: 0) { tools }
                        .buttonStyle(InkBarButtonStyle())
                        .menuIndicator(.hidden)
                        .labelStyle(.iconOnly)
                        .tint(Brand.onBar)
                        .padding(6)
                        .frame(maxWidth: 560, minHeight: Metrics.barHeight)
                        .background(Brand.bar, in: Capsule())
                        .floats()
                        .padding(.horizontal, 14)
                        .padding(.top, 8)
                        .padding(.bottom, Metrics.barBottom - ScreenEdge.bottom)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
    }
}

/// The strip under the home indicator, which what floats reaches into.
@MainActor
enum ScreenEdge {
    static var bottom: CGFloat {
        let window = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
        return min(34, window?.safeAreaInsets.bottom ?? 34)
    }
}

/// A tool on the ink: an icon (or a word) in white, 52 high, sharing the width.
public struct InkBarButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var enabled
    public init() {}
    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 20, weight: .medium))
            .foregroundStyle(Brand.onBar.opacity(enabled ? 1 : 0.4))
            .frame(maxWidth: .infinity, minHeight: 52)
            .background(.white.opacity(configuration.isPressed ? 0.14 : 0), in: Capsule())
            .contentShape(Rectangle())
    }
}

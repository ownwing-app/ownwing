import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// The large title of a screen of `tabs`. The bar around a `TabView` doesn't see its pages scroll, so each page
/// draws the title on its own strip of paint, which leaves with the scroll; the bar shows the small one from then on.
@MainActor @Observable final class UITabTitles {
    /// how far each tab has scrolled
    private var scrolled: [Int: CGFloat] = [:]
    var current = 0
    var collapsed: Bool { (scrolled[current] ?? 0) > 40 }

    func set(_ tab: Int, _ y: CGFloat) { scrolled[tab] = y }
    func offset(_ tab: Int) -> CGFloat { scrolled[tab] ?? 0 }
}

/// One page's share of it: where to say how far it has scrolled.
struct UITabTitle {
    let text: String
    let tab: Int
    let titles: UITabTitles
}

/// Over a tab's page: the title on the paint, above the content and moving with it.
struct UITabTitleZone: ViewModifier {
    let title: UITabTitle?
    @State private var height: CGFloat = 64

    func body(content: Content) -> some View {
        if let title {
            content
                .safeAreaInset(edge: .top, spacing: 0) { Color.clear.frame(height: height) }
                .overlay(alignment: .top) {
                    RoomZone { Text(verbatim: title.text).typeface(.page).accessibilityAddTraits(.isHeader) }
                        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
                        .offset(y: -min(max(0, title.titles.offset(title.tab)), height))
                        .allowsHitTesting(false)
                }
        } else { content }
    }
}

private struct UITabTitlesKey: EnvironmentKey { static let defaultValue: UITabTitles? = nil }
private struct UITabTitleKey: EnvironmentKey { static let defaultValue: UITabTitle? = nil }
extension EnvironmentValues {
    /// Set over a screen whose tabs carry its title.
    var uiTabTitles: UITabTitles? {
        get { self[UITabTitlesKey.self] }
        set { self[UITabTitlesKey.self] = newValue }
    }
    /// The title above the page's own scroll.
    var uiTabTitle: UITabTitle? {
        get { self[UITabTitleKey.self] }
        set { self[UITabTitleKey.self] = newValue }
    }
}

/// On a page's scroll: tells the title how far it has gone.
struct UITabTitleScroll: ViewModifier {
    let title: UITabTitle?
    func body(content: Content) -> some View {
        if let title {
            content.onScrollGeometryChange(for: CGFloat.self) { min(200, max(0, $0.contentOffset.y + $0.contentInsets.top)) } action: { _, y in
                title.titles.set(title.tab, y)
            }
        } else { content }
    }
}

/// The small title in the bar, there once the large one has scrolled away.
struct UITabBarTitle: View {
    let text: String
    let titles: UITabTitles
    @Environment(\.room) private var room
    var body: some View {
        Text(verbatim: text).typeface(.heading).foregroundStyle(room.on).lineLimit(1)
            .opacity(titles.collapsed ? 1 : 0)
            .animation(.easeOut(duration: 0.2), value: titles.collapsed)
            .accessibilityHidden(!titles.collapsed)
    }
}

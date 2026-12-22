import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// The large title of a screen of `tabs`. The bar around a `TabView` doesn't see its pages scroll, so a system large
/// title would stay over them: each page carries the title at its top and scrolls it away, and the bar shows the small
/// one from then on, as the system does.
@MainActor @Observable final class UITabTitles {
    /// the tabs scrolled past their title
    private var past: Set<Int> = []
    var current = 0
    var collapsed: Bool { past.contains(current) }

    func set(_ tab: Int, past isPast: Bool) {
        if isPast { past.insert(tab) } else { past.remove(tab) }
    }
}

/// One page's share of it: the words, and where to say it has scrolled.
struct UITabTitle {
    let text: String
    let tab: Int
    let titles: UITabTitles

    var view: some View {
        Text(verbatim: text).font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
            .frame(maxWidth: .infinity, alignment: .leading)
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
    /// The title the page's own scroll starts with.
    var uiTabTitle: UITabTitle? {
        get { self[UITabTitleKey.self] }
        set { self[UITabTitleKey.self] = newValue }
    }
}

/// On a page's scroll: tells the bar when the title has gone under it.
struct UITabTitleScroll: ViewModifier {
    let title: UITabTitle?
    func body(content: Content) -> some View {
        if let title {
            content.onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 40 } action: { _, past in
                title.titles.set(title.tab, past: past)
            }
        } else { content }
    }
}

/// The small title in the bar, there once the large one has scrolled away.
struct UITabBarTitle: View {
    let text: String
    let titles: UITabTitles
    var body: some View {
        Text(verbatim: text).font(.headline).lineLimit(1)
            .opacity(titles.collapsed ? 1 : 0)
            .animation(.easeOut(duration: 0.2), value: titles.collapsed)
            .accessibilityHidden(!titles.collapsed)
    }
}

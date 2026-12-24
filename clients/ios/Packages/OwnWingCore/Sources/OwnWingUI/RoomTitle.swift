import SwiftUI

// A room's title: 40 pt on the paint under the top row. As the page scrolls it slides up under the bar with the
// paint, the sheet's shoulders come to rest on the bar, and the title shows in the top row.

public extension View {
    /// The page's title on the paint, and what belongs under it (Reminders' day). The page has its scroll view inside.
    func roomTitle<Under: View>(_ title: String, @ViewBuilder under: () -> Under) -> some View { modifier(RoomTitle(title: title, under: under())) }
    /// `fixed`: it stays, for a page whose scroll view is under tools of its own (Calendar's week).
    func roomTitle(_ title: String, fixed: Bool = false) -> some View { modifier(RoomTitle(title: title, under: EmptyView(), fixed: fixed)) }
    /// The title a part of the page names (`names(page:)`).
    func roomTitle() -> some View { modifier(RoomTitle(title: nil, under: EmptyView())) }

    /// This part names the page, for `roomTitle()` around it.
    func names(page title: String) -> some View { navigationTitle(title).transformPreference(PageName.self) { if !title.isEmpty { $0 = title } } }
}

struct PageName: PreferenceKey {
    static let defaultValue: String? = nil
    static func reduce(value: inout String?, nextValue: () -> String?) { value = nextValue() ?? value }
}

/// Set by a page that stands on the ground (`quietRoom`): it says its own title.
struct QuietPage: PreferenceKey {
    static let defaultValue = false
    static func reduce(value: inout Bool, nextValue: () -> Bool) { value = value || nextValue() }
}

/// How far the page has scrolled; only the title and the bar read it, so a scroll redraws nothing else.
@MainActor @Observable
private final class Scrolled {
    var by: CGFloat = 0
    var height: CGFloat = 56
    var gone: Bool { by > height - 22 }
}

private struct RoomTitle<Under: View>: ViewModifier {
    let title: String?
    let under: Under
    var fixed = false
    @State private var named: String?
    @State private var quiet = false
    @State private var scrolled = Scrolled()

    func body(content: Content) -> some View {
        let text = title ?? named ?? ""
        content
            .onScrollGeometryChange(for: CGFloat.self) { $0.contentOffset.y + $0.contentInsets.top } action: { _, y in
                let by = fixed ? 0 : max(0, min(y, 400))
                if by != scrolled.by { scrolled.by = by }
            }
            .safeAreaInset(edge: .top, spacing: 0) { if !quiet { Painted(text: text, under: under, scrolled: scrolled) } }
            .onPreferenceChange(PageName.self) { n in if let n { named = n } }
            .onPreferenceChange(QuietPage.self) { q in quiet = q }
            .navigationTitle(text)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .principal) { InBar(text: text, quiet: quiet, scrolled: scrolled) } }
    }
}

private struct Painted<Under: View>: View {
    let text: String
    let under: Under
    let scrolled: Scrolled
    @Environment(\.room) private var room

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(text).typeface(.page).lineLimit(2).minimumScaleFactor(0.6).accessibilityAddTraits(.isHeader)
            under
        }
        .foregroundStyle(room.on)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 20).padding(.top, 2).padding(.bottom, 12)
        .background(room.paint)
        .overlay(alignment: .bottom) {
            SheetShoulders().fill(room.paint).frame(height: Metrics.sheetRadius).offset(y: Metrics.sheetRadius).allowsHitTesting(false)
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { scrolled.height = $0 }
        .offset(y: -min(scrolled.by, scrolled.height))
    }
}

private struct InBar: View {
    let text: String
    let quiet: Bool
    let scrolled: Scrolled
    @Environment(\.room) private var room
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        let shown = scrolled.gone && !quiet
        Text(text).typeface(.heading).lineLimit(1).foregroundStyle(room.on)
            .opacity(shown ? 1 : 0)
            .offset(y: shown || still ? 0 : 8)
            .animation(.easeOut(duration: 0.18), value: shown)
            .accessibilityHidden(!shown)
    }
}

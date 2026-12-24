import SwiftUI
import OwnWingCore
import OwnWingUI

/// An app in Home's library, or Settings.
struct HubPlace: Identifiable {
    let id: String
    let name: String
    let mark: AppMark.Kind
    /// the module the page zooms out of (nil: Settings, Safari)
    var module: ModuleID?
    /// an app that can't be used yet (connecting, not set up) is drawn faint
    var ready = true
    var unread = 0
    /// what VoiceOver adds: where it opens, when it isn't here
    var hint: String?
    let open: () -> Void
}

/// Home's app library: every app as its logo, the same size, its name under it, four to a row on an iPhone. The
/// first and the last logo of a row stand on the page's edges, in line with the heading.
struct HubLibrary: View {
    let places: [HubPlace]
    /// Settings is the only place: OwnWing's admin has given no app yet
    let none: Bool
    /// between the page's edges
    let width: CGFloat
    let zoom: Namespace.ID
    let add: () -> Void
    @Environment(\.dynamicTypeSize) private var type

    private var wide: Bool { width >= 600 }
    private var logo: CGFloat { wide ? 88 : 64 }
    /// what a cell has on each side of its logo
    private var side: CGFloat { wide ? 18 : 8 }
    private var columns: Int {
        if wide { return max(4, Int((width + 2 * side + 12) / (logo + 2 * side + 12))) }
        return type >= .accessibility3 ? 2 : type >= .xxLarge ? 3 : 4
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            heading
            if none {
                Text(t("ios.app.hub.empty", "No apps yet. Your OwnWing admin chooses which apps you get."))
                    .font(.body).foregroundStyle(Brand.ink2).fixedSize(horizontal: false, vertical: true)
            }
            grid
        }
    }

    private var heading: some View {
        // one line, or the button under the heading when the text is large
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) { title; Spacer(minLength: 0); addButton }
            VStack(alignment: .leading, spacing: 8) { title; addButton }
        }
    }

    private var title: some View {
        Text(t("ios.app.hub.apps", "Your apps")).typeface(.number(20)).foregroundStyle(Brand.ink).lineLimit(1).fixedSize()
            .accessibilityAddTraits(.isHeader)
    }

    private var addButton: some View {
        Button { Haptics.tap(); add() } label: {
            HStack(spacing: 6) {
                Image(systemName: "plus").font(.system(size: 14, weight: .bold))
                Text(t("ios.app.hub.add_app", "Add an app")).lineLimit(1)
            }
            .fixedSize()
        }
        .buttonStyle(.pill)
        .accessibilityIdentifier("hub.add")
    }

    private var grid: some View {
        let n = columns, all = width + 2 * side
        let cell = n >= 4 ? logo + 2 * side : (all - 8 * CGFloat(n - 1)) / CGFloat(n)
        let gap = max(0, (all - cell * CGFloat(n)) / CGFloat(n - 1))
        return VStack(alignment: .leading, spacing: wide ? 28 : 24) {
            ForEach(Array(stride(from: 0, to: places.count, by: n)), id: \.self) { start in
                HStack(alignment: .top, spacing: gap) {
                    ForEach(Array(places[start..<min(start + n, places.count)].enumerated()), id: \.element.id) { i, place in
                        app(place).frame(width: cell).modifier(Land(delay: ArrivalCurve.logoAt(start + i)))
                    }
                }
            }
        }
        .padding(.horizontal, -side)
        .padding(.top, 4)
    }

    private func app(_ p: HubPlace) -> some View {
        Button { Haptics.tap(); p.open() } label: {
            VStack(spacing: 7) {
                AppMark(p.mark, size: logo)
                    .modifier(ZoomSource(id: p.module, namespace: zoom))
                    .overlay(alignment: .topTrailing) { if let n = Notifications.badge(p.unread) { UnreadBadge(text: n).offset(x: 8, y: -8) } }
                Text(verbatim: p.name).typeface(.number(wide ? 16 : 13)).foregroundStyle(Brand.ink)
                    .multilineTextAlignment(.center).lineLimit(2).minimumScaleFactor(0.8)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity)
            }
            .opacity(p.ready ? 1 : 0.4)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .accessibilityElement(children: .ignore)
        .accessibilityAddTraits(.isButton)
        .accessibilityLabel(p.unread > 0 ? t("ios.app.hub.app_unread", "{app}, {count} unread", ["app": p.name, "count": p.unread]) : p.name)
        .accessibilityHint(p.hint ?? "")
        .accessibilityIdentifier("hub.app.\(p.id)")
        .accessibilityShowsLargeContentViewer { Text(verbatim: p.name) }
    }
}

/// An app's unread count on its logo's corner: ink, with a line of the sheet's colour round it.
private struct UnreadBadge: View {
    let text: String
    var body: some View {
        Text(verbatim: text).font(.custom(Typeface.name, fixedSize: 12)).monospacedDigit()
            .foregroundStyle(Brand.onInk)
            .padding(.horizontal, 5)
            .frame(minWidth: 22, minHeight: 22)
            .background(Brand.ink, in: Capsule())
            .padding(2)
            .background(Brand.surface, in: Capsule())
            .fixedSize()
    }
}

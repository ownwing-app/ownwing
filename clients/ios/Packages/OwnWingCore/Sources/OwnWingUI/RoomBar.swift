import SwiftUI
import UIKit
import OwnWingCore

/// A place in an app's floating bar.
public struct RoomPlace<ID: Hashable>: Identifiable {
    public let id: ID
    let title: String
    let symbol: String
    let badge: String?
    let identifier: String?
    public init(_ id: ID, _ title: String, symbol: String, badge: Int = 0, note: String? = nil, identifier: String? = nil) { self.id = id; self.title = title; self.symbol = symbol; self.badge = note ?? Notifications.badge(badge); self.identifier = identifier }
}

/// Whether the floating bar steps aside (choosing items, an editor, a full-screen page).
@MainActor @Observable
public final class RoomBarState {
    private var asked: Set<String> = []
    public init() {}
    public var hidden: Bool { !asked.isEmpty }
    func set(_ key: String, _ on: Bool) { if on { asked.insert(key) } else { asked.remove(key) } }
}

private struct RoomBarStateKey: EnvironmentKey { static let defaultValue: RoomBarState? = nil }
extension EnvironmentValues {
    var roomBarState: RoomBarState? {
        get { self[RoomBarStateKey.self] }
        set { self[RoomBarStateKey.self] = newValue }
    }
}

/// The page under the bar is a floor of paint (`quietRoom`): the main button turns ink, or it would melt into it.
private struct RoomIsQuiet: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues {
    var roomIsQuiet: Bool {
        get { self[RoomIsQuiet.self] }
        set { self[RoomIsQuiet.self] = newValue }
    }
}

private struct HidesRoomBar: ViewModifier {
    let on: Bool
    @Environment(\.roomBarState) private var state
    @State private var key = UUID().uuidString
    @State private var shown = false
    func body(content: Content) -> some View {
        content
            .onAppear { shown = true; state?.set(key, on) }
            .onChange(of: on) { _, on in if shown { state?.set(key, on) } }
            .onDisappear { shown = false; state?.set(key, false) }
    }
}

public extension View {
    /// The floating bar steps aside while this page is on screen (and `on`).
    func hidesRoomBar(_ on: Bool = true) -> some View { modifier(HidesRoomBar(on: on)) }

    /// An app's places in the floating bar, over its `TabView` (each tab `.roomTab()`), and its round main
    /// button beside it. `reselect`: a tap on the open place (nil: back to its first page, else to its top).
    func roomBar<ID: Hashable, Main: View>(_ places: [RoomPlace<ID>], selection: Binding<ID>, reselect: ((ID) -> Void)? = nil, @ViewBuilder main: () -> Main) -> some View {
        modifier(RoomBarFrame(bar: RoomBar(places: places, selection: selection, reselect: reselect), main: main()))
    }
    func roomBar<ID: Hashable>(_ places: [RoomPlace<ID>], selection: Binding<ID>, reselect: ((ID) -> Void)? = nil) -> some View {
        roomBar(places, selection: selection, reselect: reselect) { EmptyView() }
    }

    /// A tab whose place is in the floating bar: the system's bar stays away.
    func roomTab() -> some View { toolbarVisibility(.hidden, for: .tabBar) }

    /// What floats: the bar, a toast, a menu.
    func floats() -> some View { modifier(Floats()) }
}

private struct Floats: ViewModifier {
    @Environment(\.colorScheme) private var scheme
    func body(content: Content) -> some View {
        content.shadow(color: scheme == .dark ? .black.opacity(0.5) : Brand.night.opacity(0.24), radius: 14, y: 10)
    }
}

private struct RoomBarFrame<ID: Hashable, Main: View>: ViewModifier {
    let bar: RoomBar<ID>
    let main: Main
    @State private var state = RoomBarState()
    @State private var typing = false
    @State private var quiet = false
    @State private var edge: CGFloat = 34

    func body(content: Content) -> some View {
        content
            .environment(\.roomBarState, state)
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if !state.hidden && !typing {
                    HStack(spacing: 10) {
                        bar
                        main.environment(\.roomIsQuiet, quiet)
                    }
                    .floats()
                    .frame(maxWidth: 560)
                    .padding(.horizontal, 14)
                    .padding(.top, 8)
                    // 24 above the screen's own edge, over the home indicator's strip
                    .padding(.bottom, Metrics.barBottom - edge)
                    .frame(maxWidth: .infinity)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .onPreferenceChange(QuietPage.self) { q in quiet = q }
            .animation(OwnWingMotion.everyday, value: state.hidden)
            .onGeometryChange(for: CGFloat.self) { $0.safeAreaInsets.bottom } action: { edge = min(Metrics.barBottom + 10, $0) }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in typing = true }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in typing = false }
    }
}

/// The bar itself, the wall's colour like the header (light by day, deep at night): the open place is a drop of the app's bright colour with its name; the others their icons.
struct RoomBar<ID: Hashable>: View {
    let places: [RoomPlace<ID>]
    @Binding var selection: ID
    let reselect: ((ID) -> Void)?
    @Environment(\.room) private var room
    @Namespace private var drop

    /// Six places or more: the first four, then More with the rest (as on the web and Android).
    private var shown: [RoomPlace<ID>] { places.count > 5 ? Array(places.prefix(4)) : places }
    private var rest: [RoomPlace<ID>] { Array(places.dropFirst(shown.count)) }

    var body: some View {
        HStack(spacing: 0) {
            ForEach(shown) { place in
                let on = place.id == selection
                Button { choose(place) } label: { face(place, on: on) }
                    .buttonStyle(.plain)
                    .layoutPriority(on ? 1 : 0)
                    .accessibilityLabel(place.badge.map { "\(place.title), \($0)" } ?? place.title)
                    .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
                    .accessibilityIdentifier(place.identifier ?? "room.place.\(place.id)")
                    .accessibilityShowsLargeContentViewer { Label(place.title, systemImage: place.symbol) }
            }
            if !rest.isEmpty {
                if rest.contains(where: { $0.id == selection }) {
                    more(on: true).fixedSize().layoutPriority(1)
                } else {
                    // a menu doesn't shrink as a button does: the slot does, and the menu lies over it
                    Color.clear.frame(minWidth: 44, maxWidth: .infinity, minHeight: 52, maxHeight: 52).overlay { more(on: false) }
                }
            }
        }
        .padding(6)
        .frame(maxWidth: .infinity, minHeight: Metrics.barHeight)
        .background(room.soft, in: Capsule())
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .accessibilityElement(children: .contain)
    }

    private func more(on: Bool) -> some View {
        let more = RoomPlace(selection, t("ios.room.more", "More"), symbol: "ellipsis")
        return Menu {
            Picker(more.title, selection: Binding(get: { selection }, set: { id in if let place = rest.first(where: { $0.id == id }) { choose(place) } })) {
                ForEach(rest) { Label($0.title, systemImage: $0.symbol).tag($0.id) }
            }
            .pickerStyle(.inline)
            .labelsHidden()
        } label: { face(more, on: on) }
            .menuIndicator(.hidden)
            .buttonStyle(.plain)
            .accessibilityLabel(more.title)
            .accessibilityAddTraits(on ? .isSelected : [])
            .accessibilityIdentifier("room.more")
    }

    private func choose(_ place: RoomPlace<ID>) {
        Haptics.selection()
        if place.id != selection {
            withAnimation(OwnWingMotion.everyday) { selection = place.id }
        } else if let reselect { reselect(place.id) } else { RoomTop.show() }
    }

    private func face(_ place: RoomPlace<ID>, on: Bool) -> some View {
        Group {
            if on {
                // five places beside the main button leave no room for both: its name says it
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 6) { icon(place, on: true).frame(width: 26); name(place) } // a whole width: a symbol's fraction of a point fails the fit
                    name(place).minimumScaleFactor(0.7)
                }
            } else { icon(place, on: false) }
        }
        .foregroundStyle(on ? Brand.night : Brand.ink)
        .padding(.horizontal, on ? 14 : 0)
        .frame(maxWidth: on ? nil : .infinity)
        .frame(minWidth: 44, minHeight: 52)
        .background { if on { Capsule().fill(room.piece).matchedGeometryEffect(id: "drop", in: drop) } }
        .contentShape(Rectangle())
    }

    func icon(_ place: RoomPlace<ID>, on: Bool) -> some View {
        Image(systemName: place.symbol).symbolVariant(on ? .fill : .none).font(.system(size: 20, weight: .medium))
            .overlay(alignment: .topTrailing) { if let badge = place.badge, !on { CountBadge(badge).offset(x: 12, y: -8) } }
    }

    func name(_ place: RoomPlace<ID>) -> some View { Text(place.title).typeface(.chip).lineLimit(1) }
}

/// The app's main button, round, beside the bar. `RoomMain(…) { }` acts at once; with `menu`, it lists what it can make.
public struct RoomMain<Items: View>: View {
    let title: String
    let symbol: String
    let action: (() -> Void)?
    let items: Items
    @Environment(\.room) private var room
    @Environment(\.roomIsQuiet) private var quiet

    public init(_ title: String, symbol: String = "plus", @ViewBuilder menu: () -> Items) { self.title = title; self.symbol = symbol; action = nil; items = menu() }

    public var body: some View {
        Group {
            if let action {
                Button { Haptics.tap(); action() } label: { face }.buttonStyle(PressStyle())
            } else {
                Menu { items } label: { face }.menuIndicator(.hidden)
            }
        }
        .accessibilityLabel(title)
        .accessibilityShowsLargeContentViewer { Label(title, systemImage: symbol) }
    }

    var face: some View {
        Image(systemName: symbol).font(.system(size: 24, weight: .semibold)).foregroundStyle(quiet ? Brand.onBar : Brand.night)
            .frame(width: Metrics.barHeight, height: Metrics.barHeight)
            .background(quiet ? Brand.bar : room.piece, in: Circle())
            .contentShape(Circle())
    }
}

public extension RoomMain where Items == EmptyView {
    init(_ title: String, symbol: String = "plus", action: @escaping () -> Void) { self.title = title; self.symbol = symbol; self.action = action; items = EmptyView() }
}

/// A count on an icon: ink on gold, `99+` above 99.
struct CountBadge: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View {
        Text(verbatim: text).font(.system(size: 11, weight: .bold)).monospacedDigit()
            .foregroundStyle(Brand.night)
            .padding(.horizontal, 5)
            .frame(minWidth: 18, minHeight: 18)
            .background(Brand.gold, in: Capsule())
            .fixedSize()
    }
}

/// A tap on the open place: back to its first page, or up to its top (what iOS's own tab bar does).
@MainActor
enum RoomTop {
    static func show() {
        let windows = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }
        guard var c = windows.first?.rootViewController else { return }
        while let p = c.presentedViewController { c = p }
        guard let nav = visibleStack(c) else { return }
        if nav.viewControllers.count > 1 { nav.popToRootViewController(animated: true); return }
        if let s = nav.topViewController.flatMap({ scroll($0.view) }) {
            s.setContentOffset(CGPoint(x: s.contentOffset.x, y: -s.adjustedContentInset.top), animated: true)
        }
    }

    private static func visibleStack(_ c: UIViewController) -> UINavigationController? {
        if let n = c as? UINavigationController, n.viewIfLoaded?.window != nil { return n }
        if let t = c as? UITabBarController { return t.selectedViewController.flatMap(visibleStack) }
        for child in c.children where child.viewIfLoaded?.window != nil { if let n = visibleStack(child) { return n } }
        return nil
    }

    private static func scroll(_ v: UIView) -> UIScrollView? {
        if let s = v as? UIScrollView, !s.isHidden, s.isScrollEnabled, s.bounds.height > 200 { return s }
        for sub in v.subviews { if let s = scroll(sub) { return s } }
        return nil
    }
}

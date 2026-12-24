import SwiftUI
import UIKit
import OwnWingCore

// An app's room (docs/brand/system/book/5-paint.md): the paint behind the top row and the title, the content on a
// sheet with round shoulders. The bar is the system's, painted: Back and its swipe and pull to refresh are iOS's own.

public extension View {
    /// Around an app's screens: its colours for everything inside.
    func room(_ style: ModuleStyle) -> some View {
        environment(\.room, style).tint(style.text)
    }

    /// On the first page of a navigation stack: every page of the stack gets the painted bar and the sheet.
    func roomStack() -> some View { modifier(RoomStack()) }

    /// Round a page pushed on that stack: the same, with Back on the paint. `back`: false for one shown first (a sheet's).
    func roomPage(back: Bool = true) -> some View { modifier(RoomPage(back: back)) }

    /// While choosing several: no way back until done.
    func holdsBack(_ on: Bool) -> some View { preference(key: HoldsBack.self, value: on) }

    /// On a page that stands on the ground instead of a sheet (empty, done, locked): the bar goes quiet.
    func quietRoom(_ quiet: Bool = true) -> some View { background { if quiet { RoomProbe(quiet: true) } }.preference(key: QuietPage.self, value: quiet) }
}

private struct RoomStack: ViewModifier {
    @Environment(\.room) private var room
    @Environment(\.colorScheme) private var scheme
    func body(content: Content) -> some View {
        content
            .background(RoomProbe(quiet: false))
            // white on the paint by day too: the clock and the battery as well
            .toolbarColorScheme(room.colors.on.light == 0xFFFFFF ? .dark : nil, for: .navigationBar)
            .environment(\.pageScheme, scheme)
    }
}

private extension EnvironmentValues {
    /// Day or night on the page, for its tools: the bar's own can differ (`RoomStack`).
    @Entry var pageScheme: ColorScheme?
}

private struct HoldsBack: PreferenceKey {
    static let defaultValue = false
    static func reduce(value: inout Bool, nextValue: () -> Bool) { value = value || nextValue() }
}

private struct RoomPage: ViewModifier {
    let back: Bool
    @State private var held = false
    @Environment(\.dismiss) private var dismiss
    func body(content: Content) -> some View {
        content
            .roomStack()
            .onPreferenceChange(HoldsBack.self) { h in held = h }
            .navigationBarBackButtonHidden(back)
            .toolbar {
                if back, !held {
                    RoomTool(.topBarLeading) {
                        Button { dismiss() } label: { Image(systemName: "chevron.backward").fontWeight(.semibold).frame(width: 44, height: 44, alignment: .leading).contentShape(Rectangle()) }
                            .accessibilityLabel(t("ios.ui.back", "Back"))
                    }
                }
            }
    }
}

/// The back swipe, which UIKit stops when a page brings its own Back: on for every page but the first.
private final class Back: NSObject, UIGestureRecognizerDelegate {
    private weak var nav: UINavigationController?
    private static var key: UInt8 = 0

    static func keepsSwipe(_ nav: UINavigationController) {
        guard objc_getAssociatedObject(nav, &key) == nil else { return }
        let b = Back()
        b.nav = nav
        objc_setAssociatedObject(nav, &key, b, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
        nav.interactivePopGestureRecognizer?.delegate = b
    }

    func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard let nav else { return false }
        return nav.viewControllers.count > 1 && nav.transitionCoordinator == nil
    }
}

/// Finds the page's navigation bar and paints it.
private struct RoomProbe: UIViewControllerRepresentable {
    let quiet: Bool
    @Environment(\.room) private var room
    func makeUIViewController(context: Context) -> Probe { Probe() }
    func updateUIViewController(_ c: Probe, context: Context) {
        c.quiet = quiet
        c.style = room
        c.paint()
    }

    static func dismantleUIViewController(_ c: Probe, coordinator: ()) { c.leave() }

    final class Probe: UIViewController {
        var quiet = false
        var style = ModuleStyle.ownwing
        override func loadView() {
            view = UIView(); view.isUserInteractionEnabled = false; view.isHidden = true
            registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (p: Probe, _: UITraitCollection) in p.paint() }
        }
        override func didMove(toParent parent: UIViewController?) { super.didMove(toParent: parent); paint() }
        override func viewWillAppear(_ animated: Bool) { super.viewWillAppear(animated); paint() }
        override func viewIsAppearing(_ animated: Bool) { super.viewIsAppearing(animated); paint() }

        /// The page this stands in: the ancestor the navigation controller holds.
        private var page: UIViewController? {
            var c: UIViewController? = self
            while let p = c?.parent { if p is UINavigationController { return c }; c = p }
            return nil
        }

        func paint() {
            guard let nav = navigationController else { return }
            Back.keepsSwipe(nav)
            // the page's day or night, not the bar's
            let paint = UIColor(style.paint).resolvedColor(with: traitCollection), on = UIColor(style.on).resolvedColor(with: traitCollection)
            if quiet {
                guard let page else { return }
                let a = RoomBarLook.appearance(ground: nil, text: UIColor(Brand.ink)), item = page.navigationItem
                item.standardAppearance = a; item.compactAppearance = a; item.scrollEdgeAppearance = a
                Self.quietPages.add(page)
                standsIn = page
                if nav.topViewController === page { Shoulders.show(false, on: nav.navigationBar) }
            } else {
                let a = RoomBarLook.appearance(ground: paint, text: on)
                let bar = nav.navigationBar
                bar.standardAppearance = a; bar.compactAppearance = a; bar.scrollEdgeAppearance = a
                bar.tintColor = on
                Shoulders.on(bar, colour: paint)
                Shoulders.show(!(page.map(Self.quietPages.contains) ?? false), on: bar)
            }
        }

        /// The pages standing on the ground, and the one this keeps so.
        private static let quietPages = NSHashTable<UIViewController>.weakObjects()
        private weak var standsIn: UIViewController?

        /// The page has something to list after all: its bar is painted again.
        func leave() {
            guard let page = standsIn else { return }
            Self.quietPages.remove(page)
            let item = page.navigationItem
            item.standardAppearance = nil; item.compactAppearance = nil; item.scrollEdgeAppearance = nil
            if let nav = page.navigationController, nav.topViewController === page { Shoulders.show(true, on: nav.navigationBar) }
        }
    }
}

/// How a navigation bar is drawn.
public enum RoomBarLook {
    static func appearance(ground: UIColor?, text: UIColor) -> UINavigationBarAppearance {
        let a = UINavigationBarAppearance()
        if let ground { a.configureWithOpaqueBackground(); a.backgroundColor = ground } else { a.configureWithTransparentBackground() }
        a.shadowColor = .clear
        let page = Typeface.uiFont(.page, maximum: 52), heading = Typeface.uiFont(.heading, maximum: 24)
        a.largeTitleTextAttributes = [.font: page, .foregroundColor: text, .kern: -0.03 * page.pointSize]
        a.titleTextAttributes = [.font: heading, .foregroundColor: text]
        // left to itself the system tints the line under the title, unreadable on a paint of its own colour
        a.subtitleTextAttributes = [.foregroundColor: text]
        return a
    }

    /// Every bar that isn't a room's (a sheet's): plain, its titles in Gabarito. Once, at launch.
    @MainActor public static func install() {
        let a = appearance(ground: nil, text: UIColor(Brand.ink)), bar = UINavigationBar.appearance()
        bar.standardAppearance = a; bar.compactAppearance = a; bar.scrollEdgeAppearance = a
    }
}

/// The sheet's round shoulders: two corners of paint that hang from the bar, over the content that scrolls under it.
private final class Shoulders: UIView {
    static func show(_ on: Bool, on bar: UINavigationBar) { bar.subviews.first { $0 is Shoulders }?.isHidden = !on }

    static func on(_ bar: UINavigationBar, colour: UIColor) {
        let s = bar.subviews.compactMap { $0 as? Shoulders }.first ?? {
            let s = Shoulders()
            s.isUserInteractionEnabled = false
            s.backgroundColor = .clear
            s.translatesAutoresizingMaskIntoConstraints = false
            bar.addSubview(s)
            NSLayoutConstraint.activate([
                s.leadingAnchor.constraint(equalTo: bar.leadingAnchor), s.trailingAnchor.constraint(equalTo: bar.trailingAnchor),
                s.topAnchor.constraint(equalTo: bar.bottomAnchor, constant: -0.5), s.heightAnchor.constraint(equalToConstant: Metrics.sheetRadius),
            ])
            return s
        }()
        s.colour = colour
        s.setNeedsDisplay()
    }

    private var colour = UIColor.clear
    override init(frame: CGRect) {
        super.init(frame: frame)
        contentMode = .redraw
    }
    required init?(coder: NSCoder) { nil }

    override func draw(_ rect: CGRect) {
        let r = Metrics.sheetRadius, w = bounds.width
        let p = UIBezierPath()
        p.move(to: .zero); p.addLine(to: CGPoint(x: r, y: 0))
        p.addArc(withCenter: CGPoint(x: r, y: r), radius: r, startAngle: -.pi / 2, endAngle: .pi, clockwise: false)
        p.close()
        p.move(to: CGPoint(x: w, y: 0)); p.addLine(to: CGPoint(x: w - r, y: 0))
        p.addArc(withCenter: CGPoint(x: w - r, y: r), radius: r, startAngle: -.pi / 2, endAngle: 0, clockwise: true)
        p.close()
        colour.setFill()
        p.fill()
    }
}

/// A tool in the top row, on the paint: no glass behind it, in the paint's own text colour.
public struct RoomTool<Content: View>: ToolbarContent {
    let placement: ToolbarItemPlacement
    let content: Content
    public init(_ placement: ToolbarItemPlacement = .topBarTrailing, @ViewBuilder content: () -> Content) { self.placement = placement; self.content = content() }
    public var body: some ToolbarContent {
        ToolbarItem(placement: placement) { OnPaint { content } }
            .sharedBackgroundVisibility(.hidden)
    }
}

/// Icons and words on the paint.
private struct OnPaint<Content: View>: View {
    @Environment(\.room) private var room
    @Environment(\.colorScheme) private var bar
    @Environment(\.pageScheme) private var page
    @ViewBuilder let content: Content
    var body: some View {
        content.font(.system(size: 19, weight: .medium)).foregroundStyle(room.on).tint(room.on).environment(\.colorScheme, page ?? bar)
    }
}

/// More paint under the title, for what belongs to the whole page (Reminders' day): then the sheet's shoulders.
public struct RoomZone<Content: View>: View {
    @Environment(\.room) private var room
    let content: Content
    public init(@ViewBuilder content: () -> Content) { self.content = content() }
    public var body: some View {
        content
            .foregroundStyle(room.on)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 20)
            .padding(.bottom, 14)
            .background(room.paint)
            .overlay(alignment: .bottom) {
                SheetShoulders().fill(room.paint).frame(height: Metrics.sheetRadius).offset(y: Metrics.sheetRadius).allowsHitTesting(false)
            }
    }
}

/// The two corners of paint above a sheet.
public struct SheetShoulders: Shape {
    public init() {}
    public func path(in rect: CGRect) -> Path {
        Path(rect).subtracting(Path(UnevenRoundedRectangle(topLeadingRadius: rect.height, topTrailingRadius: rect.height, style: .circular).path(in: rect).cgPath))
    }
}

import SwiftUI
import OwnWingCore

public extension Color {
    /// 0xRRGGBB
    init(hex: UInt32, opacity: Double = 1) {
        self.init(.sRGB, red: Double((hex >> 16) & 0xff) / 255, green: Double((hex >> 8) & 0xff) / 255, blue: Double(hex & 0xff) / 255, opacity: opacity)
    }

    /// "#rrggbb" or "#rgb"; nil for anything else (names).
    init?(css: String) {
        guard let v = UInt32(css: css) else { return nil }
        self.init(hex: v)
    }

    init(light: UInt32, dark: UInt32) {
        self.init(UIColor { $0.userInterfaceStyle == .dark ? UIColor(Color(hex: dark)) : UIColor(Color(hex: light)) })
    }

    init(_ pair: RoomColors.Pair) { self.init(light: pair.light, dark: pair.dark) }

    /// Any colour's own set, as an app's is worked out (a calendar's or a list's colour, chosen by a person).
    var room: ModuleStyle {
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        UIColor(self).resolvedColor(with: UITraitCollection(userInterfaceStyle: .light)).getRed(&r, green: &g, blue: &b, alpha: &a)
        func byte(_ v: CGFloat) -> UInt32 { UInt32((max(0, min(1, v)) * 255).rounded()) }
        return ModuleStyle.of(byte(r) << 16 | byte(g) << 8 | byte(b))
    }
}

public extension UInt32 {
    /// "#rrggbb" or "#rgb" as 0xRRGGBB.
    init?(css: String) {
        var s = css.trimmingCharacters(in: .whitespaces)
        guard s.hasPrefix("#") else { return nil }
        s.removeFirst()
        if s.count == 3 { s = s.map { "\($0)\($0)" }.joined() }
        guard s.count == 6, let v = UInt32(s, radix: 16) else { return nil }
        self = v
    }
}

/// What a screen uses OwnWing's colours (`Brand`) for. Pages and lists sit on the sheet; an app's own
/// colours are its room's (`\.room`, `ModuleStyle`).
public enum Palette {
    /// OwnWing's own fill: its main button, a switch that is on. `accentInk` on it.
    public static let accent = Brand.paint
    public static let accentInk = Brand.onPaint
    /// Its links and small icons.
    public static let accentText = Brand.blueText
    /// Its chips and selected rows.
    public static let accentSoft = Brand.blueSoft
    /// The sheet a page's content is on.
    public static let bg = Brand.surface
    /// A card on the sheet.
    public static let card = Brand.ground
    /// Fields' and search's wells, a pressed row.
    public static let card2 = Brand.well
    /// Primary text.
    public static let label = Brand.ink
    /// Secondary text, a row's value.
    public static let label2 = Brand.ink3
    /// Chevrons, placeholders, what is off.
    public static let label3 = Brand.edge
    /// Hairlines between rows.
    public static let separator = Brand.line
    public static let danger = Brand.danger
    public static let success = Brand.success
    /// A warning's sign, on `Brand.goldSoft`.
    public static let warning = Color(light: 0x8A5A00, dark: 0xFFC83D)
}

/// An app's colours on screen (`RoomColors`, by day and by night).
public struct ModuleStyle: Sendable, Equatable {
    public let colors: RoomColors
    /// The bright colour, the same day and night: its place in the bar, its puzzle piece. Ink on it.
    public let piece: Color
    /// The app's main button, what is chosen, and the floor of a quiet page.
    public let paint: Color
    /// Text and icons on `paint`.
    public let on: Color
    /// Links and small icons, on the sheet or on `soft`.
    public let text: Color
    /// The room itself, behind the top row and the title (`Brand.ink` on it); chips, icons' tiles, selected rows.
    public let soft: Color

    public init(_ colors: RoomColors) {
        self.colors = colors
        piece = Color(hex: colors.piece); paint = Color(colors.paint); on = Color(colors.on); text = Color(colors.text); soft = Color(colors.soft)
    }
    /// From an app's one colour, 0xRRGGBB.
    public init(_ color: UInt32) { self.init(RoomColors(color)) }

    /// The same, worked out once a colour: for one read again at every drawing.
    public static func of(_ color: UInt32) -> ModuleStyle {
        cacheLock.lock(); defer { cacheLock.unlock() }
        if let s = cache[color] { return s }
        let s = ModuleStyle(color)
        cache[color] = s
        return s
    }
    private static let cacheLock = NSLock()
    nonisolated(unsafe) private static var cache: [UInt32: ModuleStyle] = [:]

    /// OwnWing's own pages: Settings, sign-in, the lock.
    public static let ownwing = ModuleStyle(.ownwing)

    // the core apps', by name
    public static let photos = ModuleStyle(Brand.pieces["photos"]!)
    public static let files = ModuleStyle(Brand.pieces["files"]!)
    public static let notes = ModuleStyle(Brand.pieces["notes"]!)
    public static let calendar = ModuleStyle(Brand.pieces["calendar"]!)
    public static let reminders = ModuleStyle(Brand.pieces["reminders"]!)
    public static let contacts = ModuleStyle(Brand.pieces["contacts"]!)

    public static func == (a: ModuleStyle, b: ModuleStyle) -> Bool { a.colors == b.colors }
}

private struct RoomKey: EnvironmentKey { static let defaultValue = ModuleStyle.ownwing }
public extension EnvironmentValues {
    /// The colours of the app whose screen this is; OwnWing's outside one.
    var room: ModuleStyle {
        get { self[RoomKey.self] }
        set { self[RoomKey.self] = newValue }
    }
}

/// How a module looks: its logo and its colours. The core modules' are here; an extension's module
/// brings its own (`OwnWingModule.look`).
public struct ModuleLook: Sendable {
    public let mark: AppMark.Kind
    public let style: ModuleStyle
    /// Everything from the logo's colour.
    public init(mark: AppMark.Kind) { self.mark = mark; style = ModuleStyle(mark.color) }

    public static let core: [ModuleID: ModuleLook] = [
        .photos: ModuleLook(mark: .photos), .files: ModuleLook(mark: .files), .notes: ModuleLook(mark: .notes),
        .calendar: ModuleLook(mark: .calendar), .reminders: ModuleLook(mark: .reminders), .contacts: ModuleLook(mark: .contacts),
    ]
    /// A module that registered none.
    public static let plain = ModuleLook(mark: .plain)

    private static let lock = NSLock()
    nonisolated(unsafe) private static var registered: [ModuleID: ModuleLook] = [:]

    /// An extension module's look (`OwnWingModule.register()`).
    public static func register(_ look: ModuleLook, for m: ModuleID) {
        lock.lock(); defer { lock.unlock() }
        registered[m] = look
    }

    public static func of(_ m: ModuleID) -> ModuleLook {
        lock.lock(); defer { lock.unlock() }
        return core[m] ?? registered[m] ?? plain
    }
}

public extension ModuleID {
    var style: ModuleStyle { ModuleLook.of(self).style }
    /// the app's logo
    var mark: AppMark.Kind { ModuleLook.of(self).mark }
}

/// The spacing scale, the same lengths as the web's `--space-*` and Android's `Space`. Every distance between
/// things is one of these.
public enum Space {
    public static let xxs: CGFloat = 2
    public static let xs: CGFloat = 4
    public static let sm: CGFloat = 8
    public static let md: CGFloat = 12
    public static let lg: CGFloat = 16
    public static let xl: CGFloat = 24
    public static let xxl: CGFloat = 32
}

/// The components' own measures (docs/brand/system/book).
public enum Metrics {
    public static let cardRadius: CGFloat = 20
    public static let cardPadding: CGFloat = Space.lg
    /// the sheet's top corners, a dialog's
    public static let sheetRadius: CGFloat = 28
    public static let fieldRadius: CGFloat = 14
    public static let photoRadius: CGFloat = 10
    public static let gap: CGFloat = Space.lg
    /// the page's edge
    public static let gutter: CGFloat = Space.lg
    public static let segmentHeight: CGFloat = 44
    public static let segmentInset: CGFloat = Space.xs
    /// a main button's and a field's height
    public static let controlHeight: CGFloat = 52
    /// the floating bar, and what it and its gap take from the bottom of the screen
    public static let barHeight: CGFloat = 64
    public static let barBottom: CGFloat = 24
}

/// A list on the sheet: flat rows with hairlines between, its groups' headings in Gabarito. Settings and forms too.
public struct GroupedList<Content: View>: View {
    private let content: Content
    public init(@ViewBuilder content: () -> Content) { self.content = content() }
    public var body: some View {
        List { content.sheetRows() }
            .sheetList()
    }
}

public extension View {
    /// The rows inside a list on the sheet.
    func sheetRows() -> some View {
        listSectionSeparator(.hidden)
            .listRowBackground(Brand.surface)
            .listRowSeparatorTint(Brand.line)
            .listRowInsets(EdgeInsets(top: 10, leading: Metrics.gutter, bottom: 10, trailing: Metrics.gutter))
    }

    /// A list as the sheet draws it, for one that needs its own `List` (a selection, a plain style).
    func sheetList() -> some View {
        listStyle(.insetGrouped)
            .contentMargins(.horizontal, 0, for: .scrollContent)
            .contentMargins(.top, 14, for: .scrollContent)
            .environment(\.defaultMinListRowHeight, 52)
            .scrollContentBackground(.hidden)
            .background(Brand.surface.ignoresSafeArea())
    }
}

public extension EdgeInsets {
    /// A row that brings its own height (a card, a well), on the page's edges.
    static let sheet = EdgeInsets(top: 0, leading: Metrics.gutter, bottom: 0, trailing: Metrics.gutter)
}

/// A group's heading on the sheet.
public struct SectionHead: View {
    let text: String
    public init(_ text: String) { self.text = text }
    public var body: some View {
        Text(text).typeface(.label).foregroundStyle(Brand.ink2).textCase(nil)
            .listRowInsets(EdgeInsets(top: 8, leading: Metrics.gutter, bottom: 6, trailing: Metrics.gutter))
            .accessibilityAddTraits(.isHeader)
    }
}

public extension Section where Parent == SectionHead, Content: View, Footer == EmptyView {
    init(head: String, @ViewBuilder content: () -> Content) {
        self.init(content: content, header: { SectionHead(head) })
    }
}

/// A viewer's or a photo editor's room: always dark, whatever the phone is set to.
public enum Darkroom {
    public static let bg = Color(hex: 0x0A0D26)
    /// Its bars and buttons, then what stands on them.
    public static let bg2 = Color(hex: 0x151A3D)
    public static let bg3 = Color(hex: 0x20264F)
    public static let ink = Color(hex: 0xF3F5FF)
    public static let ink2 = Color(hex: 0xC3CAF0)
}

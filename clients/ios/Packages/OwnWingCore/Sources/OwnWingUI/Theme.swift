import SwiftUI
import OwnWingCore

public extension Color {
    /// 0xRRGGBB
    init(hex: UInt32, opacity: Double = 1) {
        self.init(.sRGB, red: Double((hex >> 16) & 0xff) / 255, green: Double((hex >> 8) & 0xff) / 255, blue: Double(hex & 0xff) / 255, opacity: opacity)
    }

    /// "#rrggbb" or "#rgb"; nil for anything else (gradients, names).
    init?(css: String) {
        var s = css.trimmingCharacters(in: .whitespaces)
        guard s.hasPrefix("#") else { return nil }
        s.removeFirst()
        if s.count == 3 { s = s.map { "\($0)\($0)" }.joined() }
        guard s.count == 6, let v = UInt32(s, radix: 16) else { return nil }
        self.init(hex: v)
    }
}

/// OwnWing's tokens (.claude/skills/ownwing-design § Tokens, the same as OwnWing's
/// `apps/auth/web/src/styles.css`): one Apple-blue accent, the grouped grey behind white inset
/// cards, the system's label and separator greys, light and dark. The shell (hub, launcher,
/// Settings, sign-in, the lock) is built from these; each module keeps its own accent inside its
/// own screens (`ModuleLook`, the module's theme).
public enum Palette {
    // MARK: OwnWing tokens

    /// Buttons, links, selection, focus, toggles on.
    public static let accent = Color(light: 0x1068F0, dark: 0x3D8BFF)
    /// The accent as text or a glyph (links, tinted labels, icons), the web's `--accent-text`: the
    /// accent itself is below 4.5:1 as text on a dark surface and on the grouped grey. Fills keep `accent`.
    public static let accentText = Color(light: 0x0B5AD6, dark: 0x7FB0FF)
    /// Selected rows, an info wash.
    public static let accentSoft = Color(light: 0xE6F0FF, dark: 0x14233D)
    /// The OwnWing tile and hero marks only, never a page background.
    public static let brandGradient = LinearGradient(colors: [Color(hex: 0x4A94FF), Color(hex: 0x1060F0)], startPoint: .top, endPoint: .bottom)
    /// The grouped background behind everything.
    public static let bg = Color(light: 0xF2F2F7, dark: 0x000000)
    /// The grouped surface: inset groups, the sign-in card, sheets.
    public static let card = Color(light: 0xFFFFFF, dark: 0x1C1C1E)
    /// Inputs, segmented controls, a well inside a card.
    public static let card2 = Color(light: 0xF2F2F7, dark: 0x2C2C2E)
    /// Primary text.
    public static let label = Color(light: 0x000000, dark: 0xFFFFFF)
    /// Secondary text, a row's value on the right.
    public static let label2 = Color(light: 0x3C3C43, lightOpacity: 0.6, dark: 0xEBEBF5, darkOpacity: 0.6)
    /// Placeholders, chevrons, disabled.
    public static let label3 = Color(light: 0x3C3C43, lightOpacity: 0.3, dark: 0xEBEBF5, darkOpacity: 0.3)
    /// Hairlines between rows.
    public static let separator = Color(light: 0x3C3C43, lightOpacity: 0.29, dark: 0x545458, darkOpacity: 0.65)
    /// Destructive rows and buttons (red text, never a red fill on a whole card).
    public static let danger = Color(light: 0xFF3B30, dark: 0xFF453A)
    /// States only (a dot, a check).
    public static let success = Color(light: 0x34C759, dark: 0x30D158)
    /// States only.
    public static let warning = Color(light: 0xFF9500, dark: 0xFF9F0A)

    // MARK: the console's names, kept for the modules' shared pieces (Card, MessageView, StatTile…)

    /// The grouped background (`bg`).
    public static let canvas = bg
    /// The grouped background (`bg`).
    public static let shell = bg
    /// The grouped surface (`card`).
    public static let surface = card
    /// An opaque hairline for strokes around capsules and cards.
    public static let line = Color(light: 0xE5E5EA, dark: 0x38383A)
    /// Primary text (`label`).
    public static let ink = label
    /// Secondary text, readable on a card (a touch darker than `label2`).
    public static let ink2 = Color(light: 0x525257, dark: 0xB4B4BA)
    /// Tertiary text that must still be read (footnotes, captions).
    public static let ink3 = Color(light: 0x6E6E73, dark: 0x8E8E94)
    /// The main action: the accent (no black buttons).
    public static let primary = accent
    public static let primaryInk = Color.white
    /// Money and state only: paid / up, overdue / down. Never decoration.
    public static let up = Color(hex: 0x05893E)
    public static let down = Color(hex: 0xD02B31)
}

public extension Color {
    /// The text variant of an accent given as 0xRRGGBB (`AccentText`): lighter in dark mode, deeper in light, 4.5:1.
    init(accentText hex: UInt32) {
        self.init(light: AccentText.hex(hex, dark: false), dark: AccentText.hex(hex, dark: true))
    }

    /// This accent as text or a glyph: the same hue, lightened in dark mode and deepened in light
    /// until it reads at 4.5:1 (`AccentText`). For a fill, use the colour itself.
    var accentText: Color {
        func rgb(_ style: UIUserInterfaceStyle) -> UInt32 {
            let ui = UIColor(self).resolvedColor(with: UITraitCollection(userInterfaceStyle: style))
            var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
            ui.getRed(&r, green: &g, blue: &b, alpha: &a)
            func byte(_ v: CGFloat) -> UInt32 { UInt32((max(0, min(1, v)) * 255).rounded()) }
            return byte(r) << 16 | byte(g) << 8 | byte(b)
        }
        return Color(light: AccentText.hex(rgb(.light), dark: false), dark: AccentText.hex(rgb(.dark), dark: true))
    }

    init(light: UInt32, dark: UInt32) {
        self.init(light: light, lightOpacity: 1, dark: dark, darkOpacity: 1)
    }

    init(light: UInt32, lightOpacity: Double, dark: UInt32, darkOpacity: Double) {
        self.init(UIColor { $0.userInterfaceStyle == .dark ? UIColor(Color(hex: dark, opacity: darkOpacity)) : UIColor(Color(hex: light, opacity: lightOpacity)) })
    }
}

public struct ModuleStyle: Sendable {
    public let accent: Color
    public let accent2: Color
    /// Text/icons drawn on the accent.
    public let accentInk: Color
    public let accentSoft: Color
    /// The accent as text or a glyph on the screen's surface (4.5:1); `accent` stays for fills.
    public var accentText: Color { accent.accentText }

    public init(accent: Color, accent2: Color, accentInk: Color, accentSoft: Color) {
        self.accent = accent; self.accent2 = accent2; self.accentInk = accentInk; self.accentSoft = accentSoft
    }

    public var gradient: LinearGradient {
        LinearGradient(colors: [accent, accent2], startPoint: .topLeading, endPoint: .bottomTrailing)
    }
}

/// How a module looks in the OwnWing family: its mark and its colours. The core modules' are
/// here; an extension's module brings its own (`OwnWingModule.look`).
public struct ModuleLook: Sendable {
    public let mark: AppMark.Kind
    public let style: ModuleStyle
    public init(mark: AppMark.Kind, style: ModuleStyle) { self.mark = mark; self.style = style }

    public static let core: [ModuleID: ModuleLook] = [
        .photos: ModuleLook(mark: .photos, style: ModuleStyle(accent: Color(hex: 0xF4CE23), accent2: Color(hex: 0xF9AD00), accentInk: Color(hex: 0x211909), accentSoft: Color(light: 0xFCF3C5, dark: 0x332B0E))),
        .files: ModuleLook(mark: .files, style: ModuleStyle(accent: Color(hex: 0x5B6CFF), accent2: Color(hex: 0x4338CA), accentInk: .white, accentSoft: Color(light: 0xE8EAFF, dark: 0x1E2147))),
        .notes: ModuleLook(mark: .notes, style: ModuleStyle(accent: Color(hex: 0xBF4E0A), accent2: Color(hex: 0xA23E08), accentInk: .white, accentSoft: Color(light: 0xFFEBDD, dark: 0x3A2414))),
        .calendar: ModuleLook(mark: .calendar, style: ModuleStyle(accent: Color(hex: 0xC8282E), accent2: Color(hex: 0xA81F25), accentInk: .white, accentSoft: Color(light: 0xFDECEC, dark: 0x3A1616))),
        .reminders: ModuleLook(mark: .reminders, style: ModuleStyle(accent: Color(hex: 0x008474), accent2: Color(hex: 0x006B5E), accentInk: .white, accentSoft: Color(light: 0xE0F4F0, dark: 0x0F2E2A))),
        .contacts: ModuleLook(mark: .contacts, style: ModuleStyle(accent: Color(hex: 0x5B6983), accent2: Color(hex: 0x46536A), accentInk: .white, accentSoft: Color(light: 0xECEFF4, dark: 0x232831))),
    ]
    /// A module that registered none: grey.
    public static let plain = ModuleLook(mark: .plain, style: ModuleStyle(accent: Color(hex: 0x8E8E94), accent2: Color(hex: 0x636366), accentInk: .white, accentSoft: Color(light: 0xEDEDF0, dark: 0x2A2A2E)))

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
    /// the app's mark in the OwnWing family
    var mark: AppMark.Kind { ModuleLook.of(self).mark }
}

/// The spacing scale, the same lengths as the web's `--space-*` and Android's `Space` (ownwing-design
/// tokens.md § Spacing and components; the adaptive UI's README § 3). Every distance between things is one of these.
public enum Space {
    public static let xxs: CGFloat = 2
    public static let xs: CGFloat = 4
    public static let sm: CGFloat = 8
    public static let md: CGFloat = 12
    public static let lg: CGFloat = 16
    public static let xl: CGFloat = 24
    public static let xxl: CGFloat = 32
}

/// The components' own measures (tokens.md § Spacing and components).
public enum Metrics {
    public static let cardRadius: CGFloat = 24
    public static let cardPadding: CGFloat = 20
    public static let gap: CGFloat = Space.lg
    public static let labRadius: CGFloat = 14
    /// a button's or a field's corner (`r-control`)
    public static let controlRadius: CGFloat = 14
    /// the page's edge
    public static let gutter: CGFloat = Space.lg
    /// the segmented control: a 40 pt capsule, a 4 pt inset around a 32 pt pill
    public static let segmentHeight: CGFloat = 40
    public static let segmentInset: CGFloat = Space.xs
    /// a main button's and a field's height
    public static let controlHeight: CGFloat = 50
}

/// A settings-like screen's groups: an inset grouped `List`.
public struct GroupedList<Content: View>: View {
    private let content: Content
    public init(@ViewBuilder content: () -> Content) { self.content = content() }
    public var body: some View {
        List { content }
            .listStyle(.insetGrouped)
    }
}

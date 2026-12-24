import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// What a block reads while it draws: the screen and the names in scope (its `repeat`'s `item`, a
/// form's values, an `absolute`'s `box`). Passed down the environment.
@MainActor
struct UICtx {
    let screen: UIScreenModel
    let scope: ExprScope
    var form: UIFormModel?
    var formID: String?
    /// the ink the nearest gradient `background` above asks for (§ 3, the ink rule); nil outside one
    var ink: UIFill.Ink?
    /// on a block painted in the accent or a named colour: the one ink that reads there
    var onSolid: Color?
    /// the `accent` token as a fill: the extension's colour, or the document's own `accent` (§ 2, revision 3)
    var accent: Color { screen.accent(in: scope).room.paint }
    /// the accent as text or a glyph: it reads on the sheet, day and night (`RoomColors`)
    var accentText: Color { onSolid ?? accent.room.text }

    func layered(_ names: [String: JSON]) -> UICtx {
        UICtx(screen: screen, scope: LayeredScope(names, over: scope), form: form, formID: formID, ink: ink, onSolid: onSolid)
    }

    func eval(_ j: JSON?) -> JSON { j.map { screen.eval($0, scope: scope) } ?? .null }
    func prop(_ b: UIBlock, _ k: String) -> JSON { eval(b[k]) }

    /// A text value: nil when null.
    func text(_ j: JSON?) -> String? {
        let v = eval(j)
        switch v {
        case .null: return nil
        case .string(let s): return s
        default: return Expr.str(v)
        }
    }
    func text(_ b: UIBlock, _ k: String) -> String? { text(b[k]) }
    func bool(_ b: UIBlock, _ k: String, _ d: Bool) -> Bool {
        let v = prop(b, k)
        if case .bool(let x) = v { return x }
        return v.isNull ? d : v.truthy
    }
    func number(_ b: UIBlock, _ k: String) -> Double? { prop(b, k).number }
    func int(_ b: UIBlock, _ k: String) -> Int? { prop(b, k).int }

    func fire(_ actions: [UIScreenAction], locals: [String: JSON] = [:], owner: String? = nil) {
        screen.fire(actions, scope: scope, locals: locals, owner: owner)
    }

    // MARK: values (§ 3)

    /// A colour drawn as words or a glyph: the accent's and a named colour's text variant; fills use `color`.
    func textColor(_ j: JSON?) -> Color? {
        guard case .string(let s) = eval(j) else { return nil }
        if s == "accent" { return accentText }
        return UIStyle.named[s].map { ModuleStyle.of($0).text } ?? color(j)
    }

    /// `ink`, `ink2` and `ink3` on a gradient or a body of colour are the ink that reads on it (§ 3); other tokens are as they are.
    func color(_ j: JSON?) -> Color? {
        guard case .string(let s) = eval(j) else { return nil }
        if let onSolid, ["ink", "ink2", "ink3", "primaryInk"].contains(s) { return onSolid }
        if let ink, let mapped = ink.color(for: s) { return Color(uiHex: mapped) }
        return UIStyle.color(s, accent: accent)
    }

    /// The default colour of text and icons: `ink`, which on a gradient or a body of colour is its ink.
    var defaultInk: Color { onSolid ?? ink.flatMap { Color(uiHex: $0.tokens.ink) } ?? Brand.ink }

    func space(_ j: JSON?, _ d: CGFloat = 0) -> CGFloat {
        let v = eval(j)
        if let n = v.number { return CGFloat(n) }
        if let s = v.string, let t = UIStyle.spaces[s] { return t }
        return d
    }

    func radius(_ j: JSON?) -> CGFloat? {
        let v = eval(j)
        if let n = v.number { return CGFloat(n) }
        if let s = v.string { return s == "pill" ? 9999 : UIStyle.radii[s] }
        return nil
    }

    /// `width`-like sizes: points, or "fill" (nil points, `fill` true).
    func size(_ b: UIBlock, _ k: String) -> (points: CGFloat?, fill: Bool) {
        let v = prop(b, k)
        if let n = v.number { return (CGFloat(n), false) }
        if v.string == "fill" { return (nil, true) }
        if v.string == "readable" { return (680, false) }
        return (nil, false)
    }

    func insets(_ b: UIBlock) -> EdgeInsets? {
        guard let p = b["padding"] else { return nil }
        let v = eval(p)
        if case .map(let m) = v {
            var t: CGFloat = 0, l: CGFloat = 0, bo: CGFloat = 0, tr: CGFloat = 0
            // later keys win: all, then horizontal/vertical, then each side
            for k in ["all", "horizontal", "vertical", "top", "bottom", "start", "end"] {
                guard let x = m[k] else { continue }
                let n = space(x)
                switch k {
                case "all": t = n; l = n; bo = n; tr = n
                case "horizontal": l = n; tr = n
                case "vertical": t = n; bo = n
                case "top": t = n
                case "bottom": bo = n
                case "start": l = n
                default: tr = n
                }
            }
            return EdgeInsets(top: t, leading: l, bottom: bo, trailing: tr)
        }
        let n = space(v)
        return n == 0 ? nil : EdgeInsets(top: n, leading: n, bottom: n, trailing: n)
    }

    func font(_ b: UIBlock, _ k: String = "style") -> Font {
        UIStyle.font(text(b, k) ?? "body")
    }
}

private struct UICtxKey: EnvironmentKey { static let defaultValue: UICtx? = nil }
extension EnvironmentValues {
    var uiCtx: UICtx? {
        get { self[UICtxKey.self] }
        set { self[UICtxKey.self] = newValue }
    }
}

/// Where a block's gesture coordinates are measured: the nearest `absolute`'s space.
private struct UISpaceKey: EnvironmentKey { static let defaultValue: String? = nil }
/// Inside a list drawn in the page's own scroll: no `List` around the rows, so no swipe on them.
private struct UIEmbeddedKey: EnvironmentKey { static let defaultValue = false }
/// The axes of the scroll views around a block: a drag on one of them needs a long press first (§ 4.6).
private struct UIScrollAxesKey: EnvironmentKey { static let defaultValue: Set<Axis> = [] }
/// A stack's main axis, for `fill` and `grow`.
private struct UIGrowAxisKey: EnvironmentKey { static let defaultValue: Axis? = nil }
extension EnvironmentValues {
    var uiSpace: String? {
        get { self[UISpaceKey.self] }
        set { self[UISpaceKey.self] = newValue }
    }
    var uiEmbedded: Bool {
        get { self[UIEmbeddedKey.self] }
        set { self[UIEmbeddedKey.self] = newValue }
    }
    var uiScrollAxes: Set<Axis> {
        get { self[UIScrollAxesKey.self] }
        set { self[UIScrollAxesKey.self] = newValue }
    }
    var uiParentAxis: Axis? {
        get { self[UIGrowAxisKey.self] }
        set { self[UIGrowAxisKey.self] = newValue }
    }
}

/// The tokens of § 3 in OwnWing's palette (iPhone column).
enum UIStyle {
    static let spaces: [String: CGFloat] = ["none": 0, "xxs": 2, "xs": 4, "sm": 8, "md": 12, "lg": 16, "xl": 24, "xxl": 32]
    static let radii: [String: CGFloat] = ["none": 0, "small": 8, "control": 14, "card": 24, "sheet": 28]

    static func color(_ s: String, accent: Color) -> Color? {
        if s.hasPrefix("#") { return Color(uiHex: s) }
        switch s {
        case "accent": return accent
        case "accentSoft": return accent.room.soft
        case "ink": return Brand.ink
        case "ink2": return Brand.ink2
        case "ink3": return Brand.ink3
        case "canvas": return Palette.bg
        case "surface": return Palette.card
        case "surface2", "surface3": return Palette.card2
        case "line": return Palette.separator
        case "lineStrong": return Palette.label3
        case "primary": return Brand.ink
        // on a `primary` fill; on a body of colour, its ink (`onSolid`)
        case "primaryInk": return Brand.onInk
        case "danger": return Palette.danger
        case "success": return Palette.success
        case "warning": return Palette.warning
        case "clear": return .clear
        default: return named[s].map { ModuleStyle.of($0).paint }  // an unknown token is ignored (§ 13)
        }
    }

    /// The named colours, the same on the web, iPhone and Android: each a piece, worked out as an app's is
    /// (`ModuleStyle`): `paint` as a fill, `text` as words and thin icons, `soft` as a chip's ground.
    static let named: [String: UInt32] = [
        "red": 0xFF6152, "orange": 0xFF9A3D, "yellow": 0xFFC83D, "green": 0x2DBE8D, "mint": 0xA3D43B, "teal": 0x17B8C4, "cyan": 0x36A9FF,
        "blue": 0x3B6CFF, "indigo": 0x323B78, "purple": 0x9A7BFF, "pink": 0xFF7FA8, "brown": 0xD9A066, "gray": 0x8FA9CC,
    ]

    /// A chart's colours, in order, when it names none: the accent, then the others but one that is the accent's own.
    static func series(accent: Color) -> [Color] {
        let own = accent.room.colors.piece
        return [accent] + ["cyan", "yellow", "green", "pink", "teal", "orange", "purple", "brown", "mint", "gray"]
            .compactMap { named[$0].map(ModuleStyle.of) }.filter { $0.colors.piece != own }.map(\.paint)
    }

    static func font(_ style: String) -> Font {
        switch style {
        case "largeTitle": return .display(.page)
        case "title": return .display(.moment)
        case "title2": return .display(.title)
        case "title3": return .display(.heading)
        case "headline": return .display(.button)
        case "callout": return .callout
        case "subheadline": return .subheadline
        case "footnote": return .footnote
        case "caption": return .caption
        case "caption2": return .caption2
        default: return .body
        }
    }

    /// Gabarito comes in one weight: asking for another would fall back to the system's font.
    static func isDisplay(_ style: String?) -> Bool { ["largeTitle", "title", "title2", "title3", "headline"].contains(style ?? "body") }

    static func weight(_ s: String?) -> Font.Weight? {
        switch s {
        case "ultraLight": return .ultraLight
        case "thin": return .thin
        case "light": return .light
        case "regular": return .regular
        case "medium": return .medium
        case "semibold": return .semibold
        case "bold": return .bold
        case "heavy": return .heavy
        case "black": return .black
        default: return nil
        }
    }

    static func alignment(_ s: String?, vertical: Bool = false) -> HorizontalAlignment {
        switch s {
        case "center": return .center
        case "end": return .trailing
        default: return .leading
        }
    }

    static func frameAlignment(_ s: String?) -> Alignment {
        switch s {
        case "center", "stretch": return .center
        case "end": return .trailing
        default: return .leading
        }
    }

    static func zAlignment(_ s: String?) -> Alignment {
        switch s {
        case "topStart": return .topLeading
        case "top": return .top
        case "topEnd": return .topTrailing
        case "start": return .leading
        case "end": return .trailing
        case "bottomStart": return .bottomLeading
        case "bottom": return .bottom
        case "bottomEnd": return .bottomTrailing
        default: return .center
        }
    }

    /// An icon's SF Symbol; the four direction icons mirror in right-to-left by themselves (`.backward`/`.forward`).
    static func symbol(_ name: String?) -> String { UIIcons.symbol(name ?? "circle") }
}

extension Color {
    /// `#RRGGBB` or `#RRGGBBAA`
    init?(uiHex s: String) {
        var h = s
        h.removeFirst()
        guard h.count == 6 || h.count == 8, let v = UInt64(h, radix: 16) else { return nil }
        if h.count == 6 { self.init(hex: UInt32(v)) } else {
            self.init(.sRGB, red: Double((v >> 24) & 0xff) / 255, green: Double((v >> 16) & 0xff) / 255, blue: Double((v >> 8) & 0xff) / 255, opacity: Double(v & 0xff) / 255)
        }
    }
}

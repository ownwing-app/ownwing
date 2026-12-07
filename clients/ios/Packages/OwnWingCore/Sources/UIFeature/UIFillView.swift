import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// Fills (packages/contracts/ui/README.md § 3): a colour or a gradient drawn as `LinearGradient` / `RadialGradient`, stops
/// premultiplied when any has alpha, the angle and the centre mirrored in right-to-left, tokens resolved in the
/// current appearance (so a gradient of tokens follows light and dark), and the ink rule.
struct UIFillResolver {
    let accent: Color
    let scheme: ColorScheme

    /// sRGB (0–255) and alpha of a colour string in the current appearance
    func rgba(_ token: String) -> UIFill.RGBA? {
        if let h = UIFill.parseHex(token) { return h }
        guard let c = UIStyle.color(token, accent: accent) else { return nil }
        #if os(iOS)
        let u = UIColor(c).resolvedColor(with: UITraitCollection(userInterfaceStyle: scheme == .dark ? .dark : .light))
        #else
        var resolved: NSColor?
        NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)?.performAsCurrentDrawingAppearance { resolved = NSColor(c).usingColorSpace(.sRGB) }
        guard let u = resolved else { return nil }
        #endif
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        #if os(iOS)
        guard u.getRed(&r, green: &g, blue: &b, alpha: &a) else { return nil }
        #else
        u.getRed(&r, green: &g, blue: &b, alpha: &a)
        #endif
        return UIFill.RGBA(Double(r) * 255, Double(g) * 255, Double(b) * 255, Double(a))
    }

    func color(_ c: UIFill.RGBA) -> Color { Color(.sRGB, red: c.r / 255, green: c.g / 255, blue: c.b / 255, opacity: c.a) }

    /// The stops as SwiftUI draws them: the tokens themselves when every stop is opaque, else premultiplied by hand.
    func stops(_ g: UIFill.Gradient) -> [Gradient.Stop] {
        let resolved = g.stops.compactMap { s in rgba(s.color).map { (color: $0, at: s.at) } }
        guard resolved.count == g.stops.count else { return [] }
        if resolved.contains(where: { $0.color.a < 1 }) {
            return UIFill.premultipliedStops(resolved).map { Gradient.Stop(color: color($0.color), location: $0.at) }
        }
        return zip(g.stops, resolved).map { s, r in Gradient.Stop(color: color(r.color), location: s.at) }
    }

    /// The ShapeStyle of a fill in a `w` × `h` box (a chart passes 1 × 1: the style is then relative to each mark).
    @MainActor func style(_ fill: UIFill, width w: Double, height h: Double, rtl: Bool) -> AnyShapeStyle {
        switch fill {
        case .color(let c): return AnyShapeStyle(UIStyle.color(c, accent: accent) ?? Color.clear)
        case .pattern(let p):
            // as a ShapeStyle (a chart's marks): a repeating tile, its angle snapped to a multiple of 45°; a block draws it exactly (UIPatternView)
            return AnyShapeStyle(UIPatternTile.paint(p, accent: accent, scheme: scheme))
        case .gradient(let g):
            let stops = stops(g)
            guard stops.count >= 2 else { return AnyShapeStyle(Color.clear) }
            switch g.kind {
            case .linear:
                let p = UIFill.linearPoints(angle: g.angle, width: w, height: h, rtl: rtl)
                return AnyShapeStyle(LinearGradient(stops: stops, startPoint: UnitPoint(x: p.sx, y: p.sy), endPoint: UnitPoint(x: p.ex, y: p.ey)))
            case .radial:
                return AnyShapeStyle(RadialGradient(stops: stops, center: UnitPoint(x: rtl ? 1 - g.centerX : g.centerX, y: g.centerY), startRadius: 0, endRadius: CGFloat(g.radius * max(w, h))))
            }
        }
    }

    /// The ink a fill asks for on this appearance.
    func ink(_ fill: UIFill) -> UIFill.Ink? {
        guard let backdrop = rgba("surface") else { return nil }
        return fill.ink(rgba, backdrop: backdrop)
    }
}

/// A fill filling the space it is given.
struct UIFillView: View {
    let fill: UIFill
    let accent: Color
    @Environment(\.colorScheme) private var scheme
    @Environment(\.layoutDirection) private var direction

    var body: some View {
        Group {
            if case .pattern(let p) = fill {
                UIPatternView(pattern: p, accent: accent)
            } else {
                GeometryReader { geo in
                    Rectangle().fill(UIFillResolver(accent: accent, scheme: scheme).style(fill, width: geo.size.width, height: geo.size.height, rtl: direction == .rightToLeft))
                }
            }
        }
        .accessibilityHidden(true)
        .allowsHitTesting(false)
    }
}

extension UICtx {
    /// A fill property's value: a colour or a gradient; nil when absent or not one (logged: draws nothing).
    func fill(_ j: JSON?) -> UIFill? {
        guard let j else { return nil }
        let v = eval(j)
        if v.isNull { return nil }
        if let why = UIFill.problem(v) { screen.log("fill: \(why)"); return nil }
        return UIFill.parse(v)
    }

    /// The context a block's children see: its ink when its `background` is a gradient, none when it is a plain
    /// fill, the parent's otherwise (§ 3, the ink rule).
    func inked(for b: UIBlock, scheme: ColorScheme) -> UICtx {
        guard let bg = b["background"] else { return self }
        var c = self
        c.ink = nil
        let v = eval(bg)
        switch UIFill.parse(v) {
        case .gradient, .pattern:
            // a gradient's ink, and a pattern's (the ink rule on its background: text over one sits on a plain background)
            c.ink = UIFill.parse(v).flatMap { UIFillResolver(accent: accent, scheme: scheme).ink($0) }
        default: break
        }
        return c
    }
}

extension View {
    /// Draws `fill` clipped to `shape`, behind the view.
    func uiFillBackground<S: Shape>(_ fill: UIFill, accent: Color, in shape: S) -> some View {
        background { UIFillView(fill: fill, accent: accent).clipShape(shape) }
    }
}


// MARK: pattern fills (§ 3, revision 3)

/// Stripes, dots or a grid, anchored to the filled region's top-start corner (mirrored in right-to-left), drawn on a `Canvas` at the
/// device's resolution; the caller clips it to the shape. Line and dot centres sit half a gap in, so no mark is cut by the edge.
struct UIPatternView: View {
    let pattern: UIFill.Pattern
    let accent: Color
    @Environment(\.layoutDirection) private var direction

    var body: some View {
        let ink = UIStyle.color(pattern.color, accent: accent) ?? .clear
        let background = UIStyle.color(pattern.background, accent: accent) ?? .clear
        let rtl = direction == .rightToLeft
        Canvas { ctx, size in
            if rtl {
                ctx.translateBy(x: size.width, y: 0)
                ctx.scaleBy(x: -1, y: 1)
            }
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(background))
            Self.draw(pattern, in: &ctx, size: size, ink: ink)
        }
    }

    static func draw(_ p: UIFill.Pattern, in ctx: inout GraphicsContext, size: CGSize, ink: Color) {
        let gap = CGFloat(p.gap), width = CGFloat(p.width)
        switch p.kind {
        case .dots:
            var path = Path()
            var y = gap / 2
            while y - width / 2 < size.height {
                var x = gap / 2
                while x - width / 2 < size.width {
                    path.addEllipse(in: CGRect(x: x - width / 2, y: y - width / 2, width: width, height: width))
                    x += gap
                }
                y += gap
            }
            ctx.fill(path, with: .color(ink))
        case .stripes:
            ctx.stroke(lines(angle: p.angle, gap: gap, size: size), with: .color(ink), style: StrokeStyle(lineWidth: width))
        case .grid:
            var path = lines(angle: p.angle, gap: gap, size: size)
            path.addPath(lines(angle: p.angle + 90, gap: gap, size: size))
            ctx.stroke(path, with: .color(ink), style: StrokeStyle(lineWidth: width))
        }
    }

    /// Parallel lines `gap` apart along their normal, direction `angle` degrees (0 toward the top, clockwise), the first half a gap from the corner.
    static func lines(angle: Double, gap: CGFloat, size: CGSize) -> Path {
        let a = angle * Double.pi / 180
        let d = CGVector(dx: sin(a), dy: -cos(a)), n = CGVector(dx: cos(a), dy: sin(a))
        let reach = hypot(size.width, size.height)
        // the range of n·p over the region's corners
        let projections = [0, size.width * n.dx, size.height * n.dy, size.width * n.dx + size.height * n.dy]
        let lo = projections.min() ?? 0, hi = projections.max() ?? 0
        var path = Path()
        var k = Int(((lo - gap / 2) / gap).rounded(.down))
        while CGFloat(k) * gap + gap / 2 <= hi + gap {
            let o = CGFloat(k) * gap + gap / 2
            let c = CGPoint(x: n.dx * o, y: n.dy * o)
            path.move(to: CGPoint(x: c.x - d.dx * reach, y: c.y - d.dy * reach))
            path.addLine(to: CGPoint(x: c.x + d.dx * reach, y: c.y + d.dy * reach))
            k += 1
        }
        return path
    }
}

/// A pattern as a repeating tile (an `ImagePaint`), for places that take a `ShapeStyle` and not a view: a chart's marks.
/// A tile repeats only at some angles: the angle is snapped to a multiple of 45°.
enum UIPatternTile {
    @MainActor static func paint(_ p: UIFill.Pattern, accent: Color, scheme: ColorScheme) -> ImagePaint {
        let snapped = (p.angle / 45).rounded() * 45
        let diagonal = Int(abs(snapped).rounded()) % 90 == 45
        let side = CGFloat(p.gap) * (diagonal && p.kind != .dots ? CGFloat(2).squareRoot() : 1)
        var snappedPattern = p
        snappedPattern.angle = snapped
        let view = ZStack {
            UIPatternView(pattern: snappedPattern, accent: accent)
        }
        .frame(width: side, height: side)
        .environment(\.colorScheme, scheme)
        let renderer = ImageRenderer(content: view)
        renderer.scale = 3
        #if os(iOS)
        let rendered = renderer.uiImage
        #else
        let rendered = renderer.nsImage
        #endif
        let image = rendered.map { Image(platformImage: $0) } ?? Image(systemName: "circle")
        return ImagePaint(image: image, scale: 1.0 / 3)
    }
}

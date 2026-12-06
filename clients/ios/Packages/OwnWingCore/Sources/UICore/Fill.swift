import Foundation

/// Fills: a colour or a gradient (packages/contracts/ui/README.md § 3, Fills), what a fill value must look like,
/// the ink rule, and the geometry and blending a renderer needs. Held equal across platforms by `fills`
/// in vectors.json. Pure: the renderer gives how a token resolves in the current appearance.
public enum UIFill: Equatable, Sendable {
    case color(String)
    case gradient(Gradient)
    /// revision 3: lines, dots or a grid over a background
    case pattern(Pattern)

    public struct Pattern: Equatable, Sendable {
        public enum Kind: String, Sendable { case stripes, dots, grid }
        public var kind: Kind
        public var color: String
        public var background: String
        /// degrees as a gradient's (0 toward the top, clockwise); dots ignore it
        public var angle: Double
        /// distance between two lines' or dots' centres, points
        public var gap: Double
        /// a line's thickness or a dot's diameter, points
        public var width: Double
    }

    public static let patternDefaults = (angle: 45.0, gap: 6.0, widthLines: 1.5, widthDots: 2.0)

    public struct Stop: Equatable, Sendable {
        public var color: String
        public var at: Double
    }

    public struct Gradient: Equatable, Sendable {
        public enum Kind: Sendable { case linear, radial }
        public var kind: Kind
        /// linear: degrees, 0 toward the top, 90 toward the end
        public var angle: Double
        /// radial: fractions of the box from its top-start corner
        public var centerX: Double
        public var centerY: Double
        /// radial: × the box's longer side
        public var radius: Double
        public var stops: [Stop]
    }

    public static let tokenNames: Set<String> = [
        "accent", "accentSoft", "ink", "ink2", "ink3", "canvas", "surface", "surface2", "surface3", "line", "lineStrong",
        "primary", "primaryInk", "danger", "success", "warning", "clear",
        "red", "orange", "yellow", "green", "mint", "teal", "cyan", "blue", "indigo", "purple", "pink", "brown", "gray",
    ]

    /// red, green, blue (0–255) and alpha (0–1)
    public struct RGBA: Equatable, Sendable {
        public var r: Double, g: Double, b: Double, a: Double
        public init(_ r: Double, _ g: Double, _ b: Double, _ a: Double = 1) { self.r = r; self.g = g; self.b = b; self.a = a }
    }

    /// `#RRGGBB` or `#RRGGBBAA` (any case); nil for anything else.
    public static func parseHex(_ s: String) -> RGBA? {
        let u = Array(s.utf8)
        guard (u.count == 7 || u.count == 9), u[0] == 0x23 else { return nil }
        var v: [Double] = []
        var i = 1
        while i + 1 < u.count + 0 {
            func nib(_ c: UInt8) -> Int? {
                switch c {
                case 0x30...0x39: return Int(c) - 0x30
                case 0x41...0x46: return Int(c) - 0x41 + 10
                case 0x61...0x66: return Int(c) - 0x61 + 10
                default: return nil
                }
            }
            guard let h = nib(u[i]), let l = nib(u[i + 1]) else { return nil }
            v.append(Double(h * 16 + l))
            i += 2
        }
        return RGBA(v[0], v[1], v[2], v.count > 3 ? v[3] / 255 : 1)
    }

    public static func isColor(_ s: String) -> Bool { tokenNames.contains(s) || parseHex(s) != nil }

    /// Why an evaluated fill value isn't one a renderer draws, or nil when it is.
    public static func problem(_ v: JSON) -> String? {
        switch v {
        case .string(let s): return isColor(s) ? nil : "not a colour token or #RRGGBB[AA]"
        case .map(let m):
            if m.keys == ["pattern"] { return patternProblem(m["pattern"]) }
            guard m.keys == ["gradient"], case .map(let g)? = m["gradient"] else { return "a gradient fill is {gradient: {...}}" }
            let kind = g["kind"]?.string
            guard kind == "linear" || kind == "radial" else { return "kind is linear or radial" }
            let allowed: Set<String> = kind == "linear" ? ["kind", "angle", "stops"] : ["kind", "center", "radius", "stops"]
            for k in g.keys where !allowed.contains(k) { return "\(k) doesn't go with \(kind!)" }
            func num(_ j: JSON?) -> Double? { if case .number(let n)? = j, n.isFinite { return n }; return nil }
            if let a = g["angle"], !(num(a).map { abs($0) <= 3600 } ?? false) { return "angle is a number from -3600 to 3600" }
            if let r = g["radius"], !(num(r).map { $0 > 0 && $0 <= 4 } ?? false) { return "radius is above 0 and at most 4" }
            if let c = g["center"] {
                guard case .map(let cm) = c, cm.keys.allSatisfy({ $0 == "x" || $0 == "y" }) else { return "center is {x, y} from 0 to 1" }
                for k in ["x", "y"] { if let n = cm[k], !(num(n).map { $0 >= 0 && $0 <= 1 } ?? false) { return "center is {x, y} from 0 to 1" } }
            }
            guard case .list(let stops)? = g["stops"], stops.count >= 2, stops.count <= 8 else { return "a gradient has 2 to 8 stops" }
            var last = 0.0
            for s in stops {
                guard case .map(let sm) = s, sm.keys.allSatisfy({ $0 == "color" || $0 == "at" }) else { return "a stop is {color, at}" }
                guard case .string(let c)? = sm["color"], isColor(c) else { return "a stop's color is a token or #RRGGBB[AA]" }
                guard let at = num(sm["at"]), at >= 0, at <= 1 else { return "a stop's at is from 0 to 1" }
                if at < last { return "stops go in order of at" }
                last = at
            }
            return nil
        default: return "not a colour or a gradient"
        }
    }

    private static func patternProblem(_ j: JSON?) -> String? {
        guard case .map(let p)? = j else { return "a pattern fill is {pattern: {kind, color, ...}}" }
        for k in p.keys where !["kind", "color", "background", "angle", "gap", "width"].contains(k) { return "\(k) isn't a pattern property" }
        guard let kind = p["kind"]?.string, Pattern.Kind(rawValue: kind) != nil else { return "kind is stripes, dots or grid" }
        guard case .string(let c)? = p["color"], isColor(c) else { return "a pattern's color is a token or #RRGGBB[AA], never a gradient" }
        if let b = p["background"], !(b.string.map(isColor) ?? false) { return "a pattern's background is a token or #RRGGBB[AA]" }
        func num(_ j: JSON?) -> Double? { if case .number(let n)? = j, n.isFinite { return n }; return nil }
        if let a = p["angle"], !(num(a).map { abs($0) <= 3600 } ?? false) { return "angle is a number from -3600 to 3600" }
        if let g = p["gap"], !(num(g).map { $0 >= 2 && $0 <= 64 } ?? false) { return "gap is from 2 to 64" }
        let gap = num(p["gap"]) ?? patternDefaults.gap
        if let w = p["width"], !(num(w).map { $0 >= 0.5 && $0 <= gap } ?? false) { return "width is from 0.5 to the gap" }
        return nil
    }

    /// The fill an evaluated value gives; nil (draw nothing) when it isn't a valid one.
    public static func parse(_ v: JSON) -> UIFill? {
        guard problem(v) == nil else { return nil }
        if case .string(let s) = v { return .color(s) }
        if case .map = v["pattern"] {
            let p = v["pattern"]
            let kind = Pattern.Kind(rawValue: p["kind"].string ?? "stripes") ?? .stripes
            return .pattern(Pattern(kind: kind, color: p["color"].string ?? "ink", background: p["background"].string ?? "clear", angle: p["angle"].number ?? patternDefaults.angle, gap: p["gap"].number ?? patternDefaults.gap, width: p["width"].number ?? (kind == .dots ? patternDefaults.widthDots : patternDefaults.widthLines)))
        }
        let g = v["gradient"]
        let kind: Gradient.Kind = g["kind"].string == "radial" ? .radial : .linear
        let stops = (g["stops"].list ?? []).map { Stop(color: $0["color"].string ?? "clear", at: $0["at"].number ?? 0) }
        return .gradient(Gradient(kind: kind, angle: g["angle"].number ?? 180, centerX: g["center"]["x"].number ?? 0.5, centerY: g["center"]["y"].number ?? 0.5, radius: g["radius"].number ?? 0.5, stops: stops))
    }

    // MARK: the ink rule

    /// WCAG relative luminance (0–1) of an sRGB colour (channels 0–255).
    public static func relativeLuminance(_ r: Double, _ g: Double, _ b: Double) -> Double {
        func lin(_ c: Double) -> Double { let x = c / 255; return x <= 0.04045 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4) }
        return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }

    /// Above this average luminance a fill takes dark ink: where black and white text have the same WCAG contrast.
    public static let inkThreshold = 0.179

    public enum Ink: String, Sendable {
        case light, dark
        /// the ink tokens drawn on a fill that takes this ink (`ink`, `ink2`, `ink3`)
        public var tokens: (ink: String, ink2: String, ink3: String) {
            self == .light ? ("#FFFFFF", "#FFFFFFCC", "#FFFFFF99") : ("#000000", "#000000B3", "#0000008C")
        }
        public func color(for token: String) -> String? {
            switch token {
            case "ink": return tokens.ink
            case "ink2": return tokens.ink2
            case "ink3": return tokens.ink3
            default: return nil
            }
        }
    }

    public typealias Resolve = (String) -> RGBA?

    private static func luminance(_ c: RGBA, over b: RGBA) -> Double {
        func mix(_ x: Double, _ y: Double) -> Double { x * c.a + y * (1 - c.a) }
        return relativeLuminance(mix(c.r, b.r), mix(c.g, b.g), mix(c.b, b.b))
    }

    /// The average luminance along the stops (geometry plays no part); a colour with alpha is mixed over `backdrop`
    /// (the `surface` token) first. A plain colour is a one-colour gradient. nil when a colour can't be resolved.
    public func luminance(_ resolve: Resolve, backdrop: RGBA) -> Double? {
        switch self {
        case .color(let c):
            return resolve(c).map { Self.luminance($0, over: backdrop) }
        case .pattern(let p):
            // texture: the ink follows the background alone (`clear` is the surface)
            return resolve(p.background).map { Self.luminance($0, over: backdrop) }
        case .gradient(let g):
            var ls: [Double] = []
            for s in g.stops {
                guard let c = resolve(s.color) else { return nil }
                ls.append(Self.luminance(c, over: backdrop))
            }
            var sum = g.stops[0].at * ls[0]
            for i in 0..<(g.stops.count - 1) { sum += (g.stops[i + 1].at - g.stops[i].at) * ((ls[i] + ls[i + 1]) / 2) }
            sum += (1 - g.stops[g.stops.count - 1].at) * ls[ls.count - 1]
            return sum
        }
    }

    /// Which ink the fill asks for: dark above `inkThreshold`, else light.
    public func ink(_ resolve: Resolve, backdrop: RGBA) -> Ink? {
        luminance(resolve, backdrop: backdrop).map { $0 > Self.inkThreshold ? .dark : .light }
    }

    // MARK: blending and geometry

    /// Colours blend in sRGB with alpha premultiplied (what CSS does); SwiftUI blends straight alpha, so when any stop
    /// has alpha below 1 the renderer inserts stops: between two stops, `steps` interpolated in premultiplied space.
    public static func premultipliedStops(_ stops: [(color: RGBA, at: Double)], steps: Int = 8) -> [(color: RGBA, at: Double)] {
        guard stops.contains(where: { $0.color.a < 1 }), stops.count > 1 else { return stops }
        var out: [(color: RGBA, at: Double)] = [stops[0]]
        for i in 0..<(stops.count - 1) {
            let p = stops[i], q = stops[i + 1]
            if q.at > p.at {
                for k in 1..<steps {
                    let t = Double(k) / Double(steps)
                    let a = p.color.a + (q.color.a - p.color.a) * t
                    func ch(_ x: Double, _ y: Double) -> Double {
                        let pm = x * p.color.a + (y * q.color.a - x * p.color.a) * t
                        return a > 0 ? pm / a : 0
                    }
                    out.append((RGBA(ch(p.color.r, q.color.r), ch(p.color.g, q.color.g), ch(p.color.b, q.color.b), a), p.at + (q.at - p.at) * t))
                }
            }
            out.append(q)
        }
        return out
    }

    /// The gradient line of a linear gradient in a `width` × `height` box, as fractions of the box (start, end): it goes
    /// through the middle, is `|w sin a| + |h cos a|` long, so the first colour sits on one corner and the last on the
    /// opposite one (CSS's rule). In right-to-left the angle mirrors as `360 - angle`.
    public static func linearPoints(angle: Double, width: Double, height: Double, rtl: Bool) -> (sx: Double, sy: Double, ex: Double, ey: Double) {
        let a = (rtl ? 360 - angle : angle) * Double.pi / 180
        let w = max(width, 0.0001), h = max(height, 0.0001)
        let dx = sin(a), dy = -cos(a)
        let len = abs(w * sin(a)) + abs(h * cos(a))
        let hx = dx * len / 2 / w, hy = dy * len / 2 / h
        return (0.5 - hx, 0.5 - hy, 0.5 + hx, 0.5 + hy)
    }
}

import SwiftUI

/// Colours written the way the web apps write them: `oklch(L C H)`, converted to sRGB with the
/// same maths as CSS Color 4 (OKLab → linear sRGB → gamma), clipped to the sRGB gamut. Keeping the
/// iPhone's tokens in OKLCH means a design change on the web is one copied number here.
public struct OKLCH: Hashable, Sendable {
    public var l: Double
    public var c: Double
    public var h: Double
    public var alpha: Double

    public init(_ l: Double, _ c: Double, _ h: Double, alpha: Double = 1) {
        self.l = l; self.c = c; self.h = h; self.alpha = alpha
    }

    /// (r, g, b) in 0…1, gamma-encoded sRGB.
    public var srgb: (Double, Double, Double) {
        let hr = h * .pi / 180
        let a = c * cos(hr), b = c * sin(hr)
        let l_ = l + 0.3963377774 * a + 0.2158037573 * b
        let m_ = l - 0.1055613458 * a - 0.0638541728 * b
        let s_ = l - 0.0894841775 * a - 1.2914855480 * b
        let L = l_ * l_ * l_, M = m_ * m_ * m_, S = s_ * s_ * s_
        let r = 4.0767416621 * L - 3.3077115913 * M + 0.2309699292 * S
        let g = -1.2684380046 * L + 2.6097574011 * M - 0.3413193965 * S
        let bl = -0.0041960863 * L - 0.7034186147 * M + 1.7076147010 * S
        func gamma(_ x: Double) -> Double {
            let v = max(0, min(1, x))
            return v <= 0.0031308 ? 12.92 * v : 1.055 * pow(v, 1 / 2.4) - 0.055
        }
        return (gamma(r), gamma(g), gamma(bl))
    }

    public var color: Color {
        let (r, g, b) = srgb
        return Color(.sRGB, red: r, green: g, blue: b, opacity: alpha)
    }

    public func opacity(_ a: Double) -> OKLCH { OKLCH(l, c, h, alpha: a) }
}

public extension Color {
    /// `Color(oklch: 0.86, 0.17, 95)` is the web's `oklch(0.86 0.17 95)`.
    init(oklch l: Double, _ c: Double, _ h: Double, opacity: Double = 1) {
        self = OKLCH(l, c, h, alpha: opacity).color
    }

    /// A colour with one value for light mode and one for dark (follows the trait it is drawn in).
    init(light: OKLCH, dark: OKLCH) {
        #if canImport(UIKit)
        self.init(UIColor { traits in
            let (r, g, b) = (traits.userInterfaceStyle == .dark ? dark : light).srgb
            let a = traits.userInterfaceStyle == .dark ? dark.alpha : light.alpha
            return UIColor(red: r, green: g, blue: b, alpha: a)
        })
        #else
        self.init(nsColor: NSColor(name: nil) { appearance in
            let isDark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            let (r, g, b) = (isDark ? dark : light).srgb
            return NSColor(srgbRed: r, green: g, blue: b, alpha: isDark ? dark.alpha : light.alpha)
        })
        #endif
    }
}

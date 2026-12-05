import Foundation

/// An accent used as text or a glyph, not as a fill. A mid-tone accent (a fill that carries white
/// text) is too dim as text on a dark surface and sometimes on a pale one, so each accent has a
/// text variant, the web's `--accent-text`: the same hue and chroma, lighter in dark mode and
/// deeper in light mode until it reads at 4.5:1 (WCAG AA) on the worst surface of that mode.
/// Fills (buttons, chips, switches) keep the accent itself.
public enum AccentText {
    /// WCAG AA for normal text.
    public static let minimumContrast = 4.5
    /// The dimmest dark surface text sits on: `Palette.card2` (wells and inputs; card and bg are darker).
    public static let darkSurface: UInt32 = 0x2C2C2E
    /// The dimmest pale surface: `Palette.bg` and `card2`.
    public static let lightSurface: UInt32 = 0xF2F2F7

    /// The text colour (0xRRGGBB) for an accent (0xRRGGBB) in light or dark mode.
    public static func hex(_ accent: UInt32, dark: Bool) -> UInt32 {
        let surface = dark ? darkSurface : lightSurface
        if contrast(accent, surface) >= minimumContrast { return accent }
        let (l0, c, h) = oklch(accent)
        // The lightness at which the colour reads: search toward white (dark) or black (light).
        var good = dark ? 1.0 : 0.0, bad = l0
        for _ in 0..<30 {
            let mid = (good + bad) / 2
            if contrast(pack(mid, c, h), surface) >= minimumContrast + 0.05 { good = mid } else { bad = mid }
        }
        return pack(good, c, h)
    }

    /// WCAG 2 contrast ratio of two opaque colours (1…21).
    public static func contrast(_ a: UInt32, _ b: UInt32) -> Double {
        let la = luminance(a), lb = luminance(b)
        return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)
    }

    public static func luminance(_ rgb: UInt32) -> Double {
        let (r, g, b) = channels(rgb).map(linear).tuple
        return 0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    // MARK: sRGB ↔ OKLCH (CSS Color 4 maths, gamut-clipped)

    private static func channels(_ rgb: UInt32) -> [Double] {
        [Double((rgb >> 16) & 0xff) / 255, Double((rgb >> 8) & 0xff) / 255, Double(rgb & 0xff) / 255]
    }

    private static func linear(_ v: Double) -> Double { v <= 0.04045 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4) }
    private static func gamma(_ x: Double) -> Double {
        let v = max(0, min(1, x))
        return v <= 0.0031308 ? 12.92 * v : 1.055 * pow(v, 1 / 2.4) - 0.055
    }

    private static func oklch(_ rgb: UInt32) -> (Double, Double, Double) {
        let ch = channels(rgb).map(linear)
        let r = ch[0], g = ch[1], b = ch[2]
        let l = cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
        let m = cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
        let s = cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
        let L = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s
        let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s
        let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
        var h = atan2(bb, a) * 180 / .pi
        if h < 0 { h += 360 }
        return (L, (a * a + bb * bb).squareRoot(), h)
    }

    private static func pack(_ l: Double, _ c: Double, _ h: Double) -> UInt32 {
        let hr = h * .pi / 180
        let a = c * cos(hr), b = c * sin(hr)
        let l_ = l + 0.3963377774 * a + 0.2158037573 * b
        let m_ = l - 0.1055613458 * a - 0.0638541728 * b
        let s_ = l - 0.0894841775 * a - 1.2914855480 * b
        let L = l_ * l_ * l_, M = m_ * m_ * m_, S = s_ * s_ * s_
        let r = 4.0767416621 * L - 3.3077115913 * M + 0.2309699292 * S
        let g = -1.2684380046 * L + 2.6097574011 * M - 0.3413193965 * S
        let bl = -0.0041960863 * L - 0.7034186147 * M + 1.7076147010 * S
        func byte(_ x: Double) -> UInt32 { UInt32((gamma(x) * 255).rounded()) }
        return byte(r) << 16 | byte(g) << 8 | byte(bl)
    }
}

private extension Array where Element == Double {
    var tuple: (Double, Double, Double) { (self[0], self[1], self[2]) }
}

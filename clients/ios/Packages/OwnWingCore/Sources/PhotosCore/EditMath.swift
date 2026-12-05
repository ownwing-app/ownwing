import Foundation

/// The editor's adjustment math, ported line for line from the server's renderer
/// (`apps/photos/server/src/edit.rs`: `effective`, `look`, `tone`, `auto_levels`, `inscribed`,
/// `Shade`), so the on-device preview looks like what Save writes. The GPU kernel in
/// PhotosFeature (`EditRenderer`) does `Shade.pixel` with the same constants in the same order;
/// `EditMathTests` checks this file against `packages/contracts/photos/edit-golden.json` (made from the Rust).
public enum EditMath {
    /// Black and white points (0…1) and a gamma: `(0, 1, 1)` unless auto.
    public struct Levels: Equatable, Sendable {
        public var black: Double, white: Double, gamma: Double
        public init(black: Double, white: Double, gamma: Double) { self.black = black; self.white = white; self.gamma = gamma }
        public static let none = Levels(black: 0, white: 1, gamma: 1)
    }

    /// A named look as amounts added to the adjustments, and how far toward black and white.
    struct Look {
        var exposure = 0.0, contrast = 0.0, highlights = 0.0, shadows = 0.0, saturation = 0.0, vibrance = 0.0
        var warmth = 0.0, tint = 0.0, blacks = 0.0, vignette = 0.0, mono = 0.0
    }

    static func look(_ name: String) -> Look {
        let vivid = Look(contrast: 0.12, saturation: 0.12, vibrance: 0.4)
        let dramatic = Look(contrast: 0.32, highlights: -0.35, shadows: -0.15, saturation: -0.18, blacks: 0.15, vignette: 0.18)
        switch name {
        case "vivid": return vivid
        case "vivid-warm": var l = vivid; l.warmth = 0.38; l.tint = 0.05; return l
        case "vivid-cool": var l = vivid; l.warmth = -0.38; return l
        case "dramatic": return dramatic
        case "dramatic-warm": var l = dramatic; l.warmth = 0.32; return l
        case "dramatic-cool": var l = dramatic; l.warmth = -0.32; return l
        case "mono": return Look(contrast: 0.08, mono: 1)
        case "silvertone": return Look(contrast: 0.18, highlights: -0.25, shadows: 0.12, warmth: 0.06, mono: 1)
        case "noir": return Look(contrast: 0.55, highlights: -0.1, blacks: 0.3, vignette: 0.3, mono: 1)
        default: return Look()
        }
    }

    /// The adjustments with the filter and brilliance folded in (what the renderer applies), and mono.
    public static func effective(_ e: PhotoEdit) -> (edit: PhotoEdit, mono: Double) {
        var o = e
        var mono = 0.0
        if let f = e.filter, PhotoEdit.filters.contains(f) {
            let l = look(f)
            let a = clamp(e.filter_amount, 0, 1)
            o.exposure += l.exposure * a
            o.contrast += l.contrast * a
            o.highlights += l.highlights * a
            o.shadows += l.shadows * a
            o.saturation += l.saturation * a
            o.vibrance += l.vibrance * a
            o.warmth += l.warmth * a
            o.tint += l.tint * a
            o.blacks += l.blacks * a
            o.vignette += l.vignette * a
            mono = l.mono * a
        }
        // brilliance: lift the shadows, hold the highlights, a touch of contrast
        o.shadows += o.brilliance * 0.55
        o.highlights -= o.brilliance * 0.4
        o.contrast += o.brilliance * 0.08
        return (o, mono)
    }

    /// False when the server leaves the pixels untouched (`e` and `mono` from `effective`).
    public static func adjusting(_ e: PhotoEdit, mono: Double) -> Bool {
        e.auto || mono > 1e-3
            || [e.exposure, e.contrast, e.highlights, e.shadows, e.warmth, e.saturation, e.brightness, e.blacks, e.vibrance, e.tint, e.vignette].contains { abs($0) > 1e-3 }
    }

    /// Largest axis-aligned rectangle inside a w x h image rotated by `deg`.
    public static func inscribed(_ w: Double, _ h: Double, deg: Double) -> (width: Double, height: Double) {
        let a = abs(deg * .pi / 180)
        let s = sin(a), c = cos(a)
        let (long, short) = w >= h ? (w, h) : (h, w)
        var wr: Double, hr: Double
        if short <= 2 * s * c * long || abs(s - c) < 1e-10 {
            let x = 0.5 * short
            (wr, hr) = w >= h ? (x / s, x / c) : (x / c, x / s)
        } else {
            let c2 = c * c - s * s
            (wr, hr) = ((w * c - h * s) / c2, (h * c - w * s) / c2)
        }
        return (abs(wr), abs(hr))
    }

    /// Tone curve for one 8-bit value (`e` from `effective`).
    public static func tone(_ v: Double, _ e: PhotoEdit, _ lv: Levels) -> Double {
        var x = clamp((v / 255 - lv.black) / max(lv.white - lv.black, 1e-3), 0, 1)
        x = pow(x, lv.gamma)
        x *= pow(2, e.exposure * 1.5) // up to about 1.5 stops either way
        // black point: deepen (+) or lift (-) the blacks
        if e.blacks > 0 {
            let bp = e.blacks * 0.15
            x = max((x - bp) / (1 - bp), 0)
        } else if e.blacks < 0 {
            let l = -e.blacks * 0.12
            x = x * (1 - l) + l
        }
        // brightness: a mid-tone gamma that keeps black and white where they are
        if abs(e.brightness) > 1e-3 {
            x = pow(clamp(x, 0, 1), 1 / (1 + e.brightness * 0.6))
        }
        let c = 1 + e.contrast * 0.6
        x = (x - 0.5) * c + 0.5
        // shadows lift the darks, highlights pull the brights, both fading toward the mid-tones
        x += e.shadows * 0.35 * cube(1 - x) * clamp(x, 0, 1).squareRoot()
        x += e.highlights * 0.35 * cube(x) * clamp(1 - x, 0, 1).squareRoot()
        return clamp(x, 0, 1) * 255
    }

    /// The 256-entry tone LUT, applied to each channel.
    public static func lut(_ e: PhotoEdit, _ lv: Levels) -> [UInt8] {
        (0..<256).map { UInt8(tone(Double($0), e, lv).rounded()) }
    }

    /// The photos histogram auto levels reads (`bands` bytes per pixel, the first three RGB).
    public static func histogram(_ px: UnsafeBufferPointer<UInt8>, bands: Int) -> [Int] {
        var hist = [Int](repeating: 0, count: 256)
        var i = 0
        while i + bands <= px.count {
            let r: Double = 0.2126 * Double(px[i]), g: Double = 0.7152 * Double(px[i + 1]), b: Double = 0.0722 * Double(px[i + 2])
            let y = Int(r + g + b)
            hist[min(y, 255)] += 1
            i += bands
        }
        return hist
    }

    public static func histogram(_ px: [UInt8], bands: Int) -> [Int] {
        px.withUnsafeBufferPointer { histogram($0, bands: bands) }
    }

    /// Levels for auto-enhance: black and white points at 0.4% / 99.6% of photos, gamma toward a 0.46 mean.
    public static func autoLevels(histogram hist: [Int]) -> Levels {
        let n = hist.reduce(0, +)
        func at(_ q: Double) -> Double {
            let target = Int(Double(n) * q)
            var acc = 0
            for (i, h) in hist.enumerated() {
                acc += h
                if acc >= target { return Double(i) / 255 }
            }
            return 1
        }
        let b = min(at(0.004), 0.2), w = max(at(0.996), 0.8)
        var sum = 0.0
        for (i, h) in hist.enumerated() { sum += clamp((Double(i) / 255 - b) / (w - b), 0, 1) * Double(h) }
        let mean = sum / Double(max(n, 1))
        let gamma = mean > 0.02 && mean < 0.98 ? clamp(log(0.46) / log(mean), 0.7, 1.4) : 1
        return Levels(black: b, white: w, gamma: gamma)
    }

    /// The per-pixel step after the LUT: warmth, tint, saturation, vibrance, mono and the vignette,
    /// for a `width` x `height` (cropped) image.
    public struct Shade: Equatable, Sendable {
        public var lut: [UInt8]
        public var sat: Double, vib: Double, warm: Double, tint: Double, vig: Double, mono: Double
        public var cx: Double, cy: Double, invDiag: Double

        /// `e` and `mono` as `effective()` gives them, `lv` the levels.
        public init(_ e: PhotoEdit, mono: Double, levels lv: Levels, width w: Double, height h: Double) {
            lut = EditMath.lut(e, lv)
            sat = max(1 + e.saturation + (e.auto ? 0.06 : 0), 0)
            vib = e.vibrance
            warm = e.warmth * 14
            tint = e.tint * 10
            vig = clamp(e.vignette, -1, 1)
            self.mono = mono
            cx = w / 2
            cy = h / 2
            invDiag = 1 / max((cx * cx + cy * cy).squareRoot(), 1)
        }

        /// One pixel at column `x`, row `y` (top-left origin).
        public func pixel(_ c: (UInt8, UInt8, UInt8), x: Int, y yrow: Int) -> (UInt8, UInt8, UInt8) {
            var r = Double(lut[Int(c.0)]) + warm + tint * 0.5
            var g = Double(lut[Int(c.1)]) + warm * 0.25 - tint
            var bl = Double(lut[Int(c.2)]) - warm + tint * 0.5
            let y = 0.2126 * r + 0.7152 * g + 0.0722 * bl
            // vibrance boosts muted colours more than saturated ones (and spares skin a little)
            var s = sat
            if abs(vib) > 1e-3 {
                let mx = max(r, g, bl), mn = min(r, g, bl)
                let cur = mx > 0 ? (mx - mn) / mx : 0
                s *= 1 + vib * (1 - cur) * 0.9
            }
            s *= 1 - mono
            r = y + (r - y) * s
            g = y + (g - y) * s
            bl = y + (bl - y) * s
            if abs(vig) > 1e-3 {
                let dy = (Double(yrow) - cy) * invDiag
                let dx = (Double(x) - cx) * invDiag
                let d = (dx * dx + dy * dy).squareRoot()
                var t = clamp((d - 0.35) / 0.65, 0, 1)
                t = t * t * (3 - 2 * t)
                if vig > 0 {
                    let k = 1 - vig * 0.65 * t
                    r *= k; g *= k; bl *= k
                } else {
                    let k = -vig * 0.6 * t
                    r += (255 - r) * k; g += (255 - g) * k; bl += (255 - bl) * k
                }
            }
            return (UInt8(clamp(r, 0, 255)), UInt8(clamp(g, 0, 255)), UInt8(clamp(bl, 0, 255)))
        }
    }

    @inline(__always) static func clamp(_ v: Double, _ lo: Double, _ hi: Double) -> Double { min(max(v, lo), hi) }
    @inline(__always) static func cube(_ v: Double) -> Double { v * v * v }
}

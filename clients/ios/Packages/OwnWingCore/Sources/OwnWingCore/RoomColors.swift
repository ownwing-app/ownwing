import Foundation

/// An app's colours, all worked out from its one bright colour (docs/brand/system/tokens.mjs `app`):
/// the paint its room is painted in, the text on it, the same colour as text on a sheet, and the soft
/// ground behind its small icons. Ink on the bright paint by day, white on a deep paint by night.
public struct RoomColors: Hashable, Sendable {
    /// A colour by day and by night, 0xRRGGBB.
    public struct Pair: Hashable, Sendable {
        public let light: UInt32
        public let dark: UInt32
        public init(_ light: UInt32, _ dark: UInt32) { self.light = light; self.dark = dark }
    }

    /// The bright colour itself: the app's puzzle piece, its logo tile, its place in the bar.
    public let piece: UInt32
    /// The room: behind the top row and the title.
    public let paint: Pair
    /// Text and icons on `paint`.
    public let on: Pair
    /// The colour as text or a small icon, on a sheet, the ground, a well or `soft`.
    public let text: Pair
    /// A quiet ground for chips, icons and selected rows.
    public let soft: Pair

    public init(piece: UInt32, paint: Pair, on: Pair, text: Pair, soft: Pair) {
        self.piece = piece; self.paint = paint; self.on = on; self.text = text; self.soft = soft
    }

    /// OwnWing's own room: its blue is deep enough for white by day too.
    public static let ownwing = RoomColors(piece: 0x3B6CFF, paint: Pair(0x3667F6, 0x2347D9), on: Pair(white, white), text: Pair(0x2347D9, 0x9DB7FF), soft: Pair(0xDCE6FF, 0x24306B))

    /// Any app's, from one colour. One too dark for ink is lightened first.
    public init(_ given: UInt32) {
        let c = Self.until(given, Self.white, on: [Self.ink], reads: 4.5)
        let soft = Pair(Self.mix(c, Self.white, 0.82), Self.mix(c, Self.night.surface, 0.76))
        self.init(
            piece: c,
            paint: Pair(c, Self.until(Self.mix(c, Self.night.ground, 0.3), Self.night.ground, on: [Self.white], reads: 5.2)),
            on: Pair(Self.ink, Self.white),
            text: Pair(Self.until(Self.mix(c, Self.ink, 0.1), Self.ink, on: [Self.day.surface, Self.day.ground, Self.day.well, soft.light], reads: 4.6),
                       Self.until(Self.mix(c, Self.white, 0.1), Self.white, on: [Self.night.surface, Self.night.ground, Self.night.well, soft.dark], reads: 4.6)),
            soft: soft
        )
    }

    static let ink: UInt32 = 0x14183D
    static let white: UInt32 = 0xFFFFFF
    static let day: (surface: UInt32, ground: UInt32, well: UInt32) = (0xFFFFFF, 0xF5F7FF, 0xEAEFFD)
    static let night: (surface: UInt32, ground: UInt32, well: UInt32) = (0x151A3D, 0x0A0D26, 0x20264F)

    /// `a` moved toward `b` by `t`, channel by channel in sRGB.
    public static func mix(_ a: UInt32, _ b: UInt32, _ t: Double) -> UInt32 {
        var out: UInt32 = 0
        for shift: UInt32 in [16, 8, 0] {
            let x = Double((a >> shift) & 0xff), y = Double((b >> shift) & 0xff)
            out |= UInt32((x + (y - x) * t).rounded()) << shift
        }
        return out
    }

    /// The first step from `from` toward `to` that reads on every ground.
    static func until(_ from: UInt32, _ to: UInt32, on grounds: [UInt32], reads minimum: Double) -> UInt32 {
        var t = 0.0
        while t <= 1 {
            let c = mix(from, to, t)
            if grounds.allSatisfy({ contrast(c, $0) >= minimum }) { return c }
            t += 0.02
        }
        return to
    }

    /// The WCAG 2 contrast of two opaque colours (1…21).
    public static func contrast(_ a: UInt32, _ b: UInt32) -> Double {
        let x = luminance(a), y = luminance(b)
        return (max(x, y) + 0.05) / (min(x, y) + 0.05)
    }

    public static func luminance(_ rgb: UInt32) -> Double {
        func linear(_ v: UInt32) -> Double {
            let c = Double(v & 0xff) / 255
            return c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(rgb >> 16) + 0.7152 * linear(rgb >> 8) + 0.0722 * linear(rgb)
    }
}

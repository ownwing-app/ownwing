import SwiftUI
import OwnWingCore
import OwnWingUI

// Arriving on Home (`.claude/skills/ownwing-design/references/home.md` § Arriving): one short
// choreography, the same order, delays and distances as the web and Android. The glow, the greeting
// word by word, the date, the search field, Today, then each group's head and tiles. It is driven by
// the time since Home first appeared (a TimelineView while it plays, then still), so every piece is a
// pure function of that time: nothing waits on it and no tap is ever blocked. The glow, the top row,
// the greeting's two lines, the search pill, Today's cards (their counts counting up), then each
// group's title and cards.

/// When Home's entrance started, and whether it is over. Held by `HubView` (`@State`): it plays when
/// Home appears for the first time (the app opening, signing in), not when a module or Settings closes
/// over it.
@MainActor @Observable
final class HubArrival {
    private(set) var start: Date?
    /// Over: everything is simply there and the timeline stops.
    private(set) var settled = false
    /// A dev build frozen at this moment (route `hub/at-<ms>`, for a frame strip of the entrance).
    private var frozen: Double?

    /// How long it lasts, everything included (the last tile's spring settles within it).
    static let length: Double = 2000

    func begin() {
        guard start == nil else { return }
        start = Date()
        #if DEBUG
        let route = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] ?? ""
        if route.hasPrefix("hub/at-"), let ms = Double(route.dropFirst(7)) {
            frozen = ms
            settled = true
            return
        }
        #endif
        Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(Int(HubArrival.length)))
            self?.settled = true
        }
    }

    /// Milliseconds into the entrance at `date` (infinity once it is over).
    func ms(at date: Date) -> Double {
        if let frozen { return frozen }
        guard let start else { return 0 }
        if settled { return .infinity }
        return date.timeIntervalSince(start) * 1000
    }
}

private struct HubArrivalMsKey: EnvironmentKey { static let defaultValue: Double = .infinity }
extension EnvironmentValues {
    /// Milliseconds into the entrance the views below are drawn at (infinity: arrived).
    var hubArrivalMs: Double {
        get { self[HubArrivalMsKey.self] }
        set { self[HubArrivalMsKey.self] = newValue }
    }
}

/// The curves of the entrance.
enum ArrivalCurve {
    static func clamp(_ x: Double) -> Double { x.isNaN ? 0 : min(1, max(0, x)) }

    /// `ease-out`, cubic-bezier(0.23, 1, 0.32, 1), at `x` in 0…1.
    static func easeOut(_ x: Double) -> Double {
        let x = clamp(x)
        if x == 0 || x == 1 { return x }
        let (x1, y1, x2, y2) = (0.23, 1.0, 0.32, 1.0)
        func bez(_ u: Double, _ a: Double, _ b: Double) -> Double { 3 * a * u * (1 - u) * (1 - u) + 3 * b * u * u * (1 - u) + u * u * u }
        var lo = 0.0, hi = 1.0, u = x
        for _ in 0..<24 {
            u = (lo + hi) / 2
            if bez(u, x1, x2) < x { lo = u } else { hi = u }
        }
        return bez(u, y1, y2)
    }

    /// A spring of response 0.5 s and damping 0.75 from 0 to 1, `s` seconds in (a soft overshoot).
    static func spring(_ s: Double) -> Double {
        guard s > 0 else { return 0 }
        if s.isInfinite { return 1 }
        let w0 = 2 * Double.pi / 0.5, zeta = 0.75
        let wd = w0 * (1 - zeta * zeta).squareRoot()
        return 1 - exp(-zeta * w0 * s) * (cos(wd * s) + zeta * w0 / wd * sin(wd * s))
    }

    /// Reduced motion: everything fades in together over 200 ms, no movement.
    static func reduced(_ t: Double) -> Double { clamp(t / 200) }
}

/// One piece arriving: opacity 0 → 1, `rise` points up to its place and scale `from` → 1, from
/// `delay` for `duration` ms, `ease-out`.
struct Arrive: ViewModifier {
    let delay: Double
    let duration: Double
    let rise: CGFloat
    var from: CGFloat = 1
    @Environment(\.hubArrivalMs) private var t
    @Environment(\.ownwingReducedMotion) private var reduced

    func body(content: Content) -> some View {
        let p = reduced ? ArrivalCurve.reduced(t) : ArrivalCurve.easeOut((t - delay) / duration)
        content.opacity(p)
            .offset(y: reduced ? 0 : rise * (1 - p))
            .scaleEffect(reduced ? 1 : from + (1 - from) * p)
    }
}

/// An app card arriving: opacity 0 → 1 and scale 0.9 → 1 on a spring, from `delay` ms.
struct ArriveCard: ViewModifier {
    let delay: Double
    @Environment(\.hubArrivalMs) private var t
    @Environment(\.ownwingReducedMotion) private var reduced

    func body(content: Content) -> some View {
        if reduced {
            content.opacity(ArrivalCurve.reduced(t))
        } else {
            let x = ArrivalCurve.spring((t - delay) / 1000)
            content.opacity(ArrivalCurve.clamp(x)).scaleEffect(0.9 + 0.1 * x)
        }
    }
}

extension View {
    func arrive(_ delay: Double, _ duration: Double, rise: CGFloat, from: CGFloat = 1) -> some View { modifier(Arrive(delay: delay, duration: duration, rise: rise, from: from)) }
    func arriveCard(_ delay: Double) -> some View { modifier(ArriveCard(delay: delay)) }
}

/// A number counting up from 0 over 700 ms (`ease-out`) from `delay`; at once with reduced motion.
struct CountUp: View {
    let value: Int
    let delay: Double
    @Environment(\.hubArrivalMs) private var t
    @Environment(\.ownwingReducedMotion) private var reduced

    var body: some View {
        let shown = reduced ? value : Int((Double(value) * ArrivalCurve.easeOut((t - delay) / 700)).rounded())
        Text(shown.formatted(.number.locale(I18n.locale)))
    }
}

/// The soft light of the accent behind the top of Home: an ellipse filling its box (the content
/// and 20 either side, from 10 above the top row, 420 high), 22 % light / 34 % dark at its centre and
/// nothing at its edges. Opacity 0 → 1 and scale 1.15 → 1 over 900 ms, then still; there at once
/// with reduced motion.
struct HubGlow: View {
    @Environment(\.hubArrivalMs) private var t
    @Environment(\.ownwingReducedMotion) private var reduced
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let p = reduced ? 1 : ArrivalCurve.easeOut(t / 900)
        EllipticalGradient(colors: [Palette.accent.opacity(scheme == .dark ? 0.34 : 0.22), Palette.accent.opacity(0)], center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5)
            .frame(height: 420)
            .scaleEffect(1.15 - 0.15 * p)
            .opacity(p)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

import SwiftUI
import OwnWingCore
import OwnWingUI

// Arriving on Home: one short choreography, the same order, delays and distances as the web and Android: the date
// and the greeting rise, then the search field; Owen lands on it; the logos land one after the other; Today rises.
// It is driven by the time since Home first appeared (a TimelineView while it plays, then still), so every part is a
// pure function of that time: nothing waits on it and no tap is ever blocked.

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

    /// `logos`: how many the library has; it lasts until the last one has settled.
    func begin(logos: Int) {
        guard start == nil else { return }
        if OwnWingMotion.still { start = .distantPast; settled = true; return }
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
            try? await Task.sleep(for: .milliseconds(Int(ArrivalCurve.logoAt(logos) + 1200)))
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

    /// When the library's logo `i` lands: the first at 240 ms, the others 40 ms apart.
    static func logoAt(_ i: Int) -> Double { 240 + 40 * Double(i) }

    /// A spring of response 0.5 s and bounce 0.42 from 0 to 1, `s` seconds in.
    static func spring(_ s: Double) -> Double {
        guard s > 0 else { return 0 }
        if s.isInfinite { return 1 }
        let w0 = 2 * Double.pi / 0.5, zeta = 0.58
        let wd = w0 * (1 - zeta * zeta).squareRoot()
        return 1 - exp(-zeta * w0 * s) * (cos(wd * s) + zeta * w0 / wd * sin(wd * s))
    }

    /// Reduced motion: everything fades in together over 200 ms, no movement.
    static func reduced(_ t: Double) -> Double { clamp(t / 200) }
}

/// One part arriving: opacity 0 → 1 and `rise` points up to its place, from `delay` for `duration` ms, `ease-out`.
struct Arrive: ViewModifier {
    let delay: Double
    let duration: Double
    let rise: CGFloat
    @Environment(\.hubArrivalMs) private var t
    @Environment(\.ownwingReducedMotion) private var reduced

    func body(content: Content) -> some View {
        let p = reduced ? ArrivalCurve.reduced(t) : ArrivalCurve.easeOut((t - delay) / duration)
        content.opacity(p)
            .offset(y: reduced ? 0 : rise * (1 - p))
    }
}

extension View {
    func arrive(_ delay: Double, _ duration: Double, rise: CGFloat) -> some View { modifier(Arrive(delay: delay, duration: duration, rise: rise)) }
}

/// A logo, or Owen, landing in its place from 28 points above, with the spring.
struct Land: ViewModifier {
    let delay: Double
    @Environment(\.hubArrivalMs) private var t
    @Environment(\.ownwingReducedMotion) private var reduced

    func body(content: Content) -> some View {
        if reduced {
            content.opacity(ArrivalCurve.reduced(t))
        } else {
            let p = ArrivalCurve.spring((t - delay) / 1000)
            content
                .opacity(ArrivalCurve.clamp((t - delay) / 120))
                .scaleEffect(0.9 + 0.1 * p)
                .offset(y: -28 * (1 - p))
        }
    }
}

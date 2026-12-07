import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// The Live Activity's faces with sample data (`OWNWING_DEV_ROUTE=live/preview`, Debug builds only), drawn by the same
/// views as the OwnWingLive widget extension: the Lock Screen, then the Dynamic Island compact, minimal and expanded.
/// The simulator can't screenshot the real Lock Screen, so this is where they are looked at (light and dark).
struct DevLivePreview: View {
    static var shown: Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasPrefix("live/preview") == true
        #else
        false
        #endif
    }

    /// A focus round with 14:32 left of 25:00, running, two controls; and a break, paused at 3:12.
    static func samples(now: Date = Date()) -> [OwnWingLiveModel] {
        let ms = now.timeIntervalSince1970 * 1000
        let paused = t("ios.ui.timer_paused", "Paused")
        let locale = I18n.current.bcp47
        let focus = UILiveActivity(id: "round-1", title: "Focus", subtitle: "Write the quarterly report", icon: "timer", color: "#E5533D",
                                   timer: UILiveTimer(countdown: true, at: ms + 872_000, running: true, total: 1_500_000),
                                   actions: [UILiveControl(id: "pause", label: "Pause", icon: "pause", path: "/api/timer/pause"),
                                             UILiveControl(id: "skip", label: "Skip", icon: "skip", path: "/api/timer/skip")],
                                   sound: .brown, volume: 0.4)
        let rest = UILiveActivity(id: "round-2", title: "Short break", subtitle: "Stretch, drink some water", icon: "cup", color: "#2F9E6E",
                                  timer: UILiveTimer(countdown: true, at: ms, running: false, base: 192_000, total: 300_000),
                                  actions: [UILiveControl(id: "resume", label: "Resume", icon: "play", path: "/api/timer/resume"),
                                            UILiveControl(id: "skip", label: "Skip", icon: "skip", path: "/api/timer/skip")])
        return [focus, rest].map { OwnWingLiveModel(ext: "sample", state: .init(activity: $0, tint: $0.color ?? "#1068F0", locale: locale, paused: paused)) }
    }

    var body: some View {
        let samples = Self.samples()
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                section(t("ios.live.preview.lock_screen", "Lock Screen")) {
                    ForEach(samples.indices, id: \.self) { i in
                        OwnWingLiveLockScreen(model: samples[i])
                            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 24, style: .continuous))
                    }
                }
                section(t("ios.live.preview.island", "Dynamic Island")) {
                    ForEach(samples.indices, id: \.self) { i in
                        let m = samples[i]
                        HStack(spacing: 14) {
                            // compact: leading and trailing either side of the camera
                            HStack(spacing: 0) {
                                OwnWingLiveIsland.CompactLeading(model: m)
                                Spacer(minLength: 0)
                                OwnWingLiveIsland.CompactTrailing(model: m)
                            }
                            .padding(.horizontal, 10)
                            .frame(width: 236, height: 37)
                            .background(Color.black, in: Capsule())
                            .overlay(Capsule().strokeBorder(Color.white.opacity(0.14), lineWidth: 1))
                            // minimal: in an app the system's timer ring is a spinner, so its look is drawn here by hand
                            minimal(m)
                                .frame(width: 24, height: 24)
                                .padding(6.5)
                                .background(Color.black, in: Circle())
                                .overlay(Circle().strokeBorder(Color.white.opacity(0.14), lineWidth: 1))
                        }
                        .environment(\.colorScheme, .dark)
                    }
                    ForEach(samples.indices, id: \.self) { i in
                        let m = samples[i]
                        // expanded
                        VStack(spacing: 8) {
                            HStack(alignment: .top) {
                                OwnWingLiveIsland.ExpandedLeading(model: m)
                                Spacer()
                                OwnWingLiveIsland.ExpandedTrailing(model: m)
                            }
                            OwnWingLiveIsland.ExpandedBottom(model: m)
                        }
                        .padding(.horizontal, 14).padding(.top, 14).padding(.bottom, 16)
                        .frame(maxWidth: 372)
                        .background(Color.black, in: RoundedRectangle(cornerRadius: 44, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 44, style: .continuous).strokeBorder(Color.white.opacity(0.14), lineWidth: 1))
                        .environment(\.colorScheme, .dark)
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 20)
        }
        .background(Palette.bg.ignoresSafeArea())
    }

    /// The minimal presentation as the Dynamic Island draws it: the round's ring around the glyph.
    @ViewBuilder private func minimal(_ m: OwnWingLiveModel) -> some View {
        if let t = m.state.activity.timer, t.running, let total = t.total {
            let f = UITimerRing.fraction(t.spec, now: Date().timeIntervalSince1970 * 1000, total: total)
            let tint = m.tint
            ZStack {
                Circle().stroke(tint.opacity(0.25), lineWidth: 2.5)
                Circle().trim(from: 0, to: f).stroke(tint, style: StrokeStyle(lineWidth: 2.5, lineCap: .round)).rotationEffect(.degrees(-90))
                Image(systemName: m.symbol).font(.system(size: Metrics.type(10), weight: .bold)).foregroundStyle(tint)
            }
        } else {
            OwnWingLiveIsland.Minimal(model: m)
        }
    }

    @ViewBuilder private func section<Content: View>(_ title: String, @ViewBuilder _ content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.footnote.weight(.semibold)).foregroundStyle(.secondary).textCase(.uppercase).padding(.leading, 4)
            content()
        }
    }
}

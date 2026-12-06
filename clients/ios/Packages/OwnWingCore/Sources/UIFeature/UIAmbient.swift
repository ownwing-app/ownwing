import SwiftUI
import UIKit
import Observation
import OwnWingCore
import OwnWingUI
import UICore

/// An ambient screen (packages/contracts/ui/README.md § 2.3, revision 4): made to be glanced at, not touched. Full screen with
/// no chrome (no navigation bar, toolbar, search, tab bar, accessory, status bar or home indicator), on the canvas
/// colour (true black in dark), kept awake while it is in front, dimmed after `dim` seconds without a touch (the
/// waking touch reaches no block), its body moved a few points each minute so a still picture doesn't mark an OLED
/// screen, and a Close button for 3 seconds after a touch. The title stays for VoiceOver.
@MainActor @Observable
final class UIAmbientState {
    var dimmed = false
    var closeShown = false
    @ObservationIgnored private var lastTouch = Date()
    @ObservationIgnored private var dimTask: Task<Void, Never>?
    @ObservationIgnored private var closeTask: Task<Void, Never>?

    /// A touch anywhere: the Close button shows, the dim clock starts again.
    func touched(dim: Double?, reduceMotion: Bool) {
        lastTouch = Date()
        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.2)) { closeShown = true }
        closeTask?.cancel()
        closeTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(UIAmbient.closeSeconds))
            guard !Task.isCancelled else { return }
            withAnimation(reduceMotion ? nil : .easeIn(duration: 0.3)) { self?.closeShown = false }
        }
        schedule(dim: dim, reduceMotion: reduceMotion)
    }

    /// The touch that wakes a dimmed screen: only that.
    func wake(dim: Double?, reduceMotion: Bool) {
        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.35)) { dimmed = false }
        touched(dim: dim, reduceMotion: reduceMotion)
    }

    func schedule(dim: Double?, reduceMotion: Bool) {
        dimTask?.cancel()
        guard let dim else { if dimmed { dimmed = false }; return }
        let from = lastTouch
        dimTask = Task { [weak self] in
            let wait = max(0, from.addingTimeInterval(dim).timeIntervalSinceNow)
            try? await Task.sleep(for: .seconds(wait))
            guard !Task.isCancelled else { return }
            withAnimation(reduceMotion ? nil : .easeInOut(duration: 1.2)) { self?.dimmed = true }
        }
    }

    func stop() {
        dimTask?.cancel(); closeTask?.cancel()
        dimTask = nil; closeTask = nil
    }

    /// The display stays on while any ambient screen asking for it is in front.
    private static var awake = 0
    static func keepAwake(_ on: Bool) {
        awake = max(0, awake + (on ? 1 : -1))
        UIApplication.shared.isIdleTimerDisabled = awake > 0
    }
}

extension UIScreenModel {
    /// The document's `ambient`, evaluated; nil when the screen isn't ambient (§ 2.3).
    func ambientSpec(_ doc: UIScreenDocument?) -> UIAmbient? {
        guard phase == .ready, let a = doc?.ambient else { return nil }
        let scope = self.scope
        func bool(_ k: String, _ d: Bool) -> Bool {
            guard let j = a[k] else { return d }
            let v = eval(j, scope: scope)
            if case .bool(let b) = v { return b }
            return v.isNull ? d : v.truthy
        }
        return UIAmbient(keepAwake: bool("keepAwake", true), dim: UIAmbient.dimSeconds(a["dim"].flatMap { eval($0, scope: scope).number }), shift: bool("shift", true))
    }
}

/// The ambient body: dimmed to 35 % after a while, moved by the burn-in shift once a minute.
struct UIAmbientBody<Content: View>: View {
    let spec: UIAmbient
    let state: UIAmbientState
    @ViewBuilder let content: () -> Content

    var body: some View {
        Group {
            if spec.shift {
                TimelineView(.everyMinute) { t in
                    let o = UIAmbient.shift(at: t.date.timeIntervalSince1970 * 1000)
                    content().offset(x: CGFloat(o.x), y: CGFloat(o.y))
                }
            } else {
                content()
            }
        }
        .opacity(state.dimmed ? UIAmbient.dimmedOpacity : 1)
    }
}

/// The ambient screen's frame: no chrome, the canvas, keep awake, touches, the Close button.
struct UIAmbientChrome: ViewModifier {
    let model: UIScreenModel
    let spec: UIAmbient?
    let state: UIAmbientState
    let title: String
    let isRoot: Bool
    @Environment(\.uiInSheet) private var inSheet
    @Environment(\.goHome) private var goHome
    @Environment(\.uiAccessory) private var accessory
    @Environment(\.scenePhase) private var phase
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.accessibilityVoiceOverEnabled) private var voiceOver
    @State private var holdsAwake = false

    func body(content: Content) -> some View {
        if let spec {
            lifecycle(touches(frame(content, spec), spec), spec)
        } else {
            content
        }
    }

    /// no chrome, on the canvas (true black in dark)
    private func frame(_ content: Content, _ spec: UIAmbient) -> some View {
        let canvas: Color = scheme == .dark ? .black : Palette.bg
        return content
            .background(canvas.ignoresSafeArea())
            .toolbar(.hidden, for: .navigationBar)
            .toolbar(.hidden, for: .tabBar)
            .statusBarHidden(true)
            .persistentSystemOverlays(.hidden)
    }

    /// a touch shows Close and restarts the dim clock; the one that wakes a dimmed screen goes no further
    private func touches<V: View>(_ v: V, _ spec: UIAmbient) -> some View {
        let reduce = reduceMotion
        return v
            .simultaneousGesture(DragGesture(minimumDistance: 0).onChanged { _ in
                if !state.dimmed { state.touched(dim: spec.dim, reduceMotion: reduce) }
            })
            .overlay { if state.dimmed { waker(spec) } }
            .overlay(alignment: .topTrailing) { if state.closeShown || voiceOver { closeButton } }
            .overlay(alignment: .top) { titleForVoiceOver }
    }

    private func waker(_ spec: UIAmbient) -> some View {
        let reduce = reduceMotion
        return Color.clear.contentShape(Rectangle()).ignoresSafeArea()
            .gesture(DragGesture(minimumDistance: 0).onEnded { _ in state.wake(dim: spec.dim, reduceMotion: reduce) })
            .accessibilityHidden(true)
    }

    private var closeButton: some View {
        Button { close() } label: {
            Image(systemName: "xmark")
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(.secondary)
                .frame(width: 36, height: 36)
                .background(.regularMaterial, in: Circle())
        }
        .buttonStyle(.plain)
        .padding(.top, 8)
        .padding(.trailing, 16)
        .accessibilityLabel(t("ios.ui.close", "Close"))
        .transition(.opacity)
    }

    /// the title, for VoiceOver only
    private var titleForVoiceOver: some View {
        Text(verbatim: title).font(.headline).opacity(0).accessibilityAddTraits(.isHeader).allowsHitTesting(false)
            .accessibilityHidden(title.isEmpty)
    }

    private func lifecycle<V: View>(_ v: V, _ spec: UIAmbient) -> some View {
        let reduce = reduceMotion
        return v
            .onAppear {
                accessory?.ambientScreens += 1
                awake(spec.keepAwake)
                state.schedule(dim: spec.dim, reduceMotion: reduce)
            }
            .onDisappear {
                accessory?.ambientScreens -= 1
                awake(false)
                state.stop()
            }
            .onChange(of: spec.keepAwake) { _, on in awake(on && phase == .active) }
            .onChange(of: spec.dim) { _, d in state.schedule(dim: d, reduceMotion: reduce) }
            .onChange(of: phase) { _, p in awake(p == .active && spec.keepAwake) }
    }

    /// Takes or gives back this screen's hold on the display.
    private func awake(_ on: Bool) {
        guard on != holdsAwake else { return }
        holdsAwake = on
        UIAmbientState.keepAwake(on)
    }

    private func close() {
        if isRoot && !inSheet, let goHome { goHome(); return }
        model.back()
    }
}

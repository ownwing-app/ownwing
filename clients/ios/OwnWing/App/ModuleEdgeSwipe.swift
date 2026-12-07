import SwiftUI
import UIKit
import OwnWingCore
import OwnWingUI

/// A swipe from the left edge of a module's first screen goes back to Home, as a back swipe does
/// between pages: the module follows the finger with Home under it, and slides away or back on
/// release (`EdgeSwipe.commits`). Only while every navigation stack on screen is at its first page
/// (`ModuleDepth`): deeper, the edge is the stack's own back swipe. Android's system back at a
/// module's first screen does the same.
struct ModuleEdgeSwipe: ViewModifier {
    let depth: ModuleDepth
    let goHome: () -> Void
    @State private var offset: CGFloat = 0

    func body(content: Content) -> some View {
        content
            // opaque under the module, so only the part the finger uncovers shows Home
            .background(Color(uiColor: .systemBackground).ignoresSafeArea())
            .offset(x: offset)
            .shadow(color: .black.opacity(offset > 0 ? 0.2 : 0), radius: 16, x: -2)
            .background(EdgePan(enabled: depth.atRoot, changed: { x in offset = max(0, x) }, ended: { x, v, width in
                if EdgeSwipe.commits(translation: x, velocity: v, width: width) {
                    Haptics.tap()
                    withAnimation(.easeOut(duration: 0.18)) { offset = width } completion: {
                        // the module has slid away: closed at once, without the cover's own animation
                        var t = Transaction()
                        t.disablesAnimations = true
                        withTransaction(t) { goHome() }
                    }
                } else {
                    withAnimation(.spring(duration: 0.3)) { offset = 0 }
                }
            }))
            .environment(\.moduleDepth, depth)
    }
}

/// A `UIScreenEdgePanGestureRecognizer` on the module's presented screen (UIKit's own edge swipe:
/// it wins over the lists' scrolling at the very edge, as a navigation controller's does).
private struct EdgePan: UIViewRepresentable {
    var enabled: Bool
    var changed: (CGFloat) -> Void
    var ended: (_ translation: CGFloat, _ velocity: CGFloat, _ width: CGFloat) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> Probe {
        let v = Probe()
        v.isUserInteractionEnabled = false
        v.coordinator = context.coordinator
        return v
    }

    func updateUIView(_ v: Probe, context: Context) { context.coordinator.parent = self }

    static func dismantleUIView(_ v: Probe, coordinator: Coordinator) { coordinator.remove() }

    /// Finds the presented screen once it is in a window.
    final class Probe: UIView {
        weak var coordinator: Coordinator?
        override func didMoveToWindow() {
            super.didMoveToWindow()
            coordinator?.install(from: self)
        }
    }

    final class Coordinator: NSObject, UIGestureRecognizerDelegate {
        var parent: EdgePan
        private var pan: UIScreenEdgePanGestureRecognizer?

        init(_ parent: EdgePan) { self.parent = parent }

        func install(from probe: UIView) {
            guard pan == nil, probe.window != nil else { return }
            // the module's full-screen cover: the first top-level controller up the chain that was presented
            var next: UIResponder? = probe.next
            while let r = next {
                if let vc = r as? UIViewController, vc.parent == nil, vc.presentingViewController != nil {
                    let g = UIScreenEdgePanGestureRecognizer(target: self, action: #selector(handle(_:)))
                    g.edges = .left
                    g.delegate = self
                    vc.view.addGestureRecognizer(g)
                    pan = g
                    return
                }
                next = r.next
            }
        }

        func remove() {
            if let pan { pan.view?.removeGestureRecognizer(pan) }
            pan = nil
        }

        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool { parent.enabled }

        /// A list under the finger scrolls only once the edge swipe has let go.
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool {
            parent.enabled && other.view is UIScrollView
        }

        @objc func handle(_ g: UIScreenEdgePanGestureRecognizer) {
            guard let view = g.view else { return }
            let width = view.bounds.width
            switch g.state {
            case .changed: parent.changed(g.translation(in: view).x)
            case .ended: parent.ended(g.translation(in: view).x, g.velocity(in: view).x, width)
            case .cancelled, .failed: parent.ended(0, 0, width)
            default: break
            }
        }
    }
}

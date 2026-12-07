import CoreImage
import MetalKit
import SwiftUI

/// Draws the editor's rendered image (scaled to fit, centred, like `fitRect`) straight into a Metal
/// drawable: no bitmap round trip, so a slider is followed every frame. Touches pass through to
/// the SwiftUI views over it.
@MainActor struct EditCanvas {
    let renderer: EditRenderer
    let image: CIImage

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeMTKView(context: Context) -> MTKView {
        let v = MTKView(frame: .zero, device: renderer.device)
        v.isPaused = true
        v.enableSetNeedsDisplay = true
        v.framebufferOnly = false
        v.colorPixelFormat = .bgra8Unorm
        #if os(iOS)
        v.isOpaque = false
        v.backgroundColor = .clear
        v.isUserInteractionEnabled = false
        #else
        v.layer?.isOpaque = false
        v.clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
        #endif
        // the values are the file's own (colour management is off): let the display read them in its space
        (v.layer as? CAMetalLayer)?.colorspace = renderer.colorSpace
        v.delegate = context.coordinator
        context.coordinator.renderer = renderer
        context.coordinator.image = image
        return v
    }

    func updateMTKView(_ v: MTKView, context: Context) {
        context.coordinator.renderer = renderer
        context.coordinator.image = image
        v.setNeedsDisplay()
    }

    @MainActor final class Coordinator: NSObject, MTKViewDelegate {
        var renderer: EditRenderer?
        var image: CIImage?

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) { view.setNeedsDisplay() }

        func draw(in view: MTKView) {
            guard let renderer, let image, let drawable = view.currentDrawable, let cb = renderer.queue.makeCommandBuffer() else { return }
            let size = view.drawableSize
            let ext = image.extent
            guard size.width > 0, size.height > 0, ext.width > 0, ext.height > 0 else { return }
            let s = min(size.width / ext.width, size.height / ext.height)
            let placed = image
                .transformed(by: CGAffineTransform(translationX: -ext.minX, y: -ext.minY).concatenating(CGAffineTransform(scaleX: s, y: s)))
                .transformed(by: CGAffineTransform(translationX: ((size.width - ext.width * s) / 2).rounded(), y: ((size.height - ext.height * s) / 2).rounded()))
            let dest = CIRenderDestination(width: Int(size.width), height: Int(size.height), pixelFormat: view.colorPixelFormat, commandBuffer: cb) { drawable.texture }
            dest.colorSpace = nil
            _ = try? renderer.context.startTask(toClear: dest)
            _ = try? renderer.context.startTask(toRender: placed, to: dest)
            cb.present(drawable)
            cb.commit()
        }
    }
}

#if os(iOS)
extension EditCanvas: UIViewRepresentable {
    func makeUIView(context: Context) -> MTKView { makeMTKView(context: context) }
    func updateUIView(_ v: MTKView, context: Context) { updateMTKView(v, context: context) }
}
#else
extension EditCanvas: NSViewRepresentable {
    func makeNSView(context: Context) -> MTKView { makeMTKView(context: context) }
    func updateNSView(_ v: MTKView, context: Context) { updateMTKView(v, context: context) }
}
#endif

#if os(macOS)
private extension MTKView {
    /// UIKit's name for "draw again".
    func setNeedsDisplay() { needsDisplay = true }
}
#endif

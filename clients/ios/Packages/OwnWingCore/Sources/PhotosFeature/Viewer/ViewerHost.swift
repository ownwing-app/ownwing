import SwiftUI
import PhotosCore

/// Who shows the viewer. Screens ask (`viewerHost.open(items, index, zoom:)`); a host high in
/// the tree presents it, so a list screen re-rendering underneath (it does, constantly) can't
/// recreate the viewer and tear down what it has open (its menu, Info, Edit, Share: that was
/// the "buttons do nothing" bug). Apply `.photosViewerHost()` once per presentation context: Photos'
/// root, and any sheet that shows photos (Places' area sheet).
@MainActor @Observable
final class PhotosViewerHost {
    var target: ViewerTarget?
    func open(_ items: [TimelineItem], _ index: Int, zoom: Namespace.ID?) {
        guard items.indices.contains(index) else { return }
        target = ViewerTarget(items: items, index: index, zoom: zoom)
    }
}

struct ViewerTarget: Identifiable {
    let items: [TimelineItem]
    let index: Int
    var zoom: Namespace.ID? = nil
    let id = UUID()
}

private struct ViewerHostModifier: ViewModifier {
    @State private var host = PhotosViewerHost()
    func body(content: Content) -> some View {
        @Bindable var h = host
        content
            .environment(host)
            .fullScreenCover(item: $h.target) { t in
                if let ns = t.zoom {
                    ViewerScreen(items: t.items, start: t.index).navigationTransition(.zoom(sourceID: t.items[t.index].id, in: ns))
                } else {
                    ViewerScreen(items: t.items, start: t.index)
                }
            }
    }
}

extension View {
    func photosViewerHost() -> some View { modifier(ViewerHostModifier()) }
}

import SwiftUI
import OwnWingUI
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
    /// Opened from Home (a search hit): closing it goes back to Home, not to Photos' own screens.
    var home = false
    let id = UUID()
}

private struct ViewerHostModifier: ViewModifier {
    /// Photos' root: it opens `foundPhoto` (a hit on Home) in the viewer.
    var found: PhotosModel?
    @State private var host = PhotosViewerHost()
    @Environment(\.goHome) private var goHome

    func body(content: Content) -> some View {
        @Bindable var h = host
        content
            .environment(host)
            .fullScreenCover(item: $h.target) { t in
                let close: (() -> Void)? = t.home && goHome != nil ? { goHome?.callAsFunction() } : nil
                if let ns = t.zoom {
                    ViewerScreen(items: t.items, start: t.index, close: close).navigationTransition(.zoom(sourceID: t.items[t.index].id, in: ns))
                } else {
                    ViewerScreen(items: t.items, start: t.index, close: close)
                }
            }
            .task { await openFound() }
    }

    /// The photo Home found, straight in the viewer: its record from its details, by its id.
    @MainActor func openFound() async {
        guard let model = found, let id = model.foundPhoto else { return }
        model.foundPhoto = nil
        await model.prepare()
        guard let a = try? await model.api.asset(id) else { return }
        host.target = ViewerTarget(items: [TimelineItem(asset: a)], index: 0, home: true)
    }
}

extension View {
    /// Presents the viewer for the screens under it; `found` (Photos' root) also opens a photo Home found.
    func photosViewerHost(found: PhotosModel? = nil) -> some View { modifier(ViewerHostModifier(found: found)) }
}

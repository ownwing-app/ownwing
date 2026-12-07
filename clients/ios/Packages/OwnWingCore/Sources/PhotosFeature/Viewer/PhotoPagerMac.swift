#if os(macOS)
import SwiftUI
import OwnWingUI
import PhotosCore

/// The Mac's viewer pages (the iPhone's is PhotoPager.swift, a UIPageViewController): the current
/// photo fitted to the window; ← and → (or the arrows over the photo) move, pinch or ⌘+ / ⌘−
/// zoom, a double click toggles 2.5×, drag pans a zoomed photo, a click shows or hides the bars,
/// Escape closes. Same type and parameters as the iPhone's, so the viewer doesn't change.
struct PhotoPager: View {
    let items: [TimelineItem]
    @Binding var current: UInt32
    @Binding var zoomed: Bool
    /// unused on the Mac (no drag to dismiss)
    @Binding var pull: CGFloat
    let model: PhotosModel
    var currentKey: String?
    /// Live Text is the iPhone's
    var liveText: Bool
    var chromeInsets: (top: CGFloat, bottom: CGFloat)
    var onTap: () -> Void
    var onClose: () -> Void

    @State private var scale: CGFloat = 1
    @State private var pinch: CGFloat = 1
    @State private var offset: CGSize = .zero
    @State private var drag: CGSize = .zero

    private var index: Int? { items.firstIndex { $0.id == current } }
    private var effective: CGFloat { min(8, max(1, scale * pinch)) }

    var body: some View {
        GeometryReader { geo in
            ZStack {
                if let i = index {
                    page(items[i], size: geo.size)
                }
                arrows
                shortcuts
            }
            .frame(width: geo.size.width, height: geo.size.height)
            .clipped()
        }
        .onChange(of: current) { resetZoom() }
        .onChange(of: effective) { zoomed = effective > 1.01 }
    }

    // MARK: the page

    @ViewBuilder private func page(_ item: TimelineItem, size: CGSize) -> some View {
        let key = (item.id == current ? currentKey : nil) ?? item.keyHex
        if item.isVideo {
            VideoPage(id: item.id, poster: model.thumb(key, .preview)).id(item.id)
        } else {
            MacPhotoPage(item: item, key: key, preview: model.thumb(key, .preview), full: model.full(item.id),
                         placeholders: [.large, .medium, .small].compactMap { model.thumb(key, $0) },
                         headers: model.headers, zoom: effective)
                .id(item.id)
                .scaleEffect(effective)
                .offset(clamped(CGSize(width: offset.width + drag.width, height: offset.height + drag.height), size: size))
                .contentShape(Rectangle())
                .gesture(MagnifyGesture()
                    .onChanged { pinch = $0.magnification }
                    .onEnded { v in
                        scale = min(8, max(1, scale * v.magnification)); pinch = 1
                        if scale <= 1.01 { offset = .zero }
                    })
                .gesture(DragGesture()
                    .onChanged { if effective > 1.01 { drag = $0.translation } }
                    .onEnded { v in
                        guard effective > 1.01 else { return }
                        offset = clamped(CGSize(width: offset.width + v.translation.width, height: offset.height + v.translation.height), size: size)
                        drag = .zero
                    })
                .onTapGesture(count: 2) {
                    withAnimation(.easeOut(duration: 0.2)) {
                        if scale > 1.01 { scale = 1; offset = .zero } else { scale = 2.5 }
                    }
                }
                .onTapGesture { onTap() }
        }
    }

    /// A zoomed photo can be panned until its edge meets the window's, not further.
    private func clamped(_ o: CGSize, size: CGSize) -> CGSize {
        let mx = size.width * (effective - 1) / 2, my = size.height * (effective - 1) / 2
        return CGSize(width: min(mx, max(-mx, o.width)), height: min(my, max(-my, o.height)))
    }

    private func resetZoom() {
        scale = 1; pinch = 1; offset = .zero; drag = .zero
        if zoomed { zoomed = false }
    }

    private func step(_ d: Int) {
        guard let i = index, items.indices.contains(i + d) else { return }
        current = items[i + d].id
    }

    private func zoom(by f: CGFloat) {
        withAnimation(.easeOut(duration: 0.15)) {
            scale = min(8, max(1, scale * f))
            if scale <= 1.01 { offset = .zero }
        }
    }

    // MARK: the arrows and the keys

    private var arrows: some View {
        HStack {
            if let i = index, i > 0 { arrow("chevron.left") { step(-1) } }
            Spacer()
            if let i = index, i + 1 < items.count { arrow("chevron.right") { step(1) } }
        }
        .padding(.horizontal, 14)
    }

    private func arrow(_ symbol: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { Image(systemName: symbol).font(.system(size: Metrics.type(17), weight: .semibold)).frame(width: 44, height: 44) }
            .buttonStyle(.plain)
            .foregroundStyle(PhotosTokens.Dark.ink)
            .glassEffect(.regular.interactive(), in: Circle())
            .opacity(zoomed ? 0 : 1)
    }

    /// Keys that work wherever the focus is in the window.
    private var shortcuts: some View {
        ZStack {
            Button("") { step(-1) }.keyboardShortcut(.leftArrow, modifiers: [])
            Button("") { step(1) }.keyboardShortcut(.rightArrow, modifiers: [])
            Button("") { onClose() }.keyboardShortcut(.cancelAction)
            Button("") { zoom(by: 1.5) }.keyboardShortcut("+", modifiers: .command)
            Button("") { zoom(by: 1.5) }.keyboardShortcut("=", modifiers: .command)
            Button("") { zoom(by: 1 / 1.5) }.keyboardShortcut("-", modifiers: .command)
            Button("") { withAnimation { scale = 1; offset = .zero } }.keyboardShortcut("0", modifiers: .command)
        }
        .frame(width: 0, height: 0)
        .opacity(0)
        .allowsHitTesting(false)
    }
}

/// One photo, fitted: the preview first, the full resolution once zoomed past 1.4×.
private struct MacPhotoPage: View {
    let item: TimelineItem
    let key: String
    let preview: URL?
    let full: URL?
    let placeholders: [URL]
    let headers: [String: String]
    let zoom: CGFloat
    @State private var image: PlatformImage?
    @State private var hasFull = false

    var body: some View {
        ZStack {
            if let image {
                Image(platformImage: image).resizable().aspectRatio(contentMode: .fit)
            } else {
                ProgressView().tint(.white)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: key) {
            if let img = placeholders.lazy.compactMap({ ImageLoader.shared.cached($0) }).first { image = img }
            guard let url = preview else { return }
            if let img = await ImageLoader.shared.image(url, headers: headers, maxPixel: 2400), !hasFull { image = img }
        }
        .task(id: zoom > 1.4) {
            guard zoom > 1.4, !hasFull, let url = full else { return }
            if let img = await ImageLoader.shared.image(url, headers: headers, maxPixel: 8192) { image = img; hasFull = true }
        }
    }
}
#endif

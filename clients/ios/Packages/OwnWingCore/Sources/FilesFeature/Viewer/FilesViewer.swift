import SwiftUI
#if os(iOS)
import UIKit
#endif
import AVKit
import PDFKit
import OwnWingCore
import OwnWingUI
import FilesCore

/// Quick Look: a darkroom over Files, the file in the middle, swipe through the list it was opened
/// from. Pictures (HEIC too, pinch to zoom), PDFs (PDFKit), video and audio, text and code. The bar:
/// close, the name, star, details, "…" (share, rename, move, trash) and Share.
struct FilesViewer: View {
    @Environment(FilesModel.self) private var model
    @State private var chrome = true
    #if os(macOS)
    @FocusState private var keys: Bool
    private func move(_ by: Int, count: Int) {
        guard let i = model.viewer?.index, (0..<count).contains(i + by) else { return }
        model.viewer?.index = i + by
    }
    #endif

    var body: some View {
        if let v = model.viewer, v.items.indices.contains(v.index) {
            let n = v.items[v.index]
            ZStack {
                FilesTokens.Dark.bg.ignoresSafeArea()
                #if os(iOS)
                TabView(selection: Binding(get: { model.viewer?.index ?? 0 }, set: { model.viewer?.index = $0 })) {
                    ForEach(Array(v.items.enumerated()), id: \.element.id) { i, item in
                        PreviewPage(node: item, active: i == v.index)
                            .tag(i)
                            .onTapGesture { withAnimation(.easeOut(duration: 0.2)) { chrome.toggle() } }
                    }
                }
                .tabViewStyle(.page(indexDisplayMode: .never))
                .ignoresSafeArea()
                #else
                // the Mac has no pager: one page, the arrow keys move through the list, Escape closes
                PreviewPage(node: n, active: true)
                    .id(n.id)
                    .onTapGesture { withAnimation(.easeOut(duration: 0.2)) { chrome.toggle() } }
                    .focusable()
                    .focused($keys)
                    .focusEffectDisabled()
                    .onAppear { keys = true }
                    .onKeyPress(.leftArrow) { move(-1, count: v.items.count); return .handled }
                    .onKeyPress(.rightArrow) { move(1, count: v.items.count); return .handled }
                    .onKeyPress(.escape) { model.viewer = nil; return .handled }
                #endif
            }
            .overlay(alignment: .top) { if chrome { bar(n, count: v.items.count, index: v.index).transition(.opacity) } }
            .preferredColorScheme(.dark)
            .statusBarHidden(!chrome)
            .modifier(FilesActionsHost(inViewer: true))
            .modifier(FilesToastHost(toaster: model.toaster, lift: 32))
            .ownwingSensory(.selection, trigger: v.index)
        }
    }

    func bar(_ n: FilesNode, count: Int, index: Int) -> some View {
        HStack(spacing: 10) {
            Button { model.viewer = nil } label: { Image(systemName: "xmark").font(.system(size: Metrics.type(17), weight: .semibold)).frame(width: AppleDevice.isMac ? 30 : 44, height: AppleDevice.isMac ? 30 : 44) }
                .glassEffect(.regular.interactive(), in: Circle())
                .accessibilityLabel(t("ios.files.viewer.close", "Close"))
            VStack(alignment: .leading, spacing: 1) {
                Text(n.name).font(.subheadline.weight(.semibold)).lineLimit(1).truncationMode(.middle)
                Text(count > 1 ? t("ios.files.viewer.subtitle_n", "{kind} · {size} · {index} of {count}", ["kind": n.kind.single, "size": FilesFormat.bytes(n.size), "index": index + 1, "count": count]) : t("ios.files.info.kind_size", "{kind} · {size}", ["kind": n.kind.single, "size": FilesFormat.bytes(n.size)]))
                    .font(.caption).foregroundStyle(FilesTokens.Dark.ink2).lineLimit(1)
            }
            .foregroundStyle(FilesTokens.Dark.ink)
            Spacer(minLength: 4)
            HStack(spacing: 2) {
                if !n.isTrashed {
                    Button { Task { await model.star([n], !n.starred) } } label: {
                        Image(systemName: n.starred ? "star.fill" : "star").foregroundStyle(n.starred ? Color(oklch: 0.82, 0.15, 85) : FilesTokens.Dark.ink)
                            .frame(width: AppleDevice.isMac ? 30 : 40, height: AppleDevice.isMac ? 30 : 44)
                    }
                    .accessibilityLabel(n.starred ? t("ios.files.info.unstar", "Remove from Starred") : t("ios.files.info.star", "Add to Starred"))
                }
                Button { model.sheet = .info(n) } label: { Image(systemName: "info.circle").frame(width: AppleDevice.isMac ? 30 : 40, height: AppleDevice.isMac ? 30 : 44) }
                    .accessibilityLabel(t("ios.files.info.details", "Details"))
                Menu { NodeMenu(nodes: [n], inViewer: true) } label: { Image(systemName: "ellipsis").frame(width: AppleDevice.isMac ? 30 : 40, height: AppleDevice.isMac ? 30 : 44) }
                    .accessibilityLabel(t("ios.files.viewer.more", "More"))
                Button { Task { await model.share([n]) } } label: { Image(systemName: "square.and.arrow.up").frame(width: AppleDevice.isMac ? 30 : 40, height: AppleDevice.isMac ? 30 : 44) }
                    .accessibilityLabel(t("ios.files.viewer.share", "Share or save"))
            }
            .font(.system(size: Metrics.type(17), weight: .medium))
            .foregroundStyle(FilesTokens.Dark.ink)
            .padding(.horizontal, 4)
            .glassEffect(.regular.interactive(), in: Capsule())
        }
        .padding(.horizontal, 12)
        .padding(.top, 4)
    }
}

/// One file in the viewer.
struct PreviewPage: View {
    let node: FilesNode
    let active: Bool
    @Environment(FilesModel.self) private var model

    var body: some View {
        switch node.kind {
        case .image: ImagePage(node: node)
        case .pdf: FilePage(node: node) { PDFPreview(node: node, url: $0) }
        case .video, .audio: if active { MediaPage(node: node) } else { Color.clear }
        case .text, .code: TextPage(node: node)
        default:
            if FilesWorkspaceRules.hasOfficePreview(node) { OfficePage(node: node) } else { NoPreview(node: node) }
        }
    }
}

/// A picture: the file itself for what iOS draws (HEIC included), the large thumbnail for the rest;
/// pinch and double-tap to zoom.
struct ImagePage: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @State private var image: PlatformImage?
    @State private var failed = false
    static let native: Set<String> = ["jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "bmp", "tif", "tiff", "avif"]

    var body: some View {
        ZStack {
            if let image { ZoomableImage(image: image) } else if failed { NoPreview(node: node) } else { ProgressView().tint(.white) }
        }
        .task(id: node.ver) {
            let ext = (node.name as NSString).pathExtension.lowercased()
            let url = Self.native.contains(ext) && node.size < 60_000_000 ? await model.api.fileURL(node) : await model.api.thumbURL(node, .large)
            image = await ImageLoader.shared.image(url, headers: model.headers, maxPixel: 3000)
            failed = image == nil
        }
    }
}

#if os(iOS)
/// UIKit's scroll view for zooming (one gesture owner: pinch and double-tap live in UIKit).
struct ZoomableImage: UIViewRepresentable {
    let image: UIImage

    func makeUIView(context: Context) -> UIScrollView {
        let s = UIScrollView()
        s.delegate = context.coordinator
        s.maximumZoomScale = 5
        s.minimumZoomScale = 1
        s.showsVerticalScrollIndicator = false
        s.showsHorizontalScrollIndicator = false
        s.contentInsetAdjustmentBehavior = .never
        s.backgroundColor = .clear
        let iv = UIImageView(image: image)
        iv.contentMode = .scaleAspectFit
        iv.frame = s.bounds
        iv.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        s.addSubview(iv)
        context.coordinator.imageView = iv
        let dbl = UITapGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.doubleTap(_:)))
        dbl.numberOfTapsRequired = 2
        s.addGestureRecognizer(dbl)
        return s
    }

    func updateUIView(_ s: UIScrollView, context: Context) {
        if context.coordinator.imageView?.image !== image { context.coordinator.imageView?.image = image }
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    final class Coordinator: NSObject, UIScrollViewDelegate {
        weak var imageView: UIImageView?
        func viewForZooming(in scrollView: UIScrollView) -> UIView? { imageView }
        @objc func doubleTap(_ g: UITapGestureRecognizer) {
            guard let s = g.view as? UIScrollView else { return }
            if s.zoomScale > 1 { s.setZoomScale(1, animated: true) } else {
                let p = g.location(in: imageView)
                s.zoom(to: CGRect(x: p.x - 60, y: p.y - 60, width: 120, height: 120), animated: true)
            }
        }
    }
}
#else
/// AppKit's scroll view for zooming: pinch or scroll-wheel magnification, double-click to zoom in and out.
struct ZoomableImage: NSViewRepresentable {
    let image: PlatformImage

    func makeNSView(context: Context) -> NSScrollView {
        let s = NSScrollView()
        s.allowsMagnification = true
        s.maxMagnification = 5
        s.minMagnification = 1
        s.hasVerticalScroller = false
        s.hasHorizontalScroller = false
        s.drawsBackground = false
        let iv = NSImageView(image: image)
        iv.imageScaling = .scaleProportionallyUpOrDown
        iv.autoresizingMask = [.width, .height]
        iv.frame = CGRect(origin: .zero, size: s.contentSize)
        s.documentView = iv
        context.coordinator.imageView = iv
        let dbl = NSClickGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.doubleClick(_:)))
        dbl.numberOfClicksRequired = 2
        s.addGestureRecognizer(dbl)
        return s
    }

    func updateNSView(_ s: NSScrollView, context: Context) {
        if context.coordinator.imageView?.image !== image { context.coordinator.imageView?.image = image }
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    final class Coordinator: NSObject {
        weak var imageView: NSImageView?
        @objc func doubleClick(_ g: NSClickGestureRecognizer) {
            guard let s = g.view as? NSScrollView else { return }
            if s.magnification > 1 { s.setMagnification(1, centeredAt: .zero) } else {
                s.setMagnification(2.5, centeredAt: g.location(in: imageView))
            }
        }
    }
}
#endif

/// A file fetched to this phone first (PDFs), then shown.
struct FilePage<Content: View>: View {
    let node: FilesNode
    @ViewBuilder let content: (URL) -> Content
    @Environment(FilesModel.self) private var model
    @State private var local: URL?
    @State private var error: String?

    var body: some View {
        Group {
            if let local { content(local) } else if let error { NoPreview(node: node, why: error) } else { ProgressView(t("ios.files.viewer.opening", "Opening…")).tint(.white).foregroundStyle(FilesTokens.Dark.ink2) }
        }
        .task(id: node.ver) {
            do { local = try await model.download(node) } catch { self.error = Loadable<Int>.apiError(error).localizedDescription }
        }
    }
}

/// A PDF, drawn by PDFKit; one PDFKit can't open (a damaged or unusual file) offers Share instead.
struct PDFPreview: View {
    let node: FilesNode
    let url: URL
    @State private var doc: PDFDocument?
    @State private var tried = false

    var body: some View {
        Group {
            if let doc { PDFPage(document: doc).padding(.top, 60) }
            else if tried { NoPreview(node: node, why: (AppleDevice.isMac ? t("ios.files.viewer.pdf_failed_mac", "This PDF can't be opened here. Share it to open it in another app.") : t("ios.files.viewer.pdf_failed", "This PDF can't be opened on the iPhone. Share it to open it in another app."))) }
            else { ProgressView().tint(.white) }
        }
        .task(id: url) {
            doc = PDFDocument(url: url)
            tried = true
        }
    }
}

#if os(iOS)
struct PDFPage: UIViewRepresentable {
    let document: PDFDocument
    func makeUIView(context: Context) -> FitPDFView {
        let v = FitPDFView()
        v.displayMode = .singlePageContinuous
        v.displayDirection = .vertical
        v.backgroundColor = .clear
        v.pageShadowsEnabled = true
        v.document = document
        return v
    }
    func updateUIView(_ v: FitPDFView, context: Context) {
        if v.document !== document { v.document = document }
    }
}

/// PDFKit sizes its pages only once it has a size of its own (inside a pager it starts at zero):
/// fit the width on every layout until the reader zooms.
final class FitPDFView: PDFView {
    private var fitted: CGFloat = 0
    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.width > 0, document != nil, bounds.width != fitted else { return }
        fitted = bounds.width
        let fit = scaleFactorForSizeToFit
        guard fit > 0 else { return }
        minScaleFactor = fit
        maxScaleFactor = fit * 6
        scaleFactor = fit
    }
}
#else
struct PDFPage: NSViewRepresentable {
    let document: PDFDocument
    func makeNSView(context: Context) -> PDFView {
        let v = PDFView()
        v.displayMode = .singlePageContinuous
        v.displayDirection = .vertical
        v.autoScales = true
        v.backgroundColor = .clear
        v.pageShadowsEnabled = true
        v.document = document
        return v
    }
    func updateNSView(_ v: PDFView, context: Context) {
        if v.document !== document { v.document = document }
    }
}
#endif

/// Video and audio, streamed from the NAS (Range requests) with the session's header.
struct MediaPage: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @State private var player: AVPlayer?

    var body: some View {
        ZStack {
            if node.kind == .audio {
                VStack(spacing: 18) {
                    Image(systemName: "waveform").font(.system(size: Metrics.type(44), weight: .medium)).foregroundStyle(FilesTokens.Dark.ink2)
                        .frame(width: 120, height: 120).background(FilesTokens.Dark.bg2, in: RoundedRectangle(cornerRadius: 32, style: .continuous))
                    Text(node.name).font(.headline).foregroundStyle(FilesTokens.Dark.ink)
                }
            }
            if let player {
                VideoPlayer(player: player)
                    .frame(maxHeight: node.kind == .audio ? 90 : .infinity)
                    .frame(maxHeight: .infinity, alignment: node.kind == .audio ? .bottom : .center)
                    .padding(.bottom, node.kind == .audio ? 60 : 0)
            }
        }
        .task(id: node.ver) {
            let url = await model.api.fileURL(node)
            let asset = AVURLAsset(url: url, options: ["AVURLAssetHTTPHeaderFieldsKey": model.headers])
            let p = AVPlayer(playerItem: AVPlayerItem(asset: asset))
            player = p
            p.play()
        }
        .onDisappear { player?.pause() }
    }
}

/// Text and code: the first megabyte, as text with line numbers (never run, never rendered).
struct TextPage: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @State private var lines: [String]?
    @State private var error: String?
    @State private var editing = false
    static let limit = 1 << 20

    var body: some View {
        Group {
            if let lines {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(Array(lines.enumerated()), id: \.offset) { i, l in
                            HStack(alignment: .firstTextBaseline, spacing: 12) {
                                Text("\(i + 1)").foregroundStyle(FilesTokens.Dark.ink2.opacity(0.5)).frame(width: 36, alignment: .trailing)
                                Text(l.isEmpty ? " " : l).foregroundStyle(FilesTokens.Dark.ink).textSelection(.enabled)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .font(.system(size: Metrics.type(13), design: .monospaced))
                            .padding(.vertical, 1)
                        }
                        if node.size > Int64(Self.limit) {
                            Text(t("ios.files.viewer.truncated", "Showing the first {limit} of {size}. Share it to read the rest.", ["limit": FilesFormat.bytes(Int64(Self.limit)), "size": FilesFormat.bytes(node.size)]))
                                .font(.footnote).foregroundStyle(FilesTokens.Dark.ink2).padding(.top, 14)
                        }
                    }
                    .padding(16)
                }
                .background(FilesTokens.Dark.bg2, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
                .overlay(alignment: .bottomTrailing) {
                    // text and Markdown edited in place (P3)
                    if FilesWorkspaceRules.editable(model.current(node)) {
                        Button { editing = true } label: {
                            Label(t("ios.files.edit.open", "Edit"), systemImage: "pencil").font(.subheadline.weight(.semibold))
                                .padding(.horizontal, 18).frame(height: 44)
                                .foregroundStyle(FilesTokens.Dark.bg).background(FilesTokens.Dark.ink, in: Capsule())
                        }
                        .buttonStyle(.plain)
                        .padding(14)
                    }
                }
                .padding(.horizontal, 10)
                .padding(.top, 64)
                .padding(.bottom, 20)
                .sheet(isPresented: $editing) {
                    TextEditSheet(node: model.current(node), text: lines.joined(separator: "\n")) { saved in
                        if var v = model.viewer, let i = v.items.firstIndex(where: { $0.id == saved.id }) {
                            v.items[i] = saved
                            model.viewer = v
                        }
                    }
                    .environment(model)
                }
            } else if let error {
                NoPreview(node: node, why: error)
            } else {
                ProgressView().tint(.white)
            }
        }
        .task(id: node.ver) {
            do {
                let data = try await model.api.head(node, limit: Self.limit)
                let text = String(decoding: data, as: UTF8.self)
                lines = text.components(separatedBy: "\n")
            } catch { self.error = Loadable<Int>.apiError(error).localizedDescription }
        }
    }
}

/// No preview here: the icon, the name and Share (Save to Files, AirDrop, another app).
struct NoPreview: View {
    let node: FilesNode
    var why: String?
    @Environment(FilesModel.self) private var model

    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: node.kind.symbol).font(.system(size: Metrics.type(46), weight: .medium)).foregroundStyle(FilesTokens.Dark.ink2)
                .frame(width: 120, height: 120).background(FilesTokens.Dark.bg2, in: RoundedRectangle(cornerRadius: 32, style: .continuous))
            Text(node.name).font(.headline).foregroundStyle(FilesTokens.Dark.ink).multilineTextAlignment(.center)
            Text(why ?? (([.doc, .sheet, .slides] as [FilesKind]).contains(node.kind) ? t("ios.files.viewer.open_elsewhere", "Open it in another app with Share.") : t("ios.files.viewer.no_preview", "There's no preview for this kind of file.")))
                .font(.subheadline).foregroundStyle(FilesTokens.Dark.ink2).multilineTextAlignment(.center)
            Button { Task { await model.share([node]) } } label: {
                Label(t("ios.files.viewer.share_size", "Share · {size}", ["size": FilesFormat.bytes(node.size)]), systemImage: "square.and.arrow.up").font(.subheadline.weight(.semibold))
                    .padding(.horizontal, 18).frame(height: 44)
                    .foregroundStyle(FilesTokens.Dark.bg).background(FilesTokens.Dark.ink, in: Capsule())
            }
            .buttonStyle(.plain)
            .padding(.top, 4)
        }
        .padding(32)
    }
}

import SwiftUI
@preconcurrency import PDFKit
import UniformTypeIdentifiers
import OwnWingCore
import OwnWingUI
import UICore

/// `document` (packages/contracts/ui/README.md § 4.8): one PDF or image viewer inside the page, never another app. The file is
/// fetched with the module's session when the block first appears (`Accept: application/pdf` or `image/*`), checked
/// against the limits (25 MiB / 10 MiB, 500 pages, the `Content-Type` of the `kind`), kept in memory and never in the
/// offline cache; a temporary file exists only while a share runs. PDFKit draws PDFs (its own selection and links;
/// scripts and forms are removed before it sees the file); a zoomable `UIScrollView` draws images.
struct UIDocumentBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @State private var phase: Phase = .idle
    @State private var width: CGFloat = 0
    @State private var contentHeight: CGFloat?
    @State private var controller = UIDocController()
    @State private var exporting = false
    /// the step-up this block asked for when it first became visible (revision 3)
    @State private var stepToken: String?

    enum Phase { case idle, loading, ready(UIDocLoaded), failed(UIDocLimits.Problem) }

    private var kind: String { ctx.text(block, "kind") == "image" ? "image" : "pdf" }
    private var title: String { ctx.text(block, "title") ?? "" }

    /// `src`: a path, or from revision 3 a request `{path, method (GET), body}`; the key says when it changed.
    struct Request: Equatable {
        var path = "", method = "GET"
        var body: JSON?
        var key: String { method + " " + path + " " + (body?.serialized() ?? "") }
    }

    private func request() -> Request {
        switch ctx.prop(block, "src") {
        case .string(let s): return Request(path: s)
        case .map(let m):
            let method = (m["method"]?.string ?? "GET").uppercased()
            return Request(path: m["path"]?.string ?? "", method: method == "POST" ? "POST" : "GET", body: m["body"])
        default: return Request()
        }
    }

    var body: some View {
        let src = request().key
        VStack(spacing: 8) {
            switch phase {
            case .idle, .loading: placeholder { ProgressView() }
            case .failed(let p): failure(p)
            case .ready(let doc): viewer(doc)
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(ctx.prop(block, "a11y")["label"].string ?? title)
        .task(id: src) {
            switch phase {
            case .ready(let d) where d.src == src: return
            case .failed(let p) where { if case .offline = p { return false }; return true }(): return
            default:
                // a request whose body changed (a preview of unsaved settings): fetched again 250 ms after the last change, the old pages kept until then
                if case .ready = phase { try? await Task.sleep(for: .milliseconds(250)); if Task.isCancelled { return } }
                await load(request())
            }
        }
    }

    // MARK: loading

    private func load(_ req: Request) async {
        guard UIPath.isValid(req.path) else { phase = .failed(.corrupt); return }
        // the old pages stay until the new ones arrive
        if case .ready = phase {} else { phase = .loading }
        let accept = kind == "pdf" ? "application/pdf" : "image/*"
        var request = AdaptiveRequest(method: req.method, path: req.path, headers: ["Accept": accept])
        if let b = req.body, !b.isNull, req.method != "GET" { request.body = b.serializedData() }
        // revision 3: a step-up, asked when the block first becomes visible; cancelling it shows "Not unlocked" with a Retry
        if ctx.bool(block, "stepUp", false) {
            if stepToken == nil {
                stepToken = try? await ctx.screen.context.stepUp(ctx.text(block, "reason") ?? t("ios.ui.confirm_reason", "Confirm it's you"))
                if stepToken == nil { phase = .failed(.notUnlocked); return }
            }
            request.headers[OwnWingStepUp.header] = stepToken
        }
        let r = await ctx.screen.context.transport.send(request)
        if Task.isCancelled { if case .ready = phase {} else { phase = .idle }; return }
        if r.status == 403 || r.status == 401 { stepToken = nil }
        if let p = UIDocLimits.check(kind: kind, status: r.status, contentType: r.headers["content-type"], bytes: r.data.count) { phase = .failed(p); return }
        switch UIDocLoaded.make(kind: kind, data: r.data, src: req.key, title: title) {
        case .success(let d): phase = .ready(d)
        case .failure(let p): phase = .failed(p)
        }
    }

    // MARK: states

    @ViewBuilder private func placeholder<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        content().frame(maxWidth: .infinity).frame(height: 240).background(Color(.tertiarySystemFill), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
    }

    private func reason(_ p: UIDocLimits.Problem) -> String {
        switch p {
        case .offline: return t("ios.ui.doc_offline", "You're offline")
        case .tooLarge(let mb): return t("ios.ui.doc_too_large", "Too large (limit {mb} MB)", ["mb": mb])
        case .passwordProtected: return t("ios.ui.doc_password", "Password-protected documents can't be shown")
        case .tooManyPages: return t("ios.ui.doc_pages", "Too many pages (limit {n})", ["n": UIDocLimits.maxPages])
        case .notUnlocked: return t("ios.ui.doc_not_unlocked", "Not unlocked")
        case .wrongType, .corrupt: return t("ios.ui.doc_unreadable", "This file isn't the kind of document expected")
        case .request(let s): return t("ios.ui.doc_status", "The server answered {status}", ["status": s])
        }
    }

    @ViewBuilder private func failure(_ p: UIDocLimits.Problem) -> some View {
        placeholder {
            VStack(spacing: 8) {
                Image(systemName: UIStyle.symbol("doc")).font(.title).foregroundStyle(.secondary)
                Text(t("ios.ui.doc_cant_show", "Can't show this document")).font(.headline)
                Text(reason(p)).font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
                Button(t("ios.ui.retry", "Retry")) { Task { await load(request()) } }.buttonStyle(.bordered).controlSize(.small)
            }
            .padding(16)
        }
    }

    // MARK: viewer

    private struct Bar { var zoom = true, pages = true, download = true, share = true, print = true
        var any: Bool { zoom || pages || download || share || print } }

    private func bar() -> Bar {
        let v = ctx.prop(block, "toolbar")
        if case .bool(false) = v { return Bar(zoom: false, pages: false, download: false, share: false, print: false) }
        guard case .map(let m) = v else { return Bar() }
        func flag(_ k: String) -> Bool { m[k].map { $0.isNull ? true : $0.truthy } ?? true }
        return Bar(zoom: flag("zoom"), pages: flag("pages"), download: flag("download"), share: flag("share"), print: flag("print"))
    }

    @ViewBuilder private func viewer(_ doc: UIDocLoaded) -> some View {
        let bar = bar()
        let heightSpec = ctx.prop(block, "height")
        let isFit = heightSpec.isNull || heightSpec.string == "fit"
        let pageBind = doc.pdf != nil ? block["page"]?.string : nil
        VStack(spacing: 8) {
            if bar.any { toolbar(doc, bar, pageBind: pageBind) }
            Group {
                if let pdf = doc.pdf {
                    UIPDFView(pdf: pdf, controller: controller, fit: isFit, pageBind: pageBind, ctx: ctx, height: $contentHeight)
                } else if let image = doc.image {
                    UIZoomImageView(image: image, controller: controller)
                }
            }
            .frame(maxWidth: .infinity)
            .frame(height: viewerHeight(doc, isFit: isFit, spec: heightSpec))
            .frame(maxHeight: heightSpec.string == "fill" ? .infinity : nil)
            .background(Color(.tertiarySystemFill))
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            // as tall as its pages, the screen scrolls: the page is the one under a line a third down the screen
            .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).minY } action: { top in
                guard isFit, let pdf = doc.pdf, let bind = pageBind, let h = contentHeight, h > 0 else { return }
                #if os(iOS)
                let line = UIScreen.main.bounds.height * 0.33
                #else
                let line = (NSScreen.main?.frame.height ?? 800) * 0.33
                #endif
                let page = Self.page(atFraction: (line - top) / h, in: pdf)
                if Int(ctx.screen.box(bind).value.number ?? 0) != page { controller.page = page; ctx.screen.setState([(bind, .number(Double(page)))], animate: nil) }
            }
        }
        .fileExporter(isPresented: $exporting, document: UIDocPayload(data: doc.data), contentType: doc.type, defaultFilename: doc.fileName) { _ in }
    }

    /// The page at a fraction (0–1) of the stacked pages' height.
    static func page(atFraction f: CGFloat, in pdf: PDFDocument) -> Int {
        let heights = (0..<pdf.pageCount).map { pdf.page(at: $0)?.bounds(for: .cropBox).height ?? 1 }
        let total = heights.reduce(0, +)
        guard total > 0 else { return 1 }
        var acc: CGFloat = 0
        for (i, h) in heights.enumerated() {
            acc += h
            if f * total <= acc { return i + 1 }
        }
        return pdf.pageCount
    }

    private func viewerHeight(_ doc: UIDocLoaded, isFit: Bool, spec: JSON) -> CGFloat? {
        if let n = spec.number { return CGFloat(n) }
        if spec.string == "fill" { return nil }
        if let image = doc.image, width > 0 { return width * image.size.height / max(1, image.size.width) }
        return contentHeight ?? 240
    }

    @ViewBuilder private func toolbar(_ doc: UIDocLoaded, _ bar: Bar, pageBind: String?) -> some View {
        let pages = doc.pdf?.pageCount ?? 0
        let current = pageBind.map { Int(ctx.screen.box($0).value.number ?? 1) } ?? controller.page
        HStack(spacing: 4) {
            if bar.zoom {
                Button { controller.zoom(1 / 1.25) } label: { Image(systemName: "minus.magnifyingglass") }.accessibilityLabel(t("ios.ui.doc_zoom_out", "Zoom out"))
                Button { controller.zoom(1.25) } label: { Image(systemName: "plus.magnifyingglass") }.accessibilityLabel(t("ios.ui.doc_zoom_in", "Zoom in"))
                Button { controller.fit() } label: { Image(systemName: "arrow.up.left.and.down.right.magnifyingglass") }.accessibilityLabel(t("ios.ui.doc_fit", "Fit to width"))
            }
            Spacer(minLength: 8)
            if bar.pages, pages > 0 {
                Text(verbatim: t("ios.ui.doc_page_of", "{page} / {pages}", ["page": min(max(1, current), pages), "pages": pages]))
                    .font(.footnote.monospacedDigit()).foregroundStyle(.secondary)
                    .accessibilityLabel(t("ios.ui.doc_page_a11y", "Page {page} of {pages}", ["page": min(max(1, current), pages), "pages": pages]))
                Spacer(minLength: 8)
            }
            if bar.download { Button { exporting = true } label: { Image(systemName: "square.and.arrow.down") }.accessibilityLabel(t("ios.ui.doc_download", "Save to Files")) }
            if bar.share {
                ShareLink(item: UIDocFile(data: doc.data, name: doc.fileName, type: doc.type), preview: SharePreview(title)) { Image(systemName: "square.and.arrow.up") }
                    .accessibilityLabel(t("ios.ui.doc_share", "Share"))
            }
            if bar.print { Button { doc.print(title: title) } label: { Image(systemName: "printer") }.accessibilityLabel(t("ios.ui.doc_print", "Print")) }
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.borderless)
        .tint(ctx.accent)
        .padding(.horizontal, 4)
        .frame(minHeight: 36)
    }
}

// MARK: the loaded file

/// A fetched, checked document.
struct UIDocLoaded {
    let src: String
    let data: Data
    let pdf: PDFDocument?
    let image: PlatformImage?
    let type: UTType
    let fileName: String

    static func make(kind: String, data: Data, src: String, title: String) -> Result<UIDocLoaded, UIDocLimits.Problem> {
        let base = title.isEmpty ? "document" : title.replacingOccurrences(of: "/", with: "-")
        if kind == "pdf" {
            guard let pdf = PDFDocument(data: data) else { return .failure(.corrupt) }
            if pdf.isLocked { return .failure(.passwordProtected) }
            if pdf.pageCount > UIDocLimits.maxPages { return .failure(.tooManyPages) }
            sanitize(pdf)
            return .success(UIDocLoaded(src: src, data: data, pdf: pdf, image: nil, type: .pdf, fileName: base.hasSuffix(".pdf") ? base : base + ".pdf"))
        }
        guard let image = PlatformImage(data: data) else { return .failure(.corrupt) }
        let ext = data.starts(with: [0x89, 0x50]) ? "png" : (data.starts(with: [0x47, 0x49]) ? "gif" : (data.starts(with: [0x52, 0x49]) ? "webp" : "jpg"))
        let type = UTType(filenameExtension: ext) ?? .image
        return .success(UIDocLoaded(src: src, data: data, pdf: nil, image: image, type: type, fileName: base.lowercased().hasSuffix("." + ext) ? base : base + "." + ext))
    }

    /// PDF scripts, forms and JavaScript never run: widgets are dropped, and a link keeps only a page destination or an
    /// http, https or mailto address.
    static func sanitize(_ pdf: PDFDocument) {
        for i in 0..<pdf.pageCount {
            guard let page = pdf.page(at: i) else { continue }
            for a in page.annotations {
                if a.type == "Widget" || a.type == "/Widget" {
                    page.removeAnnotation(a)
                } else if a.type == "Link" {
                    if let u = a.url { if UIRichDoc.safeLink(u.absoluteString) == nil { page.removeAnnotation(a) } }
                    else if let act = a.action, !(act is PDFActionGoTo) { page.removeAnnotation(a) }
                }
            }
        }
    }

    @MainActor func print(title: String) {
        #if os(iOS)
        let c = UIPrintInteractionController.shared
        let info = UIPrintInfo(dictionary: nil)
        info.jobName = title
        info.outputType = pdf != nil ? .general : .photo
        c.printInfo = info
        c.printingItem = data
        c.present(animated: true)
        #else
        if let pdf {
            pdf.printOperation(for: NSPrintInfo.shared, scalingMode: .pageScaleToFit, autoRotate: true)?.run()
        } else if let image {
            let v = NSImageView(frame: NSRect(origin: .zero, size: image.size))
            v.image = image
            let op = NSPrintOperation(view: v)
            op.jobTitle = title
            op.run()
        }
        #endif
    }
}

/// The file a share sheet gets: exported to a temporary file only while it runs.
struct UIDocFile: Transferable {
    let data: Data
    let name: String
    let type: UTType

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(exportedContentType: .data) { file in
            let dir = FileManager.default.temporaryDirectory.appendingPathComponent("ownwing-ui-" + UUID().uuidString, isDirectory: true)
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let url = dir.appendingPathComponent(file.name)
            try file.data.write(to: url, options: .completeFileProtection)
            return SentTransferredFile(url)
        }
    }
}

/// What "Save to Files" writes.
struct UIDocPayload: FileDocument {
    static var readableContentTypes: [UTType] { [.pdf, .image] }
    let data: Data
    init(data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }
}

// MARK: zoom

/// The toolbar's hand on the viewer under it.
@MainActor @Observable final class UIDocController {
    var page = 1
    @ObservationIgnored var zoomBy: (CGFloat) -> Void = { _ in }
    @ObservationIgnored var fitToWidth: () -> Void = {}
    func zoom(_ factor: CGFloat) { zoomBy(factor) }
    func fit() { fitToWidth() }
}

// MARK: PDF

#if os(iOS)
/// PDFKit's `PDFView`, continuous and vertical, auto-scaled to the width. With `height: fit` it is as tall as its
/// pages at the block's width and the screen scrolls (its own scrolling is off until it is zoomed in).
struct UIPDFView: UIViewRepresentable {
    let pdf: PDFDocument
    let controller: UIDocController
    let fit: Bool
    let pageBind: String?
    let ctx: UICtx
    @Binding var height: CGFloat?

    final class Canvas: PDFView {
        var onLayout: ((CGFloat) -> Void)?
        override func layoutSubviews() {
            super.layoutSubviews()
            if let h = documentView?.frame.height, h > 0 { onLayout?(h) }
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> Canvas {
        let v = Canvas()
        v.document = pdf
        v.displayMode = .singlePageContinuous
        v.displayDirection = .vertical
        v.autoScales = true
        v.pageBreakMargins = UIEdgeInsets(top: 6, left: 0, bottom: 6, right: 0)
        v.backgroundColor = .clear
        v.delegate = context.coordinator
        let c = context.coordinator
        c.view = v
        v.onLayout = { h in
            DispatchQueue.main.async {
                let fitScale = v.scaleFactorForSizeToFit
                if fitScale > 0 { v.minScaleFactor = fitScale * UIDocLimits.minZoom; v.maxScaleFactor = fitScale * UIDocLimits.maxZoom }
                if c.parent.fit, v.scaleFactor <= fitScale * 1.01, c.parent.height != h { c.parent.height = h }
            }
        }
        controller.zoomBy = { [weak v] f in guard let v else { return }; v.autoScales = false; v.scaleFactor = min(v.maxScaleFactor, max(v.minScaleFactor, v.scaleFactor * f)) }
        controller.fitToWidth = { [weak v] in v?.autoScales = true }
        NotificationCenter.default.addObserver(c, selector: #selector(Coordinator.pageChanged), name: .PDFViewPageChanged, object: v)
        NotificationCenter.default.addObserver(c, selector: #selector(Coordinator.scaled), name: .PDFViewScaleChanged, object: v)
        DispatchQueue.main.async { c.scaled() }
        return v
    }

    func updateUIView(_ v: Canvas, context: Context) {
        context.coordinator.parent = self
        guard let bind = pageBind, let n = ctx.screen.box(bind).value.number else { return }
        let target = min(max(1, Int(n)), pdf.pageCount)
        let current = v.currentPage.map { pdf.index(for: $0) + 1 } ?? 1
        if target != current, let p = pdf.page(at: target - 1) { context.coordinator.programmatic = true; v.go(to: p) }
    }

    @MainActor final class Coordinator: NSObject, PDFViewDelegate {
        var parent: UIPDFView
        weak var view: Canvas?
        var programmatic = false
        init(_ p: UIPDFView) { parent = p }

        @objc func pageChanged() {
            // at the fit width the whole document is on screen and the screen scrolls: the page comes from where it is
            guard let v = view, let p = v.currentPage, !parent.fit || v.scaleFactor > v.scaleFactorForSizeToFit * 1.01 else { return }
            let n = parent.pdf.index(for: p) + 1
            parent.controller.page = n
            if programmatic { programmatic = false; return }
            if let bind = parent.pageBind, parent.ctx.screen.box(bind).value.number.map({ Int($0) }) != n {
                parent.ctx.screen.setState([(bind, .number(Double(n)))], animate: nil)
            }
        }

        /// zoomed in, the view pans by itself; at the fit width the screen scrolls
        @objc func scaled() {
            guard let v = view else { return }
            let zoomed = v.scaleFactor > v.scaleFactorForSizeToFit * 1.01
            for s in v.subviews where s is UIScrollView { (s as? UIScrollView)?.isScrollEnabled = zoomed || !parent.fit }
        }

        // http, https and mailto follow `open`'s rules; nothing else is ever opened
        func pdfViewWillClick(onLink sender: PDFView, with url: URL) {
            if UIRichDoc.safeLink(url.absoluteString) != nil { parent.ctx.screen.open(url: url) }
        }
    }
}

// MARK: image

/// A zoomable image (0.5× to 5×, double tap: fit ↔ 2×) in a `UIScrollView`; no web view.
struct UIZoomImageView: UIViewRepresentable {
    let image: UIImage
    let controller: UIDocController

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> UIScrollView {
        let s = UIScrollView()
        let iv = UIImageView(image: image)
        iv.contentMode = .scaleAspectFit
        iv.isUserInteractionEnabled = true
        iv.isAccessibilityElement = false
        s.addSubview(iv)
        s.delegate = context.coordinator
        s.minimumZoomScale = UIDocLimits.minZoom
        s.maximumZoomScale = UIDocLimits.maxZoom
        s.showsHorizontalScrollIndicator = false
        s.showsVerticalScrollIndicator = false
        s.bouncesZoom = true
        let c = context.coordinator
        c.scroll = s; c.imageView = iv
        let tap = UITapGestureRecognizer(target: c, action: #selector(Coordinator.doubleTap))
        tap.numberOfTapsRequired = 2
        s.addGestureRecognizer(tap)
        controller.zoomBy = { [weak s] f in guard let s else { return }; s.setZoomScale(min(s.maximumZoomScale, max(s.minimumZoomScale, s.zoomScale * f)), animated: true) }
        controller.fitToWidth = { [weak s] in s?.setZoomScale(1, animated: true) }
        return s
    }

    func updateUIView(_ s: UIScrollView, context: Context) {
        guard let iv = context.coordinator.imageView, s.bounds.width > 0, context.coordinator.size != s.bounds.size else { return }
        context.coordinator.size = s.bounds.size
        iv.frame = CGRect(origin: .zero, size: s.bounds.size)
        s.contentSize = s.bounds.size
    }

    @MainActor final class Coordinator: NSObject, UIScrollViewDelegate {
        weak var scroll: UIScrollView?
        weak var imageView: UIImageView?
        var size: CGSize = .zero
        nonisolated func viewForZooming(in scrollView: UIScrollView) -> UIView? { MainActor.assumeIsolated { imageView } }
        @objc func doubleTap() {
            guard let s = scroll else { return }
            s.setZoomScale(abs(s.zoomScale - 1) < 0.05 ? 2 : 1, animated: true)
        }
    }
}
#else
/// PDFKit's `PDFView` on the Mac: continuous and vertical, auto-scaled to the width. With `height: fit` it is as tall as
/// its pages and the screen scrolls (its own scrolling is off until it is zoomed in).
struct UIPDFView: NSViewRepresentable {
    let pdf: PDFDocument
    let controller: UIDocController
    let fit: Bool
    let pageBind: String?
    let ctx: UICtx
    @Binding var height: CGFloat?

    final class Canvas: PDFView {
        var onLayout: ((CGFloat) -> Void)?
        /// at the fit width the screen scrolls: the wheel goes on to it
        var passesScroll = false
        override func layout() {
            super.layout()
            if let h = documentView?.frame.height, h > 0 { onLayout?(h) }
        }
        override func scrollWheel(with event: NSEvent) {
            if passesScroll { nextResponder?.scrollWheel(with: event) } else { super.scrollWheel(with: event) }
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeNSView(context: Context) -> Canvas {
        let v = Canvas()
        v.document = pdf
        v.displayMode = .singlePageContinuous
        v.displayDirection = .vertical
        v.autoScales = true
        v.pageBreakMargins = NSEdgeInsets(top: 6, left: 0, bottom: 6, right: 0)
        v.backgroundColor = .clear
        v.delegate = context.coordinator
        let c = context.coordinator
        c.view = v
        v.onLayout = { h in
            DispatchQueue.main.async {
                let fitScale = v.scaleFactorForSizeToFit
                if fitScale > 0 { v.minScaleFactor = fitScale * UIDocLimits.minZoom; v.maxScaleFactor = fitScale * UIDocLimits.maxZoom }
                if c.parent.fit, v.scaleFactor <= fitScale * 1.01, c.parent.height != h { c.parent.height = h }
            }
        }
        controller.zoomBy = { [weak v] f in guard let v else { return }; v.autoScales = false; v.scaleFactor = min(v.maxScaleFactor, max(v.minScaleFactor, v.scaleFactor * f)) }
        controller.fitToWidth = { [weak v] in v?.autoScales = true }
        NotificationCenter.default.addObserver(c, selector: #selector(Coordinator.pageChanged), name: .PDFViewPageChanged, object: v)
        NotificationCenter.default.addObserver(c, selector: #selector(Coordinator.scaled), name: .PDFViewScaleChanged, object: v)
        DispatchQueue.main.async { c.scaled() }
        return v
    }

    func updateNSView(_ v: Canvas, context: Context) {
        context.coordinator.parent = self
        guard let bind = pageBind, let n = ctx.screen.box(bind).value.number else { return }
        let target = min(max(1, Int(n)), pdf.pageCount)
        let current = v.currentPage.map { pdf.index(for: $0) + 1 } ?? 1
        if target != current, let p = pdf.page(at: target - 1) { context.coordinator.programmatic = true; v.go(to: p) }
    }

    @MainActor final class Coordinator: NSObject, PDFViewDelegate {
        var parent: UIPDFView
        weak var view: Canvas?
        var programmatic = false
        init(_ p: UIPDFView) { parent = p }

        @objc func pageChanged() {
            guard let v = view, let p = v.currentPage, !parent.fit || v.scaleFactor > v.scaleFactorForSizeToFit * 1.01 else { return }
            let n = parent.pdf.index(for: p) + 1
            parent.controller.page = n
            if programmatic { programmatic = false; return }
            if let bind = parent.pageBind, parent.ctx.screen.box(bind).value.number.map({ Int($0) }) != n {
                parent.ctx.screen.setState([(bind, .number(Double(n)))], animate: nil)
            }
        }

        /// zoomed in, the view pans by itself; at the fit width the screen scrolls
        @objc func scaled() {
            guard let v = view else { return }
            v.passesScroll = parent.fit && v.scaleFactor <= v.scaleFactorForSizeToFit * 1.01
        }

        func pdfViewWillClick(onLink sender: PDFView, with url: URL) {
            if UIRichDoc.safeLink(url.absoluteString) != nil { parent.ctx.screen.open(url: url) }
        }
    }
}

/// A zoomable image (0.5× to 5×, double click: fit ↔ 2×, pinch or ⌘-scroll) in an `NSScrollView`.
struct UIZoomImageView: NSViewRepresentable {
    let image: PlatformImage
    let controller: UIDocController

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSScrollView {
        let s = NSScrollView()
        let iv = NSImageView(image: image)
        iv.imageScaling = .scaleProportionallyUpOrDown
        iv.setAccessibilityElement(false)
        s.documentView = iv
        s.allowsMagnification = true
        s.minMagnification = UIDocLimits.minZoom
        s.maxMagnification = UIDocLimits.maxZoom
        s.hasHorizontalScroller = false
        s.hasVerticalScroller = false
        s.drawsBackground = false
        let c = context.coordinator
        c.scroll = s; c.imageView = iv
        let click = NSClickGestureRecognizer(target: c, action: #selector(Coordinator.doubleClick))
        click.numberOfClicksRequired = 2
        s.addGestureRecognizer(click)
        controller.zoomBy = { [weak s] f in guard let s else { return }; s.animator().magnification = min(s.maxMagnification, max(s.minMagnification, s.magnification * f)) }
        controller.fitToWidth = { [weak s] in s?.animator().magnification = 1 }
        return s
    }

    func updateNSView(_ s: NSScrollView, context: Context) {
        guard let iv = context.coordinator.imageView, s.bounds.width > 0, context.coordinator.size != s.bounds.size else { return }
        context.coordinator.size = s.bounds.size
        iv.frame = NSRect(origin: .zero, size: s.bounds.size)
    }

    @MainActor final class Coordinator: NSObject {
        weak var scroll: NSScrollView?
        weak var imageView: NSImageView?
        var size: CGSize = .zero
        @objc func doubleClick() {
            guard let s = scroll else { return }
            s.animator().magnification = abs(s.magnification - 1) < 0.05 ? 2 : 1
        }
    }
}
#endif

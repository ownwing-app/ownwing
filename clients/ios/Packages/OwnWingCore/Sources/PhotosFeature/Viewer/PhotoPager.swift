#if os(iOS)
import SwiftUI
import UIKit
import VisionKit
import OwnWingUI
import PhotosCore

/// The viewer's pages, the way Photos does it: one UIPageViewController owns every gesture
/// (swipe between photos, pinch and double-tap to zoom, one tap for the chrome, pull down to
/// close), so nothing fights over a touch. Pages are made lazily (thousands of photos cost
/// nothing) and only the current one loads full resolution.
struct PhotoPager: UIViewControllerRepresentable {
    let items: [TimelineItem]
    @Binding var current: UInt32
    @Binding var zoomed: Bool
    /// 0…1 while the photo is pulled down (the darkroom fades with it)
    @Binding var pull: CGFloat
    let model: PhotosModel
    /// the current photo's key once its asset is loaded (it changes after an edit)
    var currentKey: String?
    var liveText: Bool
    /// Points that belong to the chrome (top and bottom bars) never toggle it.
    var chromeInsets: (top: CGFloat, bottom: CGFloat)
    var onTap: () -> Void
    var onClose: () -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIViewController(context: Context) -> PagerHost {
        let host = PagerHost()
        let pvc = UIPageViewController(transitionStyle: .scroll, navigationOrientation: .horizontal, options: [.interPageSpacing: 14])
        pvc.dataSource = context.coordinator
        pvc.delegate = context.coordinator
        pvc.view.backgroundColor = .clear
        context.coordinator.pager = pvc
        if let page = context.coordinator.page(for: current) {
            pvc.setViewControllers([page], direction: .forward, animated: false)
        }
        let pan = UIPanGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.pullDown(_:)))
        pan.delegate = context.coordinator
        pvc.view.addGestureRecognizer(pan)
        host.embed(pvc)
        return host
    }

    func updateUIViewController(_ host: PagerHost, context: Context) {
        let c = context.coordinator
        c.parent = self
        host.passThrough = chromeInsets
        guard let pvc = c.pager else { return }
        // the list changed (trash, restore) or the current photo was set from outside
        let shownPage = pvc.viewControllers?.first
        let shown = (shownPage as? PhotoPage)?.item.id
        let staleKey = (shownPage as? ZoomPage).map { p in currentKey != nil && p.key != currentKey } ?? false
        if shown != current || staleKey, let page = c.page(for: current) {
            pvc.setViewControllers([page], direction: .forward, animated: false)
        }
        for case let p as ZoomPage in pvc.viewControllers ?? [] { p.setLiveText(liveText && p.item.id == current) }
    }

    @MainActor
    final class Coordinator: NSObject, UIPageViewControllerDataSource, UIPageViewControllerDelegate, UIGestureRecognizerDelegate {
        var parent: PhotoPager
        weak var pager: UIPageViewController?
        init(_ p: PhotoPager) { parent = p }

        func index(of id: UInt32) -> Int? { parent.items.firstIndex { $0.id == id } }

        func page(for id: UInt32) -> UIViewController? {
            guard let i = index(of: id) else { return nil }
            return make(parent.items[i])
        }

        func make(_ item: TimelineItem) -> UIViewController {
            let m = parent.model
            let key = (item.id == parent.current ? parent.currentKey : nil) ?? item.keyHex
            if item.isVideo {
                return VideoHost(item: item, root: AnyView(VideoPage(id: item.id, poster: m.thumb(key, .preview)).environment(m)))
            }
            let page = ZoomPage(item: item, key: key,
                                preview: m.thumb(key, .preview), full: m.full(item.id),
                                placeholders: [.large, .medium, .small].compactMap { m.thumb(key, $0) },
                                headers: m.headers)
            page.onZoom = { [weak self] z in
                guard let self, page.item.id == self.parent.current, z != self.parent.zoomed else { return }
                self.parent.zoomed = z
            }
            page.onTap = { [weak self] point, height in
                guard let self else { return }
                let (top, bottom) = self.parent.chromeInsets
                // a tap that lands where the bars are is theirs, not the photo's
                if point.y < top || point.y > height - bottom { return }
                self.parent.onTap()
            }
            return page
        }

        // MARK: data source

        func pageViewController(_ pvc: UIPageViewController, viewControllerBefore vc: UIViewController) -> UIViewController? {
            guard let p = vc as? PhotoPage, let i = index(of: p.item.id), i > 0 else { return nil }
            return make(parent.items[i - 1])
        }

        func pageViewController(_ pvc: UIPageViewController, viewControllerAfter vc: UIViewController) -> UIViewController? {
            guard let p = vc as? PhotoPage, let i = index(of: p.item.id), i + 1 < parent.items.count else { return nil }
            return make(parent.items[i + 1])
        }

        func pageViewController(_ pvc: UIPageViewController, didFinishAnimating finished: Bool, previousViewControllers: [UIViewController], transitionCompleted completed: Bool) {
            guard completed, let p = pvc.viewControllers?.first as? PhotoPage else { return }
            for case let old as ZoomPage in previousViewControllers { old.resetZoom() }
            if parent.zoomed { parent.zoomed = false }
            if parent.current != p.item.id {
                parent.current = p.item.id
                Haptics.selection()
            }
        }

        // MARK: pull down to close

        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
            guard let pan = g as? UIPanGestureRecognizer, !parent.zoomed else { return false }
            let v = pan.velocity(in: pan.view)
            // only a clearly downward drag; sideways belongs to the pages
            return v.y > 0 && v.y > abs(v.x) * 1.4
        }

        func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { false }

        @objc func pullDown(_ pan: UIPanGestureRecognizer) {
            guard let view = pan.view else { return }
            let t = pan.translation(in: view)
            switch pan.state {
            case .changed:
                let p = min(1, max(0, t.y) / 300)
                let scale = 1 - p / 4
                view.transform = CGAffineTransform(translationX: t.x * 0.6, y: max(0, t.y)).scaledBy(x: scale, y: scale)
                if abs(parent.pull - p) > 0.01 { parent.pull = p }
            case .ended, .cancelled, .failed:
                let v = pan.velocity(in: view)
                if pan.state == .ended && (t.y > 120 || v.y > 900) {
                    Haptics.impact(.light)
                    parent.onClose()
                } else {
                    UIView.animate(withDuration: 0.42, delay: 0, usingSpringWithDamping: 0.86, initialSpringVelocity: 0, options: [.allowUserInteraction]) {
                        view.transform = .identity
                    }
                    parent.pull = 0
                }
            default: break
            }
        }
    }
}

/// Holds the pager. Touches where the SwiftUI bars sit (top and bottom) are not the pager's:
/// its view answers "not mine" there, so they reach the buttons drawn above it. (A full-screen
/// UIKit view otherwise takes them, which is why the menu and the bottom buttons did nothing.)
final class PagerHost: UIViewController {
    var passThrough: (top: CGFloat, bottom: CGFloat) = (0, 0) { didSet { (view as? PassView)?.passThrough = passThrough } }

    final class PassView: UIView {
        var passThrough: (top: CGFloat, bottom: CGFloat) = (0, 0)
        override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
            if point.y < passThrough.top || point.y > bounds.height - passThrough.bottom { return nil }
            return super.hitTest(point, with: event)
        }
    }

    override func loadView() { view = PassView() }

    func embed(_ child: UIViewController) {
        addChild(child)
        child.view.frame = view.bounds
        child.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(child.view)
        child.didMove(toParent: self)
    }
}

/// What every page knows: its photo.
@MainActor protocol PhotoPage: UIViewController { var item: TimelineItem { get } }

/// A video page: the SwiftUI player, hosted (with the model passed in explicitly: hosted views
/// don't inherit the environment).
final class VideoHost: UIHostingController<AnyView>, PhotoPage {
    let item: TimelineItem
    init(item: TimelineItem, root: AnyView) {
        self.item = item
        super.init(rootView: root)
        view.backgroundColor = .clear
    }
    @MainActor required dynamic init?(coder: NSCoder) { fatalError("not used") }
}

/// One photo: UIScrollView zoom 1–8×, double-tap to 2.5× at the finger, the full resolution once
/// zoomed past 1.4×, Live Text (VisionKit) when asked.
final class ZoomPage: UIViewController, PhotoPage, UIScrollViewDelegate {
    let item: TimelineItem
    let key: String
    let preview: URL?
    let full: URL?
    let placeholders: [URL]
    let headers: [String: String]
    var onZoom: ((Bool) -> Void)?
    var onTap: ((CGPoint, CGFloat) -> Void)?

    private let scroll = UIScrollView()
    private let imageView = UIImageView()
    private var hasFull = false
    private var loadingFull = false
    private var interaction: ImageAnalysisInteraction?
    private var analysedFor: UIImage?

    init(item: TimelineItem, key: String, preview: URL?, full: URL?, placeholders: [URL], headers: [String: String]) {
        self.item = item; self.key = key; self.preview = preview; self.full = full; self.placeholders = placeholders; self.headers = headers
        super.init(nibName: nil, bundle: nil)
    }
    required init?(coder: NSCoder) { fatalError("not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .clear
        scroll.frame = view.bounds
        scroll.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        scroll.delegate = self
        scroll.minimumZoomScale = 1
        scroll.maximumZoomScale = 8
        scroll.showsHorizontalScrollIndicator = false
        scroll.showsVerticalScrollIndicator = false
        scroll.contentInsetAdjustmentBehavior = .never
        scroll.decelerationRate = .fast
        scroll.bouncesZoom = true
        view.addSubview(scroll)
        imageView.contentMode = .scaleAspectFit
        imageView.isUserInteractionEnabled = true
        scroll.addSubview(imageView)

        let double = UITapGestureRecognizer(target: self, action: #selector(doubleTap(_:)))
        double.numberOfTapsRequired = 2
        scroll.addGestureRecognizer(double)
        let single = UITapGestureRecognizer(target: self, action: #selector(singleTap(_:)))
        single.require(toFail: double)
        scroll.addGestureRecognizer(single)
        load()
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        layout()
    }

    func load() {
        if let img = placeholders.lazy.compactMap({ ImageLoader.shared.cached($0) }).first { set(img) }
        guard let url = preview else { return }
        let headers = headers
        Task { [weak self] in
            if let img = await ImageLoader.shared.image(url, headers: headers, maxPixel: 2400) { self?.set(img) }
        }
    }

    func set(_ img: UIImage) {
        guard !hasFull else { return }
        let fresh = imageView.image == nil
        imageView.image = img
        layout()
        if fresh {
            imageView.alpha = 0
            UIView.animate(withDuration: 0.18) { self.imageView.alpha = 1 }
        }
        if interaction != nil { analyse() }
    }

    func layout() {
        guard let img = imageView.image, scroll.bounds.width > 0, img.size.width > 0 else { return }
        if scroll.zoomScale == 1 {
            let s = min(scroll.bounds.width / img.size.width, scroll.bounds.height / img.size.height)
            let size = CGSize(width: img.size.width * s, height: img.size.height * s)
            imageView.frame = CGRect(origin: .zero, size: size)
            scroll.contentSize = size
        }
        center()
    }

    func center() {
        let f = imageView.frame
        let x = max(0, (scroll.bounds.width - f.width) / 2)
        let y = max(0, (scroll.bounds.height - f.height) / 2)
        scroll.contentInset = UIEdgeInsets(top: y, left: x, bottom: y, right: x)
    }

    func resetZoom() { if scroll.zoomScale != 1 { scroll.setZoomScale(1, animated: false) } }

    func viewForZooming(in scrollView: UIScrollView) -> UIView? { imageView }

    func scrollViewDidZoom(_ sv: UIScrollView) {
        center()
        onZoom?(sv.zoomScale > 1.01)
        if sv.zoomScale > 1.4 { loadFull() }
    }

    func loadFull() {
        guard !hasFull, !loadingFull, let url = full else { return }
        loadingFull = true
        let headers = headers
        Task { [weak self] in
            let img = await ImageLoader.shared.image(url, headers: headers, maxPixel: 8192)
            guard let self else { return }
            if let img {
                // keep the frame; only the pixels get sharper
                self.imageView.image = img
                self.hasFull = true
                if self.interaction != nil { self.analyse() }
            }
            self.loadingFull = false
        }
    }

    @objc func doubleTap(_ g: UITapGestureRecognizer) {
        Haptics.impact(.soft)
        if scroll.zoomScale > 1.01 {
            scroll.setZoomScale(1, animated: true)
        } else {
            let p = g.location(in: imageView)
            let scale: CGFloat = 2.5
            let w = scroll.bounds.width / scale, h = scroll.bounds.height / scale
            scroll.zoom(to: CGRect(x: p.x - w / 2, y: p.y - h / 2, width: w, height: h), animated: true)
        }
    }

    @objc func singleTap(_ g: UITapGestureRecognizer) { onTap?(g.location(in: view), view.bounds.height) }

    func setLiveText(_ on: Bool) {
        guard ImageAnalyzer.isSupported else { return }
        if on, interaction == nil {
            let i = ImageAnalysisInteraction()
            i.preferredInteractionTypes = .automatic
            imageView.addInteraction(i)
            interaction = i
            analyse()
        } else if !on, let i = interaction {
            imageView.removeInteraction(i)
            interaction = nil
            analysedFor = nil
        }
    }

    func analyse() {
        guard let img = imageView.image, img !== analysedFor, let i = interaction else { return }
        analysedFor = img
        Task {
            let analyzer = ImageAnalyzer()
            let config = ImageAnalyzer.Configuration([.text, .machineReadableCode])
            if let a = try? await analyzer.analyze(img, configuration: config) { i.analysis = a }
        }
    }
}
#endif

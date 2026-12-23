import SwiftUI
import ImageIO

/// Loads images with a module's auth headers (AsyncImage can't send them), decodes off the main
/// thread, downsamples to the display size and keeps a memory cache.
public actor ImageLoader {
    public static let shared = ImageLoader()
    nonisolated(unsafe) private let cache = NSCache<NSURL, UIImage>()
    private var inFlight: [URL: Task<UIImage?, Never>] = [:]
    private let session: URLSession

    init() {
        cache.totalCostLimit = 200 * 1024 * 1024
        let c = URLSessionConfiguration.default
        c.httpShouldSetCookies = false
        c.httpCookieStorage = nil
        c.urlCache = URLCache(memoryCapacity: 32 << 20, diskCapacity: 512 << 20)
        c.requestCachePolicy = .returnCacheDataElseLoad
        session = URLSession(configuration: c)
    }

    public nonisolated func cached(_ url: URL) -> UIImage? { cache.object(forKey: url as NSURL) }

    /// Puts an image already at hand in the memory cache, as if it had been loaded from `url`.
    public nonisolated func keep(_ data: Data, for url: URL, maxPixel: CGFloat) {
        guard let img = Self.downsample(data, maxPixel: maxPixel) else { return }
        cache.setObject(img, forKey: url as NSURL, cost: Int(img.size.width * img.size.height * img.scale * img.scale * 4))
    }

    /// Forgets every image, in memory and on disk: on sign-out, so the next person on this phone
    /// never sees the last one's photos (ADR 0006).
    public func removeAll() {
        cache.removeAllObjects()
        session.configuration.urlCache?.removeAllCachedResponses()
    }

    public func image(_ url: URL, headers: [String: String], maxPixel: CGFloat) async -> UIImage? {
        if let img = cache.object(forKey: url as NSURL) { return img }
        if let t = inFlight[url] { return await t.value }
        let session = self.session
        let task = Task<UIImage?, Never> {
            var req = URLRequest(url: url)
            for (k, v) in headers { req.setValue(v, forHTTPHeaderField: k) }
            guard let (data, resp) = try? await session.data(for: req), (resp as? HTTPURLResponse)?.statusCode == 200 else { return nil }
            return ImageLoader.downsample(data, maxPixel: maxPixel)
        }
        inFlight[url] = task
        let img = await task.value
        inFlight[url] = nil
        if let img { cache.setObject(img, forKey: url as NSURL, cost: Int(img.size.width * img.size.height * img.scale * img.scale * 4)) }
        return img
    }

    static func downsample(_ data: Data, maxPixel: CGFloat) -> UIImage? {
        let opts: [CFString: Any] = [kCGImageSourceShouldCache: false]
        guard let src = CGImageSourceCreateWithData(data as CFData, opts as CFDictionary) else { return UIImage(data: data) }
        let thumbOpts: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: max(64, maxPixel),
        ]
        guard let cg = CGImageSourceCreateThumbnailAtIndex(src, 0, thumbOpts as CFDictionary) else { return UIImage(data: data) }
        return UIImage(cgImage: cg)
    }
}

/// An image from one of the home servers. `placeholder` shows until it arrives (an average
/// colour for photos).
public struct RemoteImage: View {
    let url: URL?
    let headers: [String: String]
    let maxPixel: CGFloat
    let contentMode: ContentMode
    let placeholder: Color
    @State private var image: UIImage?

    public init(_ url: URL?, headers: [String: String], maxPixel: CGFloat = 600, contentMode: ContentMode = .fill, placeholder: Color = .gray.opacity(0.15)) {
        self.url = url; self.headers = headers; self.maxPixel = maxPixel; self.contentMode = contentMode; self.placeholder = placeholder
        _image = State(initialValue: url.flatMap { ImageLoader.shared.cached($0) })
    }

    public var body: some View {
        // the placeholder takes the size it is offered; the image only fills (or fits) it
        placeholder
            .overlay {
                if let image {
                    Image(uiImage: image).resizable().aspectRatio(contentMode: contentMode).transition(.opacity)
                }
            }
            .clipped()
            .task(id: url) {
                guard let url else { image = nil; return }
                if let cached = ImageLoader.shared.cached(url) { image = cached; return }
                let img = await ImageLoader.shared.image(url, headers: headers, maxPixel: maxPixel)
                withAnimation(.easeOut(duration: 0.2)) { image = img }
            }
    }
}

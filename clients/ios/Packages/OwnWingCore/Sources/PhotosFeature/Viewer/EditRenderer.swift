import CoreImage
import Foundation
import Metal
import PhotosCore

/// The editor's on-device renderer: the server's renderer (apps/photos/server/src/edit.rs) on the GPU,
/// so a slider is followed frame by frame with no network. Geometry (quarter turns, flip,
/// straighten) is Core Image transforms; the adjustments are `EditMath` (the tested port of the
/// server's math): the tone LUT and auto levels on the CPU, once per change, and the per-pixel step
/// (`EditMath.Shade.pixel`) in a Metal Core Image kernel with the LUT as a 256 x 1 image. Colour
/// management is off, so the kernel sees the file's 8-bit values like the server does. Devices that
/// can't compile the kernel at run time get the same step on the CPU over a smaller copy.
final class EditRenderer: @unchecked Sendable {
    let device: MTLDevice
    let queue: MTLCommandQueue
    let context: CIContext
    /// nil: the CPU fallback
    let kernel: CIKernel?
    /// the base's colour space: drawn and thumbnails tagged in it (the values are never converted)
    let colorSpace: CGColorSpace
    /// the server's base (upright, unedited), downscaled for the screen and for the filter strip
    let screen: CIImage
    let thumb: CIImage
    /// the filter strip renders away from the main thread: the cache is the only mutable state
    private var levelsCache: (key: String, levels: EditMath.Levels)?
    private let lock = NSLock()

    init?(base: CIImage, screenPixels: CGFloat = 1600, thumbPixels: CGFloat = 220) {
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue() else { return nil }
        self.device = device
        self.queue = queue
        let context = CIContext(mtlCommandQueue: queue, options: [.workingColorSpace: NSNull(), .outputColorSpace: NSNull(), .name: "photos-editor"])
        self.context = context
        kernel = (try? CIKernel.kernels(withMetalString: Self.source))?.first { $0.name == "photosAdjust" }
        let colorSpace = base.colorSpace.flatMap { $0.model == .rgb ? $0 : nil } ?? CGColorSpace(name: CGColorSpace.sRGB)!
        self.colorSpace = colorSpace
        let base = base.transformed(by: CGAffineTransform(translationX: -base.extent.minX, y: -base.extent.minY))
        func scaled(_ px: CGFloat) -> CIImage? {
            let s = min(1, px / max(base.extent.width, base.extent.height))
            let rect = CGRect(x: 0, y: 0, width: max(1, (base.extent.width * s).rounded(.down)), height: max(1, (base.extent.height * s).rounded(.down)))
            let img = s < 1 ? base.clampedToExtent().applyingFilter("CILanczosScaleTransform", parameters: [kCIInputScaleKey: s, kCIInputAspectRatioKey: 1]).cropped(to: rect) : base
            // rendered once, so later frames start from these pixels
            guard let cg = context.createCGImage(img, from: rect, format: .RGBA8, colorSpace: base.colorSpace ?? colorSpace) else { return nil }
            return CIImage(cgImage: cg)
        }
        guard let screen = scaled(screenPixels), let thumb = scaled(thumbPixels) else { return nil }
        self.screen = screen
        self.thumb = thumb
    }

    // MARK: geometry (the server's order: quarter turns, flip, straighten; then the crop)

    /// The straightened image (origin at zero): what the editor shows, with the crop drawn over it.
    func geometry(_ src: CIImage, _ e: PhotoEdit) -> CIImage {
        var img = src.transformed(by: CGAffineTransform(translationX: -src.extent.minX, y: -src.extent.minY))
        for _ in 0..<((e.turns % 4 + 4) % 4) {
            // a quarter turn clockwise (Core Image's y points up)
            img = img.transformed(by: CGAffineTransform(a: 0, b: -1, c: 1, d: 0, tx: 0, ty: img.extent.width))
        }
        if e.flip {
            img = img.transformed(by: CGAffineTransform(a: -1, b: 0, c: 0, d: 1, tx: img.extent.width, ty: 0))
        }
        if abs(e.straighten) > 0.05 {
            let w = img.extent.width, h = img.extent.height
            let deg = min(max(e.straighten, -45), 45)
            // clockwise for positive degrees, like libvips' rotate, about the centre
            let t = CGAffineTransform(translationX: w / 2, y: h / 2).rotated(by: -deg * .pi / 180).translatedBy(x: -w / 2, y: -h / 2)
            let (iw, ih) = EditMath.inscribed(Double(w), Double(h), deg: e.straighten)
            let rect = CGRect(x: (w - iw) / 2, y: (h - ih) / 2, width: iw, height: ih)
            img = img.transformed(by: t).cropped(to: rect)
            img = img.transformed(by: CGAffineTransform(translationX: -rect.minX, y: -rect.minY))
        }
        return img
    }

    /// The crop inside an image of `size`, in Core Image's bottom-left coordinates, clamped like the
    /// server; the whole image without one.
    static func cropRect(_ c: [Double]?, in size: CGSize) -> CGRect {
        guard let c, c.count == 4 else { return CGRect(origin: .zero, size: size) }
        let x = min(max(c[0], 0), 1), y = min(max(c[1], 0), 1)
        let w = min(max(c[2], 0.01), 1 - x), h = min(max(c[3], 0.01), 1 - y)
        let W = Double(size.width), H = Double(size.height)
        return CGRect(x: x * W, y: (1 - y - h) * H, width: max(w * W, 1), height: max(h * H, 1))
    }

    // MARK: adjustments

    /// The edit drawn from `src` (the screen copy unless given): geometry, then (unless `adjust` is
    /// off, for hold-to-compare) the adjustments, with the vignette and auto levels taken from the
    /// crop like the server. Not cropped: the editor shows the crop itself.
    func output(_ e: PhotoEdit, from src: CIImage? = nil, adjust: Bool = true) -> CIImage {
        let geo = geometry(src ?? screen, e)
        guard adjust else { return geo }
        let (eff, mono) = EditMath.effective(e)
        guard EditMath.adjusting(eff, mono: mono) else { return geo }
        let crop = Self.cropRect(e.crop, in: geo.extent.size)
        let lv = eff.auto ? levels(e) : .none
        let shade = EditMath.Shade(eff, mono: mono, levels: lv, width: Double(crop.width), height: Double(crop.height))
        return kernel.map { apply(shade, to: geo, crop: crop, kernel: $0) } ?? applyOnCPU(shade, to: geo, crop: crop)
    }

    /// A filter strip thumbnail: the edit from the small copy, cropped.
    func thumbnail(_ e: PhotoEdit) -> CGImage? {
        let out = output(e, from: thumb)
        let crop = Self.cropRect(e.crop, in: out.extent.size).integral.intersection(out.extent)
        return context.createCGImage(out, from: crop, format: .RGBA8, colorSpace: colorSpace)
    }

    /// Auto levels of the cropped, straightened image (a 512 px copy: it is a histogram), kept until
    /// the geometry changes.
    func levels(_ e: PhotoEdit) -> EditMath.Levels {
        let key = "\(e.turns) \(e.flip) \(e.straighten) \(e.crop ?? [])"
        if let c = lock.withLock({ levelsCache }), c.key == key { return c.levels }
        let geo = geometry(screen, e)
        let crop = Self.cropRect(e.crop, in: geo.extent.size)
        let s = min(1, 512 / max(crop.width, crop.height))
        let small = geo.cropped(to: crop).transformed(by: CGAffineTransform(translationX: -crop.minX, y: -crop.minY).concatenating(CGAffineTransform(scaleX: s, y: s)))
        let w = max(1, Int(small.extent.width)), h = max(1, Int(small.extent.height))
        var px = [UInt8](repeating: 0, count: w * h * 4)
        context.render(small, toBitmap: &px, rowBytes: w * 4, bounds: CGRect(x: 0, y: 0, width: w, height: h), format: .RGBA8, colorSpace: nil)
        let lv = EditMath.autoLevels(histogram: EditMath.histogram(px, bands: 4))
        lock.withLock { levelsCache = (key, lv) }
        return lv
    }

    func lutImage(_ lut: [UInt8]) -> CIImage {
        var bytes = [UInt8](repeating: 255, count: 256 * 4)
        for (i, v) in lut.enumerated() { bytes[i * 4] = v; bytes[i * 4 + 1] = v; bytes[i * 4 + 2] = v }
        return CIImage(bitmapData: Data(bytes), bytesPerRow: 256 * 4, size: CGSize(width: 256, height: 1), format: .RGBA8, colorSpace: nil).samplingNearest()
    }

    func apply(_ shade: EditMath.Shade, to geo: CIImage, crop: CGRect, kernel: CIKernel) -> CIImage {
        let lut = lutImage(shade.lut)
        let a = CIVector(x: shade.warm, y: shade.tint, z: shade.sat, w: shade.vib)
        let b = CIVector(x: shade.mono, y: shade.vig, z: crop.midX, w: crop.midY)
        let lutExtent = lut.extent
        return kernel.apply(extent: geo.extent, roiCallback: { i, r in i == 0 ? r : lutExtent },
                            arguments: [geo, lut, a, b, NSNumber(value: shade.invDiag)]) ?? geo
    }

    /// The same step on the CPU (`EditMath.Shade.pixel` itself), over a copy at most 1000 px.
    func applyOnCPU(_ shade: EditMath.Shade, to geo: CIImage, crop: CGRect) -> CIImage {
        let s = min(1, 1000 / max(geo.extent.width, geo.extent.height))
        let img = geo.transformed(by: CGAffineTransform(scaleX: s, y: s))
        let w = Int(img.extent.width), h = Int(img.extent.height)
        guard w > 0, h > 0 else { return geo }
        var shade = shade
        let cw = crop.width * s, ch = crop.height * s
        shade.cx = Double(cw) / 2
        shade.cy = Double(ch) / 2
        shade.invDiag = 1 / max((shade.cx * shade.cx + shade.cy * shade.cy).squareRoot(), 1)
        let sh = shade
        let left = Int(crop.minX * s), top = h - Int(crop.maxY * s)
        var px = [UInt8](repeating: 0, count: w * h * 4)
        // rows come top first
        context.render(img, toBitmap: &px, rowBytes: w * 4, bounds: CGRect(x: 0, y: 0, width: w, height: h), format: .RGBA8, colorSpace: nil)
        px.withUnsafeMutableBufferPointer { buf in
            let p = buf.baseAddress!
            DispatchQueue.concurrentPerform(iterations: h) { row in
                for col in 0..<w {
                    let o = (row * w + col) * 4
                    let c = sh.pixel((p[o], p[o + 1], p[o + 2]), x: col - left, y: row - top)
                    p[o] = c.0; p[o + 1] = c.1; p[o + 2] = c.2
                }
            }
        }
        return CIImage(bitmapData: Data(px), bytesPerRow: w * 4, size: CGSize(width: w, height: h), format: .RGBA8, colorSpace: nil)
            .transformed(by: CGAffineTransform(scaleX: 1 / s, y: 1 / s))
    }

    /// `EditMath.Shade.pixel` as a Core Image kernel: same constants, same order. a = (warm, tint,
    /// sat, vib), b = (mono, vignette, crop centre x, y), invDiag from the crop; positions in Core
    /// Image's bottom-left coordinates, turned into the server's top-left rows.
    static let source = """
    #include <CoreImage/CoreImage.h>
    using namespace metal;

    extern "C" [[stitchable]] float4 photosAdjust(coreimage::sampler src, coreimage::sampler lut, float4 a, float4 b, float invDiag, coreimage::destination dest) {
        float4 p = src.sample(src.coord());
        float3 v = floor(clamp(p.rgb, 0.0, 1.0) * 255.0 + 0.5);
        float lr = floor(lut.sample(lut.transform(float2(v.r + 0.5, 0.5))).r * 255.0 + 0.5);
        float lg = floor(lut.sample(lut.transform(float2(v.g + 0.5, 0.5))).r * 255.0 + 0.5);
        float lb = floor(lut.sample(lut.transform(float2(v.b + 0.5, 0.5))).r * 255.0 + 0.5);
        float warm = a.x, tint = a.y, sat = a.z, vib = a.w, mono = b.x, vig = b.y;
        float r = lr + warm + tint * 0.5;
        float g = lg + warm * 0.25 - tint;
        float bl = lb - warm + tint * 0.5;
        float y = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
        float s = sat;
        if (abs(vib) > 1e-3) {
            float mx = max(r, max(g, bl));
            float mn = min(r, min(g, bl));
            float cur = mx > 0.0 ? (mx - mn) / mx : 0.0;
            s *= 1.0 + vib * (1.0 - cur) * 0.9;
        }
        s *= 1.0 - mono;
        r = y + (r - y) * s;
        g = y + (g - y) * s;
        bl = y + (bl - y) * s;
        if (abs(vig) > 1e-3) {
            float2 c = dest.coord();
            float dx = (c.x - 0.5 - b.z) * invDiag;
            float dy = (b.w - c.y - 0.5) * invDiag;
            float d = sqrt(dx * dx + dy * dy);
            float t = clamp((d - 0.35) / 0.65, 0.0, 1.0);
            t = t * t * (3.0 - 2.0 * t);
            if (vig > 0.0) {
                float k = 1.0 - vig * 0.65 * t;
                r *= k; g *= k; bl *= k;
            } else {
                float k = -vig * 0.6 * t;
                r += (255.0 - r) * k; g += (255.0 - g) * k; bl += (255.0 - bl) * k;
            }
        }
        return float4(floor(clamp(float3(r, g, bl), 0.0, 255.0)) / 255.0, p.a);
    }
    """
}

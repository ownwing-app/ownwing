import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// The editor (viewer/Editor.tsx): Adjust, Filters and Crop. The NAS sends the upright, unedited
/// base once; everything after is drawn on the phone (`EditRenderer`, the server's math on the GPU),
/// so nothing goes over the network while editing; hold the photo to see it without adjustments.
/// Save sends the edit once and the NAS writes it into the file, keeping the original; Cancel sends
/// nothing; Revert puts the original back.
struct EditorScreen: View {
    let item: TimelineItem
    let asset: Asset?
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @Environment(\.photos) private var style

    enum Mode: String, CaseIterable {
        case adjust = "Adjust", filters = "Filters", crop = "Crop"
        var title: String {
            switch self {
            case .adjust: return t("ios.photos.adjust", "Adjust")
            case .filters: return t("ios.photos.filters", "Filters")
            case .crop: return t("ios.photos.crop", "Crop")
            }
        }
    }
    enum Tool: String, CaseIterable, Identifiable {
        case auto, exposure, brilliance, highlights, shadows, contrast, brightness, blacks, saturation, vibrance, warmth, tint, vignette
        var id: String { rawValue }
        var label: String {
            switch self {
            case .auto: return t("ios.photos.tool.auto", "Auto")
            case .exposure: return t("ios.photos.tool.exposure", "Exposure")
            case .brilliance: return t("ios.photos.tool.brilliance", "Brilliance")
            case .highlights: return t("ios.photos.tool.highlights", "Highlights")
            case .shadows: return t("ios.photos.tool.shadows", "Shadows")
            case .contrast: return t("ios.photos.tool.contrast", "Contrast")
            case .brightness: return t("ios.photos.tool.brightness", "Brightness")
            case .blacks: return t("ios.photos.tool.black_point", "Black point")
            case .saturation: return t("ios.photos.tool.saturation", "Saturation")
            case .vibrance: return t("ios.photos.tool.vibrance", "Vibrance")
            case .warmth: return t("ios.photos.tool.warmth", "Warmth")
            case .tint: return t("ios.photos.tool.tint", "Tint")
            case .vignette: return t("ios.photos.tool.vignette", "Vignette")
            }
        }
        var symbol: String {
            switch self {
            case .auto: return "wand.and.stars"
            case .exposure: return "plusminus.circle"
            case .brilliance: return "sun.lefthalf.filled"
            case .highlights: return "sun.max"
            case .shadows: return "moon"
            case .contrast: return "circle.lefthalf.filled"
            case .brightness: return "sun.min"
            case .blacks: return "circle.fill"
            case .saturation: return "drop"
            case .vibrance: return "drop.halffull"
            case .warmth: return "thermometer.medium"
            case .tint: return "eyedropper"
            case .vignette: return "circle.dashed"
            }
        }
        var path: WritableKeyPath<PhotoEdit, Double>? {
            switch self {
            case .auto: return nil
            case .exposure: return \.exposure
            case .brilliance: return \.brilliance
            case .highlights: return \.highlights
            case .shadows: return \.shadows
            case .contrast: return \.contrast
            case .brightness: return \.brightness
            case .blacks: return \.blacks
            case .saturation: return \.saturation
            case .vibrance: return \.vibrance
            case .warmth: return \.warmth
            case .tint: return \.tint
            case .vignette: return \.vignette
            }
        }
    }
    static let filters: [(id: String?, label: String)] = [
        (nil, t("ios.photos.original", "Original")), ("vivid", t("ios.photos.filter.vivid", "Vivid")), ("vivid-warm", t("ios.photos.filter.vivid_warm", "Vivid warm")), ("vivid-cool", t("ios.photos.filter.vivid_cool", "Vivid cool")), ("dramatic", t("ios.photos.filter.dramatic", "Dramatic")),
        ("dramatic-warm", t("ios.photos.filter.dramatic_warm", "Dramatic warm")), ("dramatic-cool", t("ios.photos.filter.dramatic_cool", "Dramatic cool")), ("mono", t("ios.photos.filter.mono", "Mono")), ("silvertone", t("ios.photos.filter.silvertone", "Silvertone")), ("noir", t("ios.photos.filter.noir", "Noir")),
    ]
    static let aspects: [(label: String, r: Double?)] = [(t("ios.photos.crop.free", "Free"), nil), (t("ios.photos.original", "Original"), -1), (t("ios.photos.crop.square", "Square"), 1), ("4:5", 4.0 / 5), ("3:4", 3.0 / 4), ("2:3", 2.0 / 3), ("9:16", 9.0 / 16)]

    @State private var edit = PhotoEdit()
    @State private var history: [PhotoEdit] = [PhotoEdit()]
    @State private var at = 0
    @State private var muted = Set<Tool>()
    @State private var mode = Mode.adjust
    @State private var tool = Tool.exposure
    @State private var renderer: EditRenderer?
    @State private var failed = false
    @State private var holding = false
    @State private var busy = false
    @State private var filterThumbs: [String: PlatformImage] = [:]
    @State private var aspect: Double?
    @State private var portrait = true
    @State private var confirmCancel = false
    @State private var confirmRevert = false

    /// What is drawn and saved: the edit with muted tools at zero.
    var effective: PhotoEdit {
        var e = edit
        for t in muted { if let p = t.path { e[keyPath: p] = 0 } else if t == .auto { e.auto = false } }
        return e
    }
    var dirty: Bool { at > 0 }

    var body: some View {
        ZStack {
            PhotosTokens.Dark.bg.ignoresSafeArea()
            VStack(spacing: 0) {
                header
                photo.frame(maxHeight: .infinity)
                controls
            }
        }
        .environment(\.colorScheme, .dark)
        .task { await load() }
        #if DEBUG
        .onAppear { if ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasSuffix("-filters") == true { mode = .filters } }
        #endif
        .confirmationDialog(t("ios.photos.discard_your_changes", "Discard your changes?"), isPresented: $confirmCancel, titleVisibility: .visible) {
            Button(t("ios.photos.discard", "Discard"), role: .destructive) { dismiss() }
        }
        .confirmationDialog(t("ios.photos.revert_to_the_original", "Revert to the original?"), isPresented: $confirmRevert, titleVisibility: .visible) {
            Button(t("ios.photos.revert", "Revert"), role: .destructive) { Task { await revert() } }
        } message: { Text(t("ios.photos.every_edit_saved_into_this", "Every edit saved into this photo is removed and the untouched original Photos kept goes back in its place, under the same name and folder.")) }
    }

    /// The saved edit (the sliders start from it) and the base every frame is drawn from: the
    /// server's unedited, upright preview (`previewEdit` with an empty edit), never the edited one.
    func load() async {
        async let saved = try? model.api.edit(item.id)
        async let baseData = try? model.api.previewEdit(item.id, PhotoEdit())
        if let e = await saved {
            edit = e
            history = [e]
            at = 0
            if let c = e.crop, c.count == 4 { aspect = nil }
        }
        var base = await baseData.flatMap { CIImage(data: $0, options: [.applyOrientationProperty: true]) }
        // an untouched photo's preview thumbnail is the same picture, if the base didn't come
        if base == nil, asset?.edited != true, let u = model.thumb(asset?.key ?? item.keyHex, .preview),
           let cg = await ImageLoader.shared.image(u, headers: model.headers, maxPixel: 2560)?.cgImage {
            base = CIImage(cgImage: cg)
        }
        renderer = base.flatMap { EditRenderer(base: $0) }
        failed = renderer == nil
    }

    func toolValue(_ t: Tool) -> Double {
        if let p = t.path { return edit[keyPath: p] }
        return edit.auto ? 1 : 0
    }

    func change(_ f: (inout PhotoEdit) -> Void, commit: Bool = true) {
        f(&edit)
        if commit { self.commit() }
    }

    func commit() {
        guard history[at] != edit else { return }
        history = Array(history.prefix(at + 1)) + [edit]
        if history.count > 80 { history.removeFirst(history.count - 80) }
        at = history.count - 1
    }

    // MARK: header

    var header: some View {
        HStack(spacing: 6) {
            Button(t("ios.photos.cancel", "Cancel")) { if dirty { confirmCancel = true } else { dismiss() } }
                .padding(.horizontal, 14).frame(height: 38).glassEffect(.regular.interactive(), in: Capsule())
            Spacer()
            Button { at -= 1; edit = history[at]; Haptics.tap() } label: { Image(systemName: "arrow.uturn.backward") }.disabled(at == 0).iconButton()
            Button { at += 1; edit = history[at]; Haptics.tap() } label: { Image(systemName: "arrow.uturn.forward") }.disabled(at >= history.count - 1).iconButton()
            Button { edit = PhotoEdit(); muted = []; aspect = nil; commit(); Haptics.thud() } label: { Image(systemName: "arrow.counterclockwise") }
                .disabled(edit.isIdentity).iconButton().accessibilityLabel(t("ios.photos.reset_all", "Reset all"))
            Spacer()
            if asset?.edited == true { Button(t("ios.photos.revert", "Revert")) { confirmRevert = true }.disabled(busy).padding(.horizontal, 12).frame(height: 38) }
            Button { Task { await save() } } label: {
                if busy { ProgressView() } else { Text(t("ios.photos.save", "Save")).fontWeight(.semibold) }
            }
            .padding(.horizontal, 16).frame(height: 38)
            .foregroundStyle(style.accent.ink)
            .background(style.accent.accent, in: Capsule())
            .disabled(busy || effective.isIdentity && asset?.edited != true)
        }
        .foregroundStyle(PhotosTokens.Dark.ink)
        .padding(.horizontal, 14).padding(.top, 6)
    }

    // MARK: photo

    @ViewBuilder var photo: some View {
        GeometryReader { g in
            ZStack {
                if let renderer {
                    let e = effective
                    // the straightened image, adjusted (or not, while held); the crop is drawn over it
                    let img = renderer.output(e, adjust: !holding)
                    let size = img.extent.size
                    EditCanvas(renderer: renderer, image: img)
                        .frame(width: g.size.width, height: g.size.height)
                    if mode == .crop {
                        CropOverlay(crop: Binding(get: { edit.crop ?? [0, 0, 1, 1] }, set: { edit.crop = $0 }),
                                    imageSize: size, box: g.size, aspect: effectiveAspect(size), commit: commit)
                    } else if let c = edit.crop, c.count == 4 {
                        CropShade(crop: c, imageSize: size, box: g.size)
                    }
                } else if failed {
                    Text(t("ios.photos.the_photo_couldn_t_be", "The photo couldn't be loaded for editing.")).font(.subheadline).foregroundStyle(PhotosTokens.Dark.ink2)
                } else {
                    ProgressView().tint(.white)
                }
                if holding { Text(t("ios.photos.original", "Original")).font(.caption.weight(.semibold)).padding(.horizontal, 10).frame(height: 26).glassEffect(.regular, in: Capsule()).frame(maxHeight: .infinity, alignment: .top).padding(.top, 8) }
            }
            .contentShape(Rectangle())
            .onLongPressGesture(minimumDuration: 0.25, maximumDistance: 30, perform: {}, onPressingChanged: { down in
                guard mode != .crop else { return }
                if down != holding { Haptics.impact(.soft) }
                holding = down
            })
        }
        .padding(.horizontal, 12).padding(.top, 12).padding(.bottom, 6)
    }

    func effectiveAspect(_ size: CGSize) -> Double? {
        guard let a = aspect else { return nil }
        var r = a == -1 ? Double(size.width / max(size.height, 1)) : a
        if a != -1 && a != 1 { r = portrait ? min(r, 1 / r) : max(r, 1 / r) }
        // the crop is normalised to the image; convert the pixel ratio to normalised units
        return r * Double(size.height / max(size.width, 1))
    }

    // MARK: controls

    var controls: some View {
        VStack(spacing: 22) {
            Group {
                switch mode {
                case .adjust: adjust
                case .filters: filters
                case .crop: crop
                }
            }
            .frame(minHeight: 150, alignment: .bottom)
            SegmentedPicker(t("ios.photos.mode", "Mode"), selection: $mode, options: Mode.allCases.map { ($0, $0.title) })
                .padding(.horizontal, 40)
        }
        .padding(.top, 10)
        .padding(.bottom, 14)
        .foregroundStyle(PhotosTokens.Dark.ink)
        .ownwingSensory(.selection, trigger: mode)
    }

    var adjust: some View {
        VStack(spacing: 16) {
            if let p = tool.path {
                Text(t("ios.photos.tool_value", "{tool}  {value}", ["tool": tool.label, "value": Int((edit[keyPath: p] * 100).rounded())])).font(.system(size: Metrics.type(13), weight: .semibold)).monospacedDigit()
                    .foregroundStyle(muted.contains(tool) ? PhotosTokens.Dark.ink2 : PhotosTokens.Dark.ink)
                Ruler(value: Binding(get: { edit[keyPath: p] * 100 }, set: { v in muted.remove(tool); edit[keyPath: p] = v / 100 }), range: -100...100, onCommit: commit, label: t("ios.photos.adjust_strength", "Adjust strength"))
                    .frame(height: 44)
            } else {
                Text(edit.auto ? t("ios.photos.auto_is_on", "Auto is on") : t("ios.photos.auto_balances", "Auto: Photos balances light and colour")).font(.system(size: Metrics.type(13), weight: .semibold)).frame(height: 70)
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 14) {
                    ForEach(Tool.allCases) { t in
                        let v: Double = toolValue(t)
                        Button {
                            if t == .auto { change { $0.auto.toggle() }; tool = .auto; Haptics.impact(.medium); return }
                            if tool == t { if muted.contains(t) { muted.remove(t) } else if v != 0 { muted.insert(t) } } else { tool = t }
                            Haptics.selection()
                        } label: {
                            ToolDial(symbol: t.symbol, value: v, active: tool == t, muted: muted.contains(t), accent: style.accent.accent)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(t.label)
                    }
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 4)
            }
        }
    }

    var filters: some View {
        VStack(spacing: 16) {
            if edit.filter != nil {
                Ruler(value: Binding(get: { edit.filter_amount * 100 }, set: { edit.filter_amount = $0 / 100 }), range: 0...100, onCommit: commit, label: t("ios.photos.filter_strength", "Filter strength")).frame(height: 44)
            } else { Color.clear.frame(height: 44) }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 10) {
                    ForEach(Self.filters, id: \.label) { f in
                        Button { if edit.filter != f.id { Haptics.selection() }; change { $0.filter = f.id; $0.filter_amount = 1 } } label: {
                            VStack(spacing: 5) {
                                Group {
                                    if let img = filterThumbs[f.id ?? "none"] { Image(platformImage: img).resizable().scaledToFill() }
                                    else { PhotosTokens.Dark.bg3 }
                                }
                                .frame(width: 62, height: 62)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                .overlay { RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(edit.filter == f.id ? style.accent.accent : .clear, lineWidth: 2.5) }
                                Text(f.label).font(.system(size: Metrics.type(11), weight: .medium)).lineLimit(1)
                            }
                            .frame(width: 70)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, 20)
            }
        }
        .task(id: StripKey(ready: renderer != nil, edit: stripEdit)) {
            // drawn on the phone from a small copy of the base, each look over the current edit, away
            // from the main thread so the editor keeps answering while the strip catches up
            guard let renderer else { return }
            let base = stripEdit
            let looks = Self.filters.map(\.id)
            if !filterThumbs.isEmpty { try? await Task.sleep(for: .milliseconds(150)) }
            guard !Task.isCancelled else { return }
            let made = await Task.detached(priority: .userInitiated) { () -> [String: CGImage] in
                var out: [String: CGImage] = [:]
                for id in looks {
                    if Task.isCancelled { break }
                    var e = base
                    e.filter = id
                    e.filter_amount = 1
                    if let cg = renderer.thumbnail(e) { out[id ?? "none"] = cg }
                }
                return out
            }.value
            guard !Task.isCancelled else { return }
            filterThumbs = made.mapValues { PlatformImage(cgImage: $0) }
        }
    }

    /// The filter strip changes with everything but the filter itself.
    var stripEdit: PhotoEdit {
        var e = effective
        e.filter = nil
        e.filter_amount = 1
        return e
    }
    struct StripKey: Equatable { let ready: Bool; let edit: PhotoEdit }

    var crop: some View {
        VStack(spacing: 16) {
            Text(t("ios.photos.straighten_value", "Straighten  {degrees}°", ["degrees": Int(edit.straighten.rounded())])).font(.system(size: Metrics.type(13), weight: .semibold)).monospacedDigit()
            Ruler(value: $edit.straighten, range: -45...45, onCommit: commit, label: t("ios.photos.straighten", "Straighten")).frame(height: 44)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(Self.aspects, id: \.label) { a in
                        Button(a.label) { if aspect != a.r { Haptics.selection() }; aspect = a.r; if a.r != nil { edit.crop = nil; commit() } }
                            .font(.system(size: Metrics.type(13), weight: .semibold))
                            .padding(.horizontal, 12).frame(height: 32)
                            .background(aspect == a.r ? AnyShapeStyle(style.accent.accent) : AnyShapeStyle(PhotosTokens.Dark.bg3), in: Capsule())
                            .foregroundStyle(aspect == a.r ? style.accent.ink : PhotosTokens.Dark.ink)
                    }
                    Button { portrait.toggle(); Haptics.tap() } label: { Image(systemName: portrait ? "rectangle.portrait" : "rectangle") }.iconButton()
                    Button { change { $0.flip.toggle() }; Haptics.impact(.medium) } label: { Image(systemName: "arrow.left.and.right.righttriangle.left.righttriangle.right") }.iconButton().accessibilityLabel(t("ios.photos.flip", "Flip"))
                    Button { change { $0.turns = ($0.turns + 3) % 4; $0.crop = nil }; Haptics.impact(.medium) } label: { Image(systemName: "rotate.left") }.iconButton().accessibilityLabel(t("ios.photos.rotate", "Rotate"))
                    Button { change { $0.crop = nil; $0.straighten = 0; $0.turns = 0; $0.flip = false }; aspect = nil; Haptics.thud() } label: { Label(t("ios.photos.reset", "Reset"), systemImage: "arrow.counterclockwise") }
                        .font(.system(size: Metrics.type(13), weight: .semibold))
                        .disabled(edit.crop == nil && edit.straighten == 0 && edit.turns == 0 && !edit.flip)
                }
                .padding(.horizontal, 20)
                .buttonStyle(.plain)
            }
        }
    }

    // MARK: save

    func save() async {
        busy = true
        defer { busy = false }
        do {
            var e = effective
            if let c = e.crop, c == [0, 0, 1, 1] { e.crop = nil }
            let path = try await model.api.saveEdit(item.id, e)
            model.changed()
            Haptics.success()
            let raw = asset?.fileName?.lowercased().hasSuffix(".dng") == true
            if let path, raw, path.lowercased().hasSuffix(".jpg") {
                model.toaster.show(t("ios.photos.saved_beside_raw", "Saved as {name} beside the RAW file", ["name": String(path.split(separator: "/").last ?? "")]))
            } else {
                model.toaster.show(t("ios.photos.saved_into_file", "Saved into the file. The original is kept; Revert brings it back."))
            }
            dismiss()
        } catch {
            Haptics.error()
            model.toaster.error(Loadable<Int>.apiError(error).localizedDescription)
        }
    }

    func revert() async {
        busy = true
        defer { busy = false }
        do {
            try await model.api.revertEdit(item.id)
            model.changed()
            model.toaster.show(t("ios.photos.back_to_original", "Back to the original"))
            dismiss()
        } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }
}

private extension View {
    func iconButton() -> some View {
        font(.system(size: Metrics.type(16), weight: .semibold)).frame(width: 38, height: 38).glassEffect(.regular.interactive(), in: Circle())
    }
}

/// A round tool button with its value as a ring (the web's ToolDial).
private struct ToolDial: View {
    let symbol: String
    let value: Double
    let active: Bool
    let muted: Bool
    let accent: Color
    var body: some View {
        ZStack {
            Circle().stroke(PhotosTokens.Dark.bg3, lineWidth: 2.5)
            if value != 0 {
                Circle().trim(from: 0, to: min(1, abs(value)))
                    .stroke(muted ? PhotosTokens.Dark.ink2 : accent, style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                    .scaleEffect(x: value < 0 ? -1 : 1)
            }
            Image(systemName: symbol).font(.system(size: Metrics.type(17), weight: .medium))
                .foregroundStyle(active ? PhotosTokens.Dark.ink : PhotosTokens.Dark.ink2)
        }
        .frame(width: 52, height: 52)
        .background(active ? PhotosTokens.Dark.bg3 : .clear, in: Circle())
        .opacity(muted ? 0.55 : 1)
    }
}

/// A ruler you drag under a fixed pointer; it snaps to zero with a tick of haptics.
struct Ruler: View {
    @Binding var value: Double
    let range: ClosedRange<Double>
    var onCommit: () -> Void
    var label = t("ios.photos.strength", "Strength")
    @State private var start: Double?
    @Environment(\.photos) private var style
    private let spacing: CGFloat = 4

    var body: some View {
        GeometryReader { g in
            let mid = g.size.width / 2
            Canvas { ctx, size in
                let lo = Int(range.lowerBound), hi = Int(range.upperBound)
                for v in stride(from: lo, through: hi, by: 2) {
                    let x = mid + (CGFloat(v) - CGFloat(value)) * spacing
                    guard x > -2, x < size.width + 2 else { continue }
                    let major = v % 10 == 0
                    let h: CGFloat = v == 0 ? 22 : major ? 14 : 8
                    var p = Path()
                    p.move(to: CGPoint(x: x, y: size.height / 2 - h / 2))
                    p.addLine(to: CGPoint(x: x, y: size.height / 2 + h / 2))
                    ctx.stroke(p, with: .color(.white.opacity(major ? 0.7 : 0.35)), lineWidth: v == 0 ? 2 : 1)
                }
            }
            .overlay {
                Capsule().fill(style.accent.accent).frame(width: 3, height: 30)
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { d in
                        if start == nil { start = value }
                        var v = (start ?? 0) - Double(d.translation.width / spacing)
                        v = min(range.upperBound, max(range.lowerBound, v))
                        if range.contains(0), abs(v) < 2.5 { v = 0 }
                        v = v.rounded()
                        if v != value {
                            if v == 0 { Haptics.impact(.medium, intensity: 0.9) }
                            else if v == range.lowerBound || v == range.upperBound { Haptics.impact(.rigid, intensity: 0.7) }
                            else if Int(v / 10) != Int(value / 10) || (v * value < 0) { Haptics.impact(.light, intensity: 0.5) }
                        }
                        value = v
                    }
                    .onEnded { _ in start = nil; onCommit() }
            )
            .mask(LinearGradient(colors: [.clear, .black, .black, .clear], startPoint: .leading, endPoint: .trailing))
        }
        .padding(.horizontal, 20)
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityValue("\(Int(value))")
        .accessibilityAdjustableAction { d in
            value = min(range.upperBound, max(range.lowerBound, value + (d == .increment ? 5 : -5)))
            onCommit()
        }
    }
}

/// The image's frame inside the box (scaled to fit).
private func fitRect(_ image: CGSize, in box: CGSize) -> CGRect {
    let s = min(box.width / max(image.width, 1), box.height / max(image.height, 1))
    let w = image.width * s, h = image.height * s
    return CGRect(x: (box.width - w) / 2, y: (box.height - h) / 2, width: w, height: h)
}

/// The saved crop, shown outside the crop tool: everything outside it veiled.
private struct CropShade: View {
    let crop: [Double]
    let imageSize: CGSize
    let box: CGSize
    var body: some View {
        let r = fitRect(imageSize, in: box)
        let c = CGRect(x: r.minX + r.width * crop[0], y: r.minY + r.height * crop[1], width: r.width * crop[2], height: r.height * crop[3])
        Path { p in p.addRect(r); p.addRect(c) }
            .fill(.black.opacity(0.6), style: FillStyle(eoFill: true))
            .allowsHitTesting(false)
    }
}

/// The crop box: drag a corner to resize (held to the aspect when one is chosen), drag inside to
/// move; the thirds show while it moves.
private struct CropOverlay: View {
    @Binding var crop: [Double]
    let imageSize: CGSize
    let box: CGSize
    let aspect: Double?
    var commit: () -> Void
    @State private var startCrop: [Double]?
    @State private var moving = false

    var body: some View {
        let r = fitRect(imageSize, in: box)
        let c = crop.count == 4 ? crop : [0, 0, 1, 1]
        let rect = CGRect(x: r.minX + r.width * c[0], y: r.minY + r.height * c[1], width: r.width * c[2], height: r.height * c[3])
        ZStack(alignment: .topLeading) {
            Path { p in p.addRect(r); p.addRect(rect) }.fill(.black.opacity(0.55), style: FillStyle(eoFill: true))
            Rectangle().strokeBorder(.white, lineWidth: 1.5).frame(width: rect.width, height: rect.height).offset(x: rect.minX, y: rect.minY)
            if moving {
                Path { p in
                    for i in 1...2 {
                        let x = rect.minX + rect.width * CGFloat(i) / 3, y = rect.minY + rect.height * CGFloat(i) / 3
                        p.move(to: CGPoint(x: x, y: rect.minY)); p.addLine(to: CGPoint(x: x, y: rect.maxY))
                        p.move(to: CGPoint(x: rect.minX, y: y)); p.addLine(to: CGPoint(x: rect.maxX, y: y))
                    }
                }
                .stroke(.white.opacity(0.5), lineWidth: 0.8)
            }
            Color.clear.contentShape(Rectangle()).frame(width: rect.width, height: rect.height).offset(x: rect.minX, y: rect.minY)
                .gesture(drag(r, corner: nil))
            ForEach(0..<4, id: \.self) { i in
                let x = i % 2 == 0 ? rect.minX : rect.maxX
                let y = i < 2 ? rect.minY : rect.maxY
                Circle().fill(.white).frame(width: 18, height: 18).frame(width: 44, height: 44).contentShape(Rectangle())
                    .position(x: x, y: y)
                    .gesture(drag(r, corner: i))
            }
        }
        .frame(width: box.width, height: box.height)
        .onAppear { applyAspect() }
        .onChange(of: aspect) { applyAspect() }
    }

    func applyAspect() {
        guard let a = aspect else { return }
        // the largest box of this shape, centred
        var w = 1.0, h = 1.0
        if a > 1 { h = 1 / a } else { w = a }
        crop = [(1 - w) / 2, (1 - h) / 2, w, h]
        commit()
    }

    func drag(_ r: CGRect, corner: Int?) -> some Gesture {
        DragGesture(minimumDistance: 0)
            .onChanged { d in
                if startCrop == nil { startCrop = crop.count == 4 ? crop : [0, 0, 1, 1] }
                moving = true
                guard let s = startCrop else { return }
                let dx = Double(d.translation.width / r.width), dy = Double(d.translation.height / r.height)
                var x = s[0], y = s[1], w = s[2], h = s[3]
                let minSide = 0.08
                switch corner {
                case nil:
                    x = min(max(0, s[0] + dx), 1 - w); y = min(max(0, s[1] + dy), 1 - h)
                case 0: x = min(max(0, s[0] + dx), s[0] + s[2] - minSide); y = min(max(0, s[1] + dy), s[1] + s[3] - minSide); w = s[0] + s[2] - x; h = s[1] + s[3] - y
                case 1: w = min(max(minSide, s[2] + dx), 1 - s[0]); y = min(max(0, s[1] + dy), s[1] + s[3] - minSide); h = s[1] + s[3] - y
                case 2: x = min(max(0, s[0] + dx), s[0] + s[2] - minSide); w = s[0] + s[2] - x; h = min(max(minSide, s[3] + dy), 1 - s[1])
                default: w = min(max(minSide, s[2] + dx), 1 - s[0]); h = min(max(minSide, s[3] + dy), 1 - s[1])
                }
                if let a = aspect, corner != nil {
                    // hold the shape: width decides, height follows (within the image)
                    h = w / a
                    if corner! < 2 { y = s[1] + s[3] - h }
                    if y < 0 || y + h > 1 { h = min(h, corner! < 2 ? s[1] + s[3] : 1 - s[1]); w = h * a; if corner! < 2 { y = s[1] + s[3] - h }; if corner! % 2 == 0 { x = s[0] + s[2] - w } }
                }
                crop = [x, y, w, h]
            }
            .onEnded { _ in startCrop = nil; moving = false; commit() }
    }
}

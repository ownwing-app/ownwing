import SwiftUI
import UIKit
import AVFoundation
import Observation
import OwnWingCore
import OwnWingUI
import UICore

// The `scanner` block (packages/contracts/ui/README.md § 4.13, revision 5): the camera drawn in the screen, reading
// barcodes as it sees them. What it reports is UICore's `UIBarcode` (tested against the vectors); this file is the
// camera (AVFoundation), its preview, and the block around them.

/// The camera's permission and presence, for every scanner of the app; also which scanner holds the camera (only one
/// runs it at a time: the first one drawn).
@MainActor @Observable final class UICameraAccess {
    static let shared = UICameraAccess()

    enum State: Equatable { case unavailable, restricted, denied, notDetermined, authorized }

    private(set) var state: State
    /// the back camera has a torch
    let hasTorch: Bool
    /// the scanner that runs the camera
    private(set) var owner: UUID? = nil

    private init() {
        state = Self.read()
        hasTorch = UIBarcodeCamera.backCamera()?.hasTorch ?? false
        // the person may change it in Settings while away
        NotificationCenter.default.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { UICameraAccess.shared.refresh() }
        }
    }

    /// Where it can't run (§ 4.13): the block's `fallback` is drawn instead.
    var cantRun: Bool { state == .unavailable || state == .restricted || state == .denied }

    static func read() -> State {
        guard UIBarcodeCamera.backCamera() != nil else { return .unavailable }
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized: return .authorized
        case .notDetermined: return .notDetermined
        case .denied: return .denied
        case .restricted: return .restricted
        @unknown default: return .unavailable
        }
    }

    func refresh() {
        let s = Self.read()
        if s != state { state = s }
    }

    /// Asks the system once; after that the answer is the one given.
    func request() async {
        if AVCaptureDevice.authorizationStatus(for: .video) == .notDetermined {
            _ = await AVCaptureDevice.requestAccess(for: .video)
        }
        refresh()
    }

    @discardableResult func claim(_ id: UUID) -> Bool {
        if owner == nil { owner = id }
        return owner == id
    }

    func release(_ id: UUID) {
        if owner == id { owner = nil }
    }
}

/// One read of the detector: its text and its format by the document's name.
struct UIBarcodeRead: Sendable {
    let text: String
    let format: String
}

/// The capture session: the back camera into an `AVCaptureMetadataOutput`. Every session call runs on its own serial
/// queue (starting a session blocks); the reads arrive on the main thread.
final class UIBarcodeCamera: NSObject, AVCaptureMetadataOutputObjectsDelegate, @unchecked Sendable {
    let session = AVCaptureSession()
    private let output = AVCaptureMetadataOutput()
    private let queue = DispatchQueue(label: "app.ownwing.ui.scanner")
    /// on `queue` only
    private var device: AVCaptureDevice?
    private var configured = false
    /// set and called on the main thread
    var onRead: (@MainActor ([UIBarcodeRead]) -> Void)?

    /// The back camera; none in the simulator.
    static func backCamera() -> AVCaptureDevice? {
        #if targetEnvironment(simulator)
        return nil
        #else
        return AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
        #endif
    }

    /// The detector's types for the document's formats (§ 4.13's renderer table): a UPC-A arrives as an EAN-13, an ITF
    /// as ITF-14 or interleaved 2 of 5.
    static func types(for formats: [String]) -> [AVMetadataObject.ObjectType] {
        var out: [AVMetadataObject.ObjectType] = []
        func add(_ t: AVMetadataObject.ObjectType) { if !out.contains(t) { out.append(t) } }
        for f in formats {
            switch f {
            case "ean13", "upca": add(.ean13)
            case "ean8": add(.ean8)
            case "upce": add(.upce)
            case "code128": add(.code128)
            case "code39": add(.code39)
            case "code93": add(.code93)
            case "itf": add(.itf14); add(.interleaved2of5)
            case "codabar": add(.codabar)
            case "qr": add(.qr)
            case "dataMatrix": add(.dataMatrix)
            case "pdf417": add(.pdf417)
            case "aztec": add(.aztec)
            default: break
            }
        }
        return out
    }

    /// A detector's type by the document's name.
    static func name(_ t: AVMetadataObject.ObjectType) -> String? {
        switch t {
        case .ean13: return "ean13"
        case .ean8: return "ean8"
        case .upce: return "upce"
        case .code128: return "code128"
        case .code39: return "code39"
        case .code93: return "code93"
        case .itf14, .interleaved2of5: return "itf"
        case .codabar: return "codabar"
        case .qr: return "qr"
        case .dataMatrix: return "dataMatrix"
        case .pdf417: return "pdf417"
        case .aztec: return "aztec"
        default: return nil
        }
    }

    func start(_ types: [AVMetadataObject.ObjectType]) {
        queue.async { [self] in
            if !configured { configure() }
            guard device != nil else { return }
            let available = Set(output.availableMetadataObjectTypes)
            output.metadataObjectTypes = types.filter { available.contains($0) }
            if !session.isRunning { session.startRunning() }
        }
    }

    func stop() {
        queue.async { [self] in
            if session.isRunning { session.stopRunning() }
        }
    }

    func setTorch(_ on: Bool) {
        queue.async { [self] in
            guard let d = device, d.hasTorch, d.isTorchModeSupported(on ? .on : .off) else { return }
            do {
                try d.lockForConfiguration()
                d.torchMode = on ? .on : .off
                d.unlockForConfiguration()
            } catch {}
        }
    }

    /// The back camera, continuous autofocus, at most 1080p (§ 4.13).
    private func configure() {
        configured = true
        guard let d = Self.backCamera(), let input = try? AVCaptureDeviceInput(device: d) else { return }
        session.beginConfiguration()
        guard session.canAddInput(input), session.canAddOutput(output) else { session.commitConfiguration(); return }
        session.addInput(input)
        session.addOutput(output)
        if session.canSetSessionPreset(.hd1920x1080) { session.sessionPreset = .hd1920x1080 }
        output.setMetadataObjectsDelegate(self, queue: .main)
        session.commitConfiguration()
        if (try? d.lockForConfiguration()) != nil {
            if d.isFocusModeSupported(.continuousAutoFocus) { d.focusMode = .continuousAutoFocus }
            if d.isAutoFocusRangeRestrictionSupported { d.autoFocusRangeRestriction = .near }
            d.unlockForConfiguration()
        }
        device = d
    }

    func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput metadataObjects: [AVMetadataObject], from connection: AVCaptureConnection) {
        let reads = metadataObjects.compactMap { o -> UIBarcodeRead? in
            guard let m = o as? AVMetadataMachineReadableCodeObject, let text = m.stringValue, let format = Self.name(m.type) else { return nil }
            return UIBarcodeRead(text: text, format: format)
        }
        // the delegate's queue is the main one
        MainActor.assumeIsolated { onRead?(reads) }
    }
}

/// The camera's picture: an `AVCaptureVideoPreviewLayer` filling the block, cropped, never stretched, turned with the
/// phone.
struct UIBarcodePreview: UIViewRepresentable {
    let camera: UIBarcodeCamera

    func makeUIView(context: Context) -> PreviewView {
        let v = PreviewView()
        v.preview.session = camera.session
        v.preview.videoGravity = .resizeAspectFill
        v.followRotation()
        return v
    }

    func updateUIView(_ v: PreviewView, context: Context) {}

    final class PreviewView: UIView {
        override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
        var preview: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }
        private var rotation: AVCaptureDevice.RotationCoordinator?
        private var observation: NSKeyValueObservation?

        func followRotation() {
            guard let device = UIBarcodeCamera.backCamera() else { return }
            let r = AVCaptureDevice.RotationCoordinator(device: device, previewLayer: preview)
            rotation = r
            observation = r.observe(\.videoRotationAngleForHorizonLevelPreview, options: [.new]) { [weak self] _, _ in
                Task { @MainActor in self?.applyRotation() }
            }
        }

        func applyRotation() {
            guard let r = rotation, let c = preview.connection else { return }
            let angle = r.videoRotationAngleForHorizonLevelPreview
            if c.isVideoRotationAngleSupported(angle), c.videoRotationAngle != angle { c.videoRotationAngle = angle }
        }

        override func layoutSubviews() {
            super.layoutSubviews()
            applyRotation()
        }
    }
}

/// One scanner's state: the camera (made when it is first drawn), what it reported, whether `onScan` runs.
@MainActor @Observable final class UIScannerModel {
    let id = UUID()
    var appeared = false
    var torchOn = false
    @ObservationIgnored private var made: UIBarcodeCamera?
    @ObservationIgnored var dedup = UIBarcode.Dedup()
    /// `onScan`'s actions still run: reads aren't reported
    @ObservationIgnored var busy = false
    /// what a frame's reads go to (the block, with its current context)
    @ObservationIgnored var handler: (@MainActor ([UIBarcodeRead]) -> Void)?

    var camera: UIBarcodeCamera {
        if let made { return made }
        let c = UIBarcodeCamera()
        c.onRead = { [weak self] reads in self?.handler?(reads) }
        made = c
        return c
    }

    func start(_ formats: [String]) { camera.start(UIBarcodeCamera.types(for: formats)) }

    func stop() {
        guard let made else { return }
        made.stop()
        if torchOn { torchOn = false }
    }

    func toggleTorch() {
        torchOn.toggle()
        camera.setTorch(torchOn)
    }
}

/// The block: the preview with its viewfinder, hint and torch; the plate where it can't run (and no `fallback`, which
/// `UIBlockView` draws instead), before the permission is answered, or while another scanner holds the camera.
struct UIScannerBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @State private var model = UIScannerModel()
    @Environment(\.scenePhase) private var phase

    private var formats: [String] { UIBarcode.wanted(ctx.eval(block["formats"]).list?.compactMap(\.string)) }

    var body: some View {
        let access = UICameraAccess.shared
        let hint = ctx.text(block, "hint") ?? t("ios.ui.scanner.hint", "Point the camera at a barcode")
        let live = access.state == .authorized && access.owner == model.id
        // it runs while drawn, its screen in front (not under a pushed screen, a sheet or a cover) and the app active
        let navigator = ctx.screen.navigator
        let covered = navigator.sheet != nil || navigator.cover != nil
        let run = live && model.appeared && ctx.screen.isFront && !covered && phase == .active
        let formats = self.formats
        content(access, hint: hint, live: live)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .frame(height: block["height"] == nil ? 280 : nil)
            .clipShape(RoundedRectangle(cornerRadius: ctx.radius(block["cornerRadius"]) ?? 0, style: .continuous))
            .onAppear {
                model.handler = { reads in handle(reads) }
                model.appeared = true
                access.claim(model.id)
                if access.state == .notDetermined { Task { await access.request() } }
            }
            .onDisappear {
                model.appeared = false
                model.stop()
                access.release(model.id)
            }
            .onChange(of: access.owner) { if access.owner == nil, model.appeared { access.claim(model.id) } }
            .onChange(of: run, initial: true) { _, run in if run { model.start(formats) } else { model.stop() } }
            .onChange(of: formats) { if run { model.start(formats) } }
    }

    @ViewBuilder private func content(_ access: UICameraAccess, hint: String, live: Bool) -> some View {
        switch access.state {
        case .authorized:
            if live { camera(hint, torch: access.hasTorch && ctx.bool(block, "torch", true)) } else { plate(hint, icon: false) }
        case .notDetermined:
            plate(hint) {
                Button(t("ios.ui.scanner.use_camera", "Use the camera")) { Task { await access.request() } }
                    .buttonStyle(.bordered)
            }
        case .denied:
            plate(t("ios.ui.scanner.denied", "Allow the camera in Settings to scan")) {
                Button(t("ios.ui.scanner.open_settings", "Open Settings")) {
                    if let u = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(u) }
                }
                .buttonStyle(.bordered)
            }
        case .unavailable, .restricted:
            plate(t("ios.ui.scanner.unavailable", "The camera isn't available"))
        }
    }

    private func camera(_ hint: String, torch: Bool) -> some View {
        ZStack {
            Color.black
            UIBarcodePreview(camera: model.camera)
            // the viewfinder: a code is read anywhere in the preview, the frame only shows where to aim
            GeometryReader { g in
                let w = min(g.size.width * 0.72, 340)
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .strokeBorder(Color.white.opacity(0.9), lineWidth: 3)
                    .frame(width: w, height: min(g.size.height * 0.55, w * 0.62))
                    .position(x: g.size.width / 2, y: g.size.height / 2)
            }
            VStack {
                Spacer(minLength: 0)
                Text(verbatim: hint)
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.center)
                    .lineLimit(2)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(Color.black.opacity(0.45), in: Capsule())
                    .padding(12)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(t("ios.ui.scanner.label", "Barcode scanner"))
        .accessibilityHint(hint)
        .overlay(alignment: .topTrailing) {
            if torch {
                Button { model.toggleTorch() } label: {
                    Image(systemName: model.torchOn ? "flashlight.on.fill" : "flashlight.off.fill")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(.white)
                        .frame(width: 40, height: 40)
                        .background(Color.black.opacity(0.45), in: Circle())
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .padding(8)
                .accessibilityLabel(t("ios.ui.scanner.torch", "Torch"))
                .accessibilityValue(model.torchOn ? t("ios.ui.scanner.torch_on", "On") : t("ios.ui.scanner.torch_off", "Off"))
            }
        }
    }

    /// The `surface2` plate: the `barcode` icon, one line, and a button where there is one.
    private func plate<B: View>(_ message: String, icon: Bool = true, @ViewBuilder button: () -> B = { EmptyView() }) -> some View {
        VStack(spacing: 10) {
            if icon {
                Image(systemName: UIIcons.symbol("barcode"))
                    .font(.system(size: 32, weight: .regular))
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
            }
            Text(verbatim: message)
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
            button()
        }
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(.tertiarySystemFill))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(t("ios.ui.scanner.label", "Barcode scanner"))
    }

    // MARK: what it reports

    /// A frame's reads: normalized (`UIBarcode.normalize`), then "once while it stays in view" (`UIBarcode.Dedup`);
    /// nothing is reported while `paused` is truthy or `onScan`'s actions still run.
    private func handle(_ reads: [UIBarcodeRead]) {
        let formats = self.formats
        let codes = reads.compactMap { UIBarcode.normalize($0.text, format: $0.format, formats: formats) }
        let reporting = !model.busy && !ctx.bool(block, "paused", false)
        let now = ProcessInfo.processInfo.systemUptime * 1000
        guard let hit = model.dedup.frame(codes, now: now, reporting: reporting) else { return }
        report(hit)
    }

    /// Reporting a code (§ 4.13): `bind` is set, a success haptic, the announcement, then `onScan` with `event`.
    private func report(_ hit: UIBarcode.Scanned) {
        if let bind = block["bind"]?.string, !bind.isEmpty { ctx.screen.setState([(bind, .string(hit.code))], animate: nil) }
        Haptics.notify(.success)
        UIKit.UIAccessibility.post(notification: .announcement, argument: t("ios.ui.scanner.scanned", "Scanned {code}", ["code": hit.code]))
        let actions = block.actions("onScan")
        guard !actions.isEmpty else { return }
        let model = self.model, screen = ctx.screen, scope = ctx.scope
        model.busy = true
        Task { @MainActor in
            await UIActionRunner(host: screen).run(actions, scope: scope, locals: ["event": hit.event])
            model.busy = false
        }
    }
}

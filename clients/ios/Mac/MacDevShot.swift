#if DEBUG
import AppKit
import ScreenCaptureKit

/// Debug builds launched by clients/ios/scripts/dev-mac.sh: after `OWNWING_DEV_WAIT` seconds the window in front draws
/// itself into `OWNWING_DEV_SHOT` (a PNG), then the app quits. The app captures its own window, so the Mac needs no
/// screen-recording permission for the script (it runs over SSH). Release builds never read these.
@MainActor
enum MacDevShot {
    static func start() {
        let env = ProcessInfo.processInfo.environment
        guard let path = env["OWNWING_DEV_SHOT"], !path.isEmpty else { return }
        let wait = Double(env["OWNWING_DEV_WAIT"] ?? "") ?? 5
        Task { @MainActor in
            // OWNWING_DEV_WINDOW=900x600: the window at that content size (a small window, for the layout's limits)
            if let size = env["OWNWING_DEV_WINDOW"]?.split(separator: "x").compactMap({ Double($0) }), size.count == 2 {
                try? await Task.sleep(for: .seconds(1.5))
                for w in NSApp.windows where w.isVisible && w.styleMask.contains(.titled) && w.isResizable {
                    w.setContentSize(NSSize(width: size[0], height: size[1]))
                }
            }
            try? await Task.sleep(for: .seconds(wait))
            let window = front()
            NSLog("MacDevShot: %@", window.map { "\(type(of: $0)) \($0.title) \($0.frame)" } ?? "no window")
            if let window, let png = await capture(window) {
                try? png.write(to: URL(fileURLWithPath: path))
            }
            NSApp.terminate(nil)
        }
    }

    /// The Settings window when a route opened it, else the main window (never the menu bar item's own windows).
    static func front() -> NSWindow? {
        let shown = NSApp.windows.filter { $0.isVisible && $0.contentView != nil && $0.frame.width > 300 && $0.styleMask.contains(.titled) }
        return NSApp.keyWindow.flatMap { shown.contains($0) ? $0 : nil } ?? shown.max { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }
    }

    /// The window as the window server composes it (the sidebar's glass too), from this process's own shareable
    /// content (no screen-recording permission); drawn from its views when that fails.
    static func capture(_ window: NSWindow) async -> Data? {
        if let content = try? await SCShareableContent.currentProcess,
           let w = content.windows.first(where: { $0.windowID == CGWindowID(window.windowNumber) }) {
            let filter = SCContentFilter(desktopIndependentWindow: w)
            let config = SCStreamConfiguration()
            config.width = Int(filter.contentRect.width * CGFloat(filter.pointPixelScale))
            config.height = Int(filter.contentRect.height * CGFloat(filter.pointPixelScale))
            config.showsCursor = false
            config.ignoreShadowsSingleWindow = true
            if let cg = try? await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config) {
                return NSBitmapImageRep(cgImage: cg).representation(using: .png, properties: [:])
            }
        }
        guard let frame = window.contentView?.superview else { return nil }
        frame.layoutSubtreeIfNeeded()
        guard let rep = frame.bitmapImageRepForCachingDisplay(in: frame.bounds) else { return nil }
        frame.cacheDisplay(in: frame.bounds, to: rep)
        return rep.representation(using: .png, properties: [:])
    }
}
#endif

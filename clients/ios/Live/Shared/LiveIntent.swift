// Compiled into both the app and the OwnWingLive widget extension (project.yml): the widget's buttons name this
// intent, and the system runs it in the app's process (a LiveActivityIntent), as the person, without opening the app.
import Foundation
import AppIntents

/// One control of a live activity (packages/contracts/ui/README.md § 2.2 `activity.actions`): the app calls `path` on
/// the extension with `method` and `body`, its session and `X-OwnWing-UI: 1`, then fetches the live document again.
#if os(iOS)
public typealias OwnWingLiveIntentKind = LiveActivityIntent
#else
// the Mac's menu bar item runs it in the app itself (Mac/MacLive.swift): a plain App Intent
public typealias OwnWingLiveIntentKind = AppIntent
#endif

public struct OwnWingLiveControlIntent: OwnWingLiveIntentKind {
    public static let title: LocalizedStringResource = "Live activity control"
    public static let isDiscoverable = false

    @Parameter(title: "Extension") public var ext: String
    @Parameter(title: "Control") public var control: String
    @Parameter(title: "Path") public var path: String
    @Parameter(title: "Method") public var method: String
    @Parameter(title: "Body") public var body: String

    public init() {}

    public init(ext: String, control: String, path: String, method: String, body: String?) {
        self.ext = ext; self.control = control; self.path = path; self.method = method; self.body = body ?? ""
    }

    public func perform() async throws -> some IntentResult {
        await OwnWingLiveControls.run(OwnWingLiveControl(ext: ext, control: control, path: path, method: method, body: body.isEmpty ? nil : body))
        return .result()
    }
}

/// What a control asks the app to do.
public struct OwnWingLiveControl: Sendable, Equatable {
    public var ext: String
    public var control: String
    public var path: String
    public var method: String
    public var body: String?
}

/// Where the app takes controls (its `LiveCenter` sets `handler` at launch). In the widget's own process nothing is
/// set: a LiveActivityIntent runs in the app's.
public enum OwnWingLiveControls {
    @MainActor public static var handler: ((OwnWingLiveControl) async -> Void)?

    /// Waits a moment for the app to be ready when the system launched it in the background for this.
    @MainActor public static func run(_ c: OwnWingLiveControl) async {
        for _ in 0..<30 where handler == nil { try? await Task.sleep(for: .milliseconds(100)) }
        await handler?(c)
    }
}

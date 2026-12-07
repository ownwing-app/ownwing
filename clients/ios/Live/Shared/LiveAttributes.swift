// Compiled into both the app and the OwnWingLive widget extension (project.yml), as ActivityKit and App Intents
// want: the same attributes type and the same intent on both sides.
import Foundation
#if os(iOS)
import ActivityKit
#endif
import UICore

/// One extension's live activity (packages/contracts/ui/README.md § 2.2): which extension and which activity `id` it
/// shows (another id is another Live Activity), and the live document's activity as it was last fetched.
public struct OwnWingLiveAttributes {
    public struct ContentState: Codable, Hashable {
        /// the activity as the extension sent it (plain data, already in the person's language)
        public var activity: UILiveActivity
        /// its tint, `#RRGGBB`: the activity's colour, else the extension's
        public var tint: String
        /// the app's language (BCP 47) for the paused value's digits
        public var locale: String
        /// the app's word for "Paused", in its language (the widget has no catalogs of its own)
        public var paused: String

        public init(activity: UILiveActivity, tint: String, locale: String, paused: String) {
            self.activity = activity; self.tint = tint; self.locale = locale; self.paused = paused
        }
    }

    /// the extension's id (`/api/apps`)
    public var ext: String
    /// the extension's name
    public var name: String
    /// the activity's `id`
    public var activityID: String

    public init(ext: String, name: String, activityID: String) {
        self.ext = ext; self.name = name; self.activityID = activityID
    }
}

#if os(iOS)
// the Lock Screen's and the Dynamic Island's; the Mac draws the same content in its menu bar (Mac/MacLive.swift)
extension OwnWingLiveAttributes: ActivityAttributes {}
#endif

/// The address a tap on the Live Activity opens: the extension's `open` screen (§ 2.2), handled by the app.
public enum OwnWingLiveLink {
    public static let scheme = "ownwing"
    public static let host = "live"

    public static func url(ext: String, path: String?) -> URL? {
        var c = URLComponents()
        c.scheme = scheme
        c.host = host
        c.queryItems = [URLQueryItem(name: "ext", value: ext)] + (path.map { [URLQueryItem(name: "path", value: $0)] } ?? [])
        return c.url
    }

    /// `(ext, path)` when `url` is one of these.
    public static func parse(_ url: URL) -> (ext: String, path: String?)? {
        guard url.scheme == scheme, url.host == host, let c = URLComponents(url: url, resolvingAgainstBaseURL: false),
              let ext = c.queryItems?.first(where: { $0.name == "ext" })?.value, !ext.isEmpty else { return nil }
        let path = c.queryItems?.first(where: { $0.name == "path" })?.value
        return (ext, path.flatMap { UIPath.isValid($0) ? $0 : nil })
    }
}

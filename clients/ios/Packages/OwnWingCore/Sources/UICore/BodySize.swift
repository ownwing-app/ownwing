import Foundation

/// `env.width` and `env.height` (packages/contracts/ui/README.md § 5.6): the space the screen's body gets, in points: the
/// size of a view that keeps to the safe area (the navigation bar above it, the home indicator below). A `tabs` block's
/// page, when the body is one, wins over the screen's own size: its floating tab bar and bottom accessory are inside the
/// body, and the page keeps clear of them.
public struct UIBodySize: Equatable, Sendable {
    public var width: Double
    public var height: Double

    public init(width: Double, height: Double) {
        self.width = width
        self.height = height
    }

    /// What the screen reports: a tab page's space while one is on screen, else the screen's own.
    public static func reported(screen: UIBodySize, tabPage: UIBodySize?) -> UIBodySize {
        tabPage ?? screen
    }
}

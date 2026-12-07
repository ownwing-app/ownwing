import Foundation

// Going back to Home from a module, the same rules as Android's (`core/Workspace.kt` `HomeReturn`):
// an item Home opened (a search hit, a Today line) goes back to Home when it closes, and a swipe
// from the left edge of a module's first screen goes Home too.

/// An item Home opened inside a module: closing it goes back to Home, not to the module's own
/// screens. The module counts how deep it is (its pushed pages, plus one for a viewer or a sheet
/// over them) and reports every change with `moved(to:)`; opened from its tile, nothing is armed.
public struct HomeReturn: Equatable, Sendable {
    /// How deep the item sits (nil: nothing Home opened, the module's own navigation).
    public private(set) var item: Int?
    /// The module has shown the item (a page may come after the hand-off, once it has loaded).
    private var reached = false

    public init() {}

    /// Home opened an item `depth` deep (0: the module's first screen, nothing to come back from).
    public mutating func open(depth: Int) {
        item = depth > 0 ? depth : nil
        reached = false
    }

    /// The module is now `depth` deep: true once that has left the item Home opened, and then the
    /// module goes Home (once: it is cleared). Deeper than the item (a page opened from it) is still it.
    public mutating func moved(to depth: Int) -> Bool {
        guard let item else { return false }
        if depth >= item { reached = true; return false }
        guard reached else { return false }
        clear()
        return true
    }

    /// The person went on in the module (another tab), or left it: back is the module's own again.
    public mutating func clear() {
        item = nil
        reached = false
    }
}

/// How deep each navigation stack on a module's screen is, for the shell: a swipe from the left edge
/// goes Home only while every one on screen shows its first page. A module that reports none
/// (an extension's compiled module) keeps the swipe for its own back.
public struct StackDepths: Equatable, Sendable {
    private var depths: [String: Int] = [:]

    public init() {}

    /// Stack `key` is `depth` deep; nil: it left the screen.
    public mutating func set(_ key: String, _ depth: Int?) { depths[key] = depth }

    /// Every stack on screen is at its first page.
    public var atRoot: Bool { !depths.isEmpty && depths.values.allSatisfy { $0 == 0 } }
}

/// The left-edge swipe at a module's first screen (the module follows the finger, Home under it).
public enum EdgeSwipe {
    /// Whether a swipe that ended `translation` points to the right, moving at `velocity` points a
    /// second, on a screen `width` wide, goes Home (else the module slides back): past a third of the
    /// width, or flicked; never while moving back to the left.
    public static func commits(translation: Double, velocity: Double, width: Double) -> Bool {
        guard translation > 0, velocity > -100 else { return false }
        return translation > width / 3 || (velocity > 600 && translation > 40)
    }
}

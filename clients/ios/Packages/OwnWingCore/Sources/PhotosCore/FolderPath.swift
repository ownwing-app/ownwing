import Foundation

/// A folder path in the library ("2024/Trips/Paris", "" for the root), split the way the web's
/// folder title splits it (apps/photos/web/src/App.tsx `FolderPath`): the root, then every parent,
/// then the open folder.
public struct FolderPath: Equatable, Sendable {
    public struct Segment: Equatable, Sendable, Identifiable {
        /// what the crumb shows ("Photos" for the root)
        public let name: String
        /// the folder it opens ("" for the root)
        public let path: String
        /// the open folder: shown, not a link
        public let isCurrent: Bool
        public var id: String { path }
    }

    /// The web's name for the library root.
    public static let rootName = "Photos"

    public let path: String

    public init(_ path: String) {
        self.path = path.split(separator: "/", omittingEmptySubsequences: true).joined(separator: "/")
    }

    public var parts: [String] { path.split(separator: "/").map(String.init) }

    /// The last part, or "Photos" at the root.
    public var name: String { parts.last ?? Self.rootName }

    /// The root, then each folder down to this one; only the last is current.
    public var segments: [Segment] {
        let p = parts
        var out = [Segment(name: Self.rootName, path: "", isCurrent: p.isEmpty)]
        for i in p.indices {
            out.append(Segment(name: p[i], path: p[...i].joined(separator: "/"), isCurrent: i == p.count - 1))
        }
        return out
    }

    /// True when `self` is a folder above `other` (the root is above every folder).
    public func contains(_ other: FolderPath) -> Bool {
        guard path != other.path else { return false }
        return path.isEmpty || other.path.hasPrefix(path + "/")
    }
}

/// What a tap on a folder crumb does to a navigation stack, so it lands on that folder:
/// back to it when it is already in the stack, otherwise the folders on top of the stack give way
/// to it (keeping any of them that sit above it), and whatever was under them stays put.
public enum FolderJump {
    /// `stack` holds, for each pushed screen, its folder path, or nil for a screen that is not a
    /// folder. Keep the first `keep` screens, then push the target when `push` is true.
    public static func plan(stack: [String?], to target: String) -> (keep: Int, push: Bool) {
        let goal = FolderPath(target)
        if let i = stack.lastIndex(where: { $0.map { FolderPath($0) } == goal }) {
            return (i + 1, false)
        }
        // the folders on top of the stack, above the last screen that is not a folder
        let runStart = (stack.lastIndex(where: { $0 == nil }) ?? -1) + 1
        var keep = runStart
        for i in runStart..<stack.count {
            guard let f = stack[i], FolderPath(f).contains(goal) else { break }
            keep = i + 1
        }
        return (keep, true)
    }
}

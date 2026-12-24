import SwiftUI
import OwnWingCore
import OwnWingUI

/// The accent choices (Settings › Accent colour): the colour Photos' room is painted in. Its own pink, or another.
public enum PhotosAccent: String, CaseIterable, Identifiable, Sendable {
    case pink, yellow, orange, rose, violet, blue, teal, emerald, amber, graphite
    public var id: String { rawValue }

    public var label: String {
        switch self {
        case .pink: return t("ios.photos.accent.pink", "Pink")
        case .yellow: return t("ios.photos.accent.yellow", "Yellow")
        case .orange: return t("ios.photos.accent.orange", "Orange")
        case .rose: return t("ios.photos.accent.rose", "Rose")
        case .violet: return t("ios.photos.accent.violet", "Violet")
        case .blue: return t("ios.photos.accent.blue", "Blue")
        case .teal: return t("ios.photos.accent.teal", "Teal")
        case .emerald: return t("ios.photos.accent.emerald", "Emerald")
        case .amber: return t("ios.photos.accent.amber", "Amber")
        case .graphite: return t("ios.photos.accent.graphite", "Graphite")
        }
    }

    /// The room's colours, worked out as every app's are.
    public var room: ModuleStyle {
        switch self {
        case .pink: .photos
        case .yellow: Self.rooms[0]
        case .orange: Self.rooms[1]
        case .rose: Self.rooms[2]
        case .violet: Self.rooms[3]
        case .blue: Self.rooms[4]
        case .teal: Self.rooms[5]
        case .emerald: Self.rooms[6]
        case .amber: Self.rooms[7]
        case .graphite: Self.rooms[8]
        }
    }
    private static let rooms = [0xF4CE23, 0xFF7A4D, 0xFF6F91, 0x9A7BFF, 0x36A9FF, 0x17B8C4, 0x2DBE8D, 0xFF9A3D, 0x8FA9CC].map { ModuleStyle(UInt32($0)) }
}

/// Per-device preferences, like the web's prefs.ts (kept on this iPhone only). Light or dark is not
/// Photos': the app's `ownwing.appearance` (Your OwnWing account › On this iPhone) applies to every module.
public enum PhotosPrefs {
    public static let accentKey = "photos.accent"
    /// read only: the app-wide Animations setting (full | reduced, OwnWingMotion), set in Your OwnWing account
    public static let motionKey = "ownwing.motion"
    public static let startKey = "photos.start"     // home | library
    /// how photo lists show at first: a `GridView` raw value (stories, grid-s/m/l, squares-s/m/l,
    /// list). Settings picks the family (writing its -m size); a list's own size switch writes the rest.
    public static let densityKey = "photos.density"
    /// the library's trash days (a NAS setting), kept for the words of the trash and its confirmations
    public static let trashDaysKey = "photos.trash-days"
}

/// The current accent and motion setting, readable anywhere in Photos.
public struct PhotosStyle: Sendable {
    public var accent: PhotosAccent
    public var reducedMotion: Bool
    public var room: ModuleStyle { accent.room }

    /// Photos' springs: still at the end by default (a photo must not wobble); OwnWing's own after a flick.
    public var spring: Animation { reducedMotion ? .easeOut(duration: 0.2) : .spring(response: 0.35, dampingFraction: 1) }
    public var bouncy: Animation { reducedMotion ? .easeOut(duration: 0.2) : OwnWingMotion.everyday }
}

private struct PhotosStyleKey: EnvironmentKey {
    static let defaultValue = PhotosStyle(accent: .pink, reducedMotion: false)
}

public extension EnvironmentValues {
    var photos: PhotosStyle {
        get { self[PhotosStyleKey.self] }
        set { self[PhotosStyleKey.self] = newValue }
    }
}

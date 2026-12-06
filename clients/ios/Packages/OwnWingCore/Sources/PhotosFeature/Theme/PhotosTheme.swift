import SwiftUI
import OwnWingCore
import OwnWingUI

/// Photos' design tokens, the same numbers as apps/photos/web/src/styles/tokens.css: the Calm
/// Console (grey canvas, lighter shell, white cards, black for structure, one accent the owner
/// picks; yellow by default) and the darkroom the viewer and editor always use.
public enum PhotosTokens {
    static let canvas = Color(light: OKLCH(0.925, 0.004, 300), dark: OKLCH(0.13, 0.004, 285))
    static let shell = Color(light: OKLCH(0.962, 0.003, 300), dark: OKLCH(0.165, 0.004, 285))
    static let surface = Color(light: OKLCH(0.996, 0.001, 300), dark: OKLCH(0.205, 0.005, 285))
    static let surface2 = Color(light: OKLCH(0.955, 0.003, 300), dark: OKLCH(0.245, 0.005, 285))
    static let surface3 = Color(light: OKLCH(0.925, 0.004, 300), dark: OKLCH(0.29, 0.006, 285))
    static let line = Color(light: OKLCH(0.915, 0.004, 300), dark: OKLCH(0.285, 0.006, 285))
    static let lineStrong = Color(light: OKLCH(0.86, 0.005, 300), dark: OKLCH(0.36, 0.007, 285))
    static let ink = Color(light: OKLCH(0.2, 0.006, 285), dark: OKLCH(0.965, 0.002, 285))
    static let ink2 = Color(light: OKLCH(0.44, 0.008, 285), dark: OKLCH(0.8, 0.005, 285))
    static let ink3 = Color(light: OKLCH(0.54, 0.008, 285), dark: OKLCH(0.68, 0.006, 285))
    /// black in light mode, near-white in dark: where you are, what you do next
    static let primary = Color(light: OKLCH(0.2, 0.006, 285), dark: OKLCH(0.965, 0.002, 285))
    static let primaryInk = Color(light: OKLCH(0.99, 0, 0), dark: OKLCH(0.18, 0.005, 285))
    static let up = Color(light: OKLCH(0.55, 0.15, 150), dark: OKLCH(0.76, 0.15, 150))
    static let danger = Color(light: OKLCH(0.56, 0.2, 25), dark: OKLCH(0.72, 0.17, 25))
    static let dangerSoft = Color(light: OKLCH(0.95, 0.035, 25), dark: OKLCH(0.3, 0.07, 25))
    static let tileEmpty = Color(light: OKLCH(0.925, 0.004, 300), dark: OKLCH(0.225, 0.005, 285))
    static let scrim = Color(light: OKLCH(0.15, 0.006, 285, alpha: 0.32), dark: OKLCH(0, 0, 0, alpha: 0.5))

    /// The viewer and the editor are always a darkroom.
    enum Dark {
        static let bg = Color(oklch: 0.1, 0.003, 285)
        static let bg2 = Color(oklch: 0.165, 0.004, 285)
        static let bg3 = Color(oklch: 0.22, 0.005, 285)
        static let ink = Color(oklch: 0.965, 0.002, 285)
        static let ink2 = Color(oklch: 0.76, 0.005, 285)
    }

    // radii (tokens.css --r-*; the phone's tile radius is 6)
    static let rControl: CGFloat = 14
    static let rCard: CGFloat = 24
    static let rSheet: CGFloat = 28
    static let rTile: CGFloat = 6
}

/// The accent choices (Settings › Accent colour). The highlight, the selection and the logo.
public enum PhotosAccent: String, CaseIterable, Identifiable, Sendable {
    case yellow, orange, rose, violet, blue, teal, emerald, amber, graphite
    public var id: String { rawValue }

    public var label: String {
        switch self {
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

    /// hue and chroma (`--ah`, `--ac`)
    var hc: (h: Double, c: Double) {
        switch self {
        case .yellow: return (95, 0.17)
        case .orange: return (37, 0.2)
        case .rose: return (5, 0.2)
        case .violet: return (290, 0.21)
        case .blue: return (258, 0.19)
        case .teal: return (190, 0.12)
        case .emerald: return (158, 0.15)
        case .amber: return (70, 0.16)
        case .graphite: return (285, 0.012)
        }
    }

    /// `--accent`
    public var accent: Color {
        let (h, c) = hc
        switch self {
        case .yellow: return Color(light: OKLCH(0.86, 0.17, 95), dark: OKLCH(0.86, 0.17, 95))
        case .graphite: return Color(light: OKLCH(0.32, 0.01, 285), dark: OKLCH(0.88, 0.005, 285))
        default: return Color(light: OKLCH(0.66, c, h), dark: OKLCH(0.7, c, h))
        }
    }

    /// `--accent-2`: the far end of the accent gradient
    public var accent2: Color {
        let (h, c) = hc
        switch self {
        case .yellow: return Color(oklch: 0.8, 0.17, 78)
        case .graphite: return Color(light: OKLCH(0.2, 0.01, 285), dark: OKLCH(0.72, 0.005, 285))
        default: return Color(oklch: 0.58, c * 1.05, h - 10)
        }
    }

    /// `--accent-ink`: text and ticks drawn on the accent (dark on yellow)
    public var ink: Color {
        switch self {
        case .yellow: return Color(oklch: 0.22, 0.03, 85)
        case .graphite: return Color(light: OKLCH(0.99, 0, 0), dark: OKLCH(0.18, 0.005, 285))
        default: return Color(oklch: 0.99, 0, 0)
        }
    }

    /// `--accent-soft`: a quiet fill (selected chips, badges)
    public var soft: Color {
        let (h, c) = hc
        switch self {
        case .yellow: return Color(light: OKLCH(0.96, 0.06, 98), dark: OKLCH(0.32, 0.07, 95))
        default: return Color(light: OKLCH(0.955, c * 0.2, h), dark: OKLCH(0.3, c * 0.4, h))
        }
    }

    /// `--accent-text`: the accent as text on pale surfaces
    public var text: Color {
        let (h, c) = hc
        switch self {
        case .yellow: return Color(light: OKLCH(0.47, 0.12, 80), dark: OKLCH(0.88, 0.15, 95))
        case .graphite: return Color(light: OKLCH(0.3, 0.01, 285), dark: OKLCH(0.9, 0.005, 285))
        default: return Color(light: OKLCH(0.47, c, h), dark: OKLCH(0.8, c, h))
        }
    }

    public var gradient: LinearGradient {
        LinearGradient(colors: [accent, accent2], startPoint: .topLeading, endPoint: .bottomTrailing)
    }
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

    /// Photos' springs: critically damped by default; a little bounce only after a flick.
    public var spring: Animation { reducedMotion ? .easeOut(duration: 0.2) : .spring(response: 0.35, dampingFraction: 1) }
    public var bouncy: Animation { reducedMotion ? .easeOut(duration: 0.2) : .spring(response: 0.35, dampingFraction: 0.82) }
}

private struct PhotosStyleKey: EnvironmentKey {
    static let defaultValue = PhotosStyle(accent: .yellow, reducedMotion: false)
}

public extension EnvironmentValues {
    var photos: PhotosStyle {
        get { self[PhotosStyleKey.self] }
        set { self[PhotosStyleKey.self] = newValue }
    }
}

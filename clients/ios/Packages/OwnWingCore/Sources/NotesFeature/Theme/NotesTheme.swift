import SwiftUI
import OwnWingCore
import OwnWingUI
import NotesCore

/// Notes' look: OwnWing's grouped backgrounds and cards (`Palette`), orange as the one accent
/// (docs/brand/notes-mark.svg's, deepened so white text on it passes 4.5:1: 4.9:1). Light or dark is
/// the app's (OwnWing ID's `theme`).
enum NotesTokens {
    static let accent = Color(hex: 0xBF4E0A)
    /// the accent as text or a glyph (4.5:1 in both modes; `AccentText`)
    static let accentText = Color(accentText: 0xBF4E0A)
    static let accentSoft = Color(light: 0xFFEBDD, dark: 0x3A2414)
    /// Files' neutrals (apps/files/web/src/styles/tokens.css), so Notes sits on the same grey shell,
    /// white cards and ink as the drive; the accent only marks (ticks, bullets, the avatar)
    static let shell = Color(light: OKLCH(0.962, 0.003, 300), dark: OKLCH(0.165, 0.004, 285))
    static let bg = shell
    static let card = Color(light: OKLCH(0.996, 0.001, 300), dark: OKLCH(0.205, 0.005, 285))
    static let card2 = Color(light: OKLCH(0.955, 0.003, 300), dark: OKLCH(0.245, 0.005, 285))
    static let line = Color(light: OKLCH(0.915, 0.004, 300), dark: OKLCH(0.285, 0.006, 285))
    static let ink = Color(light: OKLCH(0.2, 0.006, 285), dark: OKLCH(0.965, 0.002, 285))
    static let ink2 = Color(light: OKLCH(0.44, 0.008, 285), dark: OKLCH(0.8, 0.005, 285))
    static let ink3 = Color(light: OKLCH(0.54, 0.008, 285), dark: OKLCH(0.68, 0.006, 285))
    /// black in light mode, near-white in dark: where you are, what you do next (the tab bar and
    /// the toolbar's buttons, as in Files)
    static let primary = ink
    static let primaryInk = Color(light: OKLCH(0.99, 0, 0), dark: OKLCH(0.18, 0.005, 285))
    static let danger = Color(light: OKLCH(0.56, 0.2, 25), dark: OKLCH(0.72, 0.17, 25))
    /// the text colours the editor offers (the web's palette, contract `color`)
    static let colors: [(hex: String, name: String)] = [
        ("#E5484D", t("ios.notes.color.red", "Red")),
        ("#F2711C", t("ios.notes.color.orange", "Orange")),
        ("#D9A400", t("ios.notes.color.yellow", "Yellow")),
        ("#30A46C", t("ios.notes.color.green", "Green")),
        ("#0090FF", t("ios.notes.color.blue", "Blue")),
        ("#8E4EC6", t("ios.notes.color.purple", "Purple")),
        ("#8B8D98", t("ios.notes.color.grey", "Grey")),
    ]

    static func color(_ hex: String?) -> Color? {
        guard let hex, hex.hasPrefix("#"), hex.count == 7, let v = UInt32(hex.dropFirst(), radix: 16) else { return nil }
        return Color(hex: v)
    }
}

/// Dates the way the web writes them: "2:32 PM" today, "Nov 24" this year, "Nov 24, 2023" before.
enum NotesFormat {
    static func when(_ d: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        if cal.isDateInToday(d) { return d.formatted(date: .omitted, time: .shortened) }
        if cal.component(.year, from: d) == cal.component(.year, from: now) { return d.formatted(.dateTime.month(.abbreviated).day()) }
        return d.formatted(.dateTime.month(.abbreviated).day().year())
    }

    static func long(_ d: Date) -> String { d.formatted(date: .abbreviated, time: .shortened) }
    static func bytes(_ b: Int64) -> String { Format.bytes(Double(b)) }
}

import SwiftUI
import OwnWingCore
import OwnWingUI
import NotesCore

enum NotesColors {
    /// the text colours the editor offers (the web's palette, contract `color`)
    static let all: [(hex: String, name: String)] = [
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

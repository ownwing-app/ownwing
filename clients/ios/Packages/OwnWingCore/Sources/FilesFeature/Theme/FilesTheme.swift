import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// Files' design tokens, the same numbers as apps/files/web/src/styles/tokens.css: Photos' Calm
/// Console (grey canvas, lighter shell, white cards, black for structure) with one accent, iris.
/// Light or dark is the app's (`ownwing.appearance`, OwnWing's Settings › General › Appearance).
enum FilesTokens {
    static let canvas = Color(light: OKLCH(0.925, 0.004, 300), dark: OKLCH(0.13, 0.004, 285))
    static let shell = Color(light: OKLCH(0.962, 0.003, 300), dark: OKLCH(0.165, 0.004, 285))
    static let surface = Color(light: OKLCH(0.996, 0.001, 300), dark: OKLCH(0.205, 0.005, 285))
    static let surface2 = Color(light: OKLCH(0.955, 0.003, 300), dark: OKLCH(0.245, 0.005, 285))
    static let surface3 = Color(light: OKLCH(0.925, 0.004, 300), dark: OKLCH(0.29, 0.006, 285))
    static let line = Color(light: OKLCH(0.915, 0.004, 300), dark: OKLCH(0.285, 0.006, 285))
    static let ink = Color(light: OKLCH(0.2, 0.006, 285), dark: OKLCH(0.965, 0.002, 285))
    static let ink2 = Color(light: OKLCH(0.44, 0.008, 285), dark: OKLCH(0.8, 0.005, 285))
    static let ink3 = Color(light: OKLCH(0.54, 0.008, 285), dark: OKLCH(0.68, 0.006, 285))
    /// black in light mode, near-white in dark: where you are, what you do next
    static let primary = Color(light: OKLCH(0.2, 0.006, 285), dark: OKLCH(0.965, 0.002, 285))
    static let primaryInk = Color(light: OKLCH(0.99, 0, 0), dark: OKLCH(0.18, 0.005, 285))
    static let up = Color(light: OKLCH(0.55, 0.15, 150), dark: OKLCH(0.76, 0.15, 150))
    static let danger = Color(light: OKLCH(0.56, 0.2, 25), dark: OKLCH(0.72, 0.17, 25))
    static let dangerSoft = Color(light: OKLCH(0.95, 0.035, 25), dark: OKLCH(0.3, 0.07, 25))

    /// The viewer is always a darkroom.
    enum Dark {
        static let bg = Color(oklch: 0.1, 0.003, 285)
        static let bg2 = Color(oklch: 0.165, 0.004, 285)
        static let bg3 = Color(oklch: 0.22, 0.005, 285)
        static let ink = Color(oklch: 0.965, 0.002, 285)
        static let ink2 = Color(oklch: 0.76, 0.005, 285)
    }

    static let rControl: CGFloat = 14
    static let rCard: CGFloat = 24
}

/// Iris, Files' one accent (tokens.css `--accent*`, light and dark). Fixed, like the web's.
enum Iris {
    static let accent = Color(light: OKLCH(0.58, 0.19, 268), dark: OKLCH(0.66, 0.17, 268))
    static let accent2 = Color(light: OKLCH(0.5, 0.21, 272), dark: OKLCH(0.58, 0.19, 272))
    static let ink = Color(oklch: 0.99, 0, 0)
    static let soft = Color(light: OKLCH(0.955, 0.035, 268), dark: OKLCH(0.3, 0.076, 268))
    static let text = Color(light: OKLCH(0.5, 0.19, 268), dark: OKLCH(0.8, 0.12, 268))
    static var gradient: LinearGradient {
        LinearGradient(colors: [accent, accent2], startPoint: .topLeading, endPoint: .bottomTrailing)
    }
}

/// How each family of file looks (the web's filelook.tsx: a hue per family, a quiet wash tile).
extension FilesKind {
    var hue: Double? {
        switch self {
        case .folder: 268
        case .image: 330
        case .video: 20
        case .audio: 300
        case .pdf: 25
        case .doc: 255
        case .sheet: 150
        case .slides: 55
        case .code: 200
        case .archive: 80
        case .text, .other: nil
        }
    }

    var symbol: String {
        switch self {
        case .folder: "folder.fill"
        case .image: "photo"
        case .video: "film"
        case .audio: "waveform"
        case .pdf: "doc.richtext"
        case .doc: "doc.text"
        case .sheet: "tablecells"
        case .slides: "rectangle.on.rectangle.angled"
        case .text: "doc.plaintext"
        case .code: "chevron.left.forwardslash.chevron.right"
        case .archive: "archivebox"
        case .other: "doc"
        }
    }

    /// "PDF", "Picture"… for a row's second line and the details.
    var single: String {
        switch self {
        case .folder: t("ios.files.single.folder", "Folder")
        case .image: t("ios.files.single.picture", "Picture")
        case .video: t("ios.files.single.video", "Video")
        case .audio: t("ios.files.single.audio", "Audio")
        case .pdf: t("ios.files.single.pdf", "PDF")
        case .doc: t("ios.files.single.document", "Document")
        case .sheet: t("ios.files.single.spreadsheet", "Spreadsheet")
        case .slides: t("ios.files.single.presentation", "Presentation")
        case .text: t("ios.files.single.text", "Text")
        case .code: t("ios.files.single.code", "Code")
        case .archive: t("ios.files.single.archive", "Archive")
        case .other: t("ios.files.single.file", "File")
        }
    }
}

/// A folder's colour (the web's FOLDER_COLORS: shown in Files only, the folder on the NAS keeps its name).
enum FolderColor {
    static let all: [(name: String, hue: Double)] = [("red", 25), ("orange", 55), ("yellow", 95), ("green", 150), ("teal", 190), ("blue", 250), ("iris", 268), ("pink", 350), ("grey", -1)]
    static func hue(_ name: String?) -> Double? { all.first { $0.name == name }?.hue }
    /// A colour's name for VoiceOver (the stored name stays as the server knows it).
    static func label(_ name: String) -> String {
        switch name {
        case "red": t("ios.files.color.red", "red")
        case "orange": t("ios.files.color.orange", "orange")
        case "yellow": t("ios.files.color.yellow", "yellow")
        case "green": t("ios.files.color.green", "green")
        case "teal": t("ios.files.color.teal", "teal")
        case "blue": t("ios.files.color.blue", "blue")
        case "iris": t("ios.files.color.iris", "iris")
        case "pink": t("ios.files.color.pink", "pink")
        case "grey": t("ios.files.color.grey", "grey")
        default: name
        }
    }
    static func swatch(_ hue: Double) -> Color { hue < 0 ? Color(oklch: 0.6, 0.01, 285) : Color(oklch: 0.66, 0.15, hue) }
    static let emoji = ["📁", "📄", "📷", "🎬", "🎵", "💼", "🏠", "🧾", "💶", "🏦", "✈️", "🎓", "🩺", "🚗", "👶", "❤️", "⭐", "🔒", "🗂️", "📦", "🛠️", "🎨", "📚", "🌍"]
}

/// Sizes and dates the way the web writes them (format.ts).
enum FilesFormat {
    static func bytes(_ b: Int64) -> String { Format.bytes(Double(b)) }

    /// "2:32 PM" today, "Nov 24" this year, "Nov 24, 2023" before.
    static func when(_ d: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        if cal.isDateInToday(d) { return d.formatted(date: .omitted, time: .shortened) }
        if cal.component(.year, from: d) == cal.component(.year, from: now) { return d.formatted(.dateTime.month(.abbreviated).day()) }
        return d.formatted(.dateTime.month(.abbreviated).day().year())
    }

    static func long(_ d: Date) -> String { d.formatted(date: .complete, time: .shortened) }

    static func items(_ n: Int) -> String { t("ios.files.count.items", "{n, plural, one {# item} other {# items}}", ["n": n]) }
    static func uploads(_ n: Int) -> String { t("ios.files.count.uploads", "{n, plural, one {# upload} other {# uploads}}", ["n": n]) }
    static func folders(_ n: Int) -> String { t("ios.files.count.folders", "{n, plural, one {# folder} other {# folders}}", ["n": n]) }
    static func files(_ n: Int) -> String { t("ios.files.count.files", "{n, plural, one {# file} other {# files}}", ["n": n]) }
    static func results(_ n: Int) -> String { t("ios.files.count.results", "{n, plural, one {# result} other {# results}}", ["n": n]) }
}

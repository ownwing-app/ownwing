import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// How each family of file looks (the web's filelook.tsx): its icon, in the app's colour.
extension FilesKind {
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
    static let all: [(name: String, color: UInt32)] = [("red", 0xFF6152), ("orange", 0xFF9A3D), ("yellow", 0xFFC83D), ("green", 0x2DBE8D), ("teal", 0x17B8C4), ("blue", 0x36A9FF), ("iris", 0x9A7BFF), ("pink", 0xFF7FA8), ("grey", 0x8FA9CC)]
    static func color(_ name: String?) -> UInt32? { all.first { $0.name == name }?.color }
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
    static let emoji = ["📁", "📄", "📷", "🎬", "🎵", "💼", "🏠", "🧾", "💶", "🏦", "✈️", "🎓", "🩺", "🚗", "👶", "❤️", "⭐", "🔒", "🗂️", "📦", "🛠️", "🎨", "📚", "🌍"]
}

extension FilesNode {
    /// Its colours: a folder's own, else the app's.
    var look: ModuleStyle { folder ? FolderColor.color(color).map(ModuleStyle.of) ?? .files : .files }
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

import SwiftUI

/// An app's logo: its symbol on a tile of its colour, both in ink line (docs/brand/system/book/2-logo.md).
/// OwnWing's own stands free, never on a tile. An app without a drawing shows its first letter on its tile.
public struct AppMark: View {
    /// One app's logo. An extension's native module has its own: `Kind(id:color:drawing:)`, the drawing in the
    /// 120-unit box with its tile first.
    public struct Kind: Identifiable, Sendable {
        public let id: String
        /// The app's one bright colour, 0xRRGGBB; its room is worked out from it (`RoomColors`).
        public let color: UInt32
        public let drawing: Drawing
        let letter: String?
        /// The whole logo as a picture, tile included: what a server gives for an app with no native module.
        let picture: URL?

        public init(id: String, color: UInt32, drawing: Drawing) { self.init(id: id, color: color, drawing: drawing, letter: nil) }
        init(id: String, color: UInt32, drawing: Drawing, letter: String?, picture: URL? = nil) { self.id = id; self.color = color; self.drawing = drawing; self.letter = letter; self.picture = picture }

        private static func core(_ id: String, _ drawing: Drawing) -> Kind { Kind(id: id, color: Brand.pieces[id] ?? steel, drawing: drawing) }
        static let steel: UInt32 = Brand.pieces["steel"] ?? 0x8FA9CC

        /// OwnWing itself.
        public static let home = Kind(id: "home", color: 0x3B6CFF, drawing: .ownwing)
        public static let photos = core("photos", .photos)
        public static let files = core("files", .files)
        public static let notes = core("notes", .notes)
        public static let calendar = core("calendar", .calendar)
        public static let reminders = core("reminders", .reminders)
        public static let contacts = core("contacts", .contacts)
        /// OwnWing's Settings, in Home's library.
        public static let settings = Kind(id: "settings", color: 0xA9C4FF, drawing: .settings)
        /// An app nothing is known about, and a site.
        public static let plain = Kind(id: "plain", color: steel, drawing: .app)
        public static let site = Kind(id: "site", color: steel, drawing: .site)

        /// An app this iPhone has no drawing of: the logo its server gives (`picture`), else its first letter on a tile of its colour.
        public static func monogram(id: String, name: String, color: UInt32?, picture: URL? = nil) -> Kind {
            let c = ModuleStyle(color ?? steel).colors.piece
            let letter = name.trimmingCharacters(in: .whitespaces).first.map { String($0).uppercased() } ?? "?"
            return Kind(id: "monogram:\(id)", color: c, drawing: .tile(c), letter: letter, picture: picture)
        }
    }

    let kind: Kind
    var size: CGFloat
    public init(_ kind: Kind, size: CGFloat = 56) { self.kind = kind; self.size = size }

    public var body: some View {
        if let picture = kind.picture { AppPicture(url: picture, size: size, color: kind.color) { drawn }.id(picture) } else { drawn }
    }

    var drawn: some View {
        DrawingView(kind.drawing)
            .overlay {
                if let letter = kind.letter {
                    Text(verbatim: letter).font(.custom(Typeface.name, fixedSize: size * 0.56)).foregroundStyle(Brand.night)
                }
            }
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

/// A logo that is a picture: the bare tile until it is here, and the drawn one when it can't be.
private struct AppPicture<Drawn: View>: View {
    let url: URL
    let size: CGFloat
    let color: UInt32
    @ViewBuilder let drawn: Drawn
    @State private var image: UIImage?
    @State private var failed = false

    var body: some View {
        Group {
            if let image = image ?? ImageLoader.shared.cached(url) {
                Image(uiImage: image).resizable().scaledToFit()
            } else if failed {
                drawn
            } else {
                DrawingView(.tile(color))
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
        .task(id: url) {
            // `data:` and a dev build's file are read as they are; a server's logo is public, no sign-in
            if url.scheme == "data" || url.isFileURL { image = (try? Data(contentsOf: url)).flatMap(UIImage.init(data:)) } else { image = await ImageLoader.shared.image(url, headers: [:], maxPixel: 180) }
            failed = image == nil
        }
    }
}

public extension Brand {
    /// The line and the words on every bright colour, day and night.
    static let night = Color(hex: 0x14183D)
}

extension Drawing {
    /// An empty tile of a colour, the shape every app's logo stands on.
    static func tile(_ color: UInt32) -> Drawing {
        let line = String(format: "%06X|14183D|4.6||||||", color)
        return Drawing(0, 0, 120, 120, line + "M30.3 2.3L89.7 2.3C105.16 2.3 117.7 14.84 117.7 30.3L117.7 89.7C117.7 105.16 105.16 117.7 89.7 117.7L30.3 117.7C14.84 117.7 2.3 105.16 2.3 89.7L2.3 30.3C2.3 14.84 14.84 2.3 30.3 2.3Z")
    }
}

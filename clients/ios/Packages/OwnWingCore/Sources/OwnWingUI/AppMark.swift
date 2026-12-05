import SwiftUI

/// The OwnWing family of marks (docs/brand/*.svg, the style: .claude/skills/ownwing-icons): each app on
/// a gradient tile of its own colour, lighter at the top, with one bold white glyph and one pale
/// accent, drawn natively from the same 120-unit geometry as docs/brand/tools/marks.py. OwnWing: a
/// cloud with a padlock and a wing (drawn by `OwnWingMark`). Photos: a pale sun over two hills in a
/// rounded frame. Files: OwnWing's folder with a slot cut through it, holding a pale sheet. Notes:
/// a page with three lines cut through it, under a pale binding. Calendar: a page on two rings
/// under a pale header, its days and today cut through. Reminders: a checklist, the first circle
/// pale and ticked. Contacts: an address book's card with a person cut through, three pale tabs. An
/// extension draws its own the same way (`Kind(id:…)`).
public struct AppMark: View {
    /// One mark: its tile's two colours, its pale accent, and its glyph.
    public struct Kind: Sendable, Hashable {
        public let id: String
        /// the tile, top to bottom
        public let top: Color
        public let bottom: Color
        /// the one pale accent (the sun, the sheet)
        public let pale: Color
        let glyph: @MainActor @Sendable (_ k: CGFloat, _ ink: Ink) -> AnyView

        /// `glyph` draws on the 120-unit tile scaled by `k` (one unit = `k` points), in `ink.glyph`
        /// with one accent in `ink.pale`; cut-outs go through the glyph with `.destinationOut`
        /// inside its own `.compositingGroup()`, so the tile shows through.
        public init(id: String, top: Color, bottom: Color, pale: Color, glyph: @escaping @MainActor @Sendable (_ k: CGFloat, _ ink: Ink) -> AnyView) {
            self.id = id; self.top = top; self.bottom = bottom; self.pale = pale; self.glyph = glyph
        }

        public static func == (a: Kind, b: Kind) -> Bool { a.id == b.id }
        public func hash(into h: inout Hasher) { h.combine(id) }

        /// The tile's gradient, top to bottom.
        public var gradient: LinearGradient { LinearGradient(colors: [top, bottom], startPoint: .top, endPoint: .bottom) }

        /// OwnWing's own mark; `AppMark` draws it with `OwnWingMark` (the owner's drawing).
        public static let home = Kind(id: "home", top: OwnWingMark.blueTop, bottom: OwnWingMark.blueBottom, pale: OwnWingMark.wingTint) { k, ink in
            AnyView(ZStack {
                OwnWingMark.cloud(k).fill(ink.glyph, style: FillStyle(eoFill: true))
                OwnWingMark.wing(k).fill(ink.pale, style: FillStyle(eoFill: true))
            })
        }

        /// A pale sun over two white hills, in a rounded frame (docs/brand/photos-mark.svg).
        public static let photos = Kind(id: "photos", top: Color(hex: 0xFFD54A), bottom: Color(hex: 0xFF9F0A), pale: Color(hex: 0xFFF1C4)) { k, ink in
            AnyView(ZStack {
                AppMark.path(k) { $0.roundedRect(24, 30, 72, 60, radius: 14) }
                    .stroke(ink.glyph, style: StrokeStyle(lineWidth: 9 * k, lineCap: .round, lineJoin: .round))
                AppMark.path(k) { $0.circle(74, 48, 8) }.fill(ink.pale)
                // M20 96 V90 L50 61 A4 4 0 0 1 56 61 L66 73 L73 66 A4 4 0 0 1 79 66 L100 90 V96 Z,
                // inside the frame
                AppMark.path(k) { p in
                    p.move(20, 96); p.line(20, 90); p.line(50, 61)
                    p.arc(center: (53, 63.6458), radius: 4, from: 221.4096, to: 318.5904)
                    p.line(66, 73); p.line(73, 66)
                    p.arc(center: (76, 68.6458), radius: 4, from: 221.4096, to: 318.5904)
                    p.line(100, 90); p.line(100, 96); p.close()
                }
                .fill(ink.glyph)
                .clipShape(AppMark.path(k) { $0.roundedRect(26, 32, 68, 56, radius: 12) })
            })
        }

        /// OwnWing's folder with a slot cut through it, holding a pale sheet (docs/brand/files-mark.svg).
        public static let files = Kind(id: "files", top: Color(hex: 0x8A93FF), bottom: Color(hex: 0x4B57F0), pale: Color(hex: 0xDADDFF)) { k, ink in
            AnyView(ZStack {
                // the sheet: M44 30 H76 A6 6 0 0 1 82 36 V58 H38 V36 A6 6 0 0 1 44 30 Z
                AppMark.path(k) { p in
                    p.move(38, 58); p.line(38, 36)
                    p.arc(center: (44, 36), radius: 6, from: 180, to: 270)
                    p.line(76, 30)
                    p.arc(center: (76, 36), radius: 6, from: 270, to: 360)
                    p.line(82, 58); p.close()
                }
                .fill(ink.pale)
                ZStack {
                    // the folder: M28 86 V50 A7 7 0 0 1 35 43 H50 A5 5 0 0 1 54 45 L58 49 H85
                    // A7 7 0 0 1 92 56 V86 A8 8 0 0 1 84 94 H36 A8 8 0 0 1 28 86 Z
                    AppMark.path(k) { p in
                        p.move(28, 86); p.line(28, 50)
                        p.arc(center: (35, 50), radius: 7, from: 180, to: 270)
                        p.line(50, 43)
                        p.arc(center: (50, 48), radius: 5, from: 270, to: 323.1301)
                        p.line(58, 49); p.line(85, 49)
                        p.arc(center: (85, 56), radius: 7, from: 270, to: 360)
                        p.line(92, 86)
                        p.arc(center: (84, 86), radius: 8, from: 0, to: 90)
                        p.line(36, 94)
                        p.arc(center: (36, 86), radius: 8, from: 90, to: 180)
                        p.close()
                    }
                    .fill(ink.glyph)
                    // the slot, cut through to the tile
                    AppMark.path(k) { $0.roundedRect(46, 66, 28, 8, radius: 4) }.fill(.black).blendMode(.destinationOut)
                }
                .compositingGroup()
            })
        }

        /// A white page with three lines cut through it, under a pale binding (docs/brand/notes-mark.svg).
        public static let notes = Kind(id: "notes", top: Color(hex: 0xFFA05C), bottom: Color(hex: 0xF2711C), pale: Color(hex: 0xFFE2CC)) { k, ink in
            AnyView(ZStack {
                // the binding: M43 20 H77 A7 7 0 0 1 77 34 H43 A7 7 0 0 1 43 20 Z
                AppMark.path(k) { $0.roundedRect(36, 20, 48, 14, radius: 7) }.fill(ink.pale)
                ZStack {
                    // the page: a rounded rectangle 28,28 64 × 70, corners 11
                    AppMark.path(k) { $0.roundedRect(28, 28, 64, 70, radius: 11) }.fill(ink.glyph)
                    // three lines, cut through to the tile
                    AppMark.path(k) { p in
                        p.roundedRect(40, 48, 40, 7, radius: 3.5)
                        p.roundedRect(40, 61, 40, 7, radius: 3.5)
                        p.roundedRect(40, 74, 26, 7, radius: 3.5)
                    }
                    .fill(.black).blendMode(.destinationOut)
                }
                .compositingGroup()
            })
        }

        /// A white page on two white rings under a pale header notched around them, its days and
        /// today (the circle) cut through it (docs/brand/calendar-mark.svg).
        public static let calendar = Kind(id: "calendar", top: Color(hex: 0xFF7A6B), bottom: Color(hex: 0xE5383B), pale: Color(hex: 0xFFDAD5)) { k, ink in
            AnyView(ZStack {
                // the header, 26..94 × 31..49, notched 3 units around each ring
                AppMark.path(k) { p in
                    p.move(26, 49); p.line(26, 43)
                    p.arc(center: (38, 43), radius: 12, from: 180, to: 270)
                    p.line(39, 31); p.line(39, 36)
                    p.arc(center: (46, 36), radius: 7, from: 180, to: 0)
                    p.line(53, 31); p.line(67, 31); p.line(67, 36)
                    p.arc(center: (74, 36), radius: 7, from: 180, to: 0)
                    p.line(81, 31); p.line(82, 31)
                    p.arc(center: (82, 43), radius: 12, from: 270, to: 360)
                    p.line(94, 49); p.close()
                }
                .fill(ink.pale)
                AppMark.path(k) { p in p.roundedRect(42, 22, 8, 18, radius: 4); p.roundedRect(70, 22, 8, 18, radius: 4) }.fill(ink.glyph)
                ZStack {
                    // the page, 26..94 × 53..97
                    AppMark.path(k) { p in
                        p.move(26, 53); p.line(94, 53); p.line(94, 85)
                        p.arc(center: (82, 85), radius: 12, from: 0, to: 90)
                        p.line(38, 97)
                        p.arc(center: (38, 85), radius: 12, from: 90, to: 180)
                        p.close()
                    }
                    .fill(ink.glyph)
                    // the days and today, cut through to the tile
                    AppMark.path(k) { p in
                        for (x, y) in [(35, 62), (54, 62), (35, 78), (54, 78), (73, 78)] as [(CGFloat, CGFloat)] {
                            p.roundedRect(x, y, 12, 10, radius: 3)
                        }
                        p.circle(79, 67, 7)
                    }
                    .fill(.black).blendMode(.destinationOut)
                }
                .compositingGroup()
            })
        }

        /// A checklist: the first circle pale with its tick cut through, two open circles
        /// (docs/brand/reminders-mark.svg).
        public static let reminders = Kind(id: "reminders", top: Color(hex: 0x4FD8C4), bottom: Color(hex: 0x0FA394), pale: Color(hex: 0xCDF5EF)) { k, ink in
            AnyView(ZStack {
                ZStack {
                    AppMark.path(k) { $0.circle(36, 35, 11) }.fill(ink.pale)
                    AppMark.path(k) { p in p.move(31, 35.5); p.line(34.5, 39); p.line(41.5, 31.5) }
                        .stroke(.black, style: StrokeStyle(lineWidth: 4 * k, lineCap: .round, lineJoin: .round))
                        .blendMode(.destinationOut)
                }
                .compositingGroup()
                AppMark.path(k) { p in
                    p.circle(36, 60, 11); p.circle(36, 60, 5)
                    p.circle(36, 85, 11); p.circle(36, 85, 5)
                }
                .fill(ink.glyph, style: FillStyle(eoFill: true))
                AppMark.path(k) { p in
                    p.roundedRect(56, 30, 40, 10, radius: 5)
                    p.roundedRect(56, 55, 40, 10, radius: 5)
                    p.roundedRect(56, 80, 28, 10, radius: 5)
                }
                .fill(ink.glyph)
            })
        }

        /// An address book's card with a person cut through it, three pale index tabs on its edge
        /// (docs/brand/contacts-mark.svg).
        public static let contacts = Kind(id: "contacts", top: Color(hex: 0xA6B4CA), bottom: Color(hex: 0x5A6A84), pale: Color(hex: 0xE2E8F1)) { k, ink in
            AnyView(ZStack {
                ZStack {
                    AppMark.path(k) { $0.roundedRect(24, 24, 60, 72, radius: 12) }.fill(ink.glyph)
                    // the person: a head, and shoulders M37 80 A17 17 0 0 1 71 80 V82 A3 3 0 0 1 68 85
                    // H40 A3 3 0 0 1 37 82 Z, cut through
                    AppMark.path(k) { p in
                        p.circle(54, 48, 10)
                        p.move(37, 80)
                        p.arc(center: (54, 80), radius: 17, from: 180, to: 360)
                        p.line(71, 82)
                        p.arc(center: (68, 82), radius: 3, from: 0, to: 90)
                        p.line(40, 85)
                        p.arc(center: (40, 82), radius: 3, from: 90, to: 180)
                        p.close()
                    }
                    .fill(.black).blendMode(.destinationOut)
                }
                .compositingGroup()
                AppMark.path(k) { p in
                    for y in [34, 54, 74] as [CGFloat] { p.roundedRect(88, y, 8, 12, radius: 4) }
                }
                .fill(ink.pale)
            })
        }

        /// A module that brings no mark: a white rounded square on a graphite tile.
        public static let plain = Kind(id: "plain", top: Color(hex: 0x8E8E93), bottom: Color(hex: 0x636366), pale: .white) { k, ink in
            AnyView(AppMark.path(k) { $0.roundedRect(36, 36, 48, 48, radius: 13) }.fill(ink.glyph))
        }

        /// An app OwnWing ID lists that this iPhone has no module for (an extension used in Safari):
        /// its initial in white on a tile of its launcher colour (graphite without one), lighter at
        /// the top as every mark. Its own icon is SVG, which the phone doesn't draw.
        public static func monogram(id: String, name: String, color: Color?) -> Kind {
            let base = color ?? Color(hex: 0x636366)
            let letter = name.trimmingCharacters(in: .whitespaces).first.map { String($0).uppercased() } ?? "?"
            return Kind(id: "monogram:\(id)", top: base.mix(with: .white, by: 0.28), bottom: base, pale: .white) { k, ink in
                AnyView(Text(letter).font(.system(size: 64 * k, weight: .bold, design: .rounded)).foregroundStyle(ink.glyph).frame(width: 120 * k, height: 120 * k))
            }
        }
    }

    /// The colours a glyph is drawn in: white and the app's pale tint on its tile.
    public struct Ink: Sendable {
        public let glyph: Color
        public let pale: Color
        public init(glyph: Color, pale: Color) { self.glyph = glyph; self.pale = pale }
    }

    /// Draws a path in the tile's 120-unit coordinates.
    public struct MarkPen {
        var path = Path()
        let k: CGFloat
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x * k, y: y * k) }
        public mutating func move(_ x: CGFloat, _ y: CGFloat) { path.move(to: pt(x, y)) }
        public mutating func line(_ x: CGFloat, _ y: CGFloat) { path.addLine(to: pt(x, y)) }
        public mutating func close() { path.closeSubpath() }
        /// An arc from angle `from` to `to` (degrees, y down as on screen): angles growing when
        /// `to` > `from` (SVG's sweep flag 1, clockwise on screen), shrinking otherwise.
        public mutating func arc(center: (CGFloat, CGFloat), radius: CGFloat, from: Double, to: Double) {
            // SwiftUI's `clockwise` is in a y-up sense: false grows the angle on a y-down screen
            path.addArc(center: pt(center.0, center.1), radius: radius * k, startAngle: .degrees(from), endAngle: .degrees(to), clockwise: to < from)
        }
        public mutating func circle(_ cx: CGFloat, _ cy: CGFloat, _ r: CGFloat) {
            path.addEllipse(in: CGRect(x: (cx - r) * k, y: (cy - r) * k, width: 2 * r * k, height: 2 * r * k))
        }
        /// A rounded rectangle with circular corners (SVG's `rx`).
        public mutating func roundedRect(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, radius: CGFloat) {
            path.addRoundedRect(in: CGRect(x: x * k, y: y * k, width: w * k, height: h * k), cornerSize: CGSize(width: radius * k, height: radius * k), style: .circular)
        }
    }

    /// A path drawn with a `MarkPen` at scale `k`.
    public static func path(_ k: CGFloat, _ draw: (inout MarkPen) -> Void) -> Path {
        var pen = MarkPen(k: k)
        draw(&pen)
        return pen.path
    }

    let kind: Kind
    var size: CGFloat
    public init(_ kind: Kind, size: CGFloat = 44) { self.kind = kind; self.size = size }

    public var body: some View {
        if kind == .home {
            OwnWingMark(size: size)
        } else {
            tile
        }
    }

    private var tile: some View {
        let k = size / 120
        return ZStack {
            RoundedRectangle(cornerRadius: 28 * k, style: .continuous).fill(kind.gradient)
            kind.glyph(k, Ink(glyph: .white, pale: kind.pale))
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

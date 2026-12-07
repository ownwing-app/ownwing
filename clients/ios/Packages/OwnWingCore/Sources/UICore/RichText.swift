import Foundation

/// The `richtext` block's format (packages/contracts/ui/README.md § 4.10.1) decoded into a typed tree the renderer draws
/// natively: never HTML, never markup something parses. Unknown is dropped, never run (§ 4.10.2): a block or inline
/// of an unknown `type`, a property, a mark, a link whose `href` isn't http, https or mailto (its text stays), an
/// image whose `src` isn't an allowed path or data image (nothing is drawn), a colour that isn't a token or hex.
/// Every `href` and `src` is checked here, whatever the validator said. The limits of § 4.10.3 hold: past 2,000
/// nodes, 8 levels, 50 images or 1 MiB of `data:` images, what fits is kept and the rest dropped.
public struct UIRichDoc: Equatable, Sendable {
    public var blocks: [Block]

    public enum Align: String, Sendable { case start, center, end, justify }

    public struct Marks: Equatable, Sendable {
        public var bold = false, italic = false, underline = false, strike = false, code = false
        public var color: String?
        public init(bold: Bool = false, italic: Bool = false, underline: Bool = false, strike: Bool = false, code: Bool = false, color: String? = nil) {
            self.bold = bold; self.italic = italic; self.underline = underline; self.strike = strike; self.code = code; self.color = color
        }
    }

    public indirect enum Inline: Equatable, Sendable {
        case text(String, Marks)
        case link(URL, [Inline])
        case lineBreak
    }

    public struct Cell: Equatable, Sendable {
        public var inline: [Inline]
        public var align: Align?
        public init(inline: [Inline], align: Align? = nil) { self.inline = inline; self.align = align }
    }

    public enum ImageSource: Equatable, Sendable {
        /// a path on the extension, fetched with the person's token
        case path(String)
        case data(Data)
    }

    public struct Image: Equatable, Sendable {
        public var src: ImageSource
        public var alt: String?
        public var decorative: Bool
        public var width: Double?
        public var align: Align
    }

    public struct Item: Equatable, Sendable { public var blocks: [Block] }

    public indirect enum Block: Equatable, Sendable {
        case paragraph([Inline], Align?)
        case heading(Int, [Inline], Align?)
        case bulletList([Item])
        case numberedList(start: Int, [Item])
        case quote([Block])
        case divider
        case image(Image)
        case table(header: [Cell]?, rows: [[Cell]])
        case spacer(Double)
    }

    public static let maxNodes = 2000, maxDepth = 8, maxImages = 50, maxDataBytes = 1 << 20

    /// The document a `content` value gives; nil when it isn't a map with `blocks`.
    public init?(_ json: JSON) {
        guard case .map(let m) = json, case .list(let list)? = m["blocks"] else { return nil }
        var p = Parser()
        blocks = p.blocks(list, depth: 1)
    }

    /// Every run's text in reading order (what a screen reader gets when nothing finer is wanted).
    public var plain: String {
        var out: [String] = []
        func inl(_ l: [Inline]) -> String {
            l.map { i -> String in
                switch i {
                case .text(let s, _): return s
                case .link(_, let c): return inl(c)
                case .lineBreak: return "\n"
                }
            }.joined()
        }
        func walk(_ bs: [Block]) {
            for b in bs {
                switch b {
                case .paragraph(let i, _), .heading(_, let i, _): out.append(inl(i))
                case .bulletList(let items), .numberedList(_, let items): for it in items { walk(it.blocks) }
                case .quote(let c): walk(c)
                case .table(let h, let rows): for r in ([h].compactMap { $0 } + rows) { out.append(r.map { inl($0.inline) }.joined(separator: ", ")) }
                case .image(let im): if let a = im.alt { out.append(a) }
                case .divider, .spacer: break
                }
            }
        }
        walk(blocks)
        return out.joined(separator: "\n")
    }

    // MARK: checks (the renderer's own line of defence)

    /// An `href` a link may have: `http:`, `https:` or `mailto:`, no whitespace or control characters, at most 2,000
    /// characters, a host for http(s) and no credentials; else nil (the text is drawn without a link).
    public static func safeLink(_ href: String) -> URL? {
        guard href.count <= 2000, !href.unicodeScalars.contains(where: { $0.value <= 0x20 || $0.value == 0x7F || (0x80...0x9F).contains($0.value) || $0.properties.isWhitespace }) else { return nil }
        guard let c = URLComponents(string: href), let scheme = c.scheme?.lowercased(), let url = c.url else { return nil }
        switch scheme {
        case "http", "https":
            guard let host = c.host, !host.isEmpty, c.user == nil, c.password == nil else { return nil }
            return url
        case "mailto":
            return href.lowercased().hasPrefix("mailto:") && href.count > 7 ? url : nil
        default: return nil
        }
    }

    /// An image `src`: a path on the extension (§ 1.4) or a `data:image/png|jpeg|gif|webp;base64,…` of at most 262,144
    /// characters that decodes; never `http(s)`, never SVG.
    public static func safeImage(_ src: String) -> ImageSource? {
        if src.hasPrefix("data:") {
            guard src.count <= 262_144 else { return nil }
            for t in ["png", "jpeg", "gif", "webp"] {
                let head = "data:image/\(t);base64,"
                if src.hasPrefix(head) {
                    guard let d = Data(base64Encoded: String(src.dropFirst(head.count))), !d.isEmpty else { return nil }
                    return .data(d)
                }
            }
            return nil
        }
        return UIPath.isValid(src) ? .path(src) : nil
    }

    // MARK: decoding

    private struct Parser {
        var nodes = 0
        var images = 0
        var dataBytes = 0

        /// counts one node; false when the budget is spent
        mutating func take() -> Bool {
            guard nodes < UIRichDoc.maxNodes else { return false }
            nodes += 1
            return true
        }

        static func align(_ j: JSON?) -> Align? { j?.string.flatMap(Align.init(rawValue:)) }

        mutating func blocks(_ list: [JSON], depth: Int) -> [Block] {
            var out: [Block] = []
            for j in list {
                guard take(), case .map(let m) = j, let type = m["type"]?.string else { continue }
                if let b = block(type, m, depth: depth) { out.append(b) }
            }
            return out
        }

        mutating func block(_ type: String, _ m: JSONMap, depth: Int) -> Block? {
            switch type {
            case "paragraph": return .paragraph(inlines(m["inline"], limit: 1000), Self.align(m["align"]))
            case "heading":
                guard let l = m["level"]?.int, (1...3).contains(l) else { return nil }
                return .heading(l, inlines(m["inline"], limit: 1000), Self.align(m["align"]))
            case "bulletList", "numberedList":
                guard depth < UIRichDoc.maxDepth, case .list(let items)? = m["items"] else { return nil }
                var out: [Item] = []
                for it in items.prefix(500) {
                    guard take(), case .map(let im) = it, case .list(let bl)? = im["blocks"] else { continue }
                    out.append(Item(blocks: blocks(bl, depth: depth + 1)))
                }
                return type == "bulletList" ? .bulletList(out) : .numberedList(start: m["start"]?.int ?? 1, out)
            case "quote":
                guard depth < UIRichDoc.maxDepth, case .list(let bl)? = m["blocks"] else { return nil }
                return .quote(blocks(bl, depth: depth + 1))
            case "divider": return .divider
            case "image":
                guard let src = m["src"]?.string, let source = UIRichDoc.safeImage(src), images < UIRichDoc.maxImages else { return nil }
                if case .data(let d) = source {
                    guard dataBytes + d.count <= UIRichDoc.maxDataBytes else { return nil }
                    dataBytes += d.count
                }
                let alt = m["alt"]?.string.map { String($0.prefix(500)) }
                let decorative = m["decorative"]?.bool == true
                guard alt != nil || decorative else { return nil }
                images += 1
                let w = m["width"]?.number.flatMap { $0 > 0 && $0.isFinite ? $0 : nil }
                return .image(Image(src: source, alt: alt, decorative: decorative, width: w, align: Self.align(m["align"]) ?? .start))
            case "table":
                guard case .list(let rows)? = m["rows"] else { return nil }
                var header: [Cell]?
                if case .list(let h)? = m["header"] { header = cells(h) }
                var body: [[Cell]] = []
                for r in rows.prefix(200) {
                    guard take(), case .list(let cs) = r else { continue }
                    body.append(cells(cs))
                }
                return .table(header: header, rows: body)
            case "spacer":
                guard let s = m["size"]?.number, s.isFinite else { return nil }
                return .spacer(min(200, max(1, s)))
            default: return nil
            }
        }

        mutating func cells(_ list: [JSON]) -> [Cell] {
            var out: [Cell] = []
            for c in list.prefix(20) {
                guard take(), case .map(let m) = c else { continue }
                out.append(Cell(inline: inlines(m["inline"], limit: 1000), align: Self.align(m["align"])))
            }
            return out
        }

        mutating func inlines(_ j: JSON?, limit: Int) -> [Inline] {
            guard case .list(let list)? = j else { return [] }
            var out: [Inline] = []
            for i in list.prefix(limit) {
                guard take() else { break }
                switch i {
                case .string(let s): if !s.isEmpty { out.append(.text(s, Marks())) }
                case .map(let m):
                    switch m["type"]?.string {
                    case "text":
                        guard let s = m["text"]?.string, s.count <= 100_000 else { continue }
                        var marks = Marks(bold: m["bold"]?.bool == true, italic: m["italic"]?.bool == true, underline: m["underline"]?.bool == true, strike: m["strike"]?.bool == true, code: m["code"]?.bool == true)
                        if let c = m["color"]?.string, UIFill.isColor(c) { marks.color = c }
                        out.append(.text(s, marks))
                    case "link":
                        let kids = inlines(m["inline"], limit: 200)
                        if let href = m["href"]?.string, let url = UIRichDoc.safeLink(href) { out.append(.link(url, kids)) } else { out.append(contentsOf: kids) }
                    case "br": out.append(.lineBreak)
                    default: break
                    }
                default: break
                }
            }
            return out
        }
    }
}

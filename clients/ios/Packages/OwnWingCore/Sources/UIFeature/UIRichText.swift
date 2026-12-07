import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// `richtext` (packages/contracts/ui/README.md § 4.10): the structured format drawn as SwiftUI views, one `AttributedString`
/// per paragraph. Never HTML, never a web view. The tree comes from `UIRichDoc`, which has already dropped what it
/// doesn't know; every link is checked again where it is opened, and every image where it is fetched.
struct UIRichTextBlock: View {
    let block: UIBlock
    let ctx: UICtx

    var body: some View {
        let doc = UIRichDoc(ctx.prop(block, "content"))
        let selectable = ctx.bool(block, "selectable", true)
        Group {
            if let doc {
                UIRichBlocks(blocks: doc.blocks, ctx: ctx, depth: 0)
                    .uiIf(selectable) { $0.textSelection(.enabled) }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .environment(\.openURL, OpenURLAction { url in
            // the scheme is checked again here, whatever the validator said
            guard UIRichDoc.safeLink(url.absoluteString) != nil else { return .discarded }
            ctx.screen.open(url: url)
            return .handled
        })
    }
}

struct UIRichBlocks: View {
    let blocks: [UIRichDoc.Block]
    let ctx: UICtx
    let depth: Int

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { _, b in
                UIRichBlockView(block: b, ctx: ctx, depth: depth)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private func frameAlignment(_ a: UIRichDoc.Align?) -> Alignment {
    switch a {
    case .center: return .center
    case .end: return .trailing
    default: return .leading
    }
}

private func textAlignment(_ a: UIRichDoc.Align?) -> TextAlignment {
    switch a {
    case .center: return .center
    case .end: return .trailing
    default: return .leading
    }
}

struct UIRichBlockView: View {
    let block: UIRichDoc.Block
    let ctx: UICtx
    let depth: Int

    var body: some View {
        switch block {
        case .paragraph(let inline, let align):
            UIRichParagraph(inline: inline, base: .body, bold: false, align: align, ctx: ctx)
        case .heading(let level, let inline, let align):
            UIRichParagraph(inline: inline, base: level == 1 ? .title : (level == 2 ? .title2 : .title3), bold: true, align: align, ctx: ctx)
                .padding(.top, 8)
                .accessibilityAddTraits(.isHeader)
        case .bulletList(let items):
            VStack(alignment: .leading, spacing: 6) {
                ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                    HStack(alignment: .firstTextBaseline, spacing: 0) {
                        Text(verbatim: ["•", "◦", "▪"][depth % 3]).frame(width: 24, alignment: .center).accessibilityHidden(true)
                        UIRichBlocks(blocks: item.blocks, ctx: ctx, depth: depth + 1)
                    }
                }
            }
        case .numberedList(let start, let items):
            let locale = ctx.screen.env.snapshot.locale
            VStack(alignment: .leading, spacing: 6) {
                ForEach(Array(items.enumerated()), id: \.offset) { i, item in
                    HStack(alignment: .firstTextBaseline, spacing: 0) {
                        Text(verbatim: (UIFormatting.number(Double(start + i), options: ["grouping": .bool(false)], locale: locale) ?? String(start + i)) + ".")
                            .monospacedDigit().frame(width: 28, alignment: .trailing).padding(.trailing, 4)
                        UIRichBlocks(blocks: item.blocks, ctx: ctx, depth: depth + 1)
                    }
                }
            }
        case .quote(let inner):
            HStack(alignment: .top, spacing: 12) {
                Rectangle().fill(Color(.opaqueSeparator)).frame(width: 3)
                UIRichBlocks(blocks: inner, ctx: ctx, depth: depth + 1).foregroundStyle(.secondary)
            }
            .fixedSize(horizontal: false, vertical: true)
        case .divider:
            Divider().padding(.vertical, 12)
        case .image(let image):
            UIRichImageView(image: image, ctx: ctx)
        case .table(let header, let rows):
            UIRichTable(header: header, rows: rows, ctx: ctx)
        case .spacer(let size):
            Color.clear.frame(height: CGFloat(size)).accessibilityHidden(true)
        }
    }
}

/// One paragraph: a `Text` of an `AttributedString`, links through the `openURL` handler above, and the real address
/// of every link a long press away.
struct UIRichParagraph: View {
    let inline: [UIRichDoc.Inline]
    let base: Font
    let bold: Bool
    let align: UIRichDoc.Align?
    let ctx: UICtx

    var body: some View {
        let links = Self.links(inline)
        Text(UIRichAttributed.make(inline, base: base, bold: bold, ctx: ctx))
            .multilineTextAlignment(textAlignment(align))
            .frame(maxWidth: .infinity, alignment: frameAlignment(align))
            .fixedSize(horizontal: false, vertical: true)
            .contextMenu {
                ForEach(Array(links.enumerated()), id: \.offset) { _, u in
                    Button { ctx.screen.open(url: u) } label: { Label(u.absoluteString, systemImage: "link") }
                    Button { Pasteboard.copy(u.absoluteString) } label: { Label(t("ios.ui.copy_address", "Copy address"), systemImage: "doc.on.doc") }
                }
            }
    }

    static func links(_ inline: [UIRichDoc.Inline]) -> [URL] {
        inline.flatMap { i -> [URL] in
            if case .link(let u, let c) = i { return [u] + links(c) }
            return []
        }
    }
}

enum UIRichAttributed {
    @MainActor static func make(_ inline: [UIRichDoc.Inline], base: Font, bold: Bool, ctx: UICtx) -> AttributedString {
        var out = AttributedString()
        func add(_ inline: [UIRichDoc.Inline], link: URL?) {
            for i in inline {
                switch i {
                case .lineBreak: out.append(AttributedString("\n"))
                case .link(let url, let kids): add(kids, link: url)
                case .text(let s, let m):
                    var a = AttributedString(s)
                    var font = base
                    if bold || m.bold { font = font.bold() }
                    if m.italic { font = font.italic() }
                    if m.code { font = Font.system(.callout, design: .monospaced); if bold || m.bold { font = font.bold() }; a.backgroundColor = Color(.tertiarySystemFill) }
                    a.font = font
                    if m.underline { a.underlineStyle = .single }
                    if m.strike { a.strikethroughStyle = .single }
                    if let c = m.color { a.foregroundColor = Self.color(c, ctx) }
                    if let link {
                        a.link = link
                        a.foregroundColor = ctx.accentText
                        a.underlineStyle = .single
                    }
                    out.append(a)
                }
            }
        }
        add(inline, link: nil)
        return out
    }

    @MainActor static func color(_ token: String, _ ctx: UICtx) -> Color? {
        if token == "accent" { return ctx.accentText }
        if let ink = ctx.ink, let mapped = ink.color(for: token) { return Color(uiHex: mapped) }
        return UIStyle.color(token, accent: ctx.accent)
    }
}

/// An image of the format: a path fetched with the person's token or a `data:` image; a `surface2` box while it loads
/// or if it fails. Never a remote address.
struct UIRichImageView: View {
    let image: UIRichDoc.Image
    let ctx: UICtx
    @State private var loaded: PlatformImage?
    @State private var failed = false

    var body: some View {
        Group {
            if let loaded {
                Image(platformImage: loaded).resizable().scaledToFit()
                    .frame(maxWidth: image.width.map { CGFloat($0) } ?? loaded.size.width)
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            } else {
                RoundedRectangle(cornerRadius: 8, style: .continuous).fill(Color(.tertiarySystemFill))
                    .frame(width: image.width.map { CGFloat($0) } ?? 120, height: image.width.map { CGFloat($0) * 0.6 } ?? 72)
                    .overlay { if !failed { ProgressView() } }
            }
        }
        .frame(maxWidth: .infinity, alignment: frameAlignment(image.align))
        .accessibilityLabel(image.alt ?? "")
        .accessibilityHidden(image.decorative)
        .accessibilityAddTraits(.isImage)
        .task { await load() }
    }

    private func load() async {
        guard loaded == nil else { return }
        switch image.src {
        case .data(let d):
            if let u = PlatformImage(data: d) { loaded = u } else { failed = true }
        case .path(let p):
            // checked again here: only a path on the extension is ever fetched, with the module's session
            guard UIPath.isValid(p) else { failed = true; return }
            let r = await ctx.screen.context.transport.send(AdaptiveRequest(method: "GET", path: p, headers: ["Accept": "image/*"]))
            guard (200..<300).contains(r.status), UIDocLimits.typeMatches(kind: "image", contentType: r.headers["content-type"]), r.data.count <= UIDocLimits.imageBytes, let u = PlatformImage(data: r.data) else { failed = true; return }
            loaded = u
        }
    }
}

/// A table of the format: 1 pt `line` borders, cells padded 8 × 6, the header semibold on `surface2`; the columns share
/// the width by their content, and a table wider than the column scrolls sideways.
struct UIRichTable: View {
    let header: [UIRichDoc.Cell]?
    let rows: [[UIRichDoc.Cell]]
    let ctx: UICtx

    var body: some View {
        let columns = max(header?.count ?? 0, rows.map(\.count).max() ?? 0)
        ScrollView(.horizontal, showsIndicators: false) {
            Grid(horizontalSpacing: 0, verticalSpacing: 0) {
                if let header, !header.isEmpty { row(header, columns, isHeader: true) }
                ForEach(Array(rows.enumerated()), id: \.offset) { _, r in row(r, columns, isHeader: false) }
            }
            .overlay(Rectangle().strokeBorder(Color(.separator), lineWidth: 1))
        }
        .scrollBounceBehavior(.basedOnSize)
    }

    private func row(_ cells: [UIRichDoc.Cell], _ columns: Int, isHeader: Bool) -> some View {
        GridRow {
            ForEach(0..<columns, id: \.self) { i in
                let c = i < cells.count ? cells[i] : UIRichDoc.Cell(inline: [], align: nil)
                Text(UIRichAttributed.make(c.inline, base: .body, bold: isHeader, ctx: ctx))
                    .multilineTextAlignment(textAlignment(c.align))
                    .padding(.horizontal, 8).padding(.vertical, 6)
                    .frame(maxWidth: .infinity, alignment: frameAlignment(c.align))
                    .background(isHeader ? Color(.tertiarySystemFill) : Color.clear)
                    .overlay(Rectangle().strokeBorder(Color(.separator), lineWidth: 0.5))
                    .accessibilityAddTraits(isHeader ? .isHeader : [])
            }
        }
    }
}

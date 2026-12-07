import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// `table` (packages/contracts/ui/README.md § 4.9): dense data in columns. Sorting happens on the device (stable, nulls last,
/// the `sort()` order); a header tap cycles ascending, descending, source order. Below 600 pt a table with a `compact`
/// template is replaced by a list of that template's rows; without one it keeps its columns and scrolls sideways with
/// the first column (and the selection circle) pinned at the start edge. With a `height` it also scrolls vertically
/// inside it, the header and the totals row pinned. SwiftUI's own `Table` is a list on iPhone and is not used.
struct UITableBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @State private var width: CGFloat?
    @State private var localSort = UITable.Sort()
    @State private var localSelected: [JSON] = []
    @State private var overrides: [String: Double] = [:]
    @State private var loadedWidths = false

    // MARK: model

    struct Col: Identifiable {
        let id: String
        let title: String
        let value: JSON?
        let fixed: Double?
        let minWidth: Double
        let align: String
        let format: String
        let options: JSONMap
        let sortable: Bool
        let sortValue: JSON?
        var numeric: Bool { UITable.isNumeric(format: format) }
    }

    struct Row: Identifiable {
        var id: String { Expr.str(key) }
        let key: JSON
        let item: JSON
        let index: Int
        let ctx: UICtx
        let cells: [String]
    }

    private func columns() -> [Col] {
        var seen = Set<String>()
        return (block["columns"]?.list ?? []).prefix(50).compactMap { j -> Col? in
            guard case .map(let m) = j, let id = m["id"]?.string, seen.insert(id).inserted else { return nil }
            let format = m["format"]?.string ?? "text"
            var fixed: Double?
            if let w = m["width"]?.number { fixed = min(UITable.maxColumnWidth, max(20, w)) }
            var opts = JSONMap()
            for k in ["currency", "decimals", "sign", "dateStyle", "durationFormat"] { if let v = m[k] { opts[k] = v } }
            return Col(id: id, title: ctx.text(m["title"]) ?? id, value: m["value"], fixed: fixed, minWidth: m["minWidth"]?.number ?? UITable.minColumnWidth,
                       align: m["align"]?.string ?? UITable.defaultAlign(format: format), format: format, options: opts, sortable: m["sortable"]?.bool == true, sortValue: m["sortValue"])
        }
    }

    private func sortState() -> UITable.Sort {
        if let path = block["sort"]?.string { return UITable.Sort(ctx.screen.box(path).value) }
        return localSort
    }

    private func setSort(_ s: UITable.Sort) {
        if let path = block["sort"]?.string { ctx.screen.setState([(path, s.json)], animate: nil) } else { localSort = s }
    }

    private func buildRows(_ cols: [Col], sort: UITable.Sort) -> [Row] {
        let items = ctx.prop(block, "rows").list ?? []
        var seen = Set<String>()
        var built: [(row: Row, sortKey: JSON)] = []
        let by = sort.by.flatMap { id in cols.first { $0.id == id && $0.sortable } }
        let env = ctx.screen.env.snapshot
        for (i, item) in items.prefix(5000).enumerated() {
            let c = ctx.layered(["item": item, "index": .number(Double(i))])
            let key = block["key"] != nil ? c.eval(block["key"]) : .number(Double(i))
            guard seen.insert(Expr.str(key)).inserted else { ctx.screen.log("table: two rows with the key \(Expr.str(key)); the second is dropped"); continue }
            var cells: [String] = []
            var sortKey: JSON = .null
            for col in cols {
                let v = col.value.map { c.eval($0) } ?? .null
                var o = JSONMap()
                for (k, x) in col.options.entries { o[k] = c.eval(x) }
                let cell = UITable.cell(v, format: col.format, options: o, env: env)
                if cell.failed { ctx.screen.log("table: column \(col.id) couldn't format \(Expr.str(v)) as \(col.format)") }
                cells.append(cell.text)
                if col.id == by?.id { sortKey = (col.sortValue.map { c.eval($0) }) ?? v }
            }
            built.append((Row(key: key, item: item, index: i, ctx: c, cells: cells), sortKey))
        }
        guard by != nil else { return built.map(\.row) }
        return UITable.order(keys: built.map(\.sortKey), descending: sort.descending).map { built[$0].row }
    }

    private func footer(_ cols: [Col], _ rows: [Row]) -> (label: String?, cells: [String])? {
        guard case .map(let f)? = block["footer"] else { return nil }
        let list = ctx.prop(block, "rows").list ?? []
        let c = ctx.layered(["rows": .list(list)])
        let cells = f["cells"]?.map
        let env = ctx.screen.env.snapshot
        let texts = cols.map { col -> String in
            guard let e = cells?[col.id] else { return "" }
            var o = JSONMap()
            for (k, x) in col.options.entries { o[k] = ctx.eval(x) }
            return UITable.cell(c.eval(e), format: col.format, options: o, env: env).text
        }
        return (ctx.text(f["label"]), texts)
    }

    private func selected() -> [JSON] {
        if let path = block["selected"]?.string { return ctx.screen.box(path).value.list ?? [] }
        return localSelected
    }

    private func setSelected(_ v: [JSON]) {
        if let path = block["selected"]?.string { ctx.screen.setState([(path, .list(v))], animate: nil) } else { localSelected = v }
    }

    private var mode: String { ctx.text(block, "selection") ?? "none" }

    private func toggle(_ key: JSON) {
        var s = selected()
        if mode == "single" { s = s.contains(key) ? [] : [key] }
        else if let i = s.firstIndex(of: key) { s.remove(at: i) } else { s.append(key) }
        setSelected(s)
    }

    private func tap(_ r: Row) {
        if mode != "none" { toggle(r.key); return }
        let actions = block.actions("onRowTap")
        if !actions.isEmpty { ctx.fire(actions, locals: ["event": .map(["key": r.key, "item": r.item, "index": .number(Double(r.index))])]) }
    }

    private func rowCtx(_ r: Row) -> UICtx { r.ctx.layered(["event": .map(["key": r.key, "item": r.item, "index": .number(Double(r.index))])]) }

    // MARK: body

    var body: some View {
        let cols = columns()
        let sort = sortState()
        let rows = buildRows(cols, sort: sort)
        let w = Double(width ?? CGFloat(ctx.screen.env.width))
        let compact = block.block("compact")
        Group {
            if let compact, UITable.usesCompact(width: w, hasCompact: true) {
                compactList(compact, cols, rows, sort)
            } else {
                wide(cols, rows, sort)
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        .frame(maxWidth: .infinity)
        .task { loadWidths(cols) }
    }

    private func widthKey(_ col: String) -> String? {
        guard let id = ctx.text(block, "id") else { return nil }
        return UITable.widthKey(extensionID: ctx.screen.context.appID, screenPath: ctx.screen.path, table: id, column: col)
    }

    private func loadWidths(_ cols: [Col]) {
        guard !loadedWidths else { return }
        loadedWidths = true
        if ctx.text(block, "id") == nil, ctx.bool(block, "resizable", true) { ctx.screen.log("table: a resizable table needs an id to remember its widths") }
        for c in cols { if let k = widthKey(c.id), let v = UITableWidths.get(k) { overrides[c.id] = v } }
    }

    // MARK: narrow: the compact template

    @ViewBuilder private func compactList(_ template: UIBlock, _ cols: [Col], _ rows: [Row], _ sort: UITable.Sort) -> some View {
        let selected = selected()
        VStack(alignment: .leading, spacing: 8) {
            let sortable = cols.filter(\.sortable)
            if !sortable.isEmpty {
                HStack {
                    Spacer(minLength: 0)
                    Menu {
                        ForEach(sortable) { c in
                            Button { setSort(sort.tapped(c.id)) } label: {
                                if sort.by == c.id { Label(c.title, systemImage: sort.descending ? "chevron.down" : "chevron.up") } else { Text(c.title) }
                            }
                        }
                    } label: { Label(t("ios.ui.table_sort", "Sort"), systemImage: "arrow.up.arrow.down").font(.subheadline) }
                }
            }
            if rows.isEmpty, let empty = block.block("empty") {
                UIBlockView(node: UINode(id: "empty", block: empty, ctx: ctx))
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(rows.enumerated()), id: \.element.id) { n, r in
                        compactRow(template, r, selected: selected.contains(r.key))
                        if n < rows.count - 1 { Divider().padding(.leading, 16) }
                    }
                }
                .background(Palette.card, in: RoundedRectangle(cornerRadius: AppleDevice.isMac ? Metrics.cardRadius : 16, style: .continuous))
            }
            if let f = footer(cols, rows) {
                VStack(spacing: 0) {
                    let entries = cols.enumerated().filter { !f.cells[$0.offset].isEmpty }
                    ForEach(Array(entries.enumerated()), id: \.offset) { n, e in
                        HStack {
                            Text(verbatim: e.element.title).foregroundStyle(.secondary)
                            Spacer()
                            Text(verbatim: f.cells[e.offset]).font(.body.weight(.semibold)).monospacedDigit()
                        }
                        .padding(.horizontal, 16).padding(.vertical, 11)
                        if n < entries.count - 1 { Divider().padding(.leading, 16) }
                    }
                }
                .background(Palette.card, in: RoundedRectangle(cornerRadius: AppleDevice.isMac ? Metrics.cardRadius : 16, style: .continuous))
            }
        }
    }

    @ViewBuilder private func compactRow(_ template: UIBlock, _ r: Row, selected: Bool) -> some View {
        let c = rowCtx(r)
        let hasOwnTap = !template.actions("onTap").isEmpty
        let items = block["rowActions"]?.list ?? []
        HStack(spacing: 10) {
            if mode == "multi" { Image(systemName: selected ? "checkmark.circle.fill" : "circle").foregroundStyle(selected ? ctx.accentText : Color.secondary).imageScale(.large) }
            UIBlockView(node: UINode(id: "row-\(r.id)", block: template, ctx: c)).environment(\.uiInList, false)
            if mode == "single", selected { Image(systemName: "checkmark").foregroundStyle(ctx.accentText) }
        }
        .padding(.horizontal, 16).padding(.vertical, 6)
        .contentShape(Rectangle())
        .onTapGesture { if mode != "none" || !hasOwnTap { tap(r) } }
        .contextMenu { if !items.isEmpty { UIMenuItems(items: items, ctx: c) } }
        .modifier(UIRowAccessibilityActions(items: items, ctx: c))
    }

    // MARK: wide: columns

    /// a row's height and type: the iPhone's 44 / 32 touch rows, a Mac table's 28 / 24 (13 / 11 pt), macos.md § 5
    private var density: (height: CGFloat, font: Font) {
        let compact = ctx.text(block, "density") == "compact"
        if AppleDevice.isMac { return compact ? (24, .subheadline) : (28, .body) }
        return compact ? (32, .footnote) : (44, .subheadline)
    }

    private func widths(_ cols: [Col], available: Double, extra: Double) -> [Double] {
        UITable.widths(cols.map { ($0.fixed, $0.minWidth) }, available: max(0, available - extra), overrides: cols.map { overrides[$0.id] })
    }

    @ViewBuilder private func wide(_ cols: [Col], _ rows: [Row], _ sort: UITable.Sort) -> some View {
        WideTable(owner: self, cols: cols, rows: rows, sort: sort, footerCells: footer(cols, rows), height: ctx.number(block, "height"))
    }

    // MARK: pieces shared with WideTable

    fileprivate func sortArrow(_ c: Col, _ sort: UITable.Sort) -> String? { sort.by == c.id ? (sort.descending ? "chevron.down" : "chevron.up") : nil }
    fileprivate func sortValueText(_ c: Col, _ sort: UITable.Sort) -> String? {
        sort.by == c.id ? (sort.descending ? t("ios.ui.table_descending", "Descending") : t("ios.ui.table_ascending", "Ascending")) : nil
    }

    fileprivate func resizeEnd(_ c: Col, to w: Double?) {
        guard let k = widthKey(c.id) else { return }
        if let w { overrides[c.id] = w; UITableWidths.set(k, w) } else { overrides[c.id] = nil; UITableWidths.remove(k) }
    }

    /// One table drawn with the model's pieces; a struct of its own keeps the scroll position's state local.
    struct WideTable: View {
        let owner: UITableBlock
        let cols: [Col]
        let rows: [Row]
        let sort: UITable.Sort
        let footerCells: (label: String?, cells: [String])?
        let height: Double?
        @State private var stickyX: CGFloat = 0
        @State private var live: [String: Double] = [:]
        @Environment(\.layoutDirection) private var direction

        var body: some View {
            let ctx = owner.ctx
            let d = owner.density
            let selectable = owner.mode != "none"
            let sticky = ctx.bool(owner.block, "stickyHeader", true)
            let resizable = ctx.bool(owner.block, "resizable", true)
            let items = owner.block["rowActions"]?.list ?? []
            let leading: Double = selectable ? 44 : 0
            let trailing: Double = items.isEmpty ? 0 : (AppleDevice.isMac ? 32 : 44)
            let avail = Double(owner.width ?? CGFloat(ctx.screen.env.width))
            let ws = owner.widths(cols, available: avail, extra: leading + trailing).enumerated().map { live[cols[$0.offset].id] ?? $0.element }
            let total = ws.reduce(0, +) + leading + trailing
            let selected = owner.selected()
            let contentWidth = max(total, avail)
            let axes: Axis.Set = height != nil ? [.horizontal, .vertical] : .horizontal
            ScrollView(axes, showsIndicators: false) {
                LazyVStack(spacing: 0, pinnedViews: height != nil && sticky ? [.sectionHeaders, .sectionFooters] : []) {
                    Section {
                        if rows.isEmpty, let empty = owner.block.block("empty") {
                            UIBlockView(node: UINode(id: "empty", block: empty, ctx: ctx)).frame(width: avail)
                        }
                        ForEach(rows) { r in
                            rowView(r, ws, leading: leading, trailing: trailing, height: d.height, font: d.font, selected: selected.contains(r.key), items: items, selectable: selectable)
                        }
                    } header: {
                        headerRow(ws, leading: leading, trailing: trailing, height: d.height, font: d.font, resizable: resizable)
                    } footer: {
                        if let f = footerCells { footerRow(f, ws, leading: leading, trailing: trailing, height: d.height, font: d.font) }
                    }
                }
                .frame(width: contentWidth, alignment: .leading)
            }
            .onScrollGeometryChange(for: CGFloat.self) { g in
                direction == .rightToLeft ? -(max(0, g.contentSize.width - g.containerSize.width - g.contentOffset.x)) : max(0, g.contentOffset.x + g.contentInsets.leading)
            } action: { _, new in stickyX = new }
            .frame(height: height.map { CGFloat($0) })
            .background(Palette.card, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color(.separator), lineWidth: 0.5))
            .accessibilityElement(children: .contain)
        }

        private func align(_ a: String) -> Alignment { a == "center" ? .center : (a == "end" ? .trailing : .leading) }

        /// The pinned start of a row: the selection circle and the first column, kept at the start edge while the rest slides under.
        private func pinned<C: View>(_ background: Color, @ViewBuilder _ content: () -> C) -> some View {
            HStack(spacing: 0) { content() }
                .background(background)
                .overlay(alignment: .trailing) { if abs(stickyX) > 0.5 { LinearGradient(colors: [.black.opacity(0.12), .clear], startPoint: direction == .rightToLeft ? .trailing : .leading, endPoint: direction == .rightToLeft ? .leading : .trailing).frame(width: 6).offset(x: direction == .rightToLeft ? -6 : 6).allowsHitTesting(false) } }
                .offset(x: stickyX)
                .zIndex(1)
        }

        private func headerRow(_ ws: [Double], leading: Double, trailing: Double, height: CGFloat, font: Font, resizable: Bool) -> some View {
            HStack(spacing: 0) {
                ForEach(Array(cols.enumerated()), id: \.element.id) { i, c in
                    let cell = headerCell(c, ws[i], height: height, font: font, resizable: resizable)
                    if i == 0 {
                        pinned(Color(.tertiarySystemBackground)) {
                            if leading > 0 { Color.clear.frame(width: leading, height: height) }
                            cell
                        }
                    } else { cell }
                }
                if trailing > 0 { Color.clear.frame(width: trailing, height: height) }
            }
            .background(Color(.tertiarySystemBackground))
            .overlay(alignment: .bottom) { Rectangle().fill(Color(.separator)).frame(height: 0.5) }
        }

        private func headerCell(_ c: Col, _ w: Double, height: CGFloat, font: Font, resizable: Bool) -> some View {
            let arrow = owner.sortArrow(c, sort)
            return ZStack(alignment: .trailing) {
                Group {
                    if c.sortable {
                        Button { owner.setSort(sort.tapped(c.id)) } label: { headerLabel(c, arrow, font) }.buttonStyle(.plain)
                            .accessibilityValue(owner.sortValueText(c, sort) ?? "")
                            .accessibilityHint(t("ios.ui.table_sort_hint", "Sorts the table by this column"))
                    } else { headerLabel(c, nil, font) }
                }
                .accessibilityAddTraits(.isHeader)
                if resizable {
                    Color.clear.frame(width: 24).contentShape(Rectangle())
                        .overlay(alignment: .trailing) { Rectangle().fill(Color(.separator)).frame(width: 0.5, height: height * 0.5) }
                        .gesture(DragGesture(minimumDistance: 2).onChanged { g in
                            let dx = Double(direction == .rightToLeft ? -g.translation.width : g.translation.width)
                            live[c.id] = min(UITable.maxColumnWidth, max(max(20, c.minWidth), w + dx))
                        }.onEnded { _ in
                            if let v = live[c.id] { owner.resizeEnd(c, to: v) }
                            live[c.id] = nil
                        })
                        .onTapGesture(count: 2) { owner.resizeEnd(c, to: nil) }
                        .accessibilityHidden(true)
                }
            }
            .frame(width: w, height: height)
        }

        private func headerLabel(_ c: Col, _ arrow: String?, _ font: Font) -> some View {
            HStack(spacing: 4) {
                if c.align == "end" { Spacer(minLength: 0) }
                Text(verbatim: c.title).font(font.weight(.semibold)).lineLimit(1).foregroundStyle(.secondary)
                if let arrow { Image(systemName: arrow).font(.caption2.weight(.bold)).foregroundStyle(.secondary) }
                if c.align != "end" && c.align != "center" || c.align == "center" { Spacer(minLength: 0) }
            }
            .padding(.horizontal, 12).padding(.trailing, 12)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: align(c.align))
            .contentShape(Rectangle())
        }

        private func rowView(_ r: Row, _ ws: [Double], leading: Double, trailing: Double, height: CGFloat, font: Font, selected: Bool, items: [JSON], selectable: Bool) -> some View {
            let c = owner.rowCtx(r)
            let bg: Color = selected ? ctx.accent.opacity(0.12) : Palette.card
            let spokenCells = zip(cols, r.cells).map { "\($0.title): \($1)" }.joined(separator: ", ")
            return HStack(spacing: 0) {
                ForEach(Array(cols.enumerated()), id: \.element.id) { i, col in
                    let cell = Text(verbatim: r.cells[i]).font(font).monospacedDigit(col.numeric).lineLimit(1).truncationMode(.tail)
                        .padding(.horizontal, 12).frame(width: ws[i], height: height, alignment: align(col.align))
                    if i == 0 {
                        pinned(bg) {
                            if leading > 0 {
                                Image(systemName: owner.mode == "single" ? (selected ? "checkmark.circle.fill" : "circle") : (selected ? "checkmark.circle.fill" : "circle"))
                                    .foregroundStyle(selected ? ctx.accentText : Color.secondary).frame(width: leading, height: height)
                            }
                            cell
                        }
                    } else { cell }
                }
                if trailing > 0 {
                    Menu { UIMenuItems(items: items, ctx: c) } label: { Image(systemName: "ellipsis").foregroundStyle(.secondary).frame(width: trailing, height: height).contentShape(Rectangle()) }
                        #if os(macOS)
                        // a row's menu on the Mac: the ellipsis alone, no pop-up button's bezel and arrow
                        .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
                        #endif
                        .accessibilityLabel(t("ios.ui.table_row_actions", "Row actions"))
                }
            }
            .background(bg)
            .overlay(alignment: .bottom) { Rectangle().fill(Color(.separator)).frame(height: 0.5) }
            .contentShape(Rectangle())
            .onTapGesture { owner.tap(r) }
            .contextMenu { if !items.isEmpty { UIMenuItems(items: items, ctx: c) } }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(spokenCells)
            .accessibilityAddTraits(selected ? .isSelected : [])
            .modifier(UIRowAccessibilityActions(items: items, ctx: c))
        }

        private func footerRow(_ f: (label: String?, cells: [String]), _ ws: [Double], leading: Double, trailing: Double, height: CGFloat, font: Font) -> some View {
            let bg = Color(.tertiarySystemBackground)
            return HStack(spacing: 0) {
                ForEach(Array(cols.enumerated()), id: \.element.id) { i, col in
                    let text = !f.cells[i].isEmpty ? f.cells[i] : (i == 0 ? (f.label ?? "") : "")
                    let cell = Text(verbatim: text).font(font.weight(.semibold)).monospacedDigit(col.numeric && !f.cells[i].isEmpty).lineLimit(1)
                        .padding(.horizontal, 12).frame(width: ws[i], height: height, alignment: align(i == 0 && f.cells[i].isEmpty ? "start" : col.align))
                    if i == 0 { pinned(bg) { if leading > 0 { Color.clear.frame(width: leading, height: height) }; cell } } else { cell }
                }
                if trailing > 0 { Color.clear.frame(width: trailing, height: height) }
            }
            .background(bg)
            .overlay(alignment: .top) { Rectangle().fill(Color(.separator)).frame(height: 0.5) }
        }

        private var ctx: UICtx { owner.ctx }
    }
}

private extension Text {
    func monospacedDigit(_ on: Bool) -> Text { on ? monospacedDigit() : self }
}

/// `rowActions` for VoiceOver (§ 4.9): one custom action per item.
struct UIRowAccessibilityActions: ViewModifier {
    let items: [JSON]
    let ctx: UICtx

    func body(content: Content) -> some View {
        let visible = items.compactMap(\.map).filter { $0["divider"]?.bool != true && $0["items"] == nil && (ctx.eval($0["if"]).isNull || ctx.eval($0["if"]).truthy) }
        content.accessibilityActions {
            ForEach(Array(visible.enumerated()), id: \.offset) { _, m in
                Button(ctx.text(m["label"]) ?? "") { ctx.fire(UIScreenAction.list(m["action"])) }
            }
        }
    }
}

/// The widths people chose for tables, kept per device (`UserDefaults`): at most 200 entries, the oldest go first,
/// deleted on sign-out.
enum UITableWidths {
    private static let store = "ui.table.widths"

    private static func load() -> [[String: Any]] { UserDefaults.standard.array(forKey: store) as? [[String: Any]] ?? [] }
    private static func save(_ e: [[String: Any]]) { UserDefaults.standard.set(e, forKey: store) }

    static func get(_ key: String) -> Double? { load().last { $0["k"] as? String == key }?["w"] as? Double }

    static func set(_ key: String, _ width: Double) {
        var e = load().filter { $0["k"] as? String != key }
        e.append(["k": key, "w": width])
        if e.count > UITable.maxRememberedWidths { e.removeFirst(e.count - UITable.maxRememberedWidths) }
        save(e)
    }

    static func remove(_ key: String) { save(load().filter { $0["k"] as? String != key }) }

    /// Signing out of an extension forgets its widths.
    static func clear(extensionID: String) {
        let prefix = "ui.table.\(extensionID)\u{1F}"
        save(load().filter { !(($0["k"] as? String)?.hasPrefix(prefix) ?? false) })
    }
}

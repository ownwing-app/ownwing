import SwiftUI
import PhotosUI
import UniformTypeIdentifiers
import OwnWingCore
import OwnWingUI
import UICore

private struct UIInListKey: EnvironmentKey { static let defaultValue = false }
private struct UISettingsKey: EnvironmentKey { static let defaultValue = false }
private struct UIInSheetKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues {
    /// drawn inside a `List` or `Form`: a button becomes a full-width row
    var uiInList: Bool { get { self[UIInListKey.self] } set { self[UIInListKey.self] = newValue } }
    /// a `settings` block: rows' icons are 29 pt chips
    var uiSettings: Bool { get { self[UISettingsKey.self] } set { self[UISettingsKey.self] = newValue } }
    /// shown in a sheet: a form's submit goes to the toolbar
    var uiInSheet: Bool { get { self[UIInSheetKey.self] } set { self[UIInSheetKey.self] = newValue } }
}

/// What a `form` field sees as `form.<name>` (tracked per field) over the screen's names.
struct FormScope: ExprScope {
    let form: UIFormModel
    let parent: ExprScope
    func value(of root: String) -> JSON? { root == "form" ? form.values : parent.value(of: root) }
    func member(_ root: String, _ key: String) -> JSON? { root == "form" ? form.box(key).value : parent.member(root, key) }
    func didRead(_ what: String) { parent.didRead(what) }
}

// MARK: lists

struct UIList: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.uiScrollAxes) private var outerAxes
    @Environment(\.uiTabTitle) private var tabTitle
    var body: some View {
        // A list inside a vertical scroll has no height of its own to scroll in: draw it in the flow
        if outerAxes.contains(.vertical) { UIEmbeddedList(block: block, ctx: ctx) } else { list }
    }

    @ViewBuilder private var list: some View {
        let nodes = ctx.expand(block.children)
        let style = ctx.text(block, "style") ?? "insetGrouped"
        let refresh = block.actions("onRefresh")
        let onEnd = block.actions("onEnd")
        let settings = block.type == "settings"
        ScrollViewReader { proxy in
        Group {
            List {
                if let tabTitle {
                    Section { tabTitle.view.listRowBackground(Color.clear).listRowInsets(EdgeInsets()).listRowSeparator(.hidden) }
                        .listSectionSpacing(8)
                }
                rows(nodes, onEnd)
            }
            .modifier(ListStyle(style: style))
            .uiIf(tabTitle != nil) { $0.contentMargins(.top, 0, for: .scrollContent) }
            .modifier(UITabTitleScroll(title: tabTitle))
        }
        // (again as the rows arrive with the data)
        .task(id: UIDev.scrollEnd ? nodes.last?.id : nil) {
            guard UIDev.scrollEnd, let last = nodes.last?.id else { return }
            // and once more after a turn on its side (OWNWING_DEV_ORIENTATION turns the app once it has launched)
            for wait in [600, 2500] {
                try? await Task.sleep(for: .milliseconds(wait))
                proxy.scrollTo(last, anchor: .bottom)
            }
        }
        }
        .uiIf(!refresh.isEmpty) { v in v.refreshable { await UIActionRunner(host: ctx.screen).run(refresh, scope: ctx.scope) } }
        .environment(\.uiInList, true)
        .environment(\.uiSettings, settings)
        .environment(\.uiEmbedded, false)
        .environment(\.uiTabTitle, nil)
        .environment(\.uiScrollAxes, [.vertical])
    }

    @ViewBuilder private func rows(_ nodes: [UINode], _ onEnd: [UIScreenAction]) -> some View {
        ForEach(nodes) { n in UIListChild(node: n) }
        if !onEnd.isEmpty {
            Color.clear.frame(height: 1).listRowBackground(Color.clear).listRowSeparator(.hidden)
                .onAppear { ctx.fire(onEnd) }
                .accessibilityHidden(true)
        }
    }
}

/// Simulator screenshots: `OWNWING_DEV_SCROLL=end` opens lists and scrolls at their end (what the bars over them leave
/// to see), Debug builds only.
enum UIDev {
    #if DEBUG
    static let scrollEnd = ProcessInfo.processInfo.environment["OWNWING_DEV_SCROLL"] == "end"
    #else
    static let scrollEnd = false
    #endif
}

/// A list, form-like, drawn in the page's own scroll: sections as cards with a header and a footer,
/// rows hairline-separated, the way the web draws it.
struct UIEmbeddedList: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let settings = block.type == "settings"
        VStack(alignment: .leading, spacing: 20) {
            ForEach(ctx.expand(block.children)) { n in
                if n.block.type == "section" { section(n.block, n.ctx) } else { card([n]) }
            }
        }
        // on its parent's edges, as on the web: the page around it has its margin already
        .frame(maxWidth: .infinity, alignment: .leading)
        .environment(\.uiInList, true)
        .environment(\.uiEmbedded, true)
        .environment(\.uiSettings, settings)
    }

    private static let inset: CGFloat = 16
    private static let rowPadding: CGFloat = 11

    private func section(_ b: UIBlock, _ c: UICtx) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            if let h = c.text(b, "header") { Text(verbatim: h).font(.footnote).foregroundStyle(.secondary).padding(.horizontal, Self.inset).accessibilityAddTraits(.isHeader) }
            card(c.expand(b.children))
            if let f = c.text(b, "footer") { Text(verbatim: f).font(.footnote).foregroundStyle(.secondary).padding(.horizontal, Self.inset) }
        }
    }

    private func card(_ nodes: [UINode]) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(nodes.enumerated()), id: \.element.id) { i, n in
                UIListChild(node: n).padding(.horizontal, Self.inset).padding(.vertical, Self.rowPadding).frame(maxWidth: .infinity, minHeight: nil, alignment: .leading)
                if i < nodes.count - 1 { Divider().padding(.leading, Self.inset) }
            }
        }
        .background(Palette.card, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }
}

struct ListStyle: ViewModifier {
    let style: String
    func body(content: Content) -> some View {
        switch style {
        case "plain": content.listStyle(.plain)
        case "grouped": content.listStyle(.grouped).scrollContentBackground(.hidden).background(Palette.bg)
        default: content.listStyle(.insetGrouped).scrollContentBackground(.hidden).background(Palette.bg)
        }
    }
}

/// A child of a list or form: a section, a row, or any block as a row of its own.
struct UIListChild: View {
    let node: UINode
    var body: some View {
        switch node.block.type {
        case "section": UISection(block: node.block, ctx: node.ctx)
        case "row": UIRow(block: node.block, ctx: node.ctx).modifier(UICommon(block: node.block, ctx: node.ctx))
        default: UIBlockView(node: node)
        }
    }
}

struct UISection: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let header = ctx.text(block, "header"), footer = ctx.text(block, "footer")
        Section {
            ForEach(ctx.expand(block.children)) { UIListChild(node: $0) }
        } header: {
            if let header { Text(verbatim: header).accessibilityAddTraits(.isHeader) }
        } footer: {
            if let footer { Text(verbatim: footer) }
        }
    }
}

struct UIRow: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.uiSettings) private var settings
    @Environment(\.layoutDirection) private var direction
    @Environment(\.uiEmbedded) private var embedded

    var body: some View {
        let swipe = block["swipe"]?.list ?? [], lead = block["leadingSwipe"]?.list ?? []
        Group {
            if embedded, !(swipe.isEmpty && lead.isEmpty) {
                // `swipeActions` only works in a `List`: here the row carries a menu of the same actions, as on the web
                HStack(spacing: 4) {
                    main
                    Menu { UISwipeButtons(items: lead + swipe, ctx: ctx) } label: {
                        Image(systemName: "ellipsis").font(.system(size: 17)).foregroundStyle(Color(.secondaryLabel))
                            .frame(width: 44, height: 28).contentShape(Rectangle().inset(by: -8))
                    }
                    .accessibilityLabel(t("ios.ui.more", "More"))
                    .padding(.trailing, -12)
                }
            } else { main }
        }
        .listRowBackground(Palette.card)
        .uiIf(!swipe.isEmpty) { $0.swipeActions(edge: .trailing, allowsFullSwipe: true) { UISwipeButtons(items: swipe, ctx: ctx) } }
        .uiIf(!lead.isEmpty) { $0.swipeActions(edge: .leading, allowsFullSwipe: true) { UISwipeButtons(items: lead, ctx: ctx) } }
    }

    @ViewBuilder private var main: some View {
        let tap = block.actions("onTap")
        let destructive = ctx.text(block, "role") == "destructive"
        if tap.isEmpty { label(destructive) } else {
            Button { ctx.fire(tap, owner: block.id) } label: { label(destructive).contentShape(Rectangle()) }
                .buttonStyle(.plain)
        }
    }

    @ViewBuilder func label(_ destructive: Bool) -> some View {
        let title = ctx.text(block, "title"), subtitle = ctx.text(block, "subtitle"), value = ctx.text(block, "value")
        let icon = ctx.text(block, "icon"), iconColor = ctx.color(block["iconColor"]) ?? (destructive ? Color(.systemRed) : ctx.accent)
        let glyphColor = ctx.textColor(block["iconColor"]) ?? (destructive ? Color(.systemRed) : ctx.accentText)
        let badge = ctx.text(block, "badge"), accessory = ctx.text(block, "accessory") ?? "none"
        let image = 40.0
        HStack(spacing: 12) {
            if let leading = block.block("leading") {
                // revision 3: a block where the icon or image would be, at most 40 × 40 points
                UIBlockView(node: UINode(id: "leading", block: leading, ctx: ctx)).frame(maxWidth: image, maxHeight: image).clipped()
            } else if let src = ctx.text(block, "image"), !src.isEmpty {
                UIImageBlock(block: UIBlock(type: "image", props: ["src": .string(src), "decorative": .bool(true)]), ctx: ctx)
                    .frame(width: image, height: image).clipShape(RoundedRectangle(cornerRadius: 9, style: .continuous))
            } else if let icon {
                if settings { IconChip(UIStyle.symbol(icon), color: iconColor) } else {
                    Image(systemName: UIStyle.symbol(icon)).font(.system(size: 20)).foregroundStyle(glyphColor).frame(width: 28)
                }
            }
            if let content = block.block("content") {
                UIBlockView(node: UINode(id: "content", block: content, ctx: ctx)).frame(maxWidth: .infinity, alignment: .leading)
            } else {
                // as long as the words need, as on the web and Android: a cooking step cut short is no use
                VStack(alignment: .leading, spacing: 2) {
                    if let title { Text(verbatim: title).foregroundStyle(destructive ? Color(.systemRed) : Color.primary) }
                    if let subtitle, !subtitle.isEmpty { Text(verbatim: subtitle).font(.subheadline).foregroundStyle(.secondary) }
                }
                .multilineTextAlignment(.leading)
                .fixedSize(horizontal: false, vertical: true)
            }
            if block.block("content") == nil { Spacer(minLength: 8) }
            if let trailing = block.block("trailing") {
                UIBlockView(node: UINode(id: "trailing", block: trailing, ctx: ctx))
            } else if let value, !value.isEmpty {
                Text(verbatim: value).foregroundStyle(.secondary).lineLimit(1)
            }
            if let badge, !badge.isEmpty {
                Text(verbatim: badge).font(.caption.weight(.semibold)).foregroundStyle(.white).padding(.horizontal, 7).padding(.vertical, 2).background(Color(.systemRed), in: Capsule())
            }
            switch accessory {
            case "chevron": Image(systemName: "chevron.forward").font(.system(size: 13, weight: .semibold)).foregroundStyle(.tertiary).accessibilityHidden(true)
            case "check": Image(systemName: "checkmark").foregroundStyle(ctx.accentText).accessibilityHidden(true)
            case "info": Image(systemName: "info.circle").foregroundStyle(ctx.accentText).accessibilityHidden(true)
            default: EmptyView()
            }
        }
        .accessibilityElement(children: .combine)
    }
}

struct UISwipeButtons: View {
    let items: [JSON]
    let ctx: UICtx
    var body: some View {
        ForEach(Array(items.enumerated()), id: \.offset) { _, item in
            if let m = item.map {
                Button(role: ctx.text(m["role"]) == "destructive" ? .destructive : nil) {
                    ctx.fire(UIScreenAction.list(m["action"]))
                } label: {
                    Label(ctx.text(m["label"]) ?? "", systemImage: UIStyle.symbol(ctx.text(m["icon"]) ?? "circle"))
                }
                .tint(ctx.color(m["tint"]))
            }
        }
    }
}

struct UIDetail: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let title = ctx.text(block, "title"), subtitle = ctx.text(block, "subtitle")
        let icon = ctx.text(block, "icon"), image = ctx.text(block, "image")
        GroupedList {
            if title != nil || icon != nil || image != nil {
                Section {
                    VStack(spacing: 8) {
                        if let image, !image.isEmpty {
                            UIImageBlock(block: UIBlock(type: "image", props: ["src": .string(image), "decorative": .bool(true)]), ctx: ctx)
                                .frame(width: 84, height: 84).clipShape(Circle())
                        } else if let icon {
                            Image(systemName: UIStyle.symbol(icon)).font(.system(size: 34)).foregroundStyle(.white)
                                .frame(width: 72, height: 72).background(ctx.color(block["iconColor"]) ?? ctx.accent, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
                        }
                        if let title { Text(verbatim: title).font(.title2.weight(.bold)).multilineTextAlignment(.center) }
                        if let subtitle, !subtitle.isEmpty { Text(verbatim: subtitle).font(.subheadline).foregroundStyle(.secondary) }
                    }
                    .frame(maxWidth: .infinity)
                    .accessibilityElement(children: .combine)
                    .listRowBackground(Color.clear)
                }
            }
            let fields = (block["fields"]?.list ?? []).enumerated().filter { _, f in ctx.eval(f.map?["if"]).isNull || ctx.eval(f.map?["if"]).truthy }
            if !fields.isEmpty {
                Section {
                    ForEach(fields, id: \.offset) { _, f in UIDetailField(field: f.map ?? JSONMap(), ctx: ctx) }
                }
            }
            ForEach(ctx.expand(block.children)) { UIListChild(node: $0) }
        }
        .scrollContentBackground(.hidden)
        .background(Palette.bg)
        .environment(\.uiInList, true)
    }
}

struct UIDetailField: View {
    let field: JSONMap
    let ctx: UICtx
    var body: some View {
        let label = ctx.text(field["label"]) ?? "", value = ctx.text(field["value"]) ?? ""
        let tap = UIScreenAction.list(field["onTap"])
        let copyable = field["copyable"].map { ctx.eval($0).truthy } ?? false
        let row = LabeledContent(label) { Text(verbatim: value).multilineTextAlignment(.trailing).textSelection(.enabled) }
        Group {
            if tap.isEmpty { row } else { Button { ctx.fire(tap) } label: { row.contentShape(Rectangle()) }.buttonStyle(.plain) }
        }
        .uiIf(copyable) { $0.contextMenu { Button(t("ios.ui.copy", "Copy"), systemImage: "doc.on.doc") { ctx.screen.copy(value, toast: nil) } } }
    }
}

// MARK: buttons and menus

struct UIButtonBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.uiInList) private var inList
    @Environment(\.uiParentAxis) private var parentAxis
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let label = ctx.text(block, "label") ?? ""
        let style = ctx.text(block, "style") ?? "secondary"
        let icon = ctx.text(block, "icon")
        let iconOnly = ctx.bool(block, "iconOnly", false)
        let size = ctx.text(block, "size") ?? "regular"
        let actions = block.actions("action")
        // asked to fill its place: the button itself is that wide, not a small one in the middle of it
        let grows = parentAxis == .horizontal && (ctx.number(block, "grow") ?? 0) > 0
        let wide = !iconOnly && (ctx.text(block, "width") == "fill" || grows)
        let content = Group {
            if let icon {
                // an icon-only button: one 20-point glyph in a 44 × 44 target, as on the web and Android
                // (a bordered style draws its own padding around it)
                if iconOnly {
                    Image(systemName: UIStyle.symbol(icon)).font(.system(size: 20))
                        .uiIf(style == "plain" || style == "link") { $0.frame(minWidth: Self.target, minHeight: Self.target).contentShape(Rectangle()) }
                } else { Label(label, systemImage: UIStyle.symbol(icon)) }
            } else { Text(verbatim: label) }
        }
        let button = Button(role: style == "destructive" ? .destructive : nil) { ctx.fire(actions, owner: block.id ?? label) } label: {
            content.frame(maxWidth: (inList && !iconOnly) || wide ? .infinity : nil)
        }
        let bg = block["background"] != nil ? ctx.fill(block["background"]) : nil
        Group {
            if inList && bg == nil {
                // in a list or section: a row of its own inside the card, centred tinted text like a List button row
                Button(role: style == "destructive" ? .destructive : nil) { ctx.fire(actions, owner: block.id ?? label) } label: {
                    content.frame(maxWidth: iconOnly ? nil : .infinity).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .fontWeight(style == "primary" ? .semibold : nil)
                .foregroundStyle(style == "destructive" ? Color(.systemRed) : (style == "plain" && !iconOnly ? Color.primary : ctx.accentText))
            } else if let bg {
                // a background replaces the style's fill: the button draws it, in the ink that reads on it
                Button(role: style == "destructive" ? .destructive : nil) { ctx.fire(actions, owner: block.id ?? label) } label: {
                    content
                        .font(size == "small" ? .subheadline.weight(.semibold) : .body.weight(.semibold))
                        .foregroundStyle(ctx.defaultInk)
                        .padding(.horizontal, UIControlMetrics.padding(size == "small" ? .small : (size == "large" ? .large : .regular)))
                        .frame(minHeight: UIControlMetrics.height(size == "small" ? .small : (size == "large" ? .large : .regular)))
                        .frame(maxWidth: (inList && !iconOnly) || wide ? .infinity : nil)
                        .background { UIFillView(fill: bg, accent: ctx.accent).clipShape(Capsule()) }
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
            } else {
            switch style {
            case "primary": button.uiProminent(accent: ctx.accent, ink: ctx.accentInk(scheme))
            // `plain` and `link` are the accent's text, as on the web and Android
            case "plain", "link": button.buttonStyle(.plain).foregroundStyle(ctx.accentText)
            case "destructive": button.buttonStyle(.bordered).tint(Color(.systemRed))
            default: button.buttonStyle(.bordered)
            }
            }
        }
        .controlSize(size == "small" ? .small : (size == "large" ? .large : .regular))
        .tint(style == "destructive" ? Color(.systemRed) : ctx.accent)
        .accessibilityLabel(label)
        .modifier(UIShortcutModifier(keys: ctx.text(block, "shortcut")))
        .uiIf(inList && bg != nil) { $0.listRowBackground(Color.clear) }
    }
}

extension UIButtonBlock {
    /// An icon-only button's target: 44 on a touch screen.
    static let target: CGFloat = 44
}

/// A filled button's measures: 32 / 44 / 52.
enum UIControlMetrics {
    static func height(_ size: ControlSize) -> CGFloat {
        return size == .small ? 32 : (size == .large ? 52 : 44)
    }
    static func padding(_ size: ControlSize) -> CGFloat {
        return size == .small ? 14 : 22
    }
}

struct UIMenuButton: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let label = ctx.text(block, "label") ?? "", icon = ctx.text(block, "icon")
        Menu {
            UIMenuItems(items: block["items"]?.list ?? [], ctx: ctx)
        } label: {
            if let icon {
                if ctx.bool(block, "iconOnly", false) { Image(systemName: UIStyle.symbol(icon)).foregroundStyle(Color(.secondaryLabel)) } else { Label(label, systemImage: UIStyle.symbol(icon)) }
            } else { Text(verbatim: label) }
        }
        .accessibilityLabel(label)
        .tint(ctx.accent)
    }
}

// MARK: tabs, segmented, empty, progress

struct UITabs: View {
    let block: UIBlock
    let ctx: UICtx
    @State private var local: String?
    @Environment(\.uiAccessory) private var accessory
    @Environment(\.uiInSheet) private var inSheet
    @Environment(\.uiTabTitles) private var titles

    var body: some View {
        let tabs = (block["tabs"]?.list ?? []).compactMap(\.map)
        let ids = tabs.map { ctx.text($0["id"]) ?? "" }
        let bind = block["bind"]?.string
        let current = bind.map { Expr.str(ctx.screen.box($0).value) } ?? local ?? ids.first ?? ""
        let selection = Binding<String>(
            get: { ids.contains(current) ? current : (ids.first ?? "") },
            set: { v in if let bind { ctx.screen.setState([(bind, .string(v))], animate: nil) } else { local = v } })
        TabView(selection: selection) {
            ForEach(Array(tabs.enumerated()), id: \.offset) { i, tab in
                Tab(ctx.text(tab["label"]) ?? "", systemImage: UIStyle.symbol(ctx.text(tab["icon"]) ?? "circle"), value: ids[i]) {
                    if let body = tab["body"].flatMap(UIBlock.init) {
                        page(i, body)
                    }
                }
                .badge(ctx.text(tab["badge"]).map { Text(verbatim: $0) })
            }
        }
        .tint(ctx.accent)
        .environment(\.uiTabTitles, nil)
        .onChange(of: selection.wrappedValue, initial: true) { _, id in titles?.current = ids.firstIndex(of: id) ?? 0 }
        .onDisappear { ctx.screen.env.set(tabPage: .some(nil)) }
        // the extension's accessory sits above the tab bar (iOS 26's bottom accessory), not floating over it
        .modifier(UITabAccessory(host: inSheet ? nil : accessory))
    }

    private func page(_ i: Int, _ body: UIBlock) -> some View {
        let title = titles.map { UITabTitle(text: ctx.text(ctx.screen.document?.title) ?? "", tab: i, titles: $0) }
        let nodes = ctx.resolve(body)
        // a page that scrolls starts with the title; over any other it stands still
        let scrolls = nodes.count == 1 && (["list", "settings"].contains(nodes[0].block.type) || (nodes[0].block.type == "scroll" && (ctx.text(nodes[0].block, "axis") ?? "vertical") == "vertical"))
        return UIBlockView(node: UINode(id: "tab-\(i)", block: body, ctx: ctx))
            .environment(\.uiTabTitle, scrolls ? title : nil)
            .uiIf(title != nil && !scrolls) { $0.safeAreaInset(edge: .top, spacing: 0) { title?.view.padding(.horizontal, 16).padding(.bottom, 8) } }
            // a tab's page is the grouped background, as a screen's: cards of `surface` show on it
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Palette.bg.ignoresSafeArea())
            // env.width/height: the page's own space, above the floating tab bar and its accessory (§ 5.6)
            .onGeometryChange(for: UIBodySize.self) { UIBodySize.of($0) } action: { ctx.screen.env.set(tabPage: .some($0)) }
            // the page ends 8 points above the accessory, as on the web and Android
            .uiIf(accessory != nil && !inSheet) { $0.safeAreaPadding(.bottom, 8) }
    }
}

struct UISegmented: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let options = (ctx.prop(block, "options").list ?? []).compactMap(\.map)
        let bind = block["bind"]?.string ?? ""
        let current = Expr.str(ctx.screen.box(bind).value)
        let onChange = block.actions("onChange")
        Picker("", selection: Binding<String>(
            get: { current },
            set: { key in
                let v = options.first { Expr.str($0["value"] ?? .null) == key }?["value"] ?? .string(key)
                ctx.screen.setState([(bind, v)], animate: nil)
                ctx.fire(onChange, locals: ["event": .map(["value": v])])
            })) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, o in
                Text(verbatim: o["label"]?.string ?? "").tag(Expr.str(o["value"] ?? .null))
            }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
    }
}

struct UIEmpty: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        let title = ctx.text(block, "title") ?? "", message = ctx.text(block, "message")
        let button = block["button"]?.map
        ContentUnavailableView {
            Label(title, systemImage: UIStyle.symbol(ctx.text(block, "icon") ?? "circle"))
        } description: {
            if let message { Text(verbatim: message) }
        } actions: {
            if let button { Button(ctx.text(button["label"]) ?? "") { ctx.fire(UIScreenAction.list(button["action"])) }.uiProminent(accent: ctx.accent, ink: ctx.accentInk(scheme)) }
        }
    }
}

struct UIProgressBlock: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let label = ctx.text(block, "label")
        let value = ctx.number(block, "value")
        let bar = ctx.text(block, "style") == "bar"
        Group {
            if let value {
                if bar { ProgressView(value: max(0, min(1, value))) { if let label { Text(verbatim: label) } } } else { ProgressView(value: max(0, min(1, value))).progressViewStyle(.circular) }
            } else if bar {
                ProgressView { if let label { Text(verbatim: label) } }.progressViewStyle(.linear)
            } else {
                ProgressView { if let label { Text(verbatim: label) } }
            }
        }
        .frame(maxWidth: bar ? .infinity : nil)
        .tint(ctx.accent)
    }
}

// MARK: sheets and alerts

struct UISheetBlock: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let presented = ctx.eval(block["presented"]).truthy
        let detents = (block["detents"]?.list ?? []).compactMap(\.string)
        let onDismiss = block.actions("onDismiss")
        Color.clear.frame(width: 0, height: 0).accessibilityHidden(true)
            .sheet(isPresented: Binding(get: { presented }, set: { on in if !on { ctx.fire(onDismiss) } })) {
                NavigationStack {
                    Group {
                        if let b = block.block("body") { UIBlockView(node: UINode(id: "sheet", block: b, ctx: ctx)) }
                    }
                    .navigationTitle(ctx.text(block, "title") ?? "")
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar { UIToolbarContent(items: block["toolbar"]?.list ?? [], ctx: ctx, close: onDismiss) }
                }
                .environment(\.uiInSheet, true)
                .environment(\.uiCtx, ctx)
                .presentationDetents(Set(detents.isEmpty ? [.large] : detents.map { $0 == "medium" ? PresentationDetent.medium : .large }))
            }
    }
}

struct UIAlertBlock: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let presented = ctx.eval(block["presented"]).truthy
        let buttons = (block["buttons"]?.list ?? []).compactMap(\.map)
        let onDismiss = block.actions("onDismiss")
        Color.clear.frame(width: 0, height: 0).accessibilityHidden(true)
            .alert(ctx.text(block, "title") ?? "", isPresented: Binding(get: { presented }, set: { on in if !on { ctx.fire(onDismiss) } })) {
                if buttons.isEmpty { Button(t("ios.ui.ok", "OK")) {} }
                ForEach(Array(buttons.enumerated()), id: \.offset) { _, b in
                    let role = ctx.text(b["role"])
                    Button(ctx.text(b["label"]) ?? "", role: role == "destructive" ? .destructive : (role == "cancel" ? .cancel : nil)) { ctx.fire(UIScreenAction.list(b["action"])) }
                }
            } message: {
                if let m = ctx.text(block, "message") { Text(verbatim: m) }
            }
    }
}

/// A document's or a sheet's toolbar (§ 4.4): primary items trailing, secondary ones in a "…" menu.
struct UIToolbarContent: ToolbarContent {
    let items: [JSON]
    let ctx: UICtx
    var close: [UIScreenAction] = []

    var visible: [JSONMap] {
        items.compactMap(\.map).filter { ctx.eval($0["if"]).isNull || ctx.eval($0["if"]).truthy }
    }

    var body: some ToolbarContent {
        ToolbarItem(placement: .topBarLeading) {
            if !close.isEmpty {
                Button(t("ios.ui.close", "Close")) { ctx.fire(close) }
            }
        }
        ToolbarItemGroup(placement: .topBarTrailing) {
            ForEach(Array(visible.filter { ctx.text($0["placement"]) != "secondary" }.enumerated()), id: \.offset) { _, i in UIToolbarButton(item: i, ctx: ctx) }
            let secondary = visible.filter { ctx.text($0["placement"]) == "secondary" }
            if !secondary.isEmpty {
                Menu {
                    ForEach(Array(secondary.enumerated()), id: \.offset) { _, i in UIToolbarButton(item: i, ctx: ctx, inMenu: true) }
                } label: { Image(systemName: "ellipsis").accessibilityLabel(t("ios.ui.more", "More")) }
            }
        }
    }
}

struct UIToolbarButton: View {
    let item: JSONMap
    let ctx: UICtx
    var inMenu = false
    var body: some View {
        let label = ctx.text(item["label"]) ?? "", icon = ctx.text(item["icon"])
        let disabled = item["disabled"].map { ctx.eval($0).truthy } ?? false
        let badge = item["badge"].flatMap { UIBadge.parse(ctx.eval($0)) }
        // the badge is part of the spoken label: "Inbox, 3"
        let spoken = badge?.spoken.map { "\(label), \($0)" } ?? label
        if let menu = item["menu"]?.list {
            Menu { UIMenuItems(items: menu, ctx: ctx) } label: { if let icon { Image(systemName: UIStyle.symbol(icon)).accessibilityLabel(label) } else { Text(verbatim: label) } }
        } else {
            Button(role: ctx.text(item["role"]) == "destructive" ? .destructive : nil) { ctx.fire(UIScreenAction.list(item["action"]), owner: ctx.text(item["id"])) } label: {
                if let icon {
                    if inMenu { Label(spoken, systemImage: UIStyle.symbol(icon)) } else {
                        Image(systemName: UIStyle.symbol(icon)).accessibilityLabel(spoken)
                            .overlay(alignment: .topTrailing) { if let badge { UIBadgeView(badge: badge).offset(x: 9, y: -7) } }
                    }
                } else { Text(verbatim: spoken) }
            }
            .disabled(disabled)
            .modifier(UIShortcutModifier(keys: ctx.text(item["shortcut"])))
            .uiIf(!inMenu) { $0 }
        }
    }
}

/// A toolbar item's badge: a red capsule with the number, or a dot.
struct UIBadgeView: View {
    let badge: UIBadge
    var body: some View {
        switch badge {
        case .dot:
            Circle().fill(Color(.systemRed)).frame(width: 9, height: 9).accessibilityHidden(true)
        case .text(let s):
            Text(verbatim: s).font(.system(size: 11, weight: .bold).monospacedDigit()).foregroundStyle(.white)
                .padding(.horizontal, 5).frame(minWidth: 16, minHeight: 16)
                .background(Color(.systemRed), in: Capsule())
                .accessibilityHidden(true)
        }
    }
}


extension View {
    /// A `primary` button: `UIProminentButtonStyle`.
    @ViewBuilder func uiProminent(accent: Color, ink: Color) -> some View {
        buttonStyle(UIProminentButtonStyle(accent: accent, ink: ink))
    }
}

/// A filled capsule in the accent, its label in the ink the ink rule picks for it (§ 3: dark above 0.179 luminance), so a light
/// `accent` doesn't carry white text.
struct UIProminentButtonStyle: ButtonStyle {
    let accent: Color
    let ink: Color
    @Environment(\.controlSize) private var size
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(size == .small ? .subheadline.weight(.semibold) : .body.weight(.semibold))
            .foregroundStyle(ink)
            .padding(.horizontal, UIControlMetrics.padding(size))
            .frame(minHeight: UIControlMetrics.height(size))
            .background(accent.opacity(enabled ? (configuration.isPressed ? 0.8 : 1) : 0.35), in: Capsule())
            .contentShape(Capsule())
    }
}

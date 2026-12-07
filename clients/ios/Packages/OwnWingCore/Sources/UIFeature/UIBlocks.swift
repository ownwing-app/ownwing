import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

// MARK: expanding children

/// One block ready to draw: where it sits in its parent, and the names it sees.
struct UINode: Identifiable {
    let id: String
    let block: UIBlock
    let ctx: UICtx
}

extension UICtx {
    /// A parent's children with `repeat`, `if` and `switch` flattened (they are replaced by what they
    /// give, one item = one child, §§ 4.2) and absent blocks (`if` falsy) left out, so they leave no space.
    func expand(_ blocks: [UIBlock], prefix: String = "") -> [UINode] {
        var out: [UINode] = []
        for (i, b) in blocks.enumerated() { expand(b, id: "\(prefix)\(i)", into: &out) }
        return out
    }

    private func expand(_ b: UIBlock, id: String, into out: inout [UINode]) {
        if let cond = b["if"], !eval(cond).truthy { return }
        switch b.type {
        case "repeat":
            guard let tpl = b.block("template") else { return }
            guard let items = eval(b["items"]).list else { return }
            let name = text(b["as"]) ?? "item", idx = text(b["indexAs"]) ?? "index"
            var seen = Set<String>()
            for (i, item) in items.prefix(5000).enumerated() {
                let c = layered([name: item, idx: .number(Double(i))])
                let key = Expr.str(c.eval(b["key"]))
                guard seen.insert(key).inserted else {
                    screen.log("repeat: two items with the key \(key); the second is dropped")
                    continue
                }
                c.expand(tpl, id: "\(id)/\(key)", into: &out)
            }
        case "if":
            let branch = eval(b["cond"]).truthy ? b.block("then") : b.block("else")
            if let branch { expand(branch, id: id + "/if", into: &out) }
        case "switch":
            let v = Expr.str(eval(b["value"]))
            let chosen = b["cases"]?.map?[v].flatMap(UIBlock.init) ?? b.block("default")
            if let chosen { expand(chosen, id: id + "/sw", into: &out) }
        default:
            out.append(UINode(id: id, block: b, ctx: self))
        }
    }

    /// One block that may be a `repeat`/`if`/`switch`: what it gives.
    func resolve(_ b: UIBlock?) -> [UINode] { b.map { expand([$0]) } ?? [] }
}

extension View {
    @ViewBuilder func uiIf<T: View>(_ cond: Bool, _ f: (Self) -> T) -> some View {
        if cond { f(self) } else { self }
    }
}

// MARK: the block

/// Draws one block: its content, then the common properties (§ 4.1).
struct UIBlockView: View {
    let node: UINode
    /// the parent makes this block take all the room on these axes (a stretched stack, a grid cell):
    /// the block itself, so its background and border fill too
    var fill: Axis.Set = []
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        let b = node.block
        content(b, ctx: node.ctx.inked(for: b, scheme: scheme))
            .modifier(UICommon(block: b, ctx: node.ctx, fill: fill))
            .environment(\.uiCtx, node.ctx)
    }

    @ViewBuilder func content(_ b: UIBlock, ctx: UICtx) -> some View {
        switch b.type {
        case "vstack": UIStack(block: b, ctx: ctx, axis: .vertical)
        case "hstack": UIStack(block: b, ctx: ctx, axis: .horizontal)
        case "zstack": UIZStack(block: b, ctx: ctx)
        case "overlay": UIOverlayBlock(block: b, ctx: ctx)
        case "absolute": UIAbsolute(block: b, ctx: ctx)
        case "grid": UIGridBlock(block: b, ctx: ctx)
        case "scroll": UIScrollBlock(block: b, ctx: ctx)
        case "spacer": Spacer(minLength: ctx.space(b["min"]))
        case "divider": UIDivider(block: b, ctx: ctx)
        case "text": UIText(block: b, ctx: ctx)
        case "image": UIImageBlock(block: b, ctx: ctx)
        case "icon": UIIconBlock(block: b, ctx: ctx)
        case "shape": UIShapeBlock(block: b, ctx: ctx)
        case "path": UIPathBlock(block: b, ctx: ctx)
        case "list", "settings": UIList(block: b, ctx: ctx)
        case "section": UISection(block: b, ctx: ctx)
        case "row": UIRow(block: b, ctx: ctx)
        case "detail": UIDetail(block: b, ctx: ctx)
        case "form": UIForm(block: b, ctx: ctx)
        case "field": UIFieldBlock(block: b, ctx: ctx)
        case "button": UIButtonBlock(block: b, ctx: ctx)
        case "menuButton": UIMenuButton(block: b, ctx: ctx)
        case "tabs": UITabs(block: b, ctx: ctx)
        case "segmented": UISegmented(block: b, ctx: ctx)
        case "chart": UIChartBlock(block: b, ctx: ctx)
        case "map": UIMapBlock(block: b, ctx: ctx)
        case "media": UIMediaBlock(block: b, ctx: ctx)
        case "empty": UIEmpty(block: b, ctx: ctx)
        case "sheet": UISheetBlock(block: b, ctx: ctx)
        case "alert": UIAlertBlock(block: b, ctx: ctx)
        case "progress": UIProgressBlock(block: b, ctx: ctx)
        case "timer": UITimerBlock(block: b, ctx: ctx)
        case "document": UIDocumentBlock(block: b, ctx: ctx)
        case "table": UITableBlock(block: b, ctx: ctx)
        case "richtext": UIRichTextBlock(block: b, ctx: ctx)
        case "repeat", "if", "switch":
            // a repeat/if/switch that isn't inside a stack: what it gives, one after another
            ForEach(ctx.resolve(b)) { UIBlockView(node: $0) }
        case "newer": UIPlaceholder()
        default:
            if let fb = b.block("fallback") { UIBlockView(node: UINode(id: "fb", block: fb, ctx: ctx)) } else { UIPlaceholder() }
        }
    }
}

/// An unknown block (§ 13): a `surface2` rounded box that says this needs a newer version.
struct UIPlaceholder: View {
    var body: some View {
        VStack(spacing: 6) {
            Text(t("ios.ui.needs_newer", "This needs a newer version of the app")).font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
            Link(t("ios.ui.update", "Update"), destination: URL(string: "https://apps.apple.com/app/id0")!).font(.subheadline.weight(.semibold))
        }
        .padding(16)
        .frame(maxWidth: .infinity)
        .background(Color(.tertiarySystemFill), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .accessibilityElement(children: .combine)
    }
}

// MARK: common properties

/// The common properties of every block (§ 4.1), in four steps so each stays small.
struct UICommon: ViewModifier {
    let block: UIBlock
    let ctx: UICtx
    var fill: Axis.Set = []

    func body(content: Content) -> some View {
        content
            .modifier(UILayoutMods(block: block, ctx: ctx, fill: fill))
            .modifier(UIPaintMods(block: block, ctx: ctx))
            // a clamped block (`UILayoutMods.clamped`) still takes the row it was offered, outside its background, centred
            .uiIf(UILayoutMods.clamped(block, ctx, fill: fill)) { $0.frame(maxWidth: .infinity) }
            .modifier(UITransformMods(block: block, ctx: ctx))
            .modifier(UIMetaMods(block: block, ctx: ctx))
    }
}

/// padding, sizes, aspect ratio, `alignSelf`
struct UILayoutMods: ViewModifier {
    let block: UIBlock
    let ctx: UICtx
    var fill: Axis.Set = []
    @Environment(\.uiParentAxis) private var parentAxis

    func body(content: Content) -> some View {
        let b = block, c = ctx
        // a gauge's `height` is its diameter: it sizes the arc, and the frame is the arc's bounding box (§ 4.12.4)
        let isGauge = b.type == "chart" && c.text(b, "kind") == "gauge"
        let w = c.size(b, "width"), h = isGauge ? (points: CGFloat?.none, fill: false) : c.size(b, "height")
        let minW = c.size(b, "minWidth"), maxW = c.size(b, "maxWidth")
        let minH = c.size(b, "minHeight"), maxH = c.size(b, "maxHeight")
        let alignSelf = c.text(b, "alignSelf")
        let fillAlignment = UIBlockAlignment.of(b, c)
        let insets = c.insets(b)
        let ratio = b["aspectRatio"] != nil ? c.number(b, "aspectRatio") : nil
        let flexible = minW.points != nil || maxW.points != nil || minH.points != nil || maxH.points != nil || maxW.fill || maxH.fill || minW.fill || minH.fill
        // `grow` in a stack: the block itself takes its share (its background with it), as on the web and Android
        let grows = parentAxis != nil && b["grow"] != nil && (c.eval(b["grow"]).number ?? 0) > 0
        let clamped = Self.clamped(b, c, fill: fill)
        content
            .uiIf(insets != nil) { $0.padding(insets!) }
            .uiIf(clamped) { $0.frame(maxWidth: .infinity, alignment: fillAlignment) }
            .uiIf(flexible) {
                $0.frame(minWidth: minW.points, maxWidth: maxW.fill ? .infinity : maxW.points, minHeight: minH.points, maxHeight: maxH.fill ? .infinity : maxH.points, alignment: fillAlignment)
            }
            .uiIf(w.points != nil || h.points != nil) { $0.frame(width: w.points, height: h.points, alignment: fillAlignment) }
            .uiIf(fill.contains(.horizontal) && w.points == nil && !w.fill && !clamped) { $0.frame(maxWidth: .infinity, alignment: fillAlignment) }
            .uiIf(fill.contains(.vertical) && h.points == nil && !h.fill) { $0.frame(maxHeight: .infinity, alignment: fillAlignment) }
            .uiIf((w.fill && !clamped) || h.fill) { $0.frame(maxWidth: w.fill && !clamped ? .infinity : nil, maxHeight: h.fill ? .infinity : nil, alignment: fillAlignment) }
            .uiIf(grows) { $0.frame(maxWidth: parentAxis == .horizontal ? .infinity : nil, maxHeight: parentAxis == .vertical ? .infinity : nil, alignment: fillAlignment) }
            .uiIf(ratio != nil) { $0.aspectRatio(CGFloat(ratio!), contentMode: .fit) }
            .modifier(UIAlignSelf(alignSelf: alignSelf, axis: parentAxis))
    }
}

extension UILayoutMods {
    /// `width: fill` (or a stretching stack) with a `maxWidth`: the space offered, then at most the maximum, so the block
    /// (its background with it) is never wider than its maximum, as on the web; `UICommon` then centres it in the row.
    /// The Mac's window is the first screen wider than most of them (a timer's 420 pt picker and cards, a readable
    /// column); the iPhone keeps its frames as they are.
    static func clamped(_ b: UIBlock, _ c: UICtx, fill: Axis.Set) -> Bool {
        guard AppleDevice.isMac, b["maxWidth"] != nil, c.size(b, "maxWidth").points != nil else { return false }
        return c.size(b, "width").fill || fill.contains(.horizontal)
    }
}

struct UIAlignSelf: ViewModifier {
    let alignSelf: String?
    let axis: Axis?
    func body(content: Content) -> some View {
        if let alignSelf, let axis {
            if axis == .vertical {
                content.frame(maxWidth: .infinity, alignment: UIStyle.frameAlignment(alignSelf))
            } else {
                content.frame(maxHeight: .infinity, alignment: alignSelf == "start" ? .top : (alignSelf == "end" ? .bottom : .center))
            }
        } else {
            content
        }
    }
}

/// clip, background, border, shadow, in that order (behind the content)
struct UIPaintMods: ViewModifier {
    let block: UIBlock
    let ctx: UICtx

    func body(content: Content) -> some View {
        let b = block, c = ctx
        let radius = c.radius(b["cornerRadius"])
        // a button draws its own background (it replaces the style's fill)
        let bg = b["background"] != nil && b.type != "button" ? c.fill(b["background"]) : nil
        let border = b["border"] != nil ? c.eval(b["border"]) : nil
        let shadow = c.text(b, "shadow")
        let shape = RoundedRectangle(cornerRadius: radius ?? 0, style: .continuous)
        let hasBorder = border?.map != nil
        let borderColor = c.color(border?["color"]) ?? Color(.separator)
        let borderWidth = CGFloat(border?["width"].number ?? 1)
        let blur: CGFloat = shadow == "lg" ? 16 : (shadow == "md" ? 8 : 3)
        let drop: CGFloat = shadow == "lg" ? 8 : (shadow == "md" ? 3 : 1)
        let hasShadow = shadow != nil && shadow != "none"
        content
            .uiIf(c.bool(b, "clip", false)) { $0.clipShape(shape) }
            .uiIf(bg != nil) { $0.uiFillBackground(bg!, accent: c.accent, in: shape) }
            .uiIf(hasBorder) { $0.overlay(shape.strokeBorder(borderColor, lineWidth: borderWidth)) }
            .uiIf(hasShadow) { $0.shadow(color: .black.opacity(0.14), radius: blur, y: drop) }
    }
}

/// opacity, rotation, scale, offset, zIndex; `disabled`
struct UITransformMods: ViewModifier {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.layoutDirection) private var direction

    func body(content: Content) -> some View {
        let b = block, c = ctx
        let opacity = b["opacity"] != nil ? c.number(b, "opacity") : nil
        let disabled = b["disabled"] != nil && c.bool(b, "disabled", false)
        let rotation = b["rotation"] != nil ? c.number(b, "rotation") : nil
        let scale = b["scale"] != nil ? c.number(b, "scale") : nil
        let off = b["offset"] != nil ? c.eval(b["offset"]) : .null
        let z = b["zIndex"] != nil ? c.number(b, "zIndex") : nil
        let control = ["button", "field", "row", "segmented", "menuButton"].contains(b.type)
        let dx = CGFloat(off["x"].number ?? 0) * (direction == .rightToLeft ? -1 : 1), dy = CGFloat(off["y"].number ?? 0)
        content
            .uiIf(opacity != nil) { $0.opacity(opacity!) }
            .uiIf(disabled) { $0.disabled(true).opacity(control ? 1 : 0.4) }
            .uiIf(rotation != nil) { $0.rotationEffect(.degrees(rotation!)) }
            .uiIf(scale != nil) { $0.scaleEffect(CGFloat(scale!)) }
            .uiIf(off.map != nil) { $0.offset(x: dx, y: dy) }
            .uiIf(z != nil) { $0.zIndex(z!) }
    }
}

/// grow, id, gestures, menu, accessibility, transition, `animate`
struct UIMetaMods: ViewModifier {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.uiSpace) private var space
    @Environment(\.uiScrollAxes) private var scrollAxes

    /// `row`, `button` and `menuButton` take their own tap
    private var ownsTap: Bool { ["row", "button", "menuButton"].contains(block.type) }

    func body(content: Content) -> some View {
        let b = block, c = ctx
        let grow = b["grow"] != nil ? c.number(b, "grow") : nil
        let a11y = b["a11y"] != nil ? c.eval(b["a11y"]) : .null
        let anim = b["animate"] != nil ? UIAnimate.animation(c.eval(b["animate"]), reduce: c.screen.reduceMotion) : nil
        let transition = c.text(b, "transition")
        content
            .uiIf(grow != nil) { $0.layoutValue(key: GrowKey.self, value: CGFloat(grow!)) }
            .uiIf(b.id != nil) { $0.id(b.id!) }
            .modifier(UIGestures(block: b, ctx: c, tap: !ownsTap, space: space, scrollAxes: scrollAxes))
            .modifier(UIMenuModifier(block: b, ctx: c))
            .uiIf(a11y.map != nil) { $0.modifier(UIAccessibility(block: b, a11y: a11y, ctx: c)) }
            .uiIf(transition != nil) { $0.transition(UIBlockAlignment.transition(transition)) }
            .uiIf(anim != nil) { $0.animation(anim, value: animationKey(c, b)) }
    }

    /// what `animate` watches: the values the visual properties come from
    func animationKey(_ c: UICtx, _ b: UIBlock) -> [JSON] {
        ["opacity", "offset", "rotation", "scale", "background", "width", "height", "zIndex", "shadow", "fill"].map { c.eval(b[$0]) }
    }
}

@MainActor
enum UIBlockAlignment {
    /// Where a block's content sits in a frame that is wider than it: a text by its `align`, a stack by its own.
    static func of(_ b: UIBlock, _ c: UICtx) -> Alignment {
        switch b.type {
        case "text": return UIStyle.frameAlignment(c.text(b, "align"))
        // a stack's content starts at its top (vstack) or its start (hstack) in a frame larger than it,
        // as on the web and Android: a month cell's day number sits at the top whatever the row's height
        case "vstack":
            switch c.text(b, "align") {
            case "center", "stretch": return .top
            case "end": return .topTrailing
            default: return .topLeading
            }
        case "hstack":
            switch c.text(b, "align") {
            case "top": return .topLeading
            case "bottom": return .bottomLeading
            default: return .leading
            }
        case "zstack", "overlay": return UIStyle.zAlignment(c.text(b, "align"))
        case "richtext", "table", "document": return .leading
        default: return .center
        }
    }

    static func transition(_ s: String?) -> AnyTransition {
        switch s {
        case "scale": return .scale
        case "slide": return .move(edge: .bottom).combined(with: .opacity)
        case "none": return .identity
        default: return .opacity
        }
    }
}

struct UIAccessibility: ViewModifier {
    let block: UIBlock
    let a11y: JSON
    let ctx: UICtx

    func body(content: Content) -> some View {
        let label = a11y["label"].string, hint = a11y["hint"].string, value = a11y["value"].string
        let isStack = ["vstack", "hstack", "zstack", "overlay", "grid"].contains(block.type)
        content
            .uiIf(a11y["hidden"].bool == true) { $0.accessibilityHidden(true) }
            .uiIf(isStack && label != nil) { $0.accessibilityElement(children: .combine) }
            .uiIf(label != nil) { $0.accessibilityLabel(label!) }
            .uiIf(hint != nil) { $0.accessibilityHint(hint!) }
            .uiIf(value != nil) { $0.accessibilityValue(value!) }
            .uiIf(a11y["role"].string == "header") { $0.accessibilityAddTraits(.isHeader) }
            .uiIf(a11y["role"].string == "button" || a11y["role"].string == "toggle") { $0.accessibilityAddTraits(.isButton) }
            .uiIf(a11y["role"].string == "link") { $0.accessibilityAddTraits(.isLink) }
            .uiIf(a11y["role"].string == "image") { $0.accessibilityAddTraits(.isImage) }
            .uiIf(a11y["role"].string == "adjustable") { $0.accessibilityAddTraits(.allowsDirectInteraction) }
    }
}

// MARK: stacks

struct GrowKey: LayoutValueKey { static let defaultValue: CGFloat = 0 }

/// A stack that shares its leftover main-axis space by `grow` ratios (§ 5.1; SwiftUI's own stacks
/// share it equally).
struct FlexStack: Layout {
    var axis: Axis
    var spacing: CGFloat
    /// 0 start, 0.5 centre, 1 end
    var cross: CGFloat
    var stretch: Bool

    private func main(_ s: CGSize) -> CGFloat { axis == .horizontal ? s.width : s.height }
    private func crossLen(_ s: CGSize) -> CGFloat { axis == .horizontal ? s.height : s.width }
    private func size(_ m: CGFloat, _ c: CGFloat) -> CGSize { axis == .horizontal ? CGSize(width: m, height: c) : CGSize(width: c, height: m) }
    private func proposal(_ m: CGFloat?, _ c: CGFloat?) -> ProposedViewSize { axis == .horizontal ? ProposedViewSize(width: m, height: c) : ProposedViewSize(width: c, height: m) }

    struct Plan { var mains: [CGFloat]; var sizes: [CGSize]; var total: CGFloat; var crossMax: CGFloat }

    func plan(_ proposal0: ProposedViewSize, _ subviews: Subviews) -> Plan {
        let avail = axis == .horizontal ? proposal0.width : proposal0.height
        let crossAvail = axis == .horizontal ? proposal0.height : proposal0.width
        let gaps = spacing * CGFloat(max(0, subviews.count - 1))
        var mains = [CGFloat](repeating: 0, count: subviews.count)
        var totalGrow: CGFloat = 0
        var used = gaps
        for (i, s) in subviews.enumerated() {
            let g = s[GrowKey.self]
            if g > 0 { totalGrow += g; continue }
            let sz = s.sizeThatFits(self.proposal(nil, stretch ? crossAvail : crossAvail))
            mains[i] = main(sz)
            used += mains[i]
        }
        if totalGrow > 0 {
            let rest = max(0, (avail ?? used) - used)
            for (i, s) in subviews.enumerated() where s[GrowKey.self] > 0 {
                mains[i] = avail == nil ? main(s.sizeThatFits(self.proposal(nil, crossAvail))) : rest * s[GrowKey.self] / totalGrow
            }
        }
        var sizes: [CGSize] = []
        var crossMax: CGFloat = 0
        for (i, s) in subviews.enumerated() {
            let sz = s.sizeThatFits(self.proposal(mains[i], crossAvail))
            sizes.append(size(mains[i], crossLen(sz)))
            crossMax = max(crossMax, crossLen(sz))
        }
        return Plan(mains: mains, sizes: sizes, total: mains.reduce(0, +) + gaps, crossMax: crossMax)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let p = plan(proposal, subviews)
        let crossAvail = axis == .horizontal ? proposal.height : proposal.width
        let c = stretch ? (crossAvail ?? p.crossMax) : p.crossMax
        let hasGrow = subviews.contains { $0[GrowKey.self] > 0 }
        let m = hasGrow ? (axis == .horizontal ? proposal.width : proposal.height) ?? p.total : p.total
        return size(m, c)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let p = plan(ProposedViewSize(bounds.size), subviews)
        let crossBox = axis == .horizontal ? bounds.height : bounds.width
        var pos = axis == .horizontal ? bounds.minX : bounds.minY
        for (i, s) in subviews.enumerated() {
            let len = stretch ? crossBox : crossLen(p.sizes[i])
            let offset = (crossBox - len) * cross
            let sz = size(p.mains[i], len)
            let origin = axis == .horizontal ? CGPoint(x: pos, y: bounds.minY + offset) : CGPoint(x: bounds.minX + offset, y: pos)
            s.place(at: origin, anchor: .topLeading, proposal: ProposedViewSize(sz))
            pos += p.mains[i] + spacing
        }
    }
}

struct UIStack: View {
    let block: UIBlock
    let ctx: UICtx
    let axis: Axis

    var body: some View {
        let nodes = ctx.expand(block.children)
        let spacing = ctx.space(block["spacing"], 8)
        let align = ctx.text(block, "align") ?? (axis == .vertical ? "start" : "center")
        let stretch = align == "stretch"
        let lazy = ctx.bool(block, "lazy", false)
        let hasGrow = nodes.contains { $0.block["grow"] != nil && ctx.eval($0.block["grow"]).number != nil }
        let items = ForEach(nodes) { n in
            UIBlockView(node: n, fill: stretch ? (axis == .vertical ? .horizontal : .vertical) : [])
        }
        Group {
            if hasGrow {
                FlexStack(axis: axis, spacing: spacing, cross: crossFactor(align), stretch: stretch) { items }
            } else if axis == .vertical {
                if lazy { LazyVStack(alignment: UIStyle.alignment(align), spacing: spacing) { items } } else { VStack(alignment: UIStyle.alignment(align), spacing: spacing) { items } }
            } else {
                if lazy { LazyHStack(alignment: vAlign(align), spacing: spacing) { items } } else { HStack(alignment: vAlign(align), spacing: spacing) { items } }
            }
        }
        .environment(\.uiParentAxis, axis)
    }

    func crossFactor(_ a: String) -> CGFloat {
        switch a {
        case "center": return 0.5
        case "end", "bottom": return 1
        default: return 0
        }
    }

    func vAlign(_ a: String) -> VerticalAlignment {
        switch a {
        case "top": return .top
        case "bottom": return .bottom
        case "baseline": return .firstTextBaseline
        default: return .center
        }
    }
}

struct UIZStack: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        ZStack(alignment: UIStyle.zAlignment(ctx.text(block, "align"))) {
            ForEach(ctx.expand(block.children)) { UIBlockView(node: $0) }
        }
    }
}

struct UIOverlayBlock: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let nodes = ctx.expand(block.children)
        if let first = nodes.first {
            UIBlockView(node: first)
                .overlay(alignment: UIStyle.zAlignment(ctx.text(block, "align"))) {
                    ForEach(Array(nodes.dropFirst())) { UIBlockView(node: $0) }
                }
        }
    }
}

// MARK: absolute

struct UIFrameKey: LayoutValueKey { static let defaultValue: CGRect? = nil }

/// `absolute` (§ 5.3): children at `frame.x, frame.y` from the top-start corner. The root `box` is
/// the size this container gets; its children's frames are evaluated after it is measured.
struct UIAbsolute: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.layoutDirection) private var direction
    @State private var id = UUID().uuidString

    var body: some View {
        let space = "abs-\(id)"
        GeometryReader { geo in
            let c = ctx.layered(["box": .map(["width": .number(Double(geo.size.width)), "height": .number(Double(geo.size.height))])])
            ZStack(alignment: .topLeading) {
                ForEach(c.expand(block.children)) { n in
                    child(n, geo.size)
                }
            }
            .frame(width: geo.size.width, height: geo.size.height, alignment: .topLeading)
        }
        .coordinateSpace(name: space)
        .environment(\.uiSpace, space)
    }

    @ViewBuilder func child(_ n: UINode, _ box: CGSize) -> some View {
        let f = n.ctx.eval(n.block["frame"])
        let x = CGFloat(f["x"].number ?? 0), y = CGFloat(f["y"].number ?? 0)
        let w = f["width"].number.map { CGFloat($0) }, h = f["height"].number.map { CGFloat($0) }
        let anim = n.block["animate"] != nil ? UIAnimate.animation(n.ctx.eval(n.block["animate"]), reduce: n.ctx.screen.reduceMotion) : nil
        let key: [JSON] = anim == nil ? [] : [.number(Double(x)), .number(Double(y)), .number(Double(w ?? 0)), .number(Double(h ?? 0))]
        UIBlockView(node: n)
            .frame(width: w, height: h, alignment: .topLeading)
            .offset(x: direction == .rightToLeft ? -x : x, y: y)
            .animation(anim, value: key)
    }
}

// MARK: grid

struct UIGridBlock: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let nodes = ctx.expand(block.children)
        let spacing = ctx.space(block["spacing"], 8)
        let rowSpacing = block["rowSpacing"] != nil ? ctx.space(block["rowSpacing"], 8) : spacing
        let colsValue = ctx.prop(block, "columns")
        let cells = nodes.map { n in (n, max(1, min(24, ctx.eval(n.block["span"]).int ?? 1))) }
        if colsValue.string == "adaptive" {
            let minW = CGFloat(ctx.number(block, "minColumnWidth") ?? 120)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: minW), spacing: spacing, alignment: .top)], alignment: .leading, spacing: rowSpacing) {
                ForEach(nodes) { UIBlockView(node: $0, fill: .horizontal) }
            }
        } else {
            let cols = max(1, min(24, colsValue.int ?? 2))
            if cells.allSatisfy({ $0.1 == 1 }) {
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(minimum: 0), spacing: spacing, alignment: .top), count: cols), alignment: .leading, spacing: rowSpacing) {
                    ForEach(nodes) { UIBlockView(node: $0, fill: .horizontal) }
                }
            } else {
                // spans: rows are filled in order, a cell takes `span` columns
                let rows = Self.rows(cells, cols)
                Grid(alignment: .topLeading, horizontalSpacing: spacing, verticalSpacing: rowSpacing) {
                    ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                        GridRow {
                            ForEach(row, id: \.0.id) { (n, span) in
                                UIBlockView(node: n, fill: .horizontal).gridCellColumns(span)
                            }
                        }
                    }
                }
            }
        }
    }

    static func rows(_ cells: [(UINode, Int)], _ cols: Int) -> [[(UINode, Int)]] {
        var rows: [[(UINode, Int)]] = [], row: [(UINode, Int)] = [], used = 0
        for (n, s) in cells {
            let span = min(s, cols)
            if used + span > cols { rows.append(row); row = []; used = 0 }
            row.append((n, span)); used += span
        }
        if !row.isEmpty { rows.append(row) }
        return rows
    }
}

// MARK: scroll

struct UIScrollBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @State private var position = ScrollPosition()
    @State private var placed = false

    var body: some View {
        let axisName = ctx.text(block, "axis") ?? "vertical"
        let axes: Axis.Set = axisName == "horizontal" ? .horizontal : (axisName == "both" ? [.horizontal, .vertical] : .vertical)
        let nodes = ctx.expand(block.children)
        let spacing = ctx.space(block["spacing"], 0)
        let lazy = ctx.bool(block, "lazy", false)
        let paged = ctx.bool(block, "paged", false)
        let items = ForEach(nodes) { UIBlockView(node: $0) }
        let refresh = block.actions("onRefresh")
        ScrollViewReader { proxy in
            ScrollView(axes, showsIndicators: ctx.bool(block, "indicators", true)) {
                Group {
                    if axes == .horizontal {
                        if lazy { LazyHStack(spacing: spacing) { items } } else { HStack(spacing: spacing) { items } }
                    } else {
                        if lazy { LazyVStack(alignment: .leading, spacing: spacing) { items } } else { VStack(alignment: .leading, spacing: spacing) { items } }
                    }
                }
                // the Mac: the scroll view takes the window's width (its scroller at the edge) and a narrower column (a
                // readable one, a timer's) sits in its middle, as the web centres it
                .uiIf(AppleDevice.isMac && axes == .vertical) { $0.frame(maxWidth: .infinity) }
                .uiIf(paged) { $0.scrollTargetLayout() }
            }
            .scrollPosition($position)
            .defaultScrollAnchor(UIDev.scrollEnd && axes == .vertical ? .bottom : nil)
            .uiIf(paged) { $0.scrollTargetBehavior(.paging) }
            .uiIf(!refresh.isEmpty) { v in
                v.refreshable { await UIActionRunner(host: ctx.screen).run(refresh, scope: ctx.scope) }
            }
            .task {
                guard !placed else { return }
                placed = true
                let start = ctx.eval(block["start"])
                if let id = start["id"].string { proxy.scrollTo(id, anchor: .top) }
                else if start["x"].number != nil || start["y"].number != nil { position.scrollTo(x: start["x"].number ?? 0, y: start["y"].number ?? 0) }
            }
            .onChange(of: ctx.screen.scrollRequest?.n) {
                guard let r = ctx.screen.scrollRequest else { return }
                let anchor: UnitPoint = r.anchor == "center" ? .center : (r.anchor == "end" ? .bottom : .top)
                if r.animate && !ctx.screen.reduceMotion { withAnimation { proxy.scrollTo(r.id, anchor: anchor) } } else { proxy.scrollTo(r.id, anchor: anchor) }
            }
        }
        .environment(\.uiScrollAxes, axes == [.horizontal, .vertical] ? [.horizontal, .vertical] : (axes == .horizontal ? [.horizontal] : [.vertical]))
    }
}

// MARK: text, icon, image, shape, path

struct UIDivider: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        Rectangle()
            .fill(ctx.color(block["color"]) ?? Color(.separator))
            .frame(height: 0.5)
            .frame(maxWidth: .infinity)
            .padding(.leading, ctx.space(block["inset"]))
            .accessibilityHidden(true)
    }
}

struct UIText: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let s = ctx.text(block, "text") ?? ""
        let align = ctx.text(block, "align") ?? "start"
        let lines = ctx.int(block, "lines")
        let trunc = ctx.text(block, "truncate") ?? "end"
        let weight = UIStyle.weight(ctx.text(block, "weight"))
        let count = block["count"] != nil ? ctx.prop(block, "count") : .null
        let counting = count["value"].number != nil
        let styled: (String) -> Text = { str in
            var text = Text(verbatim: str).font(ctx.font(block))
            if let weight { text = text.fontWeight(weight) }
            if ctx.bool(block, "italic", false) { text = text.italic() }
            if ctx.bool(block, "strike", false) { text = text.strikethrough() }
            if ctx.bool(block, "monospacedDigits", false) || counting { text = text.monospacedDigit() }
            return text
        }
        Group {
            if counting, let value = count["value"].number {
                UICountText(value: value, format: count["format"].map ?? JSONMap(), duration: min(2000, max(0, count["duration"].number ?? 600)), locale: ctx.screen.env.snapshot.locale, screen: ctx.screen, styled: styled)
            } else {
                styled(s)
            }
        }
        .foregroundStyle(ctx.textColor(block["color"]) ?? ctx.defaultInk)
        .multilineTextAlignment(align == "center" ? .center : (align == "end" ? .trailing : .leading))
        .lineLimit(lines)
        .truncationMode(trunc == "start" ? .head : (trunc == "middle" ? .middle : .tail))
        .fixedSize(horizontal: false, vertical: lines == nil)
        .uiIf(align != "start") { $0.frame(maxWidth: .infinity, alignment: align == "center" ? .center : .trailing) }
        .uiIf(ctx.bool(block, "selectable", false)) { $0.textSelection(.enabled) }
    }
}

/// `text.count` (§ 4.12.6): the first value is shown at once; when it changes the number counts from the old to the new over
/// `duration` ms with an ease-out, every frame formatted as `formatNumber(value, format)`. Reduced motion, or a change while the
/// screen is hidden, jumps. VoiceOver reads the final value only.
struct UICountText: View {
    let value: Double
    let format: JSONMap
    let duration: Double
    let locale: String
    let screen: UIScreenModel
    let styled: (String) -> Text
    @State private var from: Double?
    @State private var to: Double?
    @State private var started = Date.distantPast
    @State private var settle: Task<Void, Never>?

    private func text(_ x: Double) -> String { UIFormatting.number(x, options: format, locale: locale) ?? String(x) }

    /// ease-out cubic
    private func shown(at now: Date) -> Double {
        guard let a = from, let b = to, duration > 0 else { return to ?? value }
        let t = min(1, max(0, now.timeIntervalSince(started) * 1000 / duration))
        let e = 1 - pow(1 - t, 3)
        return a + (b - a) * e
    }

    var body: some View {
        let animating = from != nil
        TimelineView(.animation(minimumInterval: 1.0 / 60, paused: !animating)) { tl in
            styled(text(animating ? shown(at: tl.date) : (to ?? value)))
        }
        .accessibilityLabel(text(value))
        .onAppear { if to == nil { to = value } }
        .onChange(of: value) { _, new in
            let current = shown(at: Date())
            settle?.cancel()
            if screen.reduceMotion || !screen.isFront || duration == 0 { from = nil; to = new; return }
            from = current
            to = new
            started = Date()
            settle = Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(duration + 50))
                if !Task.isCancelled { from = nil }
            }
        }
    }
}

struct UIIconBlock: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let label = ctx.text(block, "label")
        let size = ctx.number(block, "size")
        let img = Image(systemName: UIStyle.symbol(ctx.text(block, "name")))
        Group {
            if let size { img.font(.system(size: CGFloat(size), weight: UIStyle.weight(ctx.text(block, "weight")) ?? .regular)) } else { img.font(ctx.font(block).weight(UIStyle.weight(ctx.text(block, "weight")) ?? .regular)) }
        }
        .foregroundStyle(ctx.textColor(block["color"]) ?? ctx.defaultInk)
        .accessibilityLabel(label ?? "")
        .accessibilityHidden(label == nil)
    }
}

struct UIImageBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @State private var origin: URL?
    @State private var headers: [String: String] = [:]

    var body: some View {
        let src = ctx.text(block, "src")
        let url = Self.resolve(src, origin: origin)
        let fit = ctx.text(block, "fit") == "fit"
        let decorative = ctx.bool(block, "decorative", false)
        // same address: the session's headers; another host: none (the token never leaves)
        let same = url.flatMap { u in origin.map { $0.host == u.host } } ?? false
        RemoteImage(url, headers: same ? headers : [:], maxPixel: 1200, contentMode: fit ? .fit : .fill, placeholder: Color(.tertiarySystemFill))
            .overlay { if url == nil, let p = ctx.text(block, "placeholder") { Image(systemName: UIStyle.symbol(p)).foregroundStyle(.secondary) } }
            .accessibilityLabel(ctx.text(block, "alt") ?? "")
            .accessibilityHidden(decorative)
            .accessibilityAddTraits(.isImage)
            .task {
                origin = await ctx.screen.context.transport.origin()
                headers = await ctx.screen.context.transport.imageHeaders()
            }
    }

    static func resolve(_ src: String?, origin: URL?) -> URL? {
        guard let src, !src.isEmpty else { return nil }
        if src.hasPrefix("/"), !src.hasPrefix("//"), let origin { return APIClient.join(origin, src, []) }
        if let u = URL(string: src), u.scheme == "https" { return u }
        return nil
    }
}

struct UIShapeBlock: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let fill = ctx.fill(block["fill"])
        let stroke = ctx.color(block["stroke"])
        let width = CGFloat(ctx.number(block, "strokeWidth") ?? 1)
        let dash = (ctx.prop(block, "dash").list ?? []).compactMap { $0.number.map { CGFloat($0) } }
        let kind = ctx.text(block, "shape") ?? "rect"
        let r = ctx.radius(block["radius"]) ?? 14
        let style = StrokeStyle(lineWidth: width, dash: dash)
        switch kind {
        case "circle": paint(Circle(), fill, stroke, style)
        case "capsule": paint(Capsule(style: .continuous), fill, stroke, style)
        case "rounded": paint(RoundedRectangle(cornerRadius: r, style: .continuous), fill, stroke, style)
        default: paint(Rectangle(), fill, stroke, style)
        }
    }

    @ViewBuilder func paint<S: Shape>(_ s: S, _ fill: UIFill?, _ stroke: Color?, _ style: StrokeStyle) -> some View {
        Color.clear
            .background { if let fill { UIFillView(fill: fill, accent: ctx.accent).clipShape(s) } }
            .overlay { if let stroke { s.stroke(stroke, style: style) } }.accessibilityHidden(true)
    }
}

/// An SVG path (`M L H V C Q Z A`, absolute and relative) scaled to its frame by `viewBox` (§ 4.2). Arcs are cubic Béziers by then
/// (`UIPathData`: SVG 2's endpoint-to-centre conversion, at most 90° a curve).
struct UISVGShape: Shape {
    let d: String
    let box: CGSize

    func path(in rect: CGRect) -> Path {
        var p = Path()
        let sx = box.width > 0 ? rect.width / box.width : 1, sy = box.height > 0 ? rect.height / box.height : 1
        func pt(_ q: UIPathData.Point) -> CGPoint { CGPoint(x: rect.minX + CGFloat(q.x) * sx, y: rect.minY + CGFloat(q.y) * sy) }
        for seg in UIPathData.parse(d) {
            switch seg {
            case .move(let a): p.move(to: pt(a))
            case .line(let a): p.addLine(to: pt(a))
            case .quad(let a, let c): p.addQuadCurve(to: pt(a), control: pt(c))
            case .cubic(let a, let c1, let c2): p.addCurve(to: pt(a), control1: pt(c1), control2: pt(c2))
            case .close: p.closeSubpath()
            }
        }
        return p
    }
}

struct UIPathBlock: View {
    let block: UIBlock
    let ctx: UICtx
    var body: some View {
        let vb = ctx.prop(block, "viewBox").list?.compactMap(\.number) ?? [24, 24]
        let shape = UISVGShape(d: ctx.text(block, "d") ?? "", box: CGSize(width: vb.first ?? 24, height: vb.count > 1 ? vb[1] : 24))
        let fill = ctx.fill(block["fill"]), stroke = ctx.color(block["stroke"])
        Color.clear
            .background { if let fill { UIFillView(fill: fill, accent: ctx.accent).clipShape(shape) } }
            .overlay { if let stroke { shape.stroke(stroke, lineWidth: CGFloat(ctx.number(block, "strokeWidth") ?? 1)) } }
            .aspectRatio(CGSize(width: vb.first ?? 24, height: vb.count > 1 ? vb[1] : 24), contentMode: .fit)
            .accessibilityHidden(true)
    }
}

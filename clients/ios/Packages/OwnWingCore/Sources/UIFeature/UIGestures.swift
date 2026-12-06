import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// `onTap`, `onLongPress`, `onDrag`, `onPinch` (§ 4.6) and what VoiceOver gets instead of a drag.
struct UIGestures: ViewModifier {
    let block: UIBlock
    let ctx: UICtx
    let tap: Bool
    let space: String?
    let scrollAxes: Set<Axis>

    func body(content: Content) -> some View {
        let tapActions = tap ? block.actions("onTap") : []
        let longActions = block.actions("onLongPress")
        let drag = block["onDrag"]?.map
        let pinch = block["onPinch"]?.map
        let coordinate: CoordinateSpace = space.map { .named($0) } ?? .local
        content
            .uiIf(!tapActions.isEmpty) { v in
                v.gesture(SpatialTapGesture(coordinateSpace: coordinate).onEnded { e in
                    ctx.fire(tapActions, locals: ["event": .map(["x": .number(e.location.x), "y": .number(e.location.y)])], owner: nil)
                })
                .accessibilityAddTraits(.isButton)
                .accessibilityAction { ctx.fire(tapActions, locals: ["event": .map(["x": .number(0), "y": .number(0)])]) }
            }
            .uiIf(!longActions.isEmpty) { v in
                v.onLongPressGesture(minimumDuration: 0.5) {
                    ctx.fire(longActions, locals: ["event": .map(["x": .number(0), "y": .number(0)])])
                }
            }
            .uiIf(drag != nil) { v in
                v.modifier(UIDragModifier(block: block, ctx: ctx, spec: drag!, coordinate: coordinate, scrollAxes: scrollAxes))
                    .modifier(UIDragAlternatives(block: block, ctx: ctx, tapActions: block.actions("onTap")))
            }
            .uiIf(pinch != nil) { v in
                v.gesture(MagnifyGesture()
                    .onChanged { m in firePinch(pinch!["change"], m) }
                    .onEnded { m in firePinch(pinch!["end"], m) })
            }
    }

    func firePinch(_ j: JSON?, _ m: MagnifyGesture.Value) {
        let actions = UIScreenAction.list(j)
        guard !actions.isEmpty else { return }
        ctx.screen.fireNow(actions, scope: ctx.scope, locals: ["event": .map(["scale": .number(m.magnification), "x": .number(m.startLocation.x), "y": .number(m.startLocation.y)])])
    }
}

/// A block with `onDrag` also offers its tap and context menu to VoiceOver (§ 9).
struct UIDragAlternatives: ViewModifier {
    let block: UIBlock
    let ctx: UICtx
    let tapActions: [UIScreenAction]
    func body(content: Content) -> some View {
        content.accessibilityAction(named: Text(t("ios.ui.open", "Open"))) { ctx.fire(tapActions, locals: ["event": .map(["x": .number(0), "y": .number(0)])]) }
    }
}

/// A drag. Inside a scroll view on its axis it starts only after a long press, whatever `activation`
/// says: otherwise the screen couldn't scroll (§ 4.6, § 16). `change` runs its `set` actions
/// synchronously so dragged blocks follow the finger.
struct UIDragModifier: ViewModifier {
    let block: UIBlock
    let ctx: UICtx
    let spec: JSONMap
    let coordinate: CoordinateSpace
    let scrollAxes: Set<Axis>
    @State private var began = false
    @GestureState private var live = false

    private var axis: String { spec["axis"]?.string ?? "both" }
    private var minDistance: CGFloat { CGFloat(spec["minDistance"]?.number ?? 8) }
    private var needsLongPress: Bool {
        if spec["activation"]?.string == "longPress" { return true }
        switch axis {
        case "x": return scrollAxes.contains(.horizontal)
        case "y": return scrollAxes.contains(.vertical)
        default: return !scrollAxes.isEmpty
        }
    }

    private func event(_ v: DragGesture.Value, end: Bool) -> [String: JSON] {
        let dx = axis == "y" ? 0 : v.translation.width, dy = axis == "x" ? 0 : v.translation.height
        var m: JSONMap = ["dx": .number(dx), "dy": .number(dy), "x": .number(v.location.x), "y": .number(v.location.y)]
        if end { m["vx"] = .number(axis == "y" ? 0 : v.velocity.width); m["vy"] = .number(axis == "x" ? 0 : v.velocity.height) }
        return ["event": .map(m)]
    }

    private func zero() -> [String: JSON] { ["event": .map(["dx": .number(0), "dy": .number(0), "x": .number(0), "y": .number(0)])] }

    private func run(_ key: String, _ locals: [String: JSON], now: Bool = false) {
        let actions = UIScreenAction.list(spec[key])
        guard !actions.isEmpty else { return }
        if now { ctx.screen.fireNow(actions, scope: ctx.scope, locals: locals) } else { ctx.fire(actions, locals: locals) }
    }

    private func started(_ v: DragGesture.Value?) {
        guard !began else { return }
        began = true
        run("start", v.map { event($0, end: false) } ?? zero(), now: true)
    }

    private func ended(_ v: DragGesture.Value?) {
        guard began else { return }
        began = false
        if let v, abs(v.translation.width) + abs(v.translation.height) > 0 { run("end", event(v, end: true)) } else { run("cancel", zero()) }
    }

    func body(content: Content) -> some View {
        if needsLongPress {
            content.gesture(
                LongPressGesture(minimumDuration: 0.5)
                    .sequenced(before: DragGesture(minimumDistance: 0, coordinateSpace: coordinate))
                    .updating($live) { _, state, _ in state = true }
                    .onChanged { phase in
                        switch phase {
                        case .second(true, let drag):
                            started(drag)
                            if let drag { run("change", event(drag, end: false), now: true) }
                        default: break
                        }
                    }
                    .onEnded { phase in
                        if case .second(true, let drag) = phase { ended(drag) } else { ended(nil) }
                    }
            )
            .onChange(of: live) { _, on in if !on && began { began = false; run("cancel", zero()) } }
        } else {
            content.gesture(
                DragGesture(minimumDistance: minDistance, coordinateSpace: coordinate)
                    .updating($live) { _, state, _ in state = true }
                    .onChanged { v in
                        started(v)
                        run("change", event(v, end: false), now: true)
                    }
                    .onEnded { v in ended(v) }
            )
            .onChange(of: live) { _, on in if !on && began { began = false; run("cancel", zero()) } }
        }
    }
}

/// `menu` on any block: the context menu (§ 4.1).
struct UIMenuModifier: ViewModifier {
    let block: UIBlock
    let ctx: UICtx

    func body(content: Content) -> some View {
        if let items = block["menu"]?.list, !items.isEmpty {
            content.contextMenu { UIMenuItems(items: items, ctx: ctx) }
        } else {
            content
        }
    }
}

/// Menu items (§ 4.4): `{label, icon, role, action, if, disabled}`, `{divider}`, `{label, items}`.
struct UIMenuItems: View {
    let items: [JSON]
    let ctx: UICtx

    var body: some View {
        ForEach(Array(items.enumerated()), id: \.offset) { _, item in
            if let m = item.map, ctx.eval(m["if"]).isNull || ctx.eval(m["if"]).truthy {
                if m["divider"]?.bool == true {
                    Divider()
                } else if let sub = m["items"]?.list {
                    Menu(ctx.text(m["label"]) ?? "") { UIMenuItems(items: sub, ctx: ctx) }
                } else {
                    Button(role: ctx.text(m["role"]) == "destructive" ? .destructive : nil) {
                        ctx.fire(UIScreenAction.list(m["action"]))
                    } label: {
                        if let icon = ctx.text(m["icon"]) { Label(ctx.text(m["label"]) ?? "", systemImage: UIStyle.symbol(icon)) } else { Text(ctx.text(m["label"]) ?? "") }
                    }
                    .disabled(m["disabled"] != nil && ctx.eval(m["disabled"]).truthy)
                    .modifier(UIShortcutModifier(keys: ctx.text(m["shortcut"])))
                }
            }
        }
    }
}

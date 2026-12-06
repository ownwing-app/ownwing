import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// Keyboard shortcuts on the iPhone and iPad (§ 4.4, revision 3): single steps only, as `.keyboardShortcut`, which the hardware
/// keyboard's ⌘ overlay lists. A chord (`"g i"`) is ignored, as is a key SwiftUI has no equivalent of (the function keys).
extension UIShortcut {
    var swiftUIStep: (key: KeyEquivalent, modifiers: EventModifiers)? {
        guard steps.count == 1, let step = steps.first else { return nil }
        let key: KeyEquivalent
        switch step.key {
        case "enter": key = .return
        case "escape": key = .escape
        case "space": key = .space
        case "backspace": key = .delete
        case "delete": key = .deleteForward
        case "up": key = .upArrow
        case "down": key = .downArrow
        case "left": key = .leftArrow
        case "right": key = .rightArrow
        case "slash": key = KeyEquivalent("/")
        case "period": key = KeyEquivalent(".")
        case "comma": key = KeyEquivalent(",")
        default:
            guard step.key.count == 1, let c = step.key.first else { return nil }
            key = KeyEquivalent(c)
        }
        var m: EventModifiers = []
        if step.mod { m.insert(.command) }
        if step.ctrl { m.insert(.control) }
        if step.alt { m.insert(.option) }
        if step.shift { m.insert(.shift) }
        return (key, m)
    }
}

/// `shortcut` on a toolbar item, a menu item or a button.
struct UIShortcutModifier: ViewModifier {
    let keys: String?
    func body(content: Content) -> some View {
        if let keys, case .success(let s) = UIShortcut.parse(keys), let step = s.swiftUIStep {
            content.keyboardShortcut(step.key, modifiers: step.modifiers)
        } else {
            content
        }
    }
}

/// The document's `shortcuts`: actions with no control of their own, as buttons that draw nothing (their `label` is what the
/// ⌘ overlay shows). They fire only while the screen is in front.
struct UIDocShortcuts: ViewModifier {
    let model: UIScreenModel
    let ctx: UICtx

    func body(content: Content) -> some View {
        let shortcuts = model.document?.shortcuts ?? []
        content.background {
            ForEach(Array(shortcuts.enumerated()), id: \.offset) { _, sc in
                if let step = sc.shortcut.swiftUIStep, sc.condition.map({ ctx.eval($0).truthy }) ?? true {
                    Button(sc.label) { ctx.fire(sc.action) }
                        .keyboardShortcut(step.key, modifiers: step.modifiers)
                        .disabled(!model.isFront)
                        .frame(width: 0, height: 0).opacity(0).accessibilityHidden(true)
                }
            }
        }
    }
}

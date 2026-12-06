import Foundation

/// Keyboard shortcuts (packages/contracts/ui/README.md § 4.4, revision 3): an author's string to its canonical form, or why it is
/// refused. Held equal to the TypeScript parser by `shortcuts` in vectors.json.
public struct UIShortcut: Equatable, Sendable {
    public enum Refusal: String, Error, Sendable { case syntax, modifier, key, refused }

    public struct Step: Equatable, Sendable {
        public var mod = false, ctrl = false, alt = false, shift = false
        public var key = ""
    }

    public var canonical: String
    public var steps: [Step]
    /// some step has none of mod, ctrl, alt: it only fires when no text field has focus
    public var bare: Bool

    static let modifiers = ["mod", "ctrl", "alt", "shift"]
    static let keys: Set<String> = {
        var k = Set("abcdefghijklmnopqrstuvwxyz0123456789".map(String.init))
        for i in 1...12 { k.insert("f\(i)") }
        k.formUnion(["enter", "escape", "space", "backspace", "delete", "up", "down", "left", "right", "slash", "period", "comma"])
        return k
    }()
    static let refusedSteps: Set<String> = [
        "mod+c", "mod+v", "mod+x", "mod+z", "mod+shift+z", "mod+y", "mod+a",
        "mod+q", "mod+w", "mod+t", "mod+shift+t", "mod+n", "mod+shift+n", "mod+r", "mod+shift+r", "mod+l", "mod+h", "mod+m", "mod+p", "mod+f", "mod+0",
        "f5", "f11", "f12", "mod+tab", "escape",
    ]
    /// most shortcuts one document's `shortcuts` list may carry
    public static let maxPerDocument = 50

    public static func parse(_ input: String) -> Result<UIShortcut, Refusal> {
        if input.isEmpty { return .failure(.syntax) }
        let raw = input.lowercased().split(separator: " ", omittingEmptySubsequences: false).map(String.init)
        if raw.count > 2 { return .failure(.syntax) }
        var steps: [Step] = [], canon: [String] = []
        for part in raw {
            if part.isEmpty { return .failure(.syntax) }
            var bits = part.split(separator: "+", omittingEmptySubsequences: false).map(String.init)
            if bits.contains(where: \.isEmpty) { return .failure(.syntax) }
            let key = bits.removeLast()
            var have = Step()
            for m in bits {
                guard modifiers.contains(m) else { return .failure(.modifier) }
                switch m {
                case "mod": if have.mod { return .failure(.modifier) }; have.mod = true
                case "ctrl": if have.ctrl { return .failure(.modifier) }; have.ctrl = true
                case "alt": if have.alt { return .failure(.modifier) }; have.alt = true
                default: if have.shift { return .failure(.modifier) }; have.shift = true
                }
            }
            var text: [String] = []
            if have.mod { text.append("mod") }
            if have.ctrl { text.append("ctrl") }
            if have.alt { text.append("alt") }
            if have.shift { text.append("shift") }
            text.append(key)
            let joined = text.joined(separator: "+")
            if refusedSteps.contains(joined) { return .failure(.refused) }
            if !keys.contains(key) { return .failure(.key) }
            have.key = key
            steps.append(have)
            canon.append(joined)
        }
        return .success(UIShortcut(canonical: canon.joined(separator: " "), steps: steps, bare: steps.contains { !$0.mod && !$0.ctrl && !$0.alt }))
    }
}

/// A toolbar item's `badge` (§ 4.4, revision 3): a number above 0 ("99+" from 100), `true` for a dot, or text of at most 3 characters.
public enum UIBadge: Equatable, Sendable {
    case text(String)
    case dot

    public static func parse(_ v: JSON) -> UIBadge? {
        switch v {
        case .number(let n):
            guard n.isFinite, n > 0 else { return nil }
            return .text(n >= 100 ? "99+" : String(Int(n.rounded(.down))))
        case .bool(true): return .dot
        case .string(let s): return !s.isEmpty && s.unicodeScalars.count <= 3 ? .text(s) : nil
        default: return nil
        }
    }

    /// what it adds to the item's spoken label: "Inbox, 3"
    public var spoken: String? { if case .text(let s) = self { return s }; return nil }
}

import Foundation

/// A `tokens` field's logic (packages/contracts/ui/README.md § 4.12.2, revision 3): what typing makes a chip, which chips are valid for the
/// field's `tokenKind`, which `suggestions` match what is typed.
public enum UITokens {
    public static let defaultMaxItems = 100
    public static let limit = 100

    /// `maxItems`: 1–100, default 100.
    public static func maxItems(_ j: JSON?) -> Int {
        guard let n = j?.int else { return defaultMaxItems }
        return min(limit, max(1, n))
    }

    /// Whether this typed character ends a token: Enter and comma always, a space for `email` (and `url`: an address has none).
    public static func isSeparator(_ ch: Character, kind: String) -> Bool {
        ch == "," || ch == "\n" || (ch == " " && (kind == "email" || kind == "url"))
    }

    /// `tokens` with what was typed added: the text, trimmed; empty and duplicate ones dropped; none past `maxItems`.
    public static func adding(_ typed: String, to tokens: [String], maxItems: Int) -> [String] {
        let t = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty, !tokens.contains(t), tokens.count < maxItems else { return tokens }
        return tokens + [t]
    }

    /// Splits pasted or typed text at separators and adds each piece.
    public static func addingAll(_ typed: String, to tokens: [String], kind: String, maxItems: Int) -> [String] {
        var out = tokens
        var piece = ""
        for ch in typed {
            if isSeparator(ch, kind: kind) { out = adding(piece, to: out, maxItems: maxItems); piece = "" } else { piece.append(ch) }
        }
        return adding(piece, to: out, maxItems: maxItems)
    }

    /// The HTML `type=email` rule (the WHATWG "valid email address").
    static func isEmail(_ s: String) -> Bool {
        s.range(of: #"^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$"#, options: .regularExpression) != nil
    }

    /// `https://` or `http://` and a host.
    static func isURL(_ s: String) -> Bool {
        let lower = s.lowercased()
        guard lower.hasPrefix("https://") || lower.hasPrefix("http://") else { return false }
        guard let u = URL(string: s), let host = u.host, !host.isEmpty else { return false }
        return true
    }

    /// Is the token valid for `tokenKind` (`text`, `email`, `url`)? Unknown kinds are `text`.
    public static func isValid(_ token: String, kind: String) -> Bool {
        switch kind {
        case "email": return isEmail(token)
        case "url": return isURL(token)
        default: return true
        }
    }

    /// Case- and accent-insensitive.
    public static func fold(_ s: String) -> String { s.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil) }

    /// The options whose `label` contains what is typed (all of them for empty text), minus the ones already chosen.
    public static func matches(_ typed: String, in options: [(value: String, label: String)], excluding chosen: [String], limit: Int = 8) -> [(value: String, label: String)] {
        let q = fold(typed.trimmingCharacters(in: .whitespaces))
        guard !q.isEmpty else { return [] }
        return Array(options.filter { !chosen.contains($0.value) && fold($0.label).contains(q) }.prefix(limit))
    }
}

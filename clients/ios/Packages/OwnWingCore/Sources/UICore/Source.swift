import Foundation

/// Reading what a data source answered (§ 6.1, § 6.2).
public enum UISource {
    /// `select`: a dotted path into the answer (`items`, `data.items`); nil path: the answer itself.
    public static func select(_ path: String?, in json: JSON) -> JSON {
        guard let path, !path.isEmpty else { return json }
        var cur = json
        for key in path.split(separator: ".") {
            guard case .map(let m) = cur else { return .null }
            cur = m[String(key)] ?? .null
        }
        return cur
    }

    /// A page's items and the cursor of the next one (null or missing: the last page).
    public static func page(_ spec: UISourceSpec, _ answer: JSON) -> (items: [JSON], next: String?) {
        let items = select(spec.pageItems, in: answer).list ?? []
        let c = select(spec.pageNext, in: answer)
        let next: String?
        switch c {
        case .string(let s) where !s.isEmpty: next = s
        case .number: next = Expr.str(c)
        default: next = nil
        }
        return (items, next)
    }
}

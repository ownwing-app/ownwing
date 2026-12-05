import Foundation

/// The `table` block's rules that don't draw (packages/contracts/ui/README.md § 4.9): sorting on the device, header taps,
/// column widths, when the compact template replaces the table, the cell texts and where widths are remembered.
public enum UITable {
    /// below this many points a table with a `compact` template is replaced by it; without one it scrolls sideways
    public static let narrow = 600.0
    public static let minColumnWidth = 80.0
    public static let maxColumnWidth = 2000.0
    public static let maxRememberedWidths = 200

    public static func usesCompact(width: Double, hasCompact: Bool) -> Bool { hasCompact && width < narrow }

    /// `{by, dir}`: a column id or nil for the source order.
    public struct Sort: Equatable, Sendable {
        public var by: String?
        public var descending: Bool
        public init(by: String? = nil, descending: Bool = false) { self.by = by; self.descending = descending }

        public init(_ j: JSON) {
            by = j["by"].string
            descending = j["dir"].string == "desc"
        }

        public var json: JSON {
            .map(["by": by.map(JSON.string) ?? .null, "dir": .string(descending ? "desc" : "asc")])
        }

        /// A tap on a sortable header: not sorted by it → ascending; ascending → descending; descending → the source order.
        public func tapped(_ column: String) -> Sort {
            guard by == column else { return Sort(by: column, descending: false) }
            return descending ? Sort() : Sort(by: column, descending: true)
        }
    }

    /// The row indices in display order for the rows' sort keys: numbers, then strings (by code point), then booleans
    /// (false first), then other values (kept in order), and null **always last**, in both directions; stable.
    public static func order(keys: [JSON], descending: Bool) -> [Int] {
        let dir = descending ? -1 : 1
        return keys.indices.sorted { i, j in
            let p = keys[i], q = keys[j]
            let rp = Expr.rank(p), rq = Expr.rank(q)
            if rp == 4 || rq == 4 { return rp == rq ? i < j : rq == 4 }
            let c = dir * Expr.compareKeys(p, q)
            return c != 0 ? c < 0 : i < j
        }
    }

    /// The widths of the columns: a fixed width (a remembered or dragged one wins), `fill` columns share what is left
    /// equally but never go under their `minWidth`. The sum can exceed `available` (the table then scrolls).
    public static func widths(_ columns: [(fixed: Double?, min: Double)], available: Double, overrides: [Double?]) -> [Double] {
        var out = [Double](repeating: 0, count: columns.count)
        var used = 0.0
        var fills: [Int] = []
        for (i, c) in columns.enumerated() {
            let lo = max(20, c.min)
            if let o = overrides[i] { out[i] = min(maxColumnWidth, max(lo, o)); used += out[i] }
            else if let w = c.fixed { out[i] = min(maxColumnWidth, max(20, w)); used += out[i] }
            else { fills.append(i) }
        }
        if !fills.isEmpty {
            let share = max(0, available - used) / Double(fills.count)
            for i in fills { out[i] = min(maxColumnWidth, max(max(20, columns[i].min), share)) }
        }
        return out
    }

    /// Where a dragged width is kept (per device, per screen): the extension's id, the screen's path without its
    /// query, the table's `id` and the column's `id`.
    public static func widthKey(extensionID: String, screenPath: String, table: String, column: String) -> String {
        let path = screenPath.split(separator: "?", maxSplits: 1, omittingEmptySubsequences: false).first.map(String.init) ?? screenPath
        return "ui.table.\(extensionID)\u{1F}\(path)\u{1F}\(table)\u{1F}\(column)"
    }

    /// The default alignment of a column: the numeric formats end, the rest start.
    public static func defaultAlign(format: String) -> String {
        ["number", "currency", "percent", "duration"].contains(format) ? "end" : "start"
    }

    public static func isNumeric(format: String) -> Bool { defaultAlign(format: format) == "end" }

    /// A cell's text: null is empty, a failing format shows the raw `str(value)` (`failed` says so, for the log).
    public static func cell(_ value: JSON, format: String, options: JSONMap, env: UIEnv) -> (text: String, failed: Bool) {
        if value.isNull { return ("", false) }
        let raw = Expr.str(value)
        func numberOptions(_ style: String?) -> JSONMap {
            var o = JSONMap()
            if let s = style { o["style"] = .string(s) }
            for k in ["decimals", "sign"] { if let v = options[k], !v.isNull { o[k] = v } }
            if style == "currency", let c = options["currency"] { o["currency"] = c }
            return o
        }
        switch format {
        case "number", "currency", "percent":
            guard case .number(let x) = value else { return (raw, true) }
            let style = format == "number" ? nil : format
            if case .text(let t) = UIFormat.number(x, numberOptions(style), locale: env.locale) { return (t, false) }
            return (raw, true)
        case "date", "datetime":
            guard let p = UIDate.parse(value) else { return (raw, true) }
            let fields: UIDate.Fields
            switch p {
            case .date(let f), .local(let f): fields = f
            case .instant(let ms):
                guard let z = UIDate.zone(env.timeZone) else { return (raw, true) }
                fields = UIDate.toZone(ms, z)
            }
            let style = options["dateStyle"]?.string ?? format
            if let t = UIFormat.date(fields, style: style, locale: env.locale, hour12: env.hour12) { return (t, false) }
            return (raw, true)
        case "duration":
            guard case .number(let ms) = value, let t = UIDuration.format(ms, options["durationFormat"]?.string ?? "auto", locale: env.locale) else { return (raw, true) }
            return (t, false)
        default: return (raw, false)
        }
    }
}

/// The `document` block's limits (§ 4.8): what a fetch may bring.
public enum UIDocLimits {
    public static let pdfBytes = 25 << 20
    public static let imageBytes = 10 << 20
    public static let maxPages = 500
    public static let maxZoom = 5.0, minZoom = 0.5
    public static let maxBitmaps = 8
    public static let maxBitmapSide = 4096.0

    public enum Problem: Error, Equatable, Sendable {
        case request(Int)
        case offline
        case wrongType
        case tooLarge(megabytes: Int)
        case tooManyPages
        case passwordProtected
        case corrupt
        /// revision 3: the step-up was cancelled
        case notUnlocked
    }

    public static func limit(kind: String) -> Int { kind == "pdf" ? pdfBytes : imageBytes }

    /// Does the `Content-Type` match the block's `kind`? (`pdf`: application/pdf; `image`: png, jpeg, gif, webp, never SVG.)
    public static func typeMatches(kind: String, contentType: String?) -> Bool {
        let t = (contentType ?? "").split(separator: ";").first.map { $0.trimmingCharacters(in: .whitespaces).lowercased() } ?? ""
        if kind == "pdf" { return t == "application/pdf" }
        return ["image/png", "image/jpeg", "image/gif", "image/webp"].contains(t)
    }

    /// The first thing wrong with an answer, or nil.
    public static func check(kind: String, status: Int, contentType: String?, bytes: Int) -> Problem? {
        if status == 0 { return .offline }
        if !(200..<300).contains(status) { return .request(status) }
        if !typeMatches(kind: kind, contentType: contentType) { return .wrongType }
        if bytes > limit(kind: kind) { return .tooLarge(megabytes: limit(kind: kind) >> 20) }
        return nil
    }

    /// A same-origin fetch only: a redirect to another host is never followed.
    public static func followsRedirect(from: URL, to: URL) -> Bool {
        from.host?.lowercased() == to.host?.lowercased() && from.scheme == to.scheme && from.port == to.port
    }
}

import Foundation

/// Text the person typed, to a number or a duration, and text made safe for a URL (packages/contracts/ui/README.md § 8.4,
/// Parsing; revision 3). Ported from `parseNumberText`, `parseDurationText` and `urlEncodeText` in
/// `packages/sdk/typescript/src/ui/expr.ts`; `parsing` in vectors.json holds them equal.
public enum UIParse {
    /// the span of a JavaScript `Date`
    static let maxMillis = 8.64e15

    /// `parseNumber`'s steps: remove every Unicode space separator, tab, `'` and `’`; remove the grouping separator (the other
    /// one); turn `decimal` into `.`; a leading U+2212 into `-`; then the text must be plain ASCII decimal.
    public static func number(_ text: String, decimal: Character) -> Double? {
        var t = String.UnicodeScalarView()
        for u in text.unicodeScalars {
            if u.properties.generalCategory == .spaceSeparator || u == "\t" || u == "'" || u == "\u{2019}" { continue }
            if u == (decimal == "." ? "," : ".") { continue }
            t.append(u == (decimal == "," ? "," : ".") ? "." : u)
        }
        var s = String(t)
        if s.hasPrefix("\u{2212}") { s = "-" + s.dropFirst() }
        let b = Array(s.utf8)
        var i = 0
        if i < b.count, b[i] == 0x2B || b[i] == 0x2D { i += 1 }
        func digits() -> Int { var n = 0; while i < b.count, b[i] >= 0x30, b[i] <= 0x39 { i += 1; n += 1 }; return n }
        if digits() > 0 {
            if i < b.count, b[i] == 0x2E { i += 1; guard digits() > 0 else { return nil } }
        } else {
            guard i < b.count, b[i] == 0x2E else { return nil }
            i += 1
            guard digits() > 0 else { return nil }
        }
        guard i == b.count, let d = Double(s), d.isFinite else { return nil }
        return d == 0 ? 0 : d
    }

    // MARK: durations

    /// A tiny cursor over ASCII bytes (the grammar has no Unicode in it).
    private struct Cursor {
        let b: [UInt8]
        var i = 0
        init(_ s: String) { b = Array(s.utf8) }
        var done: Bool { i >= b.count }
        var peek: UInt8? { i < b.count ? b[i] : nil }
        mutating func digits() -> String? {
            let start = i
            while i < b.count, b[i] >= 0x30, b[i] <= 0x39 { i += 1 }
            return i > start ? String(decoding: b[start..<i], as: UTF8.self) : nil
        }
        mutating func blanks() { while i < b.count, b[i] == 0x20 || b[i] == 0x09 { i += 1 } }
        mutating func eat(_ c: UInt8) -> Bool { if peek == c { i += 1; return true }; return false }
        /// `m` or `min`, but not the `m` of nothing
        mutating func minutesUnit() -> Bool {
            guard eat(0x6D) else { return false }
            if i + 1 < b.count, b[i] == 0x69, b[i + 1] == 0x6E { i += 2 }
            return true
        }
    }

    /// `parseDuration`'s forms: `H:MM`, `H:MM:SS`, `h`/`m`/`min`/`s` units, the last bare number minutes after `h` and seconds
    /// after `m`, and a bare number of hours with `.` or `,` as its decimal separator. Milliseconds, or nil.
    public static func duration(_ text: String) -> Double? {
        let t = text.trimmingCharacters(in: CharacterSet(charactersIn: " \t")).lowercased()
        guard let ms = durationMillis(t), ms.isFinite, ms <= maxMillis else { return nil }
        return ms
    }

    /// milliseconds of whole hours, minutes and seconds given as digit strings
    private static func hms(_ h: String?, _ m: String?, _ s: String?) -> Double {
        let hours = Double(h ?? "0") ?? 0
        let minutes = Double(m ?? "0") ?? 0
        let seconds = Double(s ?? "0") ?? 0
        let total: Double = hours * 3600 + minutes * 60 + seconds
        return total * 1000
    }

    private static func durationMillis(_ t: String) -> Double? {
        // H:MM and H:MM:SS
        if t.contains(":") {
            let parts = t.split(separator: ":", omittingEmptySubsequences: false).map(String.init)
            func plain(_ s: String, exactly n: Int? = nil) -> Double? {
                guard !s.isEmpty, s.utf8.allSatisfy({ $0 >= 0x30 && $0 <= 0x39 }), n == nil || s.utf8.count == n else { return nil }
                return Double(s)
            }
            if parts.count == 2, let h = plain(parts[0]), let m = plain(parts[1], exactly: 2), m < 60 { return (h * 60 + m) * 60000 }
            if parts.count == 3, let h = plain(parts[0]), let m = plain(parts[1], exactly: 2), let s = plain(parts[2], exactly: 2), m < 60, s < 60 { return ((h * 60 + m) * 60 + s) * 1000 }
            return nil
        }
        // a bare number of hours
        var c = Cursor(t)
        if let whole = c.digits() {
            if c.done { return (Double(whole) ?? 0) * 3600000 }
            if c.peek == 0x2E || c.peek == 0x2C {
                c.i += 1
                if let frac = c.digits(), c.done { return ((Double(whole + "." + frac) ?? 0) * 3600000).rounded(.toNearestOrAwayFromZero) }
                return nil
            }
        }
        // units: [h] [m|min] [s], each a whole number
        func units() -> Double? {
            var c = Cursor(t)
            var h: String?, m: String?, s: String?
            var start = c.i
            if let n = c.digits() { c.blanks(); if c.eat(0x68) { h = n; c.blanks() } else { c.i = start } } else { c.i = start }
            start = c.i
            if let n = c.digits() { c.blanks(); if c.minutesUnit() { m = n; c.blanks() } else { c.i = start } } else { c.i = start }
            start = c.i
            if let n = c.digits() { c.blanks(); if c.eat(0x73) { s = n; c.blanks() } else { c.i = start } } else { c.i = start }
            guard c.done, h != nil || m != nil || s != nil else { return nil }
            return hms(h, m, s)
        }
        if let ms = units() { return ms }
        // `1h30`: hours, then bare minutes
        do {
            var c = Cursor(t)
            var h: String?
            let start = c.i
            if let n = c.digits() { c.blanks(); if c.eat(0x68) { h = n; c.blanks() } else { c.i = start } }
            if let hv = h, let mn = c.digits(), c.done { return hms(hv, mn, nil) }
        }
        // `[Nh] Mm S`: minutes, then bare seconds
        do {
            var c = Cursor(t)
            var h: String?
            var start = c.i
            if let n = c.digits() { c.blanks(); if c.eat(0x68) { h = n; c.blanks() } else { c.i = start } }
            start = c.i
            if let mn = c.digits() {
                c.blanks()
                if c.minutesUnit() {
                    c.blanks()
                    if let sec = c.digits(), c.done { return hms(h, mn, sec) }
                }
            }
        }
        return nil
    }

    // MARK: URL

    /// Percent-encodes every UTF-8 byte except `A–Z a–z 0–9 - . _ ~`, upper-case hex.
    public static func urlEncode(_ text: String) -> String {
        var out = ""
        let hex = Array("0123456789ABCDEF")
        for b in text.utf8 {
            if (b >= 0x30 && b <= 0x39) || (b >= 0x41 && b <= 0x5A) || (b >= 0x61 && b <= 0x7A) || b == 0x2D || b == 0x2E || b == 0x5F || b == 0x7E {
                out.unicodeScalars.append(Unicode.Scalar(b))
            } else {
                out.append("%"); out.append(hex[Int(b >> 4)]); out.append(hex[Int(b & 15)])
            }
        }
        return out
    }
}

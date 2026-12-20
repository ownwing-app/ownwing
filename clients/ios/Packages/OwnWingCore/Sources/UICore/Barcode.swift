import Foundation

/// What a `scanner` block reports (packages/contracts/ui/README.md § 4.13, revision 5): the one rule every renderer
/// applies to what its camera's detector read. The port of `normalizeBarcode` in `@ownwing/sdk/ui` (barcode.ts), held
/// equal by `barcodes` in vectors.json (`UIVectorTests`).
public enum UIBarcode {
    /// Every format a scanner can read, by the name the document uses.
    public static let formats = ["ean13", "ean8", "upca", "upce", "code128", "code39", "code93", "itf", "codabar", "qr", "dataMatrix", "pdf417", "aztec"]
    /// What a scanner reads when the block gives no `formats`: the retail product codes.
    public static let defaultFormats = ["ean13", "ean8", "upca", "upce"]
    /// The longest text a scanner reports (code points); a longer read is dropped.
    public static let maxText = 4096
    /// How long a code must stay out of view before it is reported again (seconds).
    public static let reportAgainAfter: TimeInterval = 1.5

    static let digits: [String: Int] = ["ean13": 13, "ean8": 8, "upca": 12, "upce": 8]

    /// A code read: what `bind` is set to and what `onScan` gets as `event`.
    public struct Scanned: Equatable, Sendable {
        public let code: String
        public let format: String
        public init(code: String, format: String) { self.code = code; self.format = format }
        /// `{code, format}`, the `event` of `onScan`.
        public var event: JSON { .map(["code": .string(code), "format": .string(format)]) }
    }

    /// The block's `formats` as the scanner uses them: the list it gives, else (absent, empty) the product codes.
    public static func wanted(_ formats: [String]?) -> [String] {
        guard let formats, !formats.isEmpty else { return defaultFormats }
        return formats
    }

    static func isASCIIDigits(_ s: String) -> Bool {
        !s.isEmpty && s.unicodeScalars.allSatisfy { $0.value >= 48 && $0.value <= 57 }
    }

    /// The GS1 check digit of `body` (ASCII digits before the check digit): weights 3, 1, 3… from the right.
    public static func gtinCheckDigit(_ body: String) -> Int {
        var sum = 0
        for (i, u) in body.unicodeScalars.reversed().enumerated() {
            sum += Int(u.value - 48) * (i % 2 == 0 ? 3 : 1)
        }
        return (10 - sum % 10) % 10
    }

    /// A UPC-E code (8 digits: number system 0 or 1, six digits, the check digit) written out as its UPC-A, or nil.
    public static func upceToUpca(_ code: String) -> String? {
        let s = Array(code.unicodeScalars).map { Character($0) }
        guard s.count == 8, isASCIIDigits(code), s[0] == "0" || s[0] == "1" else { return nil }
        let n = s[0], d = Array(s[1..<7]), c = s[7], last = d[5]
        let body: [Character]
        switch last {
        case "0", "1", "2": body = [n, d[0], d[1], last, "0", "0", "0", "0", d[2], d[3], d[4]]
        case "3": body = [n, d[0], d[1], d[2], "0", "0", "0", "0", "0", d[3], d[4]]
        case "4": body = [n, d[0], d[1], d[2], d[3], "0", "0", "0", "0", "0", d[4]]
        default: body = [n] + Array(d[0..<5]) + ["0", "0", "0", "0", last]
        }
        return String(body + [c])
    }

    /// Whether a numeric code of this format (`ean13`, `ean8`, `upca`, `upce`) has the right length and check digit.
    public static func checks(_ code: String, format: String) -> Bool {
        guard let length = digits[format], code.unicodeScalars.count == length, isASCIIDigits(code) else { return false }
        guard let full = format == "upce" ? upceToUpca(code) : code else { return false }
        let scalars = Array(full.unicodeScalars)
        let body = String(String.UnicodeScalarView(scalars.dropLast()))
        return gtinCheckDigit(body) == Int(scalars[scalars.count - 1].value - 48)
    }

    /// What the scanner reports for a read: `text` as the detector gave it, `format` by the document's name, `formats`
    /// the block's list (nil or empty: the product codes). Nil when it isn't reported: a format the block doesn't ask
    /// for, a product code with a wrong length or check digit, an empty text or one longer than 4,096 code points. An
    /// EAN-13 starting with 0 is reported as the UPC-A (its last 12 digits) when the block asks for `upca`, and a UPC-A
    /// as the EAN-13 (a 0 in front) when the block asks for `ean13` and not `upca` (Apple's detector never says UPC-A).
    public static func normalize(_ text: String, format: String, formats: [String]? = nil) -> Scanned? {
        let wanted = Set(wanted(formats))
        guard Self.formats.contains(format) else { return nil }
        if digits[format] != nil {
            guard checks(text, format: format) else { return nil }
            if format == "ean13", text.hasPrefix("0"), wanted.contains("upca") { return Scanned(code: String(text.dropFirst()), format: "upca") }
            if format == "upca", !wanted.contains("upca"), wanted.contains("ean13") { return Scanned(code: "0" + text, format: "ean13") }
            return wanted.contains(format) ? Scanned(code: text, format: format) : nil
        }
        guard wanted.contains(format) else { return nil }
        let length = text.unicodeScalars.count
        guard length > 0, length <= maxText else { return nil }
        return Scanned(code: text, format: format)
    }

    /// "Once while it stays in view" (§ 4.13), the web renderer's rule: `last` is the code reported last, `at` when it
    /// was last seen (ms). Per frame, for each normalized code in order: one equal to `last` within 1.5 s of `at` sets
    /// `at` to now and isn't reported; otherwise, when `reporting` and none was chosen yet in this frame, it is chosen.
    /// A chosen code becomes `last` with `at` now and is returned. Detection keeps running while not reporting
    /// (`paused`, `onScan`'s actions running): it only refreshes `at`, and other codes are dropped. Times are injected,
    /// so it is tested on Linux.
    public struct Dedup: Sendable {
        /// the code reported last
        public private(set) var last: String?
        /// when `last` was last seen (ms)
        public private(set) var at: Double = 0

        public init() {}

        /// One detected frame: its normalized codes, the time (ms), whether reads may be reported now. The code to
        /// report, or nil.
        public mutating func frame(_ codes: [Scanned], now: Double, reporting: Bool) -> Scanned? {
            var chosen: Scanned?
            for c in codes {
                if c.code == last, now - at <= UIBarcode.reportAgainAfter * 1000 {
                    at = now
                } else if reporting, chosen == nil {
                    chosen = c
                }
            }
            guard let chosen else { return nil }
            last = chosen.code
            at = now
            return chosen
        }

        /// Forget the last code (the scanner left the screen).
        public mutating func reset() { last = nil; at = 0 }
    }
}

import Foundation

/// A JSON value for the adaptive UI (packages/contracts/ui/README.md § 8.2): numbers are IEEE doubles (never
/// `Decimal`), strings are Unicode scalars, maps keep the order of their keys. Not `Codable`: the
/// order of a map's keys is part of the language (`keys`, `entries`, `str`), and `JSONDecoder` loses it.
public enum JSON: Equatable, Sendable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case list([JSON])
    case map(JSONMap)

    public var isNull: Bool { if case .null = self { return true }; return false }
    public var string: String? { if case .string(let s) = self { return s }; return nil }
    public var number: Double? { if case .number(let n) = self { return n }; return nil }
    public var bool: Bool? { if case .bool(let b) = self { return b }; return nil }
    public var list: [JSON]? { if case .list(let l) = self { return l }; return nil }
    public var map: JSONMap? { if case .map(let m) = self { return m }; return nil }
    /// A whole number, when it is one.
    public var int: Int? {
        guard case .number(let n) = self, n == n.rounded(), abs(n) < 9e15 else { return nil }
        return Int(n)
    }

    public subscript(key: String) -> JSON { map?[key] ?? .null }

    /// `"null"`, `"boolean"`, `"number"`, `"string"`, `"list"` or `"map"`.
    public var typeName: String {
        switch self {
        case .null: return "null"
        case .bool: return "boolean"
        case .number: return "number"
        case .string: return "string"
        case .list: return "list"
        case .map: return "map"
        }
    }

    /// Null, false, 0, "", [] and {} are falsy (§ 8.2).
    public var truthy: Bool {
        switch self {
        case .null: return false
        case .bool(let b): return b
        case .number(let n): return n != 0
        case .string(let s): return !s.isEmpty
        case .list(let l): return !l.isEmpty
        case .map(let m): return !m.isEmpty
        }
    }

    public static func == (a: JSON, b: JSON) -> Bool {
        switch (a, b) {
        case (.null, .null): return true
        case (.bool(let x), .bool(let y)): return x == y
        case (.number(let x), .number(let y)): return x == y
        case (.string(let x), .string(let y)): return x.unicodeScalars.elementsEqual(y.unicodeScalars)
        case (.list(let x), .list(let y)): return x == y
        case (.map(let x), .map(let y)): return x == y
        default: return false
        }
    }
}

/// A map whose keys keep the order they were written in; equality ignores it (§ 8.2).
public struct JSONMap: Equatable, Sendable, ExpressibleByDictionaryLiteral {
    public private(set) var keys: [String]
    private var storage: [String: JSON]

    public init() { keys = []; storage = [:] }
    public init(dictionaryLiteral elements: (String, JSON)...) {
        self.init()
        for (k, v) in elements { self[k] = v }
    }

    /// From a Swift dictionary (keys in sorted order: it has none of its own).
    public init(_ dict: [String: JSON]) {
        self.init()
        for k in dict.keys.sorted() { self[k] = dict[k] }
    }

    public var isEmpty: Bool { keys.isEmpty }
    public var count: Int { keys.count }
    public func has(_ k: String) -> Bool { storage[k] != nil }
    public var values: [JSON] { keys.map { storage[$0]! } }
    public var entries: [(key: String, value: JSON)] { keys.map { ($0, storage[$0]!) } }

    /// nil when the key is absent (a present null is `.null`). Setting nil removes the key.
    public subscript(key: String) -> JSON? {
        get { storage[key] }
        set {
            if let v = newValue {
                if storage[key] == nil { keys.append(key) }
                storage[key] = v
            } else if storage.removeValue(forKey: key) != nil {
                keys.removeAll { $0 == key }
            }
        }
    }

    public static func == (a: JSONMap, b: JSONMap) -> Bool {
        a.storage == b.storage
    }
}

// MARK: parsing

public struct JSONParseError: Error, CustomStringConvertible {
    public let message: String
    public var description: String { message }
}

public extension JSON {
    static func parse(_ data: Data) throws -> JSON {
        var p = Parser(bytes: [UInt8](data))
        let v = try p.value(depth: 0)
        p.skip()
        if p.i != p.bytes.count { throw JSONParseError(message: "extra text after the value") }
        return v
    }

    static func parse(_ text: String) throws -> JSON { try parse(Data(text.utf8)) }

    private struct Parser {
        let bytes: [UInt8]
        var i = 0
        init(bytes: [UInt8]) { self.bytes = bytes }

        mutating func skip() {
            while i < bytes.count, [0x20, 0x09, 0x0A, 0x0D].contains(bytes[i]) { i += 1 }
        }

        mutating func value(depth: Int) throws -> JSON {
            if depth > 200 { throw JSONParseError(message: "nested too deep") }
            skip()
            guard i < bytes.count else { throw JSONParseError(message: "ends too soon") }
            switch bytes[i] {
            case UInt8(ascii: "{"):
                i += 1
                var m = JSONMap()
                skip()
                if i < bytes.count, bytes[i] == UInt8(ascii: "}") { i += 1; return .map(m) }
                while true {
                    skip()
                    guard i < bytes.count, bytes[i] == UInt8(ascii: "\"") else { throw JSONParseError(message: "a key is a string") }
                    let k = try string()
                    skip()
                    guard i < bytes.count, bytes[i] == UInt8(ascii: ":") else { throw JSONParseError(message: "expected :") }
                    i += 1
                    m[k] = try value(depth: depth + 1)
                    skip()
                    guard i < bytes.count else { throw JSONParseError(message: "ends too soon") }
                    if bytes[i] == UInt8(ascii: ",") { i += 1; continue }
                    if bytes[i] == UInt8(ascii: "}") { i += 1; return .map(m) }
                    throw JSONParseError(message: "expected , or }")
                }
            case UInt8(ascii: "["):
                i += 1
                var l: [JSON] = []
                skip()
                if i < bytes.count, bytes[i] == UInt8(ascii: "]") { i += 1; return .list(l) }
                while true {
                    l.append(try value(depth: depth + 1))
                    skip()
                    guard i < bytes.count else { throw JSONParseError(message: "ends too soon") }
                    if bytes[i] == UInt8(ascii: ",") { i += 1; continue }
                    if bytes[i] == UInt8(ascii: "]") { i += 1; return .list(l) }
                    throw JSONParseError(message: "expected , or ]")
                }
            case UInt8(ascii: "\""):
                return .string(try string())
            case UInt8(ascii: "t"): try word("true"); return .bool(true)
            case UInt8(ascii: "f"): try word("false"); return .bool(false)
            case UInt8(ascii: "n"): try word("null"); return .null
            default:
                return try number()
            }
        }

        mutating func word(_ w: String) throws {
            let u = Array(w.utf8)
            guard i + u.count <= bytes.count, Array(bytes[i..<i + u.count]) == u else { throw JSONParseError(message: "unexpected text") }
            i += u.count
        }

        mutating func number() throws -> JSON {
            let start = i
            while i < bytes.count, let c = Optional(bytes[i]), (c >= 0x30 && c <= 0x39) || c == 0x2B || c == 0x2D || c == 0x2E || c == 0x65 || c == 0x45 { i += 1 }
            guard i > start, let s = String(bytes: bytes[start..<i], encoding: .utf8), let d = Double(s), d.isFinite else { throw JSONParseError(message: "not a value") }
            return .number(d == 0 ? 0 : d)
        }

        mutating func hex4() throws -> UInt32 {
            guard i + 4 <= bytes.count, let s = String(bytes: bytes[i..<i + 4], encoding: .utf8), let v = UInt32(s, radix: 16) else { throw JSONParseError(message: "bad \\u escape") }
            i += 4
            return v
        }

        mutating func string() throws -> String {
            i += 1
            var out: [UInt8] = []
            while true {
                guard i < bytes.count else { throw JSONParseError(message: "a string isn't closed") }
                let c = bytes[i]
                i += 1
                if c == UInt8(ascii: "\"") { break }
                if c != UInt8(ascii: "\\") { out.append(c); continue }
                guard i < bytes.count else { throw JSONParseError(message: "a string isn't closed") }
                let e = bytes[i]
                i += 1
                switch e {
                case UInt8(ascii: "n"): out.append(0x0A)
                case UInt8(ascii: "t"): out.append(0x09)
                case UInt8(ascii: "r"): out.append(0x0D)
                case UInt8(ascii: "b"): out.append(0x08)
                case UInt8(ascii: "f"): out.append(0x0C)
                case UInt8(ascii: "u"):
                    var u = try hex4()
                    if (0xD800..<0xDC00).contains(u), i + 6 <= bytes.count, bytes[i] == UInt8(ascii: "\\"), bytes[i + 1] == UInt8(ascii: "u") {
                        let save = i
                        i += 2
                        let lo = try hex4()
                        if (0xDC00..<0xE000).contains(lo) { u = 0x10000 + ((u - 0xD800) << 10) + (lo - 0xDC00) } else { i = save }
                    }
                    out.append(contentsOf: Array(String(Unicode.Scalar(u) ?? "\u{FFFD}").utf8))
                default: out.append(e)  // " \ /
                }
            }
            return String(decoding: out, as: UTF8.self)
        }
    }
}

// MARK: writing

public extension JSON {
    /// Compact JSON, keys in order, numbers as ECMAScript prints them (`str` of a list or map, request bodies).
    func serialized() -> String {
        var out = ""
        write(into: &out)
        return out
    }

    func serializedData() -> Data { Data(serialized().utf8) }

    private func write(into out: inout String) {
        switch self {
        case .null: out += "null"
        case .bool(let b): out += b ? "true" : "false"
        case .number(let n): out += JSON.esNumber(n)
        case .string(let s): JSON.quote(s, into: &out)
        case .list(let l):
            out += "["
            for (i, x) in l.enumerated() { if i > 0 { out += "," }; x.write(into: &out) }
            out += "]"
        case .map(let m):
            out += "{"
            for (i, k) in m.keys.enumerated() {
                if i > 0 { out += "," }
                JSON.quote(k, into: &out)
                out += ":"
                m[k]!.write(into: &out)
            }
            out += "}"
        }
    }

    private static func quote(_ s: String, into out: inout String) {
        out += "\""
        for u in s.unicodeScalars {
            switch u {
            case "\"": out += "\\\""
            case "\\": out += "\\\\"
            case "\n": out += "\\n"
            case "\r": out += "\\r"
            case "\t": out += "\\t"
            case "\u{08}": out += "\\b"
            case "\u{0C}": out += "\\f"
            default:
                if u.value < 0x20 { out += String(format: "\\u%04x", u.value) } else { out.unicodeScalars.append(u) }
            }
        }
        out += "\""
    }

    /// ECMAScript's `Number.prototype.toString`: the shortest digits that round-trip; an exponent
    /// below 1e-6 and from 1e21 (`1e-7`, `1e+21`).
    static func esNumber(_ x: Double) -> String {
        if x == 0 { return "0" }
        let neg = x < 0
        // Swift's description is the shortest round-trip digits too; read its digits and exponent
        var s = "\(abs(x))"
        var exp10 = 0
        if let e = s.firstIndex(where: { $0 == "e" || $0 == "E" }) {
            exp10 = Int(s[s.index(after: e)...]) ?? 0
            s = String(s[..<e])
        }
        var intPart = s, frac = ""
        if let dot = s.firstIndex(of: ".") { intPart = String(s[..<dot]); frac = String(s[s.index(after: dot)...]) }
        var digits = intPart + frac
        var n = intPart.count + exp10  // value = 0.digits × 10^n
        while digits.hasPrefix("0") && digits.count > 1 { digits.removeFirst(); n -= 1 }
        while digits.hasSuffix("0") && digits.count > 1 { digits.removeLast() }
        let k = digits.count
        var r: String
        if k <= n && n <= 21 {
            r = digits + String(repeating: "0", count: n - k)
        } else if 0 < n && n <= 21 {
            let cut = digits.index(digits.startIndex, offsetBy: n)
            r = digits[..<cut] + "." + digits[cut...]
        } else if -6 < n && n <= 0 {
            r = "0." + String(repeating: "0", count: -n) + digits
        } else {
            let e = n - 1
            let sign = e < 0 ? "-" : "+"
            if k == 1 { r = digits + "e" + sign + String(abs(e)) } else {
                r = String(digits.first!) + "." + digits.dropFirst() + "e" + sign + String(abs(e))
            }
        }
        return neg ? "-" + r : r
    }
}

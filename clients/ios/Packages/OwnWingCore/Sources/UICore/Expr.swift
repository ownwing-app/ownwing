import Foundation

/// The adaptive UI's expression language (packages/contracts/ui/README.md § 8): a closed, side-effect-free
/// language over JSON values. Parsed once (cached), evaluated many times; a runtime error gives null
/// and a warning, never a crash. Held equal to the TypeScript and Kotlin evaluators by
/// `packages/contracts/ui/vectors.json`.

public struct UIWarning: Equatable, Sendable, CustomStringConvertible {
    /// `parse`, `name`, `type`, `math`, `range`, `date` or `budget` (§ 8.5)
    public let code: String
    public let message: String
    public var description: String { "\(code): \(message)" }
}

/// The person and device an expression runs for (§ 8.3 `env`).
public struct UIEnv: Sendable {
    public var locale: String
    public var timeZone: String
    /// the current instant, fixed for one pass over the screen
    public var now: String
    /// ISO weekday the person's week starts on (1 Monday … 7 Sunday)
    public var firstWeekday: Int?
    /// the device's 12/24-hour choice when it overrides the locale's
    public var hour12: Bool?
    /// the locale's decimal separator, "." or "," (`parseNumber`'s default; revision 3)
    public var decimal: String
    /// the whole `env` root as the expressions read it
    public private(set) var value: JSON

    public init(_ json: JSON) {
        value = json
        locale = json["locale"].string ?? "en-US"
        timeZone = json["timeZone"].string ?? "UTC"
        now = json["now"].string ?? "1970-01-01T00:00:00Z"
        firstWeekday = json["firstWeekday"].int
        hour12 = json["hour12"].bool
        decimal = json["decimal"].string ?? "."
    }

    public init(locale: String, timeZone: String, now: String, firstWeekday: Int? = nil, hour12: Bool? = nil, extra: JSONMap = JSONMap()) {
        var m: JSONMap = ["locale": .string(locale), "timeZone": .string(timeZone), "now": .string(now)]
        if let f = firstWeekday { m["firstWeekday"] = .number(Double(f)) }
        if let h = hour12 { m["hour12"] = .bool(h) }
        for (k, v) in extra.entries { m[k] = v }
        self.init(.map(m))
    }

    /// The same environment with another instant (the renderer advances it each minute).
    public func with(now: String) -> UIEnv {
        var m = value.map ?? JSONMap()
        m["now"] = .string(now)
        return UIEnv(.map(m))
    }

    public func with(_ key: String, _ v: JSON) -> UIEnv {
        var m = value.map ?? JSONMap()
        m[key] = v
        return UIEnv(.map(m))
    }
}

/// The roots an expression reads (`state`, `data`, `item`, …).
public protocol ExprScope {
    /// The root's value; nil: nothing by that name here (a `name` warning).
    func value(of root: String) -> JSON?
    /// `root.key` directly, so a scope that tracks reads can track the key, not the whole root.
    /// nil: not specialised; the evaluator reads `value(of:)` and takes the key from it.
    func member(_ root: String, _ key: String) -> JSON?
    /// An expression read something the scope can't see through `value(of:)`: `"now"` (a helper that
    /// reads `env.now`) or `"env"` (the whole root), so a renderer can track it.
    func didRead(_ what: String)
}

public extension ExprScope {
    func member(_ root: String, _ key: String) -> JSON? { nil }
    func didRead(_ what: String) {}
}

/// A scope made of a dictionary (tests, one-off evaluations).
public struct DictScope: ExprScope {
    public var roots: [String: JSON]
    public init(_ roots: [String: JSON]) { self.roots = roots }
    public func value(of root: String) -> JSON? { roots[root] }
}

/// A scope that adds names to another (a `repeat`'s `item`, a lambda's parameters).
public struct LayeredScope: ExprScope {
    public let names: [String: JSON]
    public let parent: ExprScope
    public init(_ names: [String: JSON], over parent: ExprScope) { self.names = names; self.parent = parent }
    public func value(of root: String) -> JSON? { names[root] ?? parent.value(of: root) }
    public func member(_ root: String, _ key: String) -> JSON? {
        if names[root] != nil { return nil }
        return parent.member(root, key)
    }
    public func didRead(_ what: String) { parent.didRead(what) }
}

public struct ExprResult: Sendable {
    public let value: JSON
    public let warnings: [UIWarning]
}

public struct ExprParseError: Error, CustomStringConvertible {
    public let message: String
    public var description: String { message }
}

public enum Expr {
    public static let maxSource = 4000
    public static let maxDepth = 64
    public static let defaultBudget = 10_000
    public static let maxItems = 10_000
    public static let maxString = 100_000

    /// A parsed expression (the source without its leading `=`).
    public final class Parsed: @unchecked Sendable {
        public let source: String
        let root: Node
        init(source: String, root: Node) { self.source = source; self.root = root }
    }

    indirect enum Node {
        case lit(JSON)
        case name(String)
        case member(Node, String)
        case index(Node, Node)
        case call(String, [Node])
        case lambda([String], Node)
        case list([Node])
        case map([(String, Node)])
        case neg(Node)
        case not(Node)
        case bin(String, Node, Node)
    }

    private static let cacheLock = NSLock()
    nonisolated(unsafe) private static var cache: [String: Parsed] = [:]

    public static func parse(_ src: String) throws -> Parsed {
        cacheLock.lock()
        if let hit = cache[src] { cacheLock.unlock(); return hit }
        cacheLock.unlock()
        if src.unicodeScalars.count > maxSource { throw ExprParseError(message: "longer than \(maxSource) characters") }
        var p = Parser(toks: try lex(src))
        let root = try p.expression()
        guard case .end = p.peek else { throw ExprParseError(message: "an unexpected \(p.peekText)") }
        let parsed = Parsed(source: src, root: root)
        cacheLock.lock(); defer { cacheLock.unlock() }
        if cache.count > 5000 { cache.removeAll() }
        cache[src] = parsed
        return parsed
    }

    public static func evaluate(_ src: String, scope: ExprScope, env: UIEnv, budget: Int = defaultBudget) -> ExprResult {
        guard let parsed = try? parse(src) else {
            let why: String
            do { _ = try parse(src); why = "" } catch { why = "\(error)" }
            return ExprResult(value: .null, warnings: [UIWarning(code: "parse", message: "doesn't parse: \(why)")])
        }
        return evaluate(parsed, scope: scope, env: env, budget: budget)
    }

    public static func evaluate(_ parsed: Parsed, scope: ExprScope, env: UIEnv, budget: Int = defaultBudget) -> ExprResult {
        let r = Run(scope: scope, env: env, budget: budget)
        do {
            let v = try r.ev(parsed.root)
            return ExprResult(value: v, warnings: r.warnings)
        } catch {
            return ExprResult(value: .null, warnings: r.warnings)
        }
    }

    /// Whether an expression parses (a document is refused otherwise): nil, or why not.
    public static func parseError(_ src: String) -> String? {
        do { _ = try parse(src); return nil } catch { return "\(error)" }
    }

    // MARK: lexer

    enum Tok: Equatable {
        case num(Double), str(String), id(String), op(String), end
    }

    private static let ops = ["=>", "==", "!=", "<=", ">=", "??", "&&", "||", "<", ">", "+", "-", "*", "/", "%", "(", ")", "[", "]", "{", "}", ",", ".", ":", "!"]

    private static func isDigit(_ u: Unicode.Scalar) -> Bool { u.value >= 0x30 && u.value <= 0x39 }
    private static func isIdStart(_ u: Unicode.Scalar) -> Bool { (u.value >= 0x41 && u.value <= 0x5A) || (u.value >= 0x61 && u.value <= 0x7A) || u == "_" }

    static func lex(_ src: String) throws -> [Tok] {
        let s = Array(src.unicodeScalars)
        var out: [Tok] = []
        var i = 0
        func at(_ k: Int) -> Unicode.Scalar? { k < s.count ? s[k] : nil }
        while i < s.count {
            let c = s[i]
            if c == " " || c == "\t" || c == "\n" || c == "\r" { i += 1; continue }
            if isDigit(c) {
                var j = i
                while let d = at(j), isDigit(d) { j += 1 }
                if at(j) == ".", let d = at(j + 1), isDigit(d) {
                    j += 1
                    while let d = at(j), isDigit(d) { j += 1 }
                }
                if let e = at(j), e == "e" || e == "E" {
                    var k = j + 1
                    if let sg = at(k), sg == "+" || sg == "-" { k += 1 }
                    if let d = at(k), isDigit(d) {
                        while let d = at(k), isDigit(d) { k += 1 }
                        j = k
                    }
                }
                if let n = at(j), isIdStart(n) { throw ExprParseError(message: "a number runs into a name") }
                var text = ""
                text.unicodeScalars.append(contentsOf: s[i..<j])
                out.append(.num(Double(text) ?? 0))
                i = j
                continue
            }
            if c == "\"" || c == "'" {
                var str = String.UnicodeScalarView()
                var units: [UInt16] = []
                func flush() {
                    if !units.isEmpty {
                        str.append(contentsOf: String(decoding: units, as: UTF16.self).unicodeScalars)
                        units = []
                    }
                }
                i += 1
                while true {
                    guard i < s.count else { throw ExprParseError(message: "a string isn't closed") }
                    let ch = s[i]
                    if ch == c { i += 1; break }
                    if ch == "\n" { throw ExprParseError(message: "a string runs past the line") }
                    if ch == "\\" {
                        let e = at(i + 1)
                        let simple: [Unicode.Scalar: Unicode.Scalar] = ["\\": "\\", "'": "'", "\"": "\"", "n": "\n", "t": "\t", "r": "\r"]
                        if let e, let m = simple[e] {
                            flush(); str.append(m); i += 2
                        } else if e == "u", i + 6 <= s.count, let v = UInt16(String(String.UnicodeScalarView(s[i + 2..<i + 6])), radix: 16), s[i + 2..<i + 6].allSatisfy({ $0.properties.isASCIIHexDigit }) {
                            units.append(v)  // UTF-16 units, so a surrogate pair joins
                            i += 6
                        } else { throw ExprParseError(message: "an unknown escape") }
                        continue
                    }
                    flush()
                    str.append(ch)
                    i += 1
                }
                flush()
                out.append(.str(String(str)))
                continue
            }
            if isIdStart(c) {
                var j = i
                while let d = at(j), isIdStart(d) || isDigit(d) { j += 1 }
                out.append(.id(String(String.UnicodeScalarView(s[i..<j]))))
                i = j
                continue
            }
            var matched: String?
            for o in ops {
                let u = Array(o.unicodeScalars)
                if i + u.count <= s.count, Array(s[i..<i + u.count]) == u { matched = o; break }
            }
            guard let op = matched else { throw ExprParseError(message: "an unexpected \"\(String(Character(c)))\"") }
            out.append(.op(op))
            i += op.unicodeScalars.count
        }
        out.append(.end)
        return out
    }

    // MARK: parser

    static let keywords: Set<String> = ["true", "false", "null", "and", "or", "not"]

    struct Parser {
        var toks: [Tok]
        var p = 0
        var depth = 0
        init(toks: [Tok]) { self.toks = toks }

        var peek: Tok { toks[p] }
        var peekText: String {
            switch peek {
            case .num(let n): return JSON.esNumber(n)
            case .str(let s): return "\"\(s)\""
            case .id(let s), .op(let s): return s
            case .end: return "end"
            }
        }
        func isOp(_ v: String) -> Bool { if case .op(let o) = peek, o == v { return true }; return false }
        func isWord(_ v: String) -> Bool { if case .id(let o) = peek, o == v { return true }; return false }
        mutating func expect(_ v: String) throws {
            guard isOp(v) else { throw ExprParseError(message: "expected \(v)") }
            p += 1
        }
        mutating func enter() throws {
            depth += 1
            if depth > Expr.maxDepth { throw ExprParseError(message: "nested deeper than \(Expr.maxDepth)") }
        }

        mutating func expression() throws -> Node {
            try enter()
            let n = try coalesce()
            depth -= 1
            return n
        }
        mutating func coalesce() throws -> Node {
            var l = try or()
            while isOp("??") { p += 1; l = .bin("??", l, try or()) }
            return l
        }
        mutating func or() throws -> Node {
            var l = try and()
            while isWord("or") || isOp("||") { p += 1; l = .bin("or", l, try and()) }
            return l
        }
        mutating func and() throws -> Node {
            var l = try not()
            while isWord("and") || isOp("&&") { p += 1; l = .bin("and", l, try not()) }
            return l
        }
        mutating func not() throws -> Node {
            if isWord("not") || isOp("!") {
                p += 1
                try enter()
                let x = try not()
                depth -= 1
                return .not(x)
            }
            return try comparison()
        }
        static let cmp: Set<String> = ["==", "!=", "<", "<=", ">", ">="]
        mutating func comparison() throws -> Node {
            let l = try additive()
            if case .op(let o) = peek, Parser.cmp.contains(o) {
                p += 1
                let r = try additive()
                if case .op(let u) = peek, Parser.cmp.contains(u) { throw ExprParseError(message: "comparisons don't chain: use and") }
                return .bin(o, l, r)
            }
            return l
        }
        mutating func additive() throws -> Node {
            var l = try multiplicative()
            while isOp("+") || isOp("-") {
                guard case .op(let o) = peek else { break }
                p += 1
                l = .bin(o, l, try multiplicative())
            }
            return l
        }
        mutating func multiplicative() throws -> Node {
            var l = try unary()
            while isOp("*") || isOp("/") || isOp("%") {
                guard case .op(let o) = peek else { break }
                p += 1
                l = .bin(o, l, try unary())
            }
            return l
        }
        mutating func unary() throws -> Node {
            if isOp("-") {
                p += 1
                try enter()
                let x = try unary()
                depth -= 1
                if case .lit(.number(let n)) = x { return .lit(.number(n == 0 ? 0 : -n)) }
                return .neg(x)
            }
            return try postfix()
        }
        mutating func postfix() throws -> Node {
            var n = try primary()
            while true {
                if isOp(".") {
                    p += 1
                    guard case .id(let name) = peek else { throw ExprParseError(message: "expected a name after .") }
                    p += 1
                    n = .member(n, name)
                } else if isOp("[") {
                    p += 1
                    let i = try expression()
                    try expect("]")
                    n = .index(n, i)
                } else if isOp("(") {
                    throw ExprParseError(message: "only a helper's name can be called")
                } else { return n }
            }
        }
        mutating func lambdaAhead() -> [String]? {
            if case .id(let t) = peek, !keywords.contains(t), case .op("=>") = toks[p + 1] {
                p += 2
                return [t]
            }
            if isOp("(") {
                var q = p + 1
                var params: [String] = []
                while true {
                    guard case .id(let a) = toks[q], !keywords.contains(a) else { return nil }
                    params.append(a)
                    if case .op(",") = toks[q + 1] { q += 2; continue }
                    if case .op(")") = toks[q + 1], case .op("=>") = toks[q + 2] {
                        p = q + 3
                        return params
                    }
                    return nil
                }
            }
            return nil
        }
        mutating func call(_ f: String) throws -> Node {
            guard let spec = Expr.specs[f] else { throw ExprParseError(message: "no helper named \(f)") }
            var args: [Node] = []
            if !isOp(")") {
                while true {
                    let pos = args.count
                    if let params = lambdaAhead() {
                        if !spec.fn.contains(pos) { throw ExprParseError(message: "\(f) takes no function in place \(pos + 1)") }
                        if params.count > 2 { throw ExprParseError(message: "a function takes one or two names") }
                        for n in params {
                            guard let f = n.unicodeScalars.first, (f.value >= 0x61 && f.value <= 0x7A) || f == "_" else { throw ExprParseError(message: "a function's names start with a small letter") }
                        }
                        let b = try expression()
                        args.append(.lambda(params, b))
                    } else {
                        if spec.fn.contains(pos) { throw ExprParseError(message: "\(f) takes a function in place \(pos + 1) (x => …)") }
                        args.append(try expression())
                    }
                    if isOp(",") { p += 1; continue }
                    break
                }
            }
            try expect(")")
            if args.count < spec.min || args.count > spec.max { throw ExprParseError(message: "\(f) takes \(spec.min == spec.max ? "\(spec.min)" : "\(spec.min) to \(spec.max == Int.max ? "any number of" : "\(spec.max)")") values") }
            return .call(f, args)
        }
        mutating func primary() throws -> Node {
            switch peek {
            case .num(let n): p += 1; return .lit(.number(n))
            case .str(let s): p += 1; return .lit(.string(s))
            case .id(let t):
                p += 1
                if t == "true" { return .lit(.bool(true)) }
                if t == "false" { return .lit(.bool(false)) }
                if t == "null" { return .lit(.null) }
                if keywords.contains(t) { throw ExprParseError(message: "\(t) where a value goes") }
                if isOp("(") { p += 1; return try call(t) }
                return .name(t)
            case .op("("):
                p += 1
                let n = try expression()
                try expect(")")
                return n
            case .op("["):
                p += 1
                var e: [Node] = []
                while !isOp("]") {
                    e.append(try expression())
                    if !isOp(",") { break }
                    p += 1
                }
                try expect("]")
                return .list(e)
            case .op("{"):
                p += 1
                var e: [(String, Node)] = []
                while !isOp("}") {
                    let key: String
                    switch peek {
                    case .id(let k), .str(let k): key = k
                    default: throw ExprParseError(message: "a key is a name or a string")
                    }
                    p += 1
                    try expect(":")
                    if e.contains(where: { $0.0 == key }) { throw ExprParseError(message: "the key \(key) twice") }
                    e.append((key, try expression()))
                    if !isOp(",") { break }
                    p += 1
                }
                try expect("}")
                return .map(e)
            case .end: throw ExprParseError(message: "the expression ends too soon")
            default: throw ExprParseError(message: "an unexpected \(peekText)")
            }
        }
    }

    // MARK: helper table (names, argument counts, where a function goes)

    struct Spec {
        let min: Int, max: Int, fn: [Int]
        init(_ min: Int, _ max: Int, fn: [Int] = []) { self.min = min; self.max = max; self.fn = fn }
    }

    static let specs: [String: Spec] = {
        var s: [String: Spec] = [:]
        func add(_ names: [String], _ min: Int, _ max: Int, fn: [Int] = []) { for n in names { s[n] = Spec(min, max, fn: fn) } }
        add(["if"], 2, 3)
        add(["coalesce"], 1, Int.max)
        add(["type", "isEmpty", "bool", "str", "num", "abs", "floor", "ceil", "trunc", "len", "upper", "lower", "trim", "first", "last", "reverse", "unique", "flatten", "keys", "values", "entries"], 1, 1)
        add(["round", "range"], 1, 3)
        s["round"] = Spec(1, 2)
        add(["pow", "contains", "startsWith", "endsWith", "split", "indexOf", "remove", "removeAt", "append"], 2, 2)
        add(["min", "max"], 1, Int.max)
        add(["clamp", "replace", "setAt", "set"], 3, 3)
        add(["sum", "avg"], 1, 2, fn: [1])
        add(["fixed"], 2, 2)
        add(["padStart"], 2, 3)
        add(["join"], 1, 2)
        add(["slice"], 2, 3)
        add(["filter", "map", "find", "findIndex", "some", "every", "groupBy"], 2, 2, fn: [1])
        add(["count"], 1, 2, fn: [1])
        add(["sort"], 1, 3, fn: [1])
        add(["get"], 2, 3)
        add(["merge"], 1, Int.max)
        add(["now", "today"], 0, 0)
        add(["date", "instant", "toLocal", "year", "month", "day", "weekday", "hour", "minute", "minutes", "week", "daysInMonth", "startOfMonth", "endOfMonth"], 1, 1)
        add(["startOfWeek", "monthGrid"], 1, 2)
        add(["days", "addDays", "addMonths", "addMinutes", "diffDays", "diffMinutes", "compareDates", "sameDay", "at"], 2, 2)
        add(["formatDate", "formatNumber"], 1, 2)
        add(["formatRelative", "durationSince"], 1, 1)
        add(["formatDuration"], 1, 2)
        add(["sqrt", "sin", "cos", "parseDuration", "urlEncode"], 1, 1)
        add(["atan2"], 2, 2)
        add(["pi"], 0, 0)
        add(["parseNumber"], 1, 2)
        return s
    }()

    public static var helperNames: [String] { Array(specs.keys).sorted() }

    // MARK: evaluation

    struct Abort: Error {}

    typealias Fn = (JSON, Int) throws -> JSON

    final class Run {
        let scope: ExprScope
        let env: UIEnv
        let budget: Int
        var warnings: [UIWarning] = []
        var steps = 0
        var locals: [[String: JSON]] = []

        init(scope: ExprScope, env: UIEnv, budget: Int) { self.scope = scope; self.env = env; self.budget = budget }

        @discardableResult func warn(_ code: String, _ message: String) -> JSON {
            warnings.append(UIWarning(code: code, message: message))
            return .null
        }

        func step(_ n: Int = 1) throws {
            steps += n
            if steps > budget {
                warnings.append(UIWarning(code: "budget", message: "more than \(budget) steps"))
                throw Abort()
            }
        }

        func num(_ v: Double) -> JSON {
            if !v.isFinite { return warn("math", "not a finite number") }
            return .number(v == 0 ? 0 : v)
        }

        func local(_ n: String) -> JSON? {
            for l in locals.reversed() { if let v = l[n] { return v } }
            return nil
        }

        func lookup(_ n: String) -> JSON {
            if let v = local(n) { return v }
            if n == "env" { scope.didRead("env"); return env.value }
            if let v = scope.value(of: n) { return v }
            return warn("name", "nothing named \(n) here")
        }

        func ev(_ n: Node) throws -> JSON {
            try step()
            switch n {
            case .lit(let v): return v
            case .name(let name): return lookup(name)
            case .member(let o, let key):
                if case .name(let root) = o, local(root) == nil, root != "env", let v = scope.member(root, key) {
                    try step()  // the name node's step
                    return v
                }
                let ov = try ev(o)
                switch ov {
                case .null: return .null
                case .map(let m): return m[key] ?? .null
                default: return warn("type", ".\(key) of a \(ov.typeName)")
                }
            case .index(let o, let i):
                let ov = try ev(o), iv = try ev(i)
                if ov.isNull || iv.isNull { return .null }
                switch ov {
                case .list(let l):
                    guard let k = iv.int else { return warn("type", "a list's index is a whole number") }
                    return k >= 0 && k < l.count ? l[k] : .null
                case .map(let m):
                    guard case .string(let k) = iv else { return warn("type", "a map's key is a string") }
                    return m[k] ?? .null
                default: return warn("type", "[…] of a \(ov.typeName)")
                }
            case .list(let e): return .list(try e.map { try ev($0) })
            case .map(let e):
                var m = JSONMap()
                for (k, x) in e { m[k] = try ev(x) }
                return .map(m)
            case .not(let x): return .bool(!(try ev(x)).truthy)
            case .neg(let x):
                let v = try ev(x)
                if v.isNull { return .null }
                guard case .number(let d) = v else { return warn("type", "-\(v.typeName)") }
                return num(-d)
            case .lambda: return warn("type", "a function where a value goes")
            case .call(let f, let a): return try call(f, a)
            case .bin(let op, let l, let r): return try binary(op, l, r)
            }
        }

        func binary(_ op: String, _ ln: Node, _ rn: Node) throws -> JSON {
            if op == "and" { return .bool((try ev(ln)).truthy ? (try ev(rn)).truthy : false) }
            if op == "or" { return .bool((try ev(ln)).truthy ? true : (try ev(rn)).truthy) }
            if op == "??" { let l = try ev(ln); return l.isNull ? try ev(rn) : l }
            let a = try ev(ln), b = try ev(rn)
            switch op {
            case "==": return .bool(a == b)
            case "!=": return .bool(a != b)
            case "<", "<=", ">", ">=":
                if a.isNull || b.isNull { return .null }
                let c: Int
                switch (a, b) {
                case (.number(let x), .number(let y)): c = x < y ? -1 : (x > y ? 1 : 0)
                case (.string(let x), .string(let y)): c = Expr.compareStrings(x, y)
                default: return warn("type", "\(a.typeName) \(op) \(b.typeName)")
                }
                switch op {
                case "<": return .bool(c < 0)
                case "<=": return .bool(c <= 0)
                case ">": return .bool(c > 0)
                default: return .bool(c >= 0)
                }
            case "+":
                if case .string = a { return checkString(Expr.str(a) + Expr.str(b)) }
                if case .string = b { return checkString(Expr.str(a) + Expr.str(b)) }
                if a.isNull || b.isNull { return .null }
                switch (a, b) {
                case (.number(let x), .number(let y)): return num(x + y)
                case (.list(let x), .list(let y)):
                    if x.count + y.count > Expr.maxItems { return warn("range", "more than \(Expr.maxItems) items") }
                    try step(x.count + y.count)
                    return .list(x + y)
                default: return warn("type", "\(a.typeName) + \(b.typeName)")
                }
            default:
                if a.isNull || b.isNull { return .null }
                guard case .number(let x) = a, case .number(let y) = b else { return warn("type", "\(a.typeName) \(op) \(b.typeName)") }
                if (op == "/" || op == "%") && y == 0 { return warn("math", "divided by zero") }
                switch op {
                case "-": return num(x - y)
                case "*": return num(x * y)
                case "/": return num(x / y)
                default: return num(fmod(x, y))
                }
            }
        }

        func checkString(_ s: String) -> JSON {
            if s.utf8.count > Expr.maxString && s.unicodeScalars.count > Expr.maxString { return warn("range", "a string longer than \(Expr.maxString)") }
            return .string(s)
        }
    }

    // MARK: shared value helpers

    /// `str()`: text of any value.
    public static func str(_ v: JSON) -> String {
        switch v {
        case .null: return ""
        case .string(let s): return s
        case .number(let n): return JSON.esNumber(n)
        case .bool(let b): return b ? "true" : "false"
        default: return v.serialized()
        }
    }

    /// Unicode code point order (not UTF-16's, not locale's).
    public static func compareStrings(_ a: String, _ b: String) -> Int {
        var i = a.unicodeScalars.makeIterator(), j = b.unicodeScalars.makeIterator()
        while true {
            switch (i.next(), j.next()) {
            case (nil, nil): return 0
            case (nil, _): return -1
            case (_, nil): return 1
            case (let x?, let y?): if x != y { return x.value < y.value ? -1 : 1 }
            }
        }
    }
}

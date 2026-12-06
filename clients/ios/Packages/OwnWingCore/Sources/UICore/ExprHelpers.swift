import Foundation

/// The helpers of packages/contracts/ui/README.md § 8.4, ported from `packages/sdk/typescript/src/ui/expr.ts`.
extension Expr {
    /// What an argument gave: a value, null (no warning), or a wrong type (already warned).
    enum W<T> {
        case v(T), null, bad
        var value: T? { if case .v(let x) = self { return x }; return nil }
        var isBad: Bool { if case .bad = self { return true }; return false }
    }

    struct Args {
        let r: Run
        var v: [JSON]
        let nodes: [Node]

        func num(_ i: Int, _ what: String = "a number") -> W<Double> {
            switch v[i] {
            case .null: return .null
            case .number(let n): return .v(n)
            case let x: r.warn("type", "\(what) where a \(x.typeName) is"); return .bad
            }
        }
        func int(_ i: Int) -> W<Int> {
            switch num(i, "a whole number") {
            case .v(let n):
                guard let k = JSON.number(n).int else { r.warn("type", "a whole number where a fraction is"); return .bad }
                return .v(k)
            case .null: return .null
            case .bad: return .bad
            }
        }
        func list(_ i: Int) -> W<[JSON]> {
            switch v[i] {
            case .null: return .null
            case .list(let l): return .v(l)
            case let x: r.warn("type", "a list where a \(x.typeName) is"); return .bad
            }
        }
        func map(_ i: Int) -> W<JSONMap> {
            switch v[i] {
            case .null: return .null
            case .map(let m): return .v(m)
            case let x: r.warn("type", "a map where a \(x.typeName) is"); return .bad
            }
        }
        func str(_ i: Int) -> W<String> {
            switch v[i] {
            case .null: return .null
            case .string(let s): return .v(s)
            case let x: r.warn("type", "a string where a \(x.typeName) is"); return .bad
            }
        }
        func fn(_ i: Int) -> Fn? {
            guard i < nodes.count, case .lambda(let p, let body) = nodes[i] else { return nil }
            let r = self.r
            return { x, idx in
                try r.step()
                var l: [String: JSON] = [p[0]: x]
                if p.count > 1 { l[p[1]] = .number(Double(idx)) }
                r.locals.append(l)
                defer { r.locals.removeLast() }
                return try r.ev(body)
            }
        }
    }

    // MARK: strings by code point

    static func scalars(_ s: String) -> [Unicode.Scalar] { Array(s.unicodeScalars) }
    static func string(_ u: some Sequence<Unicode.Scalar>) -> String { String(String.UnicodeScalarView(u)) }

    static func find(_ hay: [Unicode.Scalar], _ needle: [Unicode.Scalar], from: Int = 0) -> Int? {
        if needle.isEmpty { return from <= hay.count ? from : nil }
        if hay.count < needle.count { return nil }
        var i = from
        while i + needle.count <= hay.count {
            if hay[i] == needle[0], Array(hay[i..<i + needle.count]) == needle { return i }
            i += 1
        }
        return nil
    }

    // MARK: sorting keys

    public static func rank(_ v: JSON) -> Int {
        switch v {
        case .null: return 4
        case .number: return 0
        case .string: return 1
        case .bool: return 2
        default: return 3
        }
    }

    public static func compareKeys(_ x: JSON, _ y: JSON) -> Int {
        let a = rank(x), b = rank(y)
        if a != b { return a - b }
        switch (x, y) {
        case (.number(let p), .number(let q)): return p < q ? -1 : (p > q ? 1 : 0)
        case (.string(let p), .string(let q)): return compareStrings(p, q)
        case (.bool(let p), .bool(let q)): return (p ? 1 : 0) - (q ? 1 : 0)
        default: return 0
        }
    }

    static func sliceIdx(_ i: Int, _ n: Int) -> Int { i < 0 ? max(0, n + i) : min(i, n) }

    static func roundHalfAway(_ x: Double, _ d: Int) -> Double { UIFormat.roundHalfAway(x, d) }

    // MARK: dates

    static func isoWeekday(_ y: Int, _ mo: Int, _ d: Int) -> Int {
        let z = UIDate.daysFromCivil(y, mo, d)  // 1970-01-01 was a Thursday (4)
        return (((z + 3) % 7) + 7) % 7 + 1
    }

    static func shiftDays(_ f: UIDate.Fields, _ n: Int) -> UIDate.Fields {
        let c = UIDate.civilFromDays(UIDate.daysFromCivil(f.y, f.mo, f.d) + n)
        var g = f
        g.y = c.y; g.mo = c.mo; g.d = c.d
        return g
    }

    static func startOfWeek(_ f: UIDate.Fields, _ first: Int) -> UIDate.Fields {
        let back = (isoWeekday(f.y, f.mo, f.d) - first + 7) % 7
        var g = f
        g.h = 0; g.mi = 0; g.s = 0; g.ms = 0
        return shiftDays(g, -back)
    }

    static func isoWeek(_ y: Int, _ mo: Int, _ d: Int) -> Int {
        let wd = isoWeekday(y, mo, d)
        let th = UIDate.civilFromDays(UIDate.daysFromCivil(y, mo, d) + 4 - wd)
        let jan1 = UIDate.daysFromCivil(th.y, 1, 1)
        return (UIDate.daysFromCivil(th.y, th.mo, th.d) - jan1) / 7 + 1
    }
}

extension Expr.Run {
    typealias W = Expr.W
    typealias Args = Expr.Args

    func date(_ a: Args, _ i: Int) -> W<UIDate.Parsed> {
        if a.v[i].isNull { return .null }
        guard let p = UIDate.parse(a.v[i]) else { warn("date", "\(a.v[i].serialized()) isn't a date"); return .bad }
        return .v(p)
    }

    func tz() -> TimeZone? {
        guard let z = UIDate.zone(env.timeZone) else { warn("date", "no time zone \(env.timeZone)"); return nil }
        return z
    }

    func wall(_ p: UIDate.Parsed) -> UIDate.Fields? {
        switch p {
        case .date(let f), .local(let f): return f
        case .instant(let ms): return tz().map { UIDate.toZone(ms, $0) }
        }
    }

    func instant(_ p: UIDate.Parsed) -> Int? {
        switch p {
        case .instant(let ms): return ms
        case .date(let f), .local(let f): return tz().map { UIDate.fromZone(f, $0) }
        }
    }

    func sameForm(_ p: UIDate.Parsed, _ f: UIDate.Fields) -> JSON {
        if f.y < UIDate.minYear || f.y > UIDate.maxYear { return warn("range", "a year outside 1–9999") }
        switch p {
        case .date: return .string(UIDate.formatDate(y: f.y, mo: f.mo, d: f.d))
        case .local: return .string(UIDate.formatLocal(f))
        case .instant:
            guard let z = tz() else { return .null }
            return UIDate.formatInstant(UIDate.fromZone(f, z)).map(JSON.string) ?? .null
        }
    }

    func dateOf(_ f: UIDate.Fields) -> JSON { .string(UIDate.formatDate(y: f.y, mo: f.mo, d: f.d)) }

    func firstWeekday(_ a: Args, _ i: Int) -> Int? {
        let x: JSON = a.v.count > i ? a.v[i] : .number(Double(env.firstWeekday ?? 1))
        guard let k = x.int, k >= 1, k <= 7 else { warn("range", "a week starts on a day from 1 (Monday) to 7 (Sunday)"); return nil }
        return k
    }

    func nowParsed() -> Int? {
        scope.didRead("now")
        if case .instant(let ms)? = UIDate.parse(env.now) { return ms }
        warn("date", "env.now isn't an instant")
        return nil
    }

    /// A date helper's common shape: one date in, a wall clock's field out.
    func dateHelper(_ a: Args, _ get: (UIDate.Fields) -> JSON) -> JSON {
        guard case .v(let p) = date(a, 0), let f = wall(p) else { return .null }
        return get(f)
    }

    func each(_ a: Args, _ cb: ([JSON], Expr.Fn?) throws -> JSON) throws -> JSON {
        guard case .v(let l) = a.list(0) else { return .null }
        try step(l.count)
        return try cb(l, a.fn(1))
    }

    func total(_ l: [JSON], _ f: Expr.Fn?, mean: Bool) throws -> JSON {
        var s = 0.0, n = 0
        for (i, x0) in l.enumerated() {
            let x = try f?(x0, i) ?? x0
            if x.isNull { continue }
            guard case .number(let d) = x else { return warn("type", "\(mean ? "avg" : "sum") of a \(x.typeName)") }
            s += d; n += 1
        }
        if mean { return n > 0 ? num(s / Double(n)) : .null }
        return num(s)
    }

    func extreme(_ a: Args, _ dir: Int) throws -> JSON {
        var items = a.v
        if a.v.count == 1, case .list(let l) = a.v[0] { items = l }
        try step(items.count)
        var best: Double?
        for x in items {
            if x.isNull { continue }
            guard case .number(let d) = x else { return warn("type", "\(dir < 0 ? "min" : "max") of a \(x.typeName)") }
            if best == nil || (dir < 0 ? d < best! : d > best!) { best = d }
        }
        return best.map(JSON.number) ?? .null
    }

    func call(_ f: String, _ nodes: [Expr.Node]) throws -> JSON {
        if f == "if" {
            return try ev(nodes[0]).truthy ? try ev(nodes[1]) : (nodes.count > 2 ? try ev(nodes[2]) : .null)
        }
        if f == "coalesce" {
            for n in nodes { let v = try ev(n); if !v.isNull { return v } }
            return .null
        }
        let vals = try nodes.map { n -> JSON in if case .lambda = n { return .null }; return try ev(n) }
        let a = Args(r: self, v: vals, nodes: nodes)
        return try helper(f, a)
    }

    // swiftlint:disable:next cyclomatic_complexity function_body_length
    func helper(_ f: String, _ a: Args) throws -> JSON {
        let v = a.v
        switch f {
        // logic and types
        case "type": return .string(v[0].typeName)
        case "isEmpty":
            switch v[0] {
            case .null: return .bool(true)
            case .string(let s): return .bool(s.isEmpty)
            case .list(let l): return .bool(l.isEmpty)
            case .map(let m): return .bool(m.isEmpty)
            default: return .bool(false)
            }
        case "bool": return .bool(v[0].truthy)
        case "str": return checkString(Expr.str(v[0]))
        case "num":
            switch v[0] {
            case .null, .number: return v[0]
            case .string(let s):
                let t = s.trimmingCharacters(in: CharacterSet(charactersIn: " \t\n\r"))
                guard Expr.isNumberText(t), let d = Double(t), d.isFinite else { return .null }
                return .number(d == 0 ? 0 : d)
            default: return warn("type", "num of a \(v[0].typeName)")
            }

        // numbers
        case "abs", "floor", "ceil", "trunc":
            guard case .v(let x) = a.num(0) else { return .null }
            switch f {
            case "abs": return num(abs(x))
            case "floor": return num(x.rounded(.down))
            case "ceil": return num(x.rounded(.up))
            default: return num(x.rounded(.towardZero))
            }
        case "round":
            let x = a.num(0)
            let d: W<Int> = v.count > 1 ? a.int(1) : .v(0)
            guard case .v(let xv) = x, case .v(let dv) = d else { return .null }
            if dv < 0 || dv > 10 { return warn("range", "round to 0–10 decimals") }
            return num(Expr.roundHalfAway(xv, dv))
        case "pow":
            guard case .v(let x) = a.num(0), case .v(let y) = a.num(1) else { return .null }
            return num(pow(x, y))
        case "sqrt":
            guard case .v(let x) = a.num(0) else { return .null }
            return x < 0 ? warn("math", "the square root of a negative number") : num(x.squareRoot())
        case "sin":
            guard case .v(let x) = a.num(0) else { return .null }
            return num(sin(x))
        case "cos":
            guard case .v(let x) = a.num(0) else { return .null }
            return num(cos(x))
        case "atan2":
            guard case .v(let y) = a.num(0), case .v(let x) = a.num(1) else { return .null }
            return num(atan2(y, x))
        case "pi": return .number(Double.pi)
        case "parseNumber":
            guard case .v(let t) = a.str(0) else { return .null }
            let dec = v.count > 1 ? v[1] : .string(env.decimal)
            guard case .string(let d) = dec, d == "." || d == "," else { return warn("range", "the decimal separator is \".\" or \",\"") }
            return UIParse.number(t, decimal: Character(d)).map(JSON.number) ?? .null
        case "parseDuration":
            guard case .v(let t) = a.str(0) else { return .null }
            return UIParse.duration(t).map(JSON.number) ?? .null
        case "urlEncode":
            if v[0].isNull { return .string("") }
            return checkString(UIParse.urlEncode(v[0].string ?? Expr.str(v[0])))
        case "min": return try extreme(a, -1)
        case "max": return try extreme(a, 1)
        case "clamp":
            let x = a.num(0), lo = a.num(1), hi = a.num(2)
            guard case .v(let xv) = x, case .v(let l) = lo, case .v(let h) = hi else { return .null }
            if l > h { return warn("range", "clamp's low is above its high") }
            return .number(min(max(xv, l), h))
        case "sum", "avg": return try each(a) { l, fn in try total(l, fn, mean: f == "avg") }
        case "fixed":
            guard case .v(let x) = a.num(0), case .v(let d) = a.int(1) else { return .null }
            if d < 0 || d > 10 { return warn("range", "fixed to 0–10 decimals") }
            if abs(x) >= 1e21 { return warn("range", "too large for fixed") }
            let r = Expr.roundHalfAway(x, d)
            return .string(String(format: "%.\(d)f", r == 0 ? 0 : r))
        case "padStart":
            let s = Expr.scalars(Expr.str(v[0]))
            let n = a.int(1)
            let ch: W<String> = v.count > 2 ? a.str(2) : .v(" ")
            guard case .v(let nv) = n, case .v(let c) = ch else { return .null }
            let cs = Expr.scalars(c)
            if cs.count != 1 { return warn("range", "padStart pads with one character") }
            if nv > Expr.maxString { return warn("range", "too long") }
            return .string(String(repeating: c, count: max(0, nv - s.count)) + Expr.string(s))

        // strings and lists
        case "len":
            switch v[0] {
            case .null: return .number(0)
            case .string(let s): return .number(Double(s.unicodeScalars.count))
            case .list(let l): return .number(Double(l.count))
            case .map(let m): return .number(Double(m.count))
            default: return warn("type", "len of a \(v[0].typeName)")
            }
        case "upper": guard case .v(let s) = a.str(0) else { return .null }; return .string(s.uppercased())
        case "lower": guard case .v(let s) = a.str(0) else { return .null }; return .string(s.lowercased())
        case "trim":
            guard case .v(let s) = a.str(0) else { return .null }
            var u = Expr.scalars(s)[...]
            while let x = u.first, x.properties.isWhitespace { u.removeFirst() }
            while let x = u.last, x.properties.isWhitespace { u.removeLast() }
            return .string(Expr.string(u))
        case "contains":
            switch v[0] {
            case .null: return .bool(false)
            case .string(let s):
                guard case .string(let t) = v[1] else { return warn("type", "contains in a string takes a string") }
                return .bool(Expr.find(Expr.scalars(s), Expr.scalars(t)) != nil)
            case .list(let l):
                try step(l.count)
                return .bool(l.contains { $0 == v[1] })
            case .map(let m):
                guard case .string(let k) = v[1] else { return warn("type", "a map's key is a string") }
                return .bool(m.has(k))
            default: return warn("type", "contains in a \(v[0].typeName)")
            }
        case "startsWith", "endsWith":
            guard case .v(let s) = a.str(0), case .v(let t) = a.str(1) else { return .null }
            let x = Expr.scalars(s), y = Expr.scalars(t)
            return .bool(f == "startsWith" ? x.starts(with: y) : (x.count >= y.count && Array(x[(x.count - y.count)...]) == y))
        case "split":
            guard case .v(let s) = a.str(0), case .v(let sep) = a.str(1) else { return .null }
            let x = Expr.scalars(s)
            var out: [JSON] = []
            if sep.isEmpty {
                out = x.map { .string(String($0)) }
            } else {
                let y = Expr.scalars(sep)
                var from = 0
                while let i = Expr.find(x, y, from: from) { out.append(.string(Expr.string(x[from..<i]))); from = i + y.count }
                out.append(.string(Expr.string(x[from...])))
            }
            if out.count > Expr.maxItems { return warn("range", "more than \(Expr.maxItems) items") }
            try step(out.count)
            return .list(out)
        case "join":
            let l = a.list(0)
            let sep: W<String> = v.count > 1 ? a.str(1) : .v("")
            guard case .v(let lv) = l, case .v(let sp) = sep else { return .null }
            try step(lv.count)
            return checkString(lv.map(Expr.str).joined(separator: sp))
        case "replace":
            guard case .v(let s) = a.str(0), case .v(let fi) = a.str(1), case .v(let w) = a.str(2) else { return .null }
            if fi.isEmpty { return .string(s) }
            let x = Expr.scalars(s), y = Expr.scalars(fi), z = Expr.scalars(w)
            var out: [Unicode.Scalar] = []
            var from = 0
            while let i = Expr.find(x, y, from: from) { out += x[from..<i]; out += z; from = i + y.count }
            out += x[from...]
            return checkString(Expr.string(out))
        case "slice":
            let x = v[0]
            let st = a.int(1)
            let en: W<Int> = v.count > 2 ? a.int(2) : .null
            if x.isNull || en.isBad { return .null }
            guard case .v(let s) = st else { return .null }
            let e = en.value
            switch x {
            case .string(let str):
                let u = Expr.scalars(str)
                let b = Expr.sliceIdx(s, u.count), c = e.map { Expr.sliceIdx($0, u.count) } ?? u.count
                try step(max(0, c - b))
                return .string(Expr.string(u[b..<max(b, c)]))
            case .list(let l):
                let b = Expr.sliceIdx(s, l.count), c = e.map { Expr.sliceIdx($0, l.count) } ?? l.count
                try step(max(0, c - b))
                return .list(Array(l[b..<max(b, c)]))
            default: return warn("type", "slice of a \(x.typeName)")
            }
        case "indexOf":
            switch v[0] {
            case .null: return .number(-1)
            case .string(let s):
                guard case .string(let t) = v[1] else { return warn("type", "indexOf in a string takes a string") }
                return .number(Double(Expr.find(Expr.scalars(s), Expr.scalars(t)) ?? -1))
            case .list(let l):
                try step(l.count)
                return .number(Double(l.firstIndex { $0 == v[1] } ?? -1))
            default: return warn("type", "indexOf in a \(v[0].typeName)")
            }

        // lists
        case "first": guard case .v(let l) = a.list(0) else { return .null }; return l.first ?? .null
        case "last": guard case .v(let l) = a.list(0) else { return .null }; return l.last ?? .null
        case "filter": return try each(a) { l, fn in .list(try l.enumerated().filter { try fn!($1, $0).truthy }.map(\.element)) }
        case "map": return try each(a) { l, fn in .list(try l.enumerated().map { try fn!($1, $0) }) }
        case "find": return try each(a) { l, fn in
            for (i, x) in l.enumerated() { if try fn!(x, i).truthy { return x } }
            return .null
        }
        case "findIndex": return try each(a) { l, fn in
            for (i, x) in l.enumerated() { if try fn!(x, i).truthy { return .number(Double(i)) } }
            return .number(-1)
        }
        case "some": return try each(a) { l, fn in
            for (i, x) in l.enumerated() { if try fn!(x, i).truthy { return .bool(true) } }
            return .bool(false)
        }
        case "every": return try each(a) { l, fn in
            for (i, x) in l.enumerated() { if !(try fn!(x, i).truthy) { return .bool(false) } }
            return .bool(true)
        }
        case "count": return try each(a) { l, fn in
            guard let fn else { return .number(Double(l.count)) }
            var n = 0
            for (i, x) in l.enumerated() { if try fn(x, i).truthy { n += 1 } }
            return .number(Double(n))
        }
        case "sort":
            guard case .v(let l) = a.list(0) else { return .null }
            let order: W<String> = v.count > 2 ? a.str(2) : .v("asc")
            guard case .v(let o) = order else { return .null }
            if o != "asc" && o != "desc" { return warn("range", "sort's order is \"asc\" or \"desc\"") }
            let fn = a.fn(1)
            try step(l.count)
            var keyed: [(x: JSON, k: JSON, i: Int)] = []
            for (i, x) in l.enumerated() { keyed.append((x, try fn?(x, i) ?? x, i)) }
            let dir = o == "desc" ? -1 : 1
            keyed.sort { p, q in
                let rp = Expr.rank(p.k), rq = Expr.rank(q.k)
                if rp == 4 || rq == 4 { return rp == rq ? p.i < q.i : rq == 4 }
                let c = dir * Expr.compareKeys(p.k, q.k)
                return c != 0 ? c < 0 : p.i < q.i
            }
            return .list(keyed.map(\.x))
        case "reverse":
            if case .string(let s) = v[0] { return .string(Expr.string(Expr.scalars(s).reversed())) }
            guard case .v(let l) = a.list(0) else { return .null }
            return .list(l.reversed())
        case "unique":
            guard case .v(let l) = a.list(0) else { return .null }
            try step(l.count)
            var out: [JSON] = []
            for x in l {
                try step(out.count)
                if !out.contains(where: { $0 == x }) { out.append(x) }
            }
            return .list(out)
        case "flatten":
            guard case .v(let l) = a.list(0) else { return .null }
            var out: [JSON] = []
            for x in l { if case .list(let y) = x { out += y } else { out.append(x) } }
            if out.count > Expr.maxItems { return warn("range", "more than \(Expr.maxItems) items") }
            try step(out.count)
            return .list(out)
        case "range":
            var n: [Int] = []
            for i in 0..<v.count {
                guard case .v(let k) = a.int(i) else { return .null }
                n.append(k)
            }
            let (from, to, by) = n.count == 1 ? (0, n[0], 1) : (n[0], n[1], n.count > 2 ? n[2] : 1)
            if by == 0 { return warn("range", "range's step is 0") }
            let count = max(0, Int((Double(to - from) / Double(by)).rounded(.up)))
            if count > Expr.maxItems { return warn("range", "more than \(Expr.maxItems) items") }
            try step(count)
            return .list((0..<count).map { .number(Double(from + $0 * by)) })
        case "groupBy": return try each(a) { l, fn in
            var out: [(key: JSON, items: [JSON])] = []
            for (i, x) in l.enumerated() {
                let k = try fn!(x, i)
                if let g = out.firstIndex(where: { $0.key == k }) { out[g].items.append(x) } else { out.append((k, [x])) }
            }
            return .list(out.map { .map(["key": $0.key, "items": .list($0.items)]) })
        }
        case "append":
            let l = a.list(0)
            if l.isBad { return .null }
            let items = l.value ?? []
            if items.count >= Expr.maxItems { return warn("range", "more than \(Expr.maxItems) items") }
            try step(items.count)
            return .list(items + [v[1]])
        case "remove":
            guard case .v(let l) = a.list(0) else { return .null }
            try step(l.count)
            return .list(l.filter { $0 != v[1] })
        case "removeAt":
            guard case .v(let l) = a.list(0), case .v(let i) = a.int(1) else { return .null }
            try step(l.count)
            if i >= 0 && i < l.count { var m = l; m.remove(at: i); return .list(m) }
            return .list(l)
        case "setAt":
            guard case .v(let l) = a.list(0), case .v(let i) = a.int(1) else { return .null }
            if i < 0 || i >= l.count { return warn("range", "no item \(i)") }
            try step(l.count)
            var m = l; m[i] = v[2]
            return .list(m)
        case "keys": guard case .v(let m) = a.map(0) else { return .null }; return .list(m.keys.map(JSON.string))
        case "values": guard case .v(let m) = a.map(0) else { return .null }; return .list(m.values)
        case "entries": guard case .v(let m) = a.map(0) else { return .null }; return .list(m.entries.map { .map(["key": .string($0.key), "value": $0.value]) })
        case "get":
            let x = v[0], k = v[1]
            let dflt: JSON = v.count > 2 ? v[2] : .null
            if x.isNull || k.isNull { return dflt }
            var out: JSON = .null
            switch x {
            case .list(let l):
                guard let i = k.int else { return warn("type", "a list's index is a whole number") }
                out = i >= 0 && i < l.count ? l[i] : .null
            case .map(let m):
                guard case .string(let s) = k else { return warn("type", "a map's key is a string") }
                out = m[s] ?? .null
            default: return warn("type", "get from a \(x.typeName)")
            }
            return out.isNull ? dflt : out
        case "set":
            let m = a.map(0), k = a.str(1)
            if m.isBad { return .null }
            guard case .v(let key) = k else { return .null }
            var o = m.value ?? JSONMap()
            o[key] = v[2]
            return .map(o)
        case "merge":
            var out = JSONMap()
            for i in 0..<v.count {
                let m = a.map(i)
                if m.isBad { return .null }
                if let mv = m.value { for (k, x) in mv.entries { out[k] = x } }
            }
            return .map(out)

        // dates
        case "now":
            guard let ms = nowParsed() else { return .null }
            return UIDate.formatInstant(ms).map(JSON.string) ?? .null
        case "today":
            guard let ms = nowParsed(), let z = tz() else { return .null }
            return dateOf(UIDate.toZone(ms, z))
        case "date": return dateHelper(a) { dateOf($0) }
        case "instant":
            guard case .v(let p) = date(a, 0), let ms = instant(p) else { return .null }
            return UIDate.formatInstant(ms).map(JSON.string) ?? .null
        case "toLocal": return dateHelper(a) { .string(UIDate.formatLocal($0)) }
        case "year": return dateHelper(a) { .number(Double($0.y)) }
        case "month": return dateHelper(a) { .number(Double($0.mo)) }
        case "day": return dateHelper(a) { .number(Double($0.d)) }
        case "weekday": return dateHelper(a) { .number(Double(Expr.isoWeekday($0.y, $0.mo, $0.d))) }
        case "hour": return dateHelper(a) { .number(Double($0.h)) }
        case "minute": return dateHelper(a) { .number(Double($0.mi)) }
        case "minutes": return dateHelper(a) { .number(Double($0.h * 60 + $0.mi)) }
        case "week": return dateHelper(a) { .number(Double(Expr.isoWeek($0.y, $0.mo, $0.d))) }
        case "daysInMonth": return dateHelper(a) { .number(Double(UIDate.monthLength($0.y, $0.mo))) }
        case "startOfMonth": return dateHelper(a) { var g = $0; g.d = 1; return dateOf(g) }
        case "endOfMonth": return dateHelper(a) { var g = $0; g.d = UIDate.monthLength($0.y, $0.mo); return dateOf(g) }
        case "startOfWeek":
            guard case .v(let p) = date(a, 0), let fl = wall(p) else { return .null }
            guard let first = firstWeekday(a, 1) else { return .null }
            return dateOf(Expr.startOfWeek(fl, first))
        case "monthGrid":
            guard case .v(let p) = date(a, 0), let fl = wall(p) else { return .null }
            guard let first = firstWeekday(a, 1) else { return .null }
            var g = fl; g.d = 1
            let start = Expr.startOfWeek(g, first)
            try step(42)
            return .list((0..<42).map { dateOf(Expr.shiftDays(start, $0)) })
        case "days":
            guard case .v(let p) = date(a, 0), case .v(let n) = a.int(1) else { return .null }
            if n < 0 || n > Expr.maxItems { return warn("range", "0–\(Expr.maxItems) days") }
            guard let fl = wall(p) else { return .null }
            try step(n)
            return .list((0..<n).map { dateOf(Expr.shiftDays(fl, $0)) })
        case "addDays":
            guard case .v(let p) = date(a, 0), case .v(let n) = a.int(1) else { return .null }
            guard let fl = wall(p) else { return .null }
            return sameForm(p, Expr.shiftDays(fl, n))
        case "addMonths":
            guard case .v(let p) = date(a, 0), case .v(let n) = a.int(1) else { return .null }
            guard let fl = wall(p) else { return .null }
            let total = fl.y * 12 + (fl.mo - 1) + n
            let y = UIDate.floorDiv(total, 12)
            let mo = total - y * 12 + 1
            if y < UIDate.minYear || y > UIDate.maxYear { return warn("range", "a year outside 1–9999") }
            var g = fl; g.y = y; g.mo = mo; g.d = min(fl.d, UIDate.monthLength(y, mo))
            return sameForm(p, g)
        case "addMinutes":
            guard case .v(let p) = date(a, 0), case .v(let n) = a.num(1) else { return .null }
            func jsRound(_ d: Double) -> Int { Int((d + 0.5).rounded(.down)) }
            switch p {
            case .instant(let ms):
                return UIDate.formatInstant(jsRound(Double(ms) + n * 60000)).map(JSON.string) ?? warn("range", "a year outside 1–9999")
            case .date(let fl), .local(let fl):
                let g = UIDate.utcToFields(jsRound(Double(UIDate.fieldsToUtc(fl)) + n * 60000))
                if g.y < UIDate.minYear || g.y > UIDate.maxYear { return warn("range", "a year outside 1–9999") }
                return .string(UIDate.formatLocal(g))
            }
        case "diffDays", "sameDay":
            guard case .v(let p) = date(a, 0), case .v(let q) = date(a, 1) else { return .null }
            guard let x = wall(p), let y = wall(q) else { return .null }
            if f == "sameDay" { return .bool(x.y == y.y && x.mo == y.mo && x.d == y.d) }
            return .number(Double(UIDate.daysFromCivil(y.y, y.mo, y.d) - UIDate.daysFromCivil(x.y, x.mo, x.d)))
        case "diffMinutes", "compareDates":
            guard case .v(let p) = date(a, 0), case .v(let q) = date(a, 1) else { return .null }
            guard let x = instant(p), let y = instant(q) else { return .null }
            if f == "diffMinutes" { return num(Double(y - x) / 60000) }
            return .number(x < y ? -1 : (x > y ? 1 : 0))
        case "at":
            guard case .v(let p) = date(a, 0), case .v(let m) = a.num(1) else { return .null }
            guard let fl = wall(p), let z = tz() else { return .null }
            let mins = Int((m * 60000 + 0.5).rounded(.down))
            let local = UIDate.utcToFields(UIDate.daysFromCivil(fl.y, fl.mo, fl.d) * 86_400_000 + mins)
            if local.y < UIDate.minYear || local.y > UIDate.maxYear { return warn("range", "a year outside 1–9999") }
            return UIDate.formatInstant(UIDate.fromZone(local, z)).map(JSON.string) ?? .null

        // formatting
        case "formatDate":
            guard case .v(let p) = date(a, 0) else { return .null }
            let style: W<String> = v.count > 1 ? a.str(1) : .v("date")
            guard case .v(let st) = style, let fl = wall(p) else { return .null }
            if let out = UIFormat.date(fl, style: st, locale: env.locale, hour12: env.hour12) { return .string(out) }
            return warn("range", "no date style \(st)")
        case "formatNumber":
            let x = a.num(0)
            let o: W<JSONMap> = v.count > 1 ? a.map(1) : .v(JSONMap())
            if o.isBad { return .null }
            guard case .v(let xv) = x else { return .null }
            switch UIFormat.number(xv, o.value ?? JSONMap(), locale: env.locale) {
            case .text(let s): return .string(s)
            case .failure(let why): return warn("range", why)
            }
        case "durationSince":
            guard case .v(let p) = date(a, 0) else { return .null }
            guard let ms = instant(p), let now = nowParsed() else { return .null }
            return .number(Double(now - ms))
        case "formatDuration":
            guard case .v(let ms) = a.num(0) else { return .null }
            let fmt: W<String> = v.count > 1 ? a.str(1) : .v("auto")
            guard case .v(let f) = fmt else { return .null }
            guard UIDuration.formats.contains(f) else { return warn("range", "no duration format \(f)") }
            guard ms <= UIDuration.maxMillis else { return warn("range", "a duration beyond 8.64e15 ms") }
            return UIDuration.format(ms, f, locale: env.locale).map(JSON.string) ?? .null
        case "formatRelative":
            guard case .v(let p) = date(a, 0), let now = nowParsed() else { return .null }
            guard let ms = instant(p), let fl = wall(p), let z = tz() else { return .null }
            let n = UIDate.toZone(now, z)
            let days = UIDate.daysFromCivil(fl.y, fl.mo, fl.d) - UIDate.daysFromCivil(n.y, n.mo, n.d)
            return .string(UIFormat.relative(seconds: Double(ms - now) / 1000, days: days, locale: env.locale))
        default:
            return warn("parse", "no helper named \(f)")
        }
    }
}

extension Expr {
    /// `^[+-]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?$`
    static func isNumberText(_ t: String) -> Bool {
        let b = Array(t.utf8)
        var i = 0
        if i < b.count, b[i] == 0x2B || b[i] == 0x2D { i += 1 }
        func digits() -> Int { var n = 0; while i < b.count, b[i] >= 0x30, b[i] <= 0x39 { i += 1; n += 1 }; return n }
        let a = digits()
        if a > 0 {
            if i < b.count, b[i] == 0x2E { i += 1; _ = digits() }
        } else {
            guard i < b.count, b[i] == 0x2E else { return false }
            i += 1
            guard digits() > 0 else { return false }
        }
        if i < b.count, b[i] == 0x65 || b[i] == 0x45 {
            i += 1
            if i < b.count, b[i] == 0x2B || b[i] == 0x2D { i += 1 }
            guard digits() > 0 else { return false }
        }
        return i == b.count
    }
}

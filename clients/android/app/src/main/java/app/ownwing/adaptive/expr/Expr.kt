package app.ownwing.adaptive.expr

import java.math.BigDecimal
import java.math.RoundingMode
import java.util.concurrent.ConcurrentHashMap

/*
 * The adaptive UI's expression language (packages/contracts/ui/README.md § 8): a closed, side-effect-free
 * language over JSON values. A port of the reference `packages/sdk/typescript/src/ui/expr.ts`, held equal to
 * it by packages/contracts/ui/vectors.json. Values are plain Kotlin: null, Boolean, Double (every number,
 * never an Int), String, List<Any?>, Map<String, Any?> (insertion ordered). An expression never
 * throws: every runtime error gives null and a warning.
 */

enum class WarningCode(val code: String) { PARSE("parse"), NAME("name"), TYPE("type"), MATH("math"), RANGE("range"), DATE("date"), BUDGET("budget") }

data class Warning(val code: WarningCode, val message: String)

class ParseError(message: String, val at: Int) : Exception(message)

object Limits {
    const val SOURCE = 4000
    const val DEPTH = 64
    const val BUDGET = 10000
    const val ITEMS = 10000
    const val STRING = 100000
}

// --- the tree -----------------------------------------------------------------------------------

sealed interface Node {
    data class Lit(val v: Any?) : Node
    data class Name(val n: String) : Node
    data class Member(val o: Node, val n: String) : Node
    data class Index(val o: Node, val i: Node) : Node
    data class Call(val f: String, val a: List<Node>) : Node
    data class Lambda(val p: List<String>, val b: Node) : Node
    data class ListN(val e: List<Node>) : Node
    data class MapN(val e: List<Pair<String, Node>>) : Node
    data class Un(val op: String, val x: Node) : Node
    data class Bin(val op: String, val l: Node, val r: Node) : Node
}

class Parsed(val src: String, val root: Node)

// --- lexer --------------------------------------------------------------------------------------

private sealed interface Tok {
    val at: Int
    data class Num(val v: Double, override val at: Int) : Tok
    data class Str(val v: String, override val at: Int) : Tok
    data class Id(val v: String, override val at: Int) : Tok
    data class Op(val v: String, override val at: Int) : Tok
    data class End(override val at: Int) : Tok
}

private val OPS = listOf("=>", "==", "!=", "<=", ">=", "??", "&&", "||", "<", ">", "+", "-", "*", "/", "%", "(", ")", "[", "]", "{", "}", ",", ".", ":", "!")
private val NUMBER = Regex("^[0-9]+(\\.[0-9]+)?([eE][+-]?[0-9]+)?")
private val IDENT = Regex("^[A-Za-z_][A-Za-z0-9_]*")
private val KEYWORDS = setOf("true", "false", "null", "and", "or", "not")

private fun isAsciiLetter(c: Char) = c in 'A'..'Z' || c in 'a'..'z' || c == '_'

private fun lex(src: String): List<Tok> {
    val out = ArrayList<Tok>()
    var i = 0
    while (i < src.length) {
        val c = src[i]
        if (c == ' ' || c == '\t' || c == '\n' || c == '\r') { i++; continue }
        val at = i
        if (c in '0'..'9') {
            val rest = src.substring(i)
            val m = NUMBER.find(rest)!!
            if (rest.length > m.value.length && isAsciiLetter(rest[m.value.length])) throw ParseError("a number runs into a name", at)
            out.add(Tok.Num(m.value.toDouble(), at))
            i += m.value.length
            continue
        }
        if (c == '"' || c == '\'') {
            val sb = StringBuilder()
            i++
            while (true) {
                if (i >= src.length) throw ParseError("a string isn't closed", at)
                val ch = src[i]
                if (ch == c) { i++; break }
                if (ch == '\n') throw ParseError("a string runs past the line", at)
                if (ch == '\\') {
                    val e = src.getOrNull(i + 1)
                    val simple = when (e) { '\\' -> '\\'; '\'' -> '\''; '"' -> '"'; 'n' -> '\n'; 't' -> '\t'; 'r' -> '\r'; else -> null }
                    if (simple != null) { sb.append(simple); i += 2 }
                    else if (e == 'u' && i + 6 <= src.length && src.substring(i + 2, i + 6).all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) {
                        sb.append(src.substring(i + 2, i + 6).toInt(16).toChar()); i += 6
                    } else throw ParseError("an unknown escape", i)
                    continue
                }
                sb.append(ch)
                i++
            }
            out.add(Tok.Str(sb.toString(), at))
            continue
        }
        if (isAsciiLetter(c)) {
            val m = IDENT.find(src.substring(i))!!
            out.add(Tok.Id(m.value, at))
            i += m.value.length
            continue
        }
        val op = OPS.firstOrNull { src.startsWith(it, i) } ?: throw ParseError("an unexpected ${quote(c.toString())}", at)
        out.add(Tok.Op(op, at))
        i += op.length
    }
    out.add(Tok.End(src.length))
    return out
}

private fun quote(s: String) = "\"$s\""

// --- parser -------------------------------------------------------------------------------------

object Expr {
    private val cache = ConcurrentHashMap<String, Parsed>()

    /** Parses one expression (its source without the leading "="). Throws [ParseError]. */
    fun parse(src: String): Parsed {
        cache[src]?.let { return it }
        if (src.length > Limits.SOURCE) throw ParseError("longer than ${Limits.SOURCE} characters", 0)
        val p = Parser(lex(src))
        val root = p.run()
        val parsed = Parsed(src, root)
        if (cache.size > 5000) cache.clear()
        cache[src] = parsed
        return parsed
    }

    /** The expression a document string holds, or null when it is plain text (it doesn't start with `=`). */
    fun isExpression(s: String) = s.startsWith("=")
}

private class Parser(val toks: List<Tok>) {
    var p = 0
    var depth = 0
    fun peek() = toks[p]
    fun isOp(v: String) = (peek() as? Tok.Op)?.v == v
    fun isWord(v: String) = (peek() as? Tok.Id)?.v == v
    fun expect(v: String) { if (!isOp(v)) throw ParseError("expected $v", peek().at); p++ }
    fun enter() { if (++depth > Limits.DEPTH) throw ParseError("nested deeper than ${Limits.DEPTH}", peek().at) }

    fun run(): Node {
        val root = expression()
        if (peek() !is Tok.End) throw ParseError("an unexpected ${describe(peek())}", peek().at)
        return root
    }

    fun describe(t: Tok) = when (t) { is Tok.Op -> t.v; is Tok.Id -> t.v; is Tok.Str -> "string"; is Tok.Num -> "number"; is Tok.End -> "end" }

    fun expression(): Node { enter(); val n = coalesce(); depth--; return n }

    fun coalesce(): Node {
        var l = or()
        while (isOp("??")) { p++; l = Node.Bin("??", l, or()) }
        return l
    }
    fun or(): Node {
        var l = and()
        while (isWord("or") || isOp("||")) { p++; l = Node.Bin("or", l, and()) }
        return l
    }
    fun and(): Node {
        var l = not()
        while (isWord("and") || isOp("&&")) { p++; l = Node.Bin("and", l, not()) }
        return l
    }
    fun not(): Node {
        if (isWord("not") || isOp("!")) { p++; enter(); val x = not(); depth--; return Node.Un("not", x) }
        return comparison()
    }
    private val CMP = setOf("==", "!=", "<", "<=", ">", ">=")
    fun comparison(): Node {
        val l = additive()
        val t = peek()
        if (t is Tok.Op && t.v in CMP) {
            p++
            val r = additive()
            val u = peek()
            if (u is Tok.Op && u.v in CMP) throw ParseError("comparisons don't chain: use and", u.at)
            return Node.Bin(t.v, l, r)
        }
        return l
    }
    fun additive(): Node {
        var l = multiplicative()
        while (isOp("+") || isOp("-")) { val op = (peek() as Tok.Op).v; p++; l = Node.Bin(op, l, multiplicative()) }
        return l
    }
    fun multiplicative(): Node {
        var l = unary()
        while (isOp("*") || isOp("/") || isOp("%")) { val op = (peek() as Tok.Op).v; p++; l = Node.Bin(op, l, unary()) }
        return l
    }
    fun unary(): Node {
        if (isOp("-")) {
            p++; enter()
            val x = unary()
            depth--
            if (x is Node.Lit && x.v is Double) { val v = -x.v; return Node.Lit(if (v == 0.0) 0.0 else v) }
            return Node.Un("-", x)
        }
        return postfix()
    }
    fun postfix(): Node {
        var n = primary()
        while (true) {
            if (isOp(".")) {
                p++
                val t = peek()
                if (t !is Tok.Id) throw ParseError("expected a name after .", t.at)
                p++
                n = Node.Member(n, t.v)
            } else if (isOp("[")) {
                p++
                val i = expression()
                expect("]")
                n = Node.Index(n, i)
            } else if (isOp("(")) throw ParseError("only a helper's name can be called", peek().at)
            else return n
        }
    }

    fun lambdaAhead(): List<String>? {
        val t = peek()
        if (t is Tok.Id && t.v !in KEYWORDS) {
            val n = toks[p + 1]
            if (n is Tok.Op && n.v == "=>") { p += 2; return listOf(t.v) }
        }
        if (isOp("(")) {
            var q = p + 1
            val params = ArrayList<String>()
            while (true) {
                val a = toks[q]
                if (a !is Tok.Id || a.v in KEYWORDS) return null
                params.add(a.v)
                val b = toks[q + 1]
                if (b is Tok.Op && b.v == ",") { q += 2; continue }
                if (b is Tok.Op && b.v == ")") {
                    val c = toks[q + 2]
                    if (c is Tok.Op && c.v == "=>") { p = q + 3; return params }
                }
                return null
            }
        }
        return null
    }

    private val PARAM = Regex("^[a-z_][A-Za-z0-9_]*$")

    fun call(f: String, at: Int): Node {
        val h = HELPERS[f] ?: throw ParseError("no helper named $f", at)
        val args = ArrayList<Node>()
        if (!isOp(")")) {
            while (true) {
                val pos = args.size
                val params = lambdaAhead()
                if (params != null) {
                    if (pos !in h.fn) throw ParseError("$f takes no function in place ${pos + 1}", peek().at)
                    if (params.size > 2) throw ParseError("a function takes one or two names", peek().at)
                    for (n in params) if (!PARAM.matches(n)) throw ParseError("a function's names start with a small letter", peek().at)
                    val b = expression()
                    args.add(Node.Lambda(params, b))
                } else {
                    if (pos in h.fn) throw ParseError("$f takes a function in place ${pos + 1} (x => …)", peek().at)
                    args.add(expression())
                }
                if (isOp(",")) { p++; continue }
                break
            }
        }
        expect(")")
        if (args.size < h.min || args.size > h.max) throw ParseError("$f takes ${h.min} to ${h.max} values", at)
        return Node.Call(f, args)
    }

    fun primary(): Node {
        val t = peek()
        when (t) {
            is Tok.Num -> { p++; return Node.Lit(t.v) }
            is Tok.Str -> { p++; return Node.Lit(t.v) }
            is Tok.Id -> {
                p++
                when (t.v) { "true" -> return Node.Lit(true); "false" -> return Node.Lit(false); "null" -> return Node.Lit(null) }
                if (t.v in KEYWORDS) throw ParseError("${t.v} where a value goes", t.at)
                if (isOp("(")) { p++; return call(t.v, t.at) }
                return Node.Name(t.v)
            }
            is Tok.Op -> {
                if (t.v == "(") { p++; val n = expression(); expect(")"); return n }
                if (t.v == "[") {
                    p++
                    val e = ArrayList<Node>()
                    while (!isOp("]")) { e.add(expression()); if (!isOp(",")) break; p++ }
                    expect("]")
                    return Node.ListN(e)
                }
                if (t.v == "{") {
                    p++
                    val e = ArrayList<Pair<String, Node>>()
                    while (!isOp("}")) {
                        val key = peek()
                        val name = when (key) { is Tok.Id -> key.v; is Tok.Str -> key.v; else -> throw ParseError("a key is a name or a string", key.at) }
                        p++
                        expect(":")
                        if (e.any { it.first == name }) throw ParseError("the key $name twice", key.at)
                        e.add(name to expression())
                        if (!isOp(",")) break
                        p++
                    }
                    expect("}")
                    return Node.MapN(e)
                }
                throw ParseError("an unexpected ${t.v}", t.at)
            }
            is Tok.End -> throw ParseError("the expression ends too soon", t.at)
        }
    }
}

// --- values -------------------------------------------------------------------------------------

object Values {
    fun typeOf(v: Any?): String = when (v) {
        null -> "null"
        is Boolean -> "boolean"
        is Number -> "number"
        is String -> "string"
        is List<*> -> "list"
        is Map<*, *> -> "map"
        else -> "null"
    }

    fun truthy(v: Any?): Boolean = when (v) {
        null -> false
        is Boolean -> v
        is Number -> v.toDouble() != 0.0
        is String -> v.isNotEmpty()
        is List<*> -> v.isNotEmpty()
        is Map<*, *> -> v.isNotEmpty()
        else -> true
    }

    fun equal(a: Any?, b: Any?): Boolean {
        if (a == null || b == null) return a == null && b == null
        if (a is Number && b is Number) return a.toDouble() == b.toDouble()
        val ta = typeOf(a)
        if (ta != typeOf(b)) return false
        return when (ta) {
            "list" -> { val x = a as List<*>; val y = b as List<*>; x.size == y.size && x.indices.all { equal(x[it], y[it]) } }
            "map" -> { val x = a as Map<*, *>; val y = b as Map<*, *>; x.size == y.size && x.keys.all { y.containsKey(it) && equal(x[it], y[it]) } }
            else -> a == b
        }
    }

    /** Unicode code point order (not UTF-16's). */
    fun compareStrings(a: String, b: String): Int {
        var i = 0
        var j = 0
        while (i < a.length && j < b.length) {
            val x = a.codePointAt(i)
            val y = b.codePointAt(j)
            if (x != y) return if (x < y) -1 else 1
            i += Character.charCount(x)
            j += Character.charCount(y)
        }
        val ra = a.length - i
        val rb = b.length - j
        return if (ra == 0 && rb == 0) 0 else if (ra == 0) -1 else 1
    }

    /** ECMAScript's Number::toString: shortest round-trip digits, exponent form below 1e-6 and from 1e21. */
    fun numberToString(d: Double): String {
        if (d == 0.0) return "0"
        if (d.isNaN()) return "NaN"
        if (d.isInfinite()) return if (d > 0) "Infinity" else "-Infinity"
        if (d < 0) return "-" + numberToString(-d)
        if (d < 9e15 && d == Math.floor(d)) return d.toLong().toString()
        // the shortest digit string that reads back as the same double
        var digits = ""
        var exp = 0
        for (prec in 1..17) {
            val s = String.format(java.util.Locale.ROOT, "%." + (prec - 1) + "e", d)
            if (s.toDouble() == d) {
                val mant = s.substringBefore('e')
                exp = s.substringAfter('e').toInt()
                digits = mant.replace(".", "")
                break
            }
        }
        digits = digits.trimEnd('0').ifEmpty { "0" }
        val k = digits.length
        val n = exp + 1 // the decimal point sits after n digits
        return when {
            n in k..21 -> digits + "0".repeat(n - k)
            n in 1..21 -> digits.substring(0, n) + "." + digits.substring(n)
            n in -5..0 -> "0." + "0".repeat(-n) + digits
            else -> {
                val e = n - 1
                val sign = if (e < 0) "-" else "+"
                (if (k == 1) digits else digits[0] + "." + digits.substring(1)) + "e" + sign + Math.abs(e)
            }
        }
    }

    private fun jsonString(s: String): String {
        val sb = StringBuilder("\"")
        var i = 0
        while (i < s.length) {
            val c = s[i]
            when {
                c == '"' -> sb.append("\\\"")
                c == '\\' -> sb.append("\\\\")
                c == '\b' -> sb.append("\\b")
                c == '\u000c' -> sb.append("\\f")
                c == '\n' -> sb.append("\\n")
                c == '\r' -> sb.append("\\r")
                c == '\t' -> sb.append("\\t")
                c < ' ' -> sb.append("\\u" + c.code.toString(16).padStart(4, '0'))
                Character.isHighSurrogate(c) && i + 1 < s.length && Character.isLowSurrogate(s[i + 1]) -> { sb.append(c).append(s[i + 1]); i++ }
                Character.isSurrogate(c) -> sb.append("\\u" + c.code.toString(16))
                else -> sb.append(c)
            }
            i++
        }
        return sb.append('"').toString()
    }

    fun json(v: Any?): String = when (v) {
        null -> "null"
        is Boolean -> v.toString()
        is Number -> { val d = v.toDouble(); if (d.isNaN() || d.isInfinite()) "null" else numberToString(d) }
        is String -> jsonString(v)
        is List<*> -> v.joinToString(",", "[", "]") { json(it) }
        is Map<*, *> -> v.entries.joinToString(",", "{", "}") { jsonString(it.key as String) + ":" + json(it.value) }
        else -> "null"
    }

    /** str(): text of any value. */
    fun str(v: Any?): String = when (v) {
        null -> ""
        is String -> v
        is Number -> numberToString(v.toDouble())
        is Boolean -> if (v) "true" else "false"
        else -> json(v)
    }

    fun cp(s: String): IntArray = s.codePoints().toArray()
    fun fromCp(a: IntArray, from: Int = 0, to: Int = a.size): String {
        val sb = StringBuilder()
        for (i in from until to) sb.appendCodePoint(a[i])
        return sb.toString()
    }
}

// --- evaluation ---------------------------------------------------------------------------------

private class Abort : Exception(null, null, false, false)

internal object Bad

private class Run(val scope: Map<String, Any?>, val env: Map<String, Any?>, val budget: Int, val cldr: Cldr?) {
    val warnings = ArrayList<Warning>()
    var steps = 0
    val locals = ArrayList<Map<String, Any?>>()
}

private fun warn(r: Run, code: WarningCode, message: String): Any? { r.warnings.add(Warning(code, message)); return null }

private fun step(r: Run, n: Int = 1) {
    r.steps += n
    if (r.steps > r.budget) {
        r.warnings.add(Warning(WarningCode.BUDGET, "more than ${r.budget} steps"))
        throw Abort()
    }
}

private fun num(r: Run, v: Double): Any? {
    if (v.isNaN() || v.isInfinite()) return warn(r, WarningCode.MATH, "not a finite number")
    return if (v == 0.0) 0.0 else v
}

class EvalResult(val value: Any?, val warnings: List<Warning>)

object Evaluator {
    /** Evaluates an expression (source without "=") against the roots in [scope]; [env] is also the root `env`. */
    fun evaluate(expr: String, scope: Map<String, Any?>, env: Map<String, Any?>, budget: Int = Limits.BUDGET, cldr: Cldr? = CldrHolder.cldr): EvalResult {
        val parsed = try {
            Expr.parse(expr)
        } catch (e: ParseError) {
            return EvalResult(null, listOf(Warning(WarningCode.PARSE, "doesn't parse: ${e.message}")))
        }
        return evaluate(parsed, scope, env, budget, cldr)
    }

    fun evaluate(parsed: Parsed, scope: Map<String, Any?>, env: Map<String, Any?>, budget: Int = Limits.BUDGET, cldr: Cldr? = CldrHolder.cldr): EvalResult {
        val r = Run(scope, env, budget, cldr)
        return try {
            EvalResult(ev(r, parsed.root), r.warnings)
        } catch (_: Abort) {
            EvalResult(null, r.warnings)
        }
    }
}

private fun lookup(r: Run, n: String): Any? {
    for (i in r.locals.indices.reversed()) {
        val l = r.locals[i]
        if (l.containsKey(n)) return l[n]
    }
    if (n == "env") return r.env
    if (r.scope.containsKey(n)) return r.scope[n]
    return warn(r, WarningCode.NAME, "nothing named $n here")
}

private fun ev(r: Run, n: Node): Any? {
    step(r)
    return when (n) {
        is Node.Lit -> n.v
        is Node.Name -> lookup(r, n.n)
        is Node.Member -> {
            val o = ev(r, n.o)
            when {
                o == null -> null
                o !is Map<*, *> -> warn(r, WarningCode.TYPE, ".${n.n} of a ${Values.typeOf(o)}")
                else -> if (o.containsKey(n.n)) o[n.n] else null
            }
        }
        is Node.Index -> {
            val o = ev(r, n.o)
            val i = ev(r, n.i)
            when {
                o == null || i == null -> null
                o is List<*> -> {
                    if (i !is Double || i != Math.floor(i) || i.isInfinite()) warn(r, WarningCode.TYPE, "a list's index is a whole number")
                    else if (i >= 0 && i < o.size) o[i.toInt()] else null
                }
                o is Map<*, *> -> if (i !is String) warn(r, WarningCode.TYPE, "a map's key is a string") else if (o.containsKey(i)) o[i] else null
                else -> warn(r, WarningCode.TYPE, "[…] of a ${Values.typeOf(o)}")
            }
        }
        is Node.ListN -> n.e.map { ev(r, it) }
        is Node.MapN -> { val o = LinkedHashMap<String, Any?>(); for ((k, x) in n.e) o[k] = ev(r, x); o }
        is Node.Un -> {
            val x = ev(r, n.x)
            if (n.op == "not") !Values.truthy(x)
            else if (x == null) null
            else if (x !is Double) warn(r, WarningCode.TYPE, "-${Values.typeOf(x)}")
            else num(r, -x)
        }
        is Node.Lambda -> warn(r, WarningCode.TYPE, "a function where a value goes")
        is Node.Call -> callHelper(r, n.f, n.a)
        is Node.Bin -> binary(r, n.op, n.l, n.r)
    }
}

private fun binary(r: Run, op: String, ln: Node, rn: Node): Any? {
    if (op == "and") return if (Values.truthy(ev(r, ln))) Values.truthy(ev(r, rn)) else false
    if (op == "or") return if (Values.truthy(ev(r, ln))) true else Values.truthy(ev(r, rn))
    if (op == "??") { val l = ev(r, ln); return l ?: ev(r, rn) }
    val a = ev(r, ln)
    val b = ev(r, rn)
    when (op) {
        "==" -> return Values.equal(a, b)
        "!=" -> return !Values.equal(a, b)
        "<", "<=", ">", ">=" -> {
            if (a == null || b == null) return null
            val c = if (a is Double && b is Double) (if (a < b) -1 else if (a > b) 1 else 0)
            else if (a is String && b is String) Values.compareStrings(a, b)
            else return warn(r, WarningCode.TYPE, "${Values.typeOf(a)} $op ${Values.typeOf(b)}")
            return when (op) { "<" -> c < 0; "<=" -> c <= 0; ">" -> c > 0; else -> c >= 0 }
        }
        "+" -> {
            if (a is String || b is String) return checkString(r, Values.str(a) + Values.str(b))
            if (a == null || b == null) return null
            if (a is Double && b is Double) return num(r, a + b)
            if (a is List<*> && b is List<*>) {
                if (a.size + b.size > Limits.ITEMS) return warn(r, WarningCode.RANGE, "more than ${Limits.ITEMS} items")
                step(r, a.size + b.size)
                return a + b
            }
            return warn(r, WarningCode.TYPE, "${Values.typeOf(a)} + ${Values.typeOf(b)}")
        }
        else -> {
            if (a == null || b == null) return null
            if (a !is Double || b !is Double) return warn(r, WarningCode.TYPE, "${Values.typeOf(a)} $op ${Values.typeOf(b)}")
            if ((op == "/" || op == "%") && b == 0.0) return warn(r, WarningCode.MATH, "divided by zero")
            return num(r, when (op) { "-" -> a - b; "*" -> a * b; "/" -> a / b; else -> a % b })
        }
    }
}

private fun checkString(r: Run, s: String): Any? {
    if (s.length > Limits.STRING && s.codePointCount(0, s.length) > Limits.STRING) return warn(r, WarningCode.RANGE, "a string longer than ${Limits.STRING}")
    return s
}

// --- helpers ------------------------------------------------------------------------------------

private typealias Fn = (Any?, Int) -> Any?

private class Args(val r: Run, val v: List<Any?>, val nodes: List<Node>) {
    fun fn(i: Int): Fn? {
        val n = nodes.getOrNull(i)
        if (n !is Node.Lambda) return null
        return { x, idx ->
            step(r)
            val l = HashMap<String, Any?>()
            l[n.p[0]] = x
            if (n.p.size > 1) l[n.p[1]] = idx.toDouble()
            r.locals.add(l)
            try { ev(r, n.b) } finally { r.locals.removeAt(r.locals.size - 1) }
        }
    }
}

private class Helper(
    val min: Int,
    val max: Int,
    val fn: Set<Int> = emptySet(),
    val lazy: ((Run, List<Node>) -> Any?)? = null,
    val run: ((Args) -> Any?)? = null,
)

private fun callHelper(r: Run, f: String, nodes: List<Node>): Any? {
    val h = HELPERS[f]!!
    h.lazy?.let { return it(r, nodes) }
    val v = nodes.map { if (it is Node.Lambda) null else ev(r, it) }
    return h.run!!(Args(r, v, nodes))
}

private fun H(min: Int, max: Int, fn: Set<Int> = emptySet(), run: (Args) -> Any?) = Helper(min, max, fn, null, run)

private fun bad(x: Any?) = x == null || x === Bad

private fun wantNum(a: Args, i: Int, what: String = "a number"): Any? {
    val x = a.v.getOrNull(i) ?: return null
    if (x !is Number) { warn(a.r, WarningCode.TYPE, "$what where a ${Values.typeOf(x)} is"); return Bad }
    return x.toDouble()
}
private fun wantInt(a: Args, i: Int): Any? {
    val x = wantNum(a, i, "a whole number")
    if (x is Double && (x != Math.floor(x) || x.isInfinite())) { warn(a.r, WarningCode.TYPE, "a whole number where a fraction is"); return Bad }
    return x
}
private fun wantList(a: Args, i: Int): Any? {
    val x = a.v.getOrNull(i) ?: return null
    if (x !is List<*>) { warn(a.r, WarningCode.TYPE, "a list where a ${Values.typeOf(x)} is"); return Bad }
    return x
}
private fun wantMap(a: Args, i: Int): Any? {
    val x = a.v.getOrNull(i) ?: return null
    if (x !is Map<*, *>) { warn(a.r, WarningCode.TYPE, "a map where a ${Values.typeOf(x)} is"); return Bad }
    return x
}
private fun wantStr(a: Args, i: Int): Any? {
    val x = a.v.getOrNull(i) ?: return null
    if (x !is String) { warn(a.r, WarningCode.TYPE, "a string where a ${Values.typeOf(x)} is"); return Bad }
    return x
}

@Suppress("UNCHECKED_CAST")
private fun lst(x: Any?): List<Any?> = x as List<Any?>

/** Each element of a list through its function; null when the list isn't one. */
private fun each(a: Args, cb: (List<Any?>, Fn?) -> Any?): Any? {
    val l = wantList(a, 0)
    if (bad(l)) return null
    step(a.r, lst(l).size)
    return cb(lst(l), a.fn(1))
}

private val POW10 = doubleArrayOf(1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10)

private fun roundHalfAway(x: Double, d: Int): Double {
    val p = POW10[d]
    return Math.signum(x) * Math.floor(Math.abs(x) * p + 0.5) / p
}

private fun rank(v: Any?): Int = when (v) { null -> 4; is Number -> 0; is String -> 1; is Boolean -> 2; else -> 3 }

private fun compareKeys(x: Any?, y: Any?): Int {
    val a = rank(x)
    val b = rank(y)
    if (a != b) return a - b
    return when (a) {
        0 -> { val p = (x as Number).toDouble(); val q = (y as Number).toDouble(); if (p < q) -1 else if (p > q) 1 else 0 }
        1 -> Values.compareStrings(x as String, y as String)
        2 -> (if (x as Boolean) 1 else 0) - (if (y as Boolean) 1 else 0)
        else -> 0
    }
}

private fun sliceIdx(i: Int, n: Int): Int = if (i < 0) Math.max(0, n + i) else Math.min(i, n)

// dates

private fun wantDate(a: Args, i: Int): Any? {
    val x = a.v.getOrNull(i) ?: return null
    val p = Dates.parse(x)
    if (p == null) { warn(a.r, WarningCode.DATE, "${Values.json(x)} isn't a date"); return Bad }
    return p
}
private fun zone(r: Run): String? {
    val tz = r.env["timeZone"]
    if (tz !is String || !Dates.validZone(tz)) { warn(r, WarningCode.DATE, "no time zone ${Values.str(tz)}"); return null }
    return tz
}
private fun wall(r: Run, p: Dates.Parsed): Dates.Fields? = when (p) {
    is Dates.Parsed.Date -> p.f
    is Dates.Parsed.Local -> p.f
    is Dates.Parsed.Instant -> zone(r)?.let { Dates.toZone(p.ms, it) }
}
private fun instant(r: Run, p: Dates.Parsed): Long? = when (p) {
    is Dates.Parsed.Instant -> p.ms
    is Dates.Parsed.Date -> zone(r)?.let { Dates.fromZone(p.f, it) }
    is Dates.Parsed.Local -> zone(r)?.let { Dates.fromZone(p.f, it) }
}
private fun sameForm(r: Run, p: Dates.Parsed, f: Dates.Fields): Any? {
    if (f.y < Dates.MIN_YEAR || f.y > Dates.MAX_YEAR) return warn(r, WarningCode.RANGE, "a year outside 1–9999")
    return when (p) {
        is Dates.Parsed.Date -> Dates.formatLocalDate(f)
        is Dates.Parsed.Local -> Dates.formatLocal(f)
        is Dates.Parsed.Instant -> zone(r)?.let { Dates.formatInstant(Dates.fromZone(f, it)) }
    }
}
private fun shiftDays(f: Dates.Fields, n: Long): Dates.Fields {
    val c = Dates.civilFromDays(Dates.daysFromCivil(f.y, f.mo, f.d) + n)
    return f.copy(y = c.y, mo = c.mo, d = c.d)
}
private fun dateOf(f: Dates.Fields) = Dates.formatLocalDate(f)
private fun isoWeekday(f: Dates.Fields): Int {
    val z = Dates.daysFromCivil(f.y, f.mo, f.d) // 1970-01-01 was a Thursday (4)
    return (Math.floorMod(z + 3, 7L) + 1).toInt()
}
private fun startOfWeek(f: Dates.Fields, first: Int): Dates.Fields {
    val back = (isoWeekday(f) - first + 7) % 7
    return shiftDays(f.copy(h = 0, mi = 0, s = 0, ms = 0), -back.toLong())
}
private fun firstWeekday(a: Args, i: Int): Int? {
    val x: Any? = if (a.v.size > i) a.v[i] else (a.r.env["firstWeekday"] ?: 1.0)
    if (x !is Double || x != Math.floor(x) || x < 1 || x > 7) { warn(a.r, WarningCode.RANGE, "a week starts on a day from 1 (Monday) to 7 (Sunday)"); return null }
    return x.toInt()
}
private fun isoWeek(f: Dates.Fields): Int {
    val wd = isoWeekday(f)
    val thursday = Dates.civilFromDays(Dates.daysFromCivil(f.y, f.mo, f.d) + 4 - wd)
    val jan1 = Dates.daysFromCivil(thursday.y, 1, 1)
    return (Math.floorDiv(Dates.daysFromCivil(thursday.y, thursday.mo, thursday.d) - jan1, 7L) + 1).toInt()
}

private fun dateHelper(extra: Int = 0, get: (Dates.Fields, Args) -> Any?): Helper = H(1, 1 + extra) { a ->
    val d = wantDate(a, 0)
    if (bad(d)) null else {
        val f = wall(a.r, d as Dates.Parsed)
        if (f == null) null else get(f, a)
    }
}

/** An instant as a timer's `since` or `until` gives it: epoch milliseconds, or any date string (a local one in the person's zone); null when it isn't one. */
fun instantMillis(x: Any?, env: Map<String, Any?>): Long? {
    if (x is Double) return if (x.isFinite()) x.toLong() else null
    val p = Dates.parse(x) ?: return null
    return instant(Run(emptyMap(), env, 100, null), p)
}

private fun nowParsed(r: Run): Dates.Parsed.Instant? {
    val p = Dates.parse(r.env["now"])
    if (p !is Dates.Parsed.Instant) { warn(r, WarningCode.DATE, "env.now isn't an instant"); return null }
    return p
}

private fun d(x: Int): Double = x.toDouble()
private fun d(x: Long): Double = x.toDouble()

private fun extreme(a: Args, dir: Int): Any? {
    val items = if (a.v.size == 1 && a.v[0] is List<*>) lst(a.v[0]) else a.v
    step(a.r, items.size)
    var best: Double? = null
    for (x in items) {
        if (x == null) continue
        if (x !is Number) return warn(a.r, WarningCode.TYPE, "${if (dir < 0) "min" else "max"} of a ${Values.typeOf(x)}")
        val v = x.toDouble()
        if (best == null || (if (dir < 0) v < best else v > best)) best = v
    }
    return best
}

private fun total(a: Args, l: List<Any?>, f: Fn?, mean: Boolean): Any? {
    var s = 0.0
    var n = 0
    for (i in l.indices) {
        val x = if (f != null) f(l[i], i) else l[i]
        if (x == null) continue
        if (x !is Number) return warn(a.r, WarningCode.TYPE, "${if (mean) "avg" else "sum"} of a ${Values.typeOf(x)}")
        s += x.toDouble()
        n++
    }
    if (mean) return if (n > 0) num(a.r, s / n) else null
    return num(a.r, s)
}

private val NUM_RE = Regex("^[+-]?([0-9]+\\.?[0-9]*|\\.[0-9]+)([eE][+-]?[0-9]+)?$")

private fun isWhiteSpace(cp: Int) = cp in 0x09..0x0D || cp == 0x20 || cp == 0x85 || cp == 0xA0 || cp == 0x1680 || cp in 0x2000..0x200A ||
    cp == 0x2028 || cp == 0x2029 || cp == 0x202F || cp == 0x205F || cp == 0x3000

private fun cldrOf(r: Run): Cldr? = r.cldr

private val LOCK = Any()

private val HELPERS: Map<String, Helper> = buildMap {
    // logic
    put("if", Helper(2, 3, lazy = { r, a -> if (Values.truthy(ev(r, a[0]))) ev(r, a[1]) else if (a.size > 2) ev(r, a[2]) else null }))
    put("coalesce", Helper(1, Int.MAX_VALUE, lazy = { r, a ->
        var out: Any? = null
        for (n in a) { val v = ev(r, n); if (v != null) { out = v; break } }
        out
    }))
    put("type", H(1, 1) { a -> Values.typeOf(a.v[0]) })
    put("isEmpty", H(1, 1) { a ->
        val x = a.v[0]
        x == null || x == "" || (x is List<*> && x.isEmpty()) || (x is Map<*, *> && x.isEmpty())
    })
    put("bool", H(1, 1) { a -> Values.truthy(a.v[0]) })
    put("str", H(1, 1) { a -> checkString(a.r, Values.str(a.v[0])) })
    put("num", H(1, 1) { a ->
        val x = a.v[0]
        when {
            x == null -> null
            x is Number -> x.toDouble()
            x !is String -> warn(a.r, WarningCode.TYPE, "num of a ${Values.typeOf(x)}")
            else -> {
                val t = x.trim { it == ' ' || it == '\t' || it == '\n' || it == '\r' }
                if (!NUM_RE.matches(t)) null else {
                    val n = t.toDouble()
                    if (n.isNaN() || n.isInfinite()) null else if (n == 0.0) 0.0 else n
                }
            }
        }
    })

    // numbers
    fun unaryNum(name: String, f: (Double) -> Double) = put(name, H(1, 1) { a -> val x = wantNum(a, 0); if (bad(x)) null else num(a.r, f(x as Double)) })
    unaryNum("abs") { Math.abs(it) }
    unaryNum("floor") { Math.floor(it) }
    unaryNum("ceil") { Math.ceil(it) }
    unaryNum("trunc") { if (it < 0) Math.ceil(it) else Math.floor(it) }
    put("round", H(1, 2) { a ->
        val x = wantNum(a, 0)
        val dd = if (a.v.size > 1) wantInt(a, 1) else 0.0
        if (bad(x) || bad(dd)) null
        else if ((dd as Double) < 0 || dd > 10) warn(a.r, WarningCode.RANGE, "round to 0–10 decimals")
        else num(a.r, roundHalfAway(x as Double, dd.toInt()))
    })
    put("pow", H(2, 2) { a ->
        val x = wantNum(a, 0); val y = wantNum(a, 1)
        if (bad(x) || bad(y)) null else num(a.r, Math.pow(x as Double, y as Double))
    })
    put("sqrt", H(1, 1) { a ->
        val x = wantNum(a, 0)
        if (bad(x) || x == null) null else if ((x as Double) < 0) warn(a.r, WarningCode.MATH, "the square root of a negative number") else num(a.r, Math.sqrt(x))
    })
    unaryNum("sin") { Math.sin(it) }
    unaryNum("cos") { Math.cos(it) }
    put("atan2", H(2, 2) { a ->
        val y = wantNum(a, 0); val x = wantNum(a, 1)
        if (bad(y) || bad(x) || y == null || x == null) null else num(a.r, Math.atan2(y as Double, x as Double))
    })
    put("pi", H(0, 0) { _ -> Math.PI })
    put("parseNumber", H(1, 2) { a ->
        val t = wantStr(a, 0)
        if (bad(t) || t == null) return@H null
        val dec = if (a.v.size > 1) a.v[1] else (a.r.env["decimal"] ?: ".")
        if (dec != "." && dec != ",") return@H warn(a.r, WarningCode.RANGE, "the decimal separator is \".\" or \",\"")
        app.ownwing.adaptive.Parsing.parseNumber(t as String, (dec as String)[0])
    })
    put("parseDuration", H(1, 1) { a ->
        val t = wantStr(a, 0)
        if (bad(t) || t == null) null else app.ownwing.adaptive.Parsing.parseDuration(t as String)
    })
    put("urlEncode", H(1, 1) { a ->
        val x = a.v[0]
        if (x == null) "" else checkString(a.r, app.ownwing.adaptive.Parsing.urlEncode(if (x is String) x else Values.str(x)))
    })
    put("min", H(1, Int.MAX_VALUE) { a -> extreme(a, -1) })
    put("max", H(1, Int.MAX_VALUE) { a -> extreme(a, 1) })
    put("clamp", H(3, 3) { a ->
        val x = wantNum(a, 0); val lo = wantNum(a, 1); val hi = wantNum(a, 2)
        if (bad(x) || bad(lo) || bad(hi)) null
        else if ((lo as Double) > (hi as Double)) warn(a.r, WarningCode.RANGE, "clamp's low is above its high")
        else Math.min(Math.max(x as Double, lo), hi)
    })
    put("sum", H(1, 2, setOf(1)) { a -> each(a) { l, f -> total(a, l, f, false) } })
    put("avg", H(1, 2, setOf(1)) { a -> each(a) { l, f -> total(a, l, f, true) } })
    put("fixed", H(2, 2) { a ->
        val x = wantNum(a, 0); val dd = wantInt(a, 1)
        if (bad(x) || bad(dd)) null
        else if ((dd as Double) < 0 || dd > 10) warn(a.r, WarningCode.RANGE, "fixed to 0–10 decimals")
        else if (Math.abs(x as Double) >= 1e21) warn(a.r, WarningCode.RANGE, "too large for fixed")
        else {
            var v = roundHalfAway(x, dd.toInt())
            if (v == 0.0) v = 0.0
            BigDecimal(v).setScale(dd.toInt(), RoundingMode.HALF_UP).toPlainString()
        }
    })
    put("padStart", H(2, 3) { a ->
        val s = Values.cp(Values.str(a.v[0]))
        val n = wantInt(a, 1)
        val ch = if (a.v.size > 2) wantStr(a, 2) else " "
        if (bad(n) || bad(ch)) null
        else if (Values.cp(ch as String).size != 1) warn(a.r, WarningCode.RANGE, "padStart pads with one character")
        else if ((n as Double) > Limits.STRING) warn(a.r, WarningCode.RANGE, "too long")
        else ch.repeat(Math.max(0, n.toInt() - s.size)) + Values.fromCp(s)
    })

    // strings and lists
    put("len", H(1, 1) { a ->
        when (val x = a.v[0]) {
            null -> 0.0
            is String -> d(x.codePointCount(0, x.length))
            is List<*> -> d(x.size)
            is Map<*, *> -> d(x.size)
            else -> warn(a.r, WarningCode.TYPE, "len of a ${Values.typeOf(x)}")
        }
    })
    put("upper", H(1, 1) { a -> val s = wantStr(a, 0); if (bad(s)) null else (s as String).uppercase(java.util.Locale.ROOT) })
    put("lower", H(1, 1) { a -> val s = wantStr(a, 0); if (bad(s)) null else (s as String).lowercase(java.util.Locale.ROOT) })
    put("trim", H(1, 1) { a ->
        val s = wantStr(a, 0)
        if (bad(s)) null else {
            val c = Values.cp(s as String)
            var i = 0
            var j = c.size
            while (i < j && isWhiteSpace(c[i])) i++
            while (j > i && isWhiteSpace(c[j - 1])) j--
            Values.fromCp(c, i, j)
        }
    })
    put("contains", H(2, 2) { a ->
        val x = a.v[0]; val y = a.v[1]
        when {
            x == null -> false
            x is String -> if (y is String) x.contains(y) else warn(a.r, WarningCode.TYPE, "contains in a string takes a string")
            x is List<*> -> { step(a.r, x.size); x.any { Values.equal(it, y) } }
            x is Map<*, *> -> if (y is String) x.containsKey(y) else warn(a.r, WarningCode.TYPE, "a map's key is a string")
            else -> warn(a.r, WarningCode.TYPE, "contains in a ${Values.typeOf(x)}")
        }
    })
    put("startsWith", H(2, 2) { a -> val s = wantStr(a, 0); val t = wantStr(a, 1); if (bad(s) || bad(t)) null else (s as String).startsWith(t as String) })
    put("endsWith", H(2, 2) { a -> val s = wantStr(a, 0); val t = wantStr(a, 1); if (bad(s) || bad(t)) null else (s as String).endsWith(t as String) })
    put("split", H(2, 2) { a ->
        val s = wantStr(a, 0); val sep = wantStr(a, 1)
        if (bad(s) || bad(sep)) null else {
            val out: List<String> = if (sep == "") Values.cp(s as String).map { String(Character.toChars(it)) } else splitJs(s as String, sep as String)
            if (out.size > Limits.ITEMS) warn(a.r, WarningCode.RANGE, "more than ${Limits.ITEMS} items")
            else { step(a.r, out.size); out }
        }
    })
    put("join", H(1, 2) { a ->
        val l = wantList(a, 0)
        val sep = if (a.v.size > 1) wantStr(a, 1) else ""
        if (bad(l) || bad(sep)) null else { step(a.r, lst(l).size); checkString(a.r, lst(l).joinToString(sep as String) { Values.str(it) }) }
    })
    put("replace", H(3, 3) { a ->
        val s = wantStr(a, 0); val f = wantStr(a, 1); val w = wantStr(a, 2)
        if (bad(s) || bad(f) || bad(w)) null else if (f == "") s else checkString(a.r, (s as String).replace(f as String, w as String))
    })
    put("slice", H(2, 3) { a ->
        val x = a.v[0]
        val st = wantInt(a, 1)
        val en = if (a.v.size > 2) wantInt(a, 2) else null
        if (x == null || bad(st) || en === Bad) null
        else if (x is String) {
            val c = Values.cp(x)
            val s = sliceIdx((st as Double).toInt(), c.size)
            val e = if (en == null) c.size else sliceIdx((en as Double).toInt(), c.size)
            val out = Values.fromCp(c, s, Math.max(s, e))
            step(a.r, Math.max(0, e - s))
            out
        } else if (x is List<*>) {
            val s = sliceIdx((st as Double).toInt(), x.size)
            val e = if (en == null) x.size else sliceIdx((en as Double).toInt(), x.size)
            val out = x.subList(s, Math.max(s, e)).toList()
            step(a.r, out.size)
            out
        } else warn(a.r, WarningCode.TYPE, "slice of a ${Values.typeOf(x)}")
    })
    put("indexOf", H(2, 2) { a ->
        val x = a.v[0]; val y = a.v[1]
        when {
            x == null -> -1.0
            x is String -> if (y !is String) warn(a.r, WarningCode.TYPE, "indexOf in a string takes a string") else {
                val i = x.indexOf(y)
                if (i < 0) -1.0 else d(x.codePointCount(0, i))
            }
            x is List<*> -> { step(a.r, x.size); d(x.indexOfFirst { Values.equal(it, y) }) }
            else -> warn(a.r, WarningCode.TYPE, "indexOf in a ${Values.typeOf(x)}")
        }
    })

    // lists
    put("first", H(1, 1) { a -> val l = wantList(a, 0); if (bad(l)) null else lst(l).firstOrNull() })
    put("last", H(1, 1) { a -> val l = wantList(a, 0); if (bad(l)) null else lst(l).lastOrNull() })
    put("filter", H(2, 2, setOf(1)) { a -> each(a) { l, f -> l.filterIndexed { i, x -> Values.truthy(f!!(x, i)) } } })
    put("map", H(2, 2, setOf(1)) { a -> each(a) { l, f -> l.mapIndexed { i, x -> f!!(x, i) } } })
    put("find", H(2, 2, setOf(1)) { a -> each(a) { l, f -> var out: Any? = null; for ((i, x) in l.withIndex()) if (Values.truthy(f!!(x, i))) { out = x; break }; out } })
    put("findIndex", H(2, 2, setOf(1)) { a -> each(a) { l, f -> var out = -1; for ((i, x) in l.withIndex()) if (Values.truthy(f!!(x, i))) { out = i; break }; d(out) } })
    put("some", H(2, 2, setOf(1)) { a -> each(a) { l, f -> var out = false; for ((i, x) in l.withIndex()) if (Values.truthy(f!!(x, i))) { out = true; break }; out } })
    put("every", H(2, 2, setOf(1)) { a -> each(a) { l, f -> var out = true; for ((i, x) in l.withIndex()) if (!Values.truthy(f!!(x, i))) { out = false; break }; out } })
    put("count", H(1, 2, setOf(1)) { a -> each(a) { l, f -> if (f != null) d(l.withIndex().count { (i, x) -> Values.truthy(f(x, i)) }) else d(l.size) } })
    put("sort", H(1, 3, setOf(1)) { a ->
        val l = wantList(a, 0)
        if (bad(l)) return@H null
        val order = if (a.v.size > 2) wantStr(a, 2) else "asc"
        if (bad(order)) return@H null
        if (order != "asc" && order != "desc") return@H warn(a.r, WarningCode.RANGE, "sort's order is \"asc\" or \"desc\"")
        val f = a.fn(1)
        step(a.r, lst(l).size)
        class K(val x: Any?, val k: Any?, val i: Int)
        val keyed = lst(l).mapIndexed { i, x -> K(x, if (f != null) f(x, i) else x, i) }
        val dir = if (order == "desc") -1 else 1
        keyed.sortedWith { p, q ->
            val rp = rank(p.k)
            val rq = rank(q.k)
            if (rp == 4 || rq == 4) { if (rp == rq) p.i - q.i else if (rp == 4) 1 else -1 }
            else { val c = dir * compareKeys(p.k, q.k); if (c != 0) c else p.i - q.i }
        }.map { it.x }
    })
    put("reverse", H(1, 1) { a ->
        val x = a.v[0]
        if (x is String) Values.fromCp(Values.cp(x).reversedArray())
        else { val l = wantList(a, 0); if (bad(l)) null else lst(l).reversed() }
    })
    put("unique", H(1, 1) { a ->
        val l = wantList(a, 0)
        if (bad(l)) null else {
            step(a.r, lst(l).size)
            val out = ArrayList<Any?>()
            for (x in lst(l)) { step(a.r, out.size); if (out.none { Values.equal(x, it) }) out.add(x) }
            out
        }
    })
    put("flatten", H(1, 1) { a ->
        val l = wantList(a, 0)
        if (bad(l)) null else {
            val out = ArrayList<Any?>()
            for (x in lst(l)) if (x is List<*>) out.addAll(x) else out.add(x)
            if (out.size > Limits.ITEMS) warn(a.r, WarningCode.RANGE, "more than ${Limits.ITEMS} items") else { step(a.r, out.size); out }
        }
    })
    put("range", H(1, 3) { a ->
        val n = a.v.indices.map { wantInt(a, it) }
        if (n.any { bad(it) }) return@H null
        val from: Double; val to: Double; val by: Double
        if (n.size == 1) { from = 0.0; to = n[0] as Double; by = 1.0 } else { from = n[0] as Double; to = n[1] as Double; by = if (n.size > 2) n[2] as Double else 1.0 }
        if (by == 0.0) return@H warn(a.r, WarningCode.RANGE, "range's step is 0")
        val count = Math.max(0.0, Math.ceil((to - from) / by))
        if (count > Limits.ITEMS) return@H warn(a.r, WarningCode.RANGE, "more than ${Limits.ITEMS} items")
        step(a.r, count.toInt())
        List(count.toInt()) { from + it * by }
    })
    put("groupBy", H(2, 2, setOf(1)) { a ->
        each(a) { l, f ->
            class G(val key: Any?, val items: ArrayList<Any?>)
            val out = ArrayList<G>()
            for ((i, x) in l.withIndex()) {
                val k = f!!(x, i)
                val g = out.firstOrNull { Values.equal(it.key, k) }
                if (g != null) g.items.add(x) else out.add(G(k, arrayListOf(x)))
            }
            out.map { linkedMapOf<String, Any?>("key" to it.key, "items" to it.items) }
        }
    })
    put("append", H(2, 2) { a ->
        val l = wantList(a, 0)
        if (l === Bad) null
        else {
            val items = if (l == null) emptyList<Any?>() else lst(l)
            if (items.size >= Limits.ITEMS) warn(a.r, WarningCode.RANGE, "more than ${Limits.ITEMS} items")
            else { step(a.r, items.size); items + arrayListOf(a.v[1]) }
        }
    })
    put("remove", H(2, 2) { a ->
        val l = wantList(a, 0)
        if (bad(l)) null else { step(a.r, lst(l).size); lst(l).filter { !Values.equal(it, a.v[1]) } }
    })
    put("removeAt", H(2, 2) { a ->
        val l = wantList(a, 0); val i = wantInt(a, 1)
        if (bad(l) || bad(i)) null else {
            val x = lst(l)
            step(a.r, x.size)
            val k = i as Double
            if (k >= 0 && k < x.size) x.filterIndexed { j, _ -> j != k.toInt() } else x.toList()
        }
    })
    put("setAt", H(3, 3) { a ->
        val l = wantList(a, 0); val i = wantInt(a, 1)
        if (bad(l) || bad(i)) null else {
            val x = lst(l)
            val k = i as Double
            if (k < 0 || k >= x.size) warn(a.r, WarningCode.RANGE, "no item ${Values.str(k)}")
            else { step(a.r, x.size); x.mapIndexed { j, v -> if (j == k.toInt()) a.v[2] else v } }
        }
    })
    put("keys", H(1, 1) { a -> val m = wantMap(a, 0); if (bad(m)) null else (m as Map<*, *>).keys.toList() })
    put("values", H(1, 1) { a -> val m = wantMap(a, 0); if (bad(m)) null else (m as Map<*, *>).values.toList() })
    put("entries", H(1, 1) { a -> val m = wantMap(a, 0); if (bad(m)) null else (m as Map<*, *>).entries.map { linkedMapOf<String, Any?>("key" to it.key, "value" to it.value) } })
    put("get", H(2, 3) { a ->
        val x = a.v[0]; val k = a.v[1]
        val dflt = a.v.getOrNull(2)
        if (x == null || k == null) return@H dflt
        val v: Any? = when (x) {
            is List<*> -> {
                if (k !is Double || k != Math.floor(k)) return@H warn(a.r, WarningCode.TYPE, "a list's index is a whole number")
                x.getOrNull(k.toInt())
            }
            is Map<*, *> -> {
                if (k !is String) return@H warn(a.r, WarningCode.TYPE, "a map's key is a string")
                if (x.containsKey(k)) x[k] else null
            }
            else -> return@H warn(a.r, WarningCode.TYPE, "get from a ${Values.typeOf(x)}")
        }
        v ?: dflt
    })
    put("set", H(3, 3) { a ->
        val m = wantMap(a, 0); val k = wantStr(a, 1)
        if (m === Bad || bad(k)) null else {
            val out = LinkedHashMap<String, Any?>()
            if (m != null) for ((kk, vv) in m as Map<*, *>) out[kk as String] = vv
            out[k as String] = a.v[2]
            out
        }
    })
    put("merge", H(1, Int.MAX_VALUE) { a ->
        val out = LinkedHashMap<String, Any?>()
        for (i in a.v.indices) {
            val m = wantMap(a, i)
            if (m === Bad) return@H null
            if (m != null) for ((k, v) in m as Map<*, *>) out[k as String] = v
        }
        out
    })

    // dates
    put("now", H(0, 0) { a -> nowParsed(a.r)?.let { Dates.formatInstant(it.ms) } })
    put("today", H(0, 0) { a -> nowParsed(a.r)?.let { p -> wall(a.r, p)?.let { dateOf(it) } } })
    put("date", dateHelper { f, _ -> dateOf(f) })
    put("instant", H(1, 1) { a ->
        val dd = wantDate(a, 0)
        val ms = if (bad(dd)) null else instant(a.r, dd as Dates.Parsed)
        if (ms == null) null else Dates.formatInstant(ms)
    })
    put("toLocal", dateHelper { f, _ -> Dates.formatLocal(f) })
    put("year", dateHelper { f, _ -> d(f.y) })
    put("month", dateHelper { f, _ -> d(f.mo) })
    put("day", dateHelper { f, _ -> d(f.d) })
    put("weekday", dateHelper { f, _ -> d(isoWeekday(f)) })
    put("hour", dateHelper { f, _ -> d(f.h) })
    put("minute", dateHelper { f, _ -> d(f.mi) })
    put("minutes", dateHelper { f, _ -> d(f.h * 60 + f.mi) })
    put("week", dateHelper { f, _ -> d(isoWeek(f)) })
    put("daysInMonth", dateHelper { f, _ -> d(Dates.monthLength(f.y, f.mo)) })
    put("startOfMonth", dateHelper { f, _ -> dateOf(f.copy(d = 1)) })
    put("endOfMonth", dateHelper { f, _ -> dateOf(f.copy(d = Dates.monthLength(f.y, f.mo))) })
    put("startOfWeek", dateHelper(1) { f, a -> firstWeekday(a, 1)?.let { dateOf(startOfWeek(f, it)) } })
    put("monthGrid", dateHelper(1) { f, a ->
        val first = firstWeekday(a, 1)
        if (first == null) null else {
            val start = startOfWeek(f.copy(d = 1), first)
            step(a.r, 42)
            List(42) { dateOf(shiftDays(start, it.toLong())) }
        }
    })
    put("days", H(2, 2) { a ->
        val dd = wantDate(a, 0); val n = wantInt(a, 1)
        if (bad(dd) || bad(n)) null
        else if ((n as Double) < 0 || n > Limits.ITEMS) warn(a.r, WarningCode.RANGE, "0–${Limits.ITEMS} days")
        else {
            val f = wall(a.r, dd as Dates.Parsed)
            if (f == null) null else { step(a.r, n.toInt()); List(n.toInt()) { dateOf(shiftDays(f, it.toLong())) } }
        }
    })
    put("addDays", H(2, 2) { a ->
        val dd = wantDate(a, 0); val n = wantInt(a, 1)
        if (bad(dd) || bad(n)) null else wall(a.r, dd as Dates.Parsed)?.let { sameForm(a.r, dd, shiftDays(it, (n as Double).toLong())) }
    })
    put("addMonths", H(2, 2) { a ->
        val dd = wantDate(a, 0); val n = wantInt(a, 1)
        if (bad(dd) || bad(n)) return@H null
        val f = wall(a.r, dd as Dates.Parsed) ?: return@H null
        val total = f.y * 12L + (f.mo - 1) + (n as Double).toLong()
        val y = Math.floorDiv(total, 12L)
        val mo = (total - y * 12 + 1).toInt()
        if (y < Dates.MIN_YEAR || y > Dates.MAX_YEAR) return@H warn(a.r, WarningCode.RANGE, "a year outside 1–9999")
        sameForm(a.r, dd, f.copy(y = y.toInt(), mo = mo, d = Math.min(f.d, Dates.monthLength(y.toInt(), mo))))
    })
    put("addMinutes", H(2, 2) { a ->
        val dd = wantDate(a, 0); val n = wantNum(a, 1)
        if (bad(dd) || bad(n)) return@H null
        val p = dd as Dates.Parsed
        val mins = n as Double
        if (p is Dates.Parsed.Instant) {
            Dates.formatInstant(Math.round(p.ms + mins * 60000.0)) ?: warn(a.r, WarningCode.RANGE, "a year outside 1–9999")
        } else {
            val f0 = if (p is Dates.Parsed.Date) p.f else (p as Dates.Parsed.Local).f
            val f = Dates.utcToFields(Math.round(Dates.fieldsToUtc(f0) + mins * 60000.0))
            if (f.y < Dates.MIN_YEAR || f.y > Dates.MAX_YEAR) warn(a.r, WarningCode.RANGE, "a year outside 1–9999") else Dates.formatLocal(f)
        }
    })
    put("diffDays", H(2, 2) { a ->
        val x = wantDate(a, 0); val y = wantDate(a, 1)
        if (bad(x) || bad(y)) return@H null
        val f = wall(a.r, x as Dates.Parsed); val g = wall(a.r, y as Dates.Parsed)
        if (f == null || g == null) null else d(Dates.daysFromCivil(g.y, g.mo, g.d) - Dates.daysFromCivil(f.y, f.mo, f.d))
    })
    put("diffMinutes", H(2, 2) { a ->
        val x = wantDate(a, 0); val y = wantDate(a, 1)
        if (bad(x) || bad(y)) return@H null
        val p = instant(a.r, x as Dates.Parsed); val q = instant(a.r, y as Dates.Parsed)
        if (p == null || q == null) null else num(a.r, (q - p) / 60000.0)
    })
    put("compareDates", H(2, 2) { a ->
        val x = wantDate(a, 0); val y = wantDate(a, 1)
        if (bad(x) || bad(y)) return@H null
        val p = instant(a.r, x as Dates.Parsed); val q = instant(a.r, y as Dates.Parsed)
        if (p == null || q == null) null else if (p < q) -1.0 else if (p > q) 1.0 else 0.0
    })
    put("sameDay", H(2, 2) { a ->
        val x = wantDate(a, 0); val y = wantDate(a, 1)
        if (bad(x) || bad(y)) return@H null
        val f = wall(a.r, x as Dates.Parsed); val g = wall(a.r, y as Dates.Parsed)
        if (f != null && g != null) f.y == g.y && f.mo == g.mo && f.d == g.d else null
    })
    put("at", H(2, 2) { a ->
        val dd = wantDate(a, 0); val m = wantNum(a, 1)
        if (bad(dd) || bad(m)) return@H null
        val f = wall(a.r, dd as Dates.Parsed)
        val tz = zone(a.r)
        if (f == null || tz == null) return@H null
        val local = Dates.utcToFields(Dates.daysFromCivil(f.y, f.mo, f.d) * 86400000L + Math.round((m as Double) * 60000.0))
        if (local.y < Dates.MIN_YEAR || local.y > Dates.MAX_YEAR) return@H warn(a.r, WarningCode.RANGE, "a year outside 1–9999")
        Dates.formatInstant(Dates.fromZone(local, tz))
    })

    // formatting in the person's language and time zone
    put("formatDate", H(1, 2) { a ->
        val dd = wantDate(a, 0)
        val style = if (a.v.size > 1) wantStr(a, 1) else "date"
        if (bad(dd) || bad(style)) return@H null
        val f = wall(a.r, dd as Dates.Parsed) ?: return@H null
        val skeleton = DATE_STYLES[style as String] ?: return@H warn(a.r, WarningCode.RANGE, "no date style $style")
        val c = cldrOf(a.r) ?: return@H warn(a.r, WarningCode.RANGE, "no formatting data on this device")
        c.formatDate(f, skeleton, a.r.env["locale"] as? String ?: "en-US", a.r.env["hour12"] as? Boolean)
    })
    put("formatNumber", H(1, 2) { a ->
        val x = wantNum(a, 0)
        val o = if (a.v.size > 1) wantMap(a, 1) else emptyMap<String, Any?>()
        if (bad(x) || o === Bad) return@H null
        val opts = numberOptions((o ?: emptyMap<String, Any?>()) as Map<*, *>)
        if (opts is String) return@H warn(a.r, WarningCode.RANGE, opts)
        val c = cldrOf(a.r) ?: return@H warn(a.r, WarningCode.RANGE, "no formatting data on this device")
        c.formatNumber(x as Double, opts as NumberOptions, a.r.env["locale"] as? String ?: "en-US") ?: warn(a.r, WarningCode.RANGE, "these decimals don't fit this style")
    })
    put("formatRelative", H(1, 1) { a ->
        val dd = wantDate(a, 0)
        val now = nowParsed(a.r)
        if (bad(dd) || now == null) return@H null
        val ms = instant(a.r, dd as Dates.Parsed)
        val f = wall(a.r, dd)
        val n = wall(a.r, now)
        if (ms == null || f == null || n == null) return@H null
        val days = (Dates.daysFromCivil(f.y, f.mo, f.d) - Dates.daysFromCivil(n.y, n.mo, n.d)).toInt()
        val c = cldrOf(a.r) ?: return@H warn(a.r, WarningCode.RANGE, "no formatting data on this device")
        c.formatRelative((ms - now.ms) / 1000.0, days, a.r.env["locale"] as? String ?: "en-US")
    })
    // durations (a timer's text; README § 8.4)
    put("durationSince", H(1, 1) { a ->
        val dd = wantDate(a, 0)
        val now = nowParsed(a.r)
        if (bad(dd) || now == null) return@H null
        val ms = instant(a.r, dd as Dates.Parsed) ?: return@H null
        d(now.ms - ms)
    })
    put("formatDuration", H(1, 2) { a ->
        val ms = wantNum(a, 0)
        val format = if (a.v.size > 1) wantStr(a, 1) else "auto"
        if (bad(ms) || bad(format)) return@H null
        if ((ms as Double) > 8.64e15) return@H warn(a.r, WarningCode.RANGE, "a duration beyond 8.64e15 ms")
        val c = cldrOf(a.r) ?: return@H warn(a.r, WarningCode.RANGE, "no formatting data on this device")
        app.ownwing.adaptive.Durations.format(ms, format as String, a.r.env["locale"] as? String ?: "en-US", c) ?: warn(a.r, WarningCode.RANGE, "no duration format $format")
    })
}

/** JS `String.split(sep)` for a non-empty separator (a trailing empty part is kept). */
private fun splitJs(s: String, sep: String): List<String> {
    val out = ArrayList<String>()
    var from = 0
    while (true) {
        val i = s.indexOf(sep, from)
        if (i < 0) { out.add(s.substring(from)); break }
        out.add(s.substring(from, i))
        from = i + sep.length
    }
    return out
}

private val NUMBER_OPTIONS = setOf("style", "decimals", "minDecimals", "maxDecimals", "grouping", "currency", "sign")

/** formatNumber's options, checked: [NumberOptions], or the reason they are wrong. */
private fun numberOptions(o: Map<*, *>): Any {
    for (k in o.keys) if (k !in NUMBER_OPTIONS) return "formatNumber has no option $k"
    val style = o["style"] ?: "decimal"
    if (style != "decimal" && style != "percent" && style != "currency" && style != "compact") return "no number style ${Values.str(style)}"
    fun int(k: String): Any? {
        val v = o[k] ?: return null
        if (v !is Double || v != Math.floor(v) || v < 0 || v > 10) return Bad
        return v.toInt()
    }
    var min = int("minDecimals")
    var max = int("maxDecimals")
    val dec = int("decimals")
    if (dec != null) { min = dec; max = dec }
    if (min === Bad || max === Bad) return "decimals are whole numbers from 0 to 10"
    if (min != null && max != null && (min as Int) > (max as Int)) return "minDecimals is above maxDecimals"
    var currency: String? = null
    if (style == "currency") {
        val c = o["currency"]
        if (c !is String || !Regex("^[A-Z]{3}$").matches(c)) return "a currency is its ISO 4217 code, like EUR"
        currency = c
    } else if (o["currency"] != null) return "currency goes with style currency"
    var grouping = true
    if (o.containsKey("grouping")) { grouping = o["grouping"] as? Boolean ?: return "grouping is true or false" }
    var always = false
    if (o.containsKey("sign")) {
        val s = o["sign"]
        if (s != "auto" && s != "always") return "sign is \"auto\" or \"always\""
        always = s == "always"
    }
    return NumberOptions(style as String, min as Int?, max as Int?, grouping, currency, always)
}

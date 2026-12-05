package app.ownwing.adaptive

import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.expr.Values
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Revision 3's `math`, `parsing`, `shortcuts` and `fills.patterns` in packages/contracts/ui/vectors.json, and the arcs' geometry. */
class RevisionThreeVectorsTest {
    private val root = JsonObject(Json.parseToJsonElement(File(System.getProperty("ownwing.contracts"), "ui/vectors.json").readText()).jsonObject)

    private fun run(section: String): List<String> {
        CldrHolder.cldr = Icu4jCldr()
        val baseEnv = Json2.toValue(root["env"]!!) as Map<*, *>
        val baseScope = Json2.toValue(root["scope"]!!) as Map<*, *>
        val failures = ArrayList<String>()
        for (c in root[section]!!.jsonObject["cases"]!!.jsonArray) {
            val o = c.jsonObject
            val env = LinkedHashMap<String, Any?>(); baseEnv.forEach { (k, v) -> env[k as String] = v }
            (o["env"]?.let { Json2.toValue(it) } as Map<*, *>?)?.forEach { (k, v) -> env[k as String] = v }
            val scope = LinkedHashMap<String, Any?>(); baseScope.forEach { (k, v) -> scope[k as String] = v }
            val expr = o["expr"]!!.jsonPrimitive.content
            val r = Evaluator.evaluate(expr, scope, env)
            if (o["error"] != null) {
                if (r.warnings.none { it.code.code == "parse" }) failures += "$expr: expected a parse error"
                continue
            }
            val want = Json2.toValue(o["expect"]!!)
            val approx = o["approx"]?.jsonPrimitive?.boolean == true
            val got = r.value
            val ok = if (approx && got is Double && want is Double) {
                if (want == 0.0) got == 0.0 else Math.abs(got - want) <= 1e-12 * Math.abs(want)
            } else Values.equal(got, want)
            if (!ok) { failures += "$expr: expected ${Values.json(want)} got ${Values.json(got)} ${r.warnings}"; continue }
            val warn = o["warn"]?.jsonPrimitive?.content
            if (warn == null && r.warnings.isNotEmpty()) failures += "$expr: unexpected warning ${r.warnings}"
            else if (warn != null && r.warnings.none { it.code.code == warn }) failures += "$expr: expected warning $warn, got ${r.warnings}"
        }
        return failures
    }

    @Test fun math() { val f = run("math"); assertTrue(f.joinToString("\n"), f.isEmpty()) }
    @Test fun parsing() { val f = run("parsing"); assertTrue(f.joinToString("\n"), f.isEmpty()) }

    @Test fun shortcuts() {
        val cases = root["shortcuts"]!!.jsonObject["cases"]!!.jsonArray
        assertEquals(146, cases.size)
        val failures = ArrayList<String>()
        for (c in cases) {
            val o = c.jsonObject
            val input = o["input"]!!.jsonPrimitive.content
            val p = Shortcuts.parse(input)
            val refused = o["refused"]?.jsonPrimitive?.content
            if (refused != null) {
                if (p !is Shortcuts.Parse.Refused || p.reason.code != refused) failures += "'$input': expected $refused, got $p"
            } else if (p !is Shortcuts.Parse.Ok || p.canonical != o["canonical"]!!.jsonPrimitive.content || p.bare != o["bare"]!!.jsonPrimitive.boolean) failures += "'$input': got $p"
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }

    @Test fun patterns() {
        val pat = root["fills"]!!.jsonObject["patterns"]!!.jsonObject
        val failures = ArrayList<String>()
        for (c in pat["valid"]!!.jsonArray) {
            val o = c.jsonObject
            if (Fills.check(Json2.toValue(o["fill"]!!)).ok != o["ok"]!!.jsonPrimitive.boolean) failures += "valid ${o["name"]}"
        }
        val tokens = root["fills"]!!.jsonObject["tokens"]!!.jsonObject
        for (c in pat["ink"]!!.jsonArray) {
            val o = c.jsonObject
            val scheme = tokens[o["scheme"]!!.jsonPrimitive.content]!!.jsonObject
            val resolve = { s: String -> (if (s == "clear") scheme["surface"]!!.jsonPrimitive.content else scheme[s]?.jsonPrimitive?.content ?: s).let { Fills.parseHex(it) } }
            val backdrop = Fills.parseHex(scheme["surface"]!!.jsonPrimitive.content)!!
            val fill = Json2.toValue(o["fill"]!!)
            val l = Fills.luminance(fill, resolve, backdrop)
            if (l == null || Math.abs(l - o["luminance"]!!.jsonPrimitive.double) > 0.0001) failures += "ink ${o["name"]}: luminance $l"
            val verdict = Fills.inkOn(fill, resolve, backdrop)?.name?.lowercase()
            if (verdict != o["ink"]!!.jsonPrimitive.content) failures += "ink ${o["name"]}: $verdict"
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }

    @Test fun arcs() {
        // a quarter circle: one curve, ending on the point, control points the kappa distance away
        val q = Arcs.cubics(10.0, 0.0, 10.0, 10.0, 0.0, false, true, 0.0, 10.0)!!
        assertEquals(1, q.size)
        assertEquals(0.0, q[0].x, 1e-9); assertEquals(10.0, q[0].y, 1e-9)
        // a half circle is two curves of 90 degrees and every point of it is on the circle
        val h = Arcs.cubics(0.0, 0.0, 5.0, 5.0, 0.0, false, true, 10.0, 0.0)!!
        assertEquals(2, h.size)
        assertEquals(5.0, h[0].x, 1e-9); assertEquals(-5.0, h[0].y, 1e-9)
        assertEquals(10.0, h[1].x, 1e-9); assertEquals(0.0, h[1].y, 1e-9)
        // radii too small are scaled up; a large arc takes more curves; a zero radius is a line; the same point is nothing
        assertEquals(2, Arcs.cubics(0.0, 0.0, 1.0, 1.0, 0.0, false, false, 10.0, 0.0)!!.size)
        assertEquals(3, Arcs.cubics(10.0, 0.0, 10.0, 10.0, 0.0, true, true, 0.0, 10.0)!!.size)
        assertEquals(null, Arcs.cubics(0.0, 0.0, 0.0, 5.0, 0.0, false, true, 3.0, 3.0))
        assertTrue(Arcs.cubics(1.0, 1.0, 5.0, 5.0, 0.0, false, true, 1.0, 1.0)!!.isEmpty())
        // the midpoint of a curve of a circle's quarter lies on it
        val c = q[0]; val mx = (10.0 + 3 * c.x1 + 3 * c.x2 + c.x) / 8; val my = (0.0 + 3 * c.y1 + 3 * c.y2 + c.y) / 8
        assertEquals(10.0, Math.hypot(mx, my), 1e-3)
    }

    @Test fun shortcutsFireSingleStepsAndChords() {
        fun ok(s: String) = Shortcuts.parse(s) as Shortcuts.Parse.Ok
        val m = Shortcuts.Matcher { listOf(ok("mod+k") to "search", ok("g i") to "inbox", ok("n") to "new", ok("shift+mod+s") to "save") }
        fun press(k: String, ctrl: Boolean = false, alt: Boolean = false, shift: Boolean = false) = Shortcuts.Press(k, ctrl, alt, shift)
        assertEquals("search", m.feed(press("k", ctrl = true), 0, false).fired)
        assertEquals("search", m.feed(press("k", ctrl = true), 0, true).fired)            // a modifier fires in a text field
        assertEquals(null, m.feed(press("n"), 0, true).fired)                              // a bare step doesn't
        assertEquals(false, m.feed(press("n"), 0, true).consumed)
        assertEquals("new", m.feed(press("n"), 0, false).fired)
        assertEquals("save", m.feed(press("s", ctrl = true, shift = true), 0, false).fired)
        assertEquals(null, m.feed(press("k", ctrl = true, shift = true), 0, false).fired)  // modifiers must be exact
        // a chord: the first step is swallowed, the second within 1.5 s fires
        assertEquals(true, m.feed(press("g"), 100, false).consumed)
        assertEquals("inbox", m.feed(press("i"), 1000, false).fired)
        m.feed(press("g"), 2000, false)
        assertEquals(null, m.feed(press("i"), 4000, false).fired)                          // too late
        m.feed(press("g"), 5000, false)
        assertEquals(false, m.feed(press("x"), 5100, false).consumed)                       // another key cancels it
        assertEquals(null, m.feed(press("i"), 5200, false).fired)
    }
}

/** Token and suggestion rules (README § 4.12.2). */
class FieldRulesTest {
    @Test fun tokens() {
        assertTrue(FieldRules.tokenOk("email", "ada@example.com")); assertTrue(!FieldRules.tokenOk("email", "ada@")); assertTrue(!FieldRules.tokenOk("email", "a b@example.com"))
        assertTrue(FieldRules.tokenOk("url", "https://example.com/x")); assertTrue(!FieldRules.tokenOk("url", "ftp://example.com")); assertTrue(!FieldRules.tokenOk("url", "https://"))
        assertTrue(FieldRules.tokenOk("text", "anything"))
        assertEquals(listOf("a", "b"), FieldRules.add(listOf("a"), "  b ", 10))
        assertEquals(listOf("a"), FieldRules.add(listOf("a"), "a", 10))        // a duplicate
        assertEquals(listOf("a"), FieldRules.add(listOf("a"), "   ", 10))      // empty
        assertEquals(listOf("a"), FieldRules.add(listOf("a"), "b", 1))         // maxItems
        assertTrue(FieldRules.ends(',', "text")); assertTrue(FieldRules.ends(' ', "email")); assertTrue(!FieldRules.ends(' ', "text"))
        assertTrue(FieldRules.invalid("email", listOf("ada@example.com", "nope")))
    }

    @Test fun suggestionsIgnoreCaseAndAccents() {
        assertTrue(FieldRules.matches("Élodie Martin", "elo")); assertTrue(FieldRules.matches("Accounts", "ACC")); assertTrue(!FieldRules.matches("Ada", "x")); assertTrue(FieldRules.matches("x", ""))
    }
}

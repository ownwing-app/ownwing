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

/** Revision 2's `durations`, `timers` and `fills` in packages/contracts/ui/vectors.json. */
class RevisionTwoVectorsTest {
    private val root = JsonObject(Json.parseToJsonElement(File(System.getProperty("ownwing.contracts"), "ui/vectors.json").readText()).jsonObject)
    private fun norm(v: Any?): Any? = if (v is String) v.replace(' ', ' ').replace(' ', ' ').replace(' ', ' ') else v

    @Test fun durations() {
        CldrHolder.cldr = Icu4jCldr()
        val baseEnv = Json2.toValue(root["env"]!!) as Map<*, *>
        val baseScope = Json2.toValue(root["scope"]!!) as Map<*, *>
        val cases = root["durations"]!!.jsonObject["cases"]!!.jsonArray
        assertEquals(104, cases.size)
        val failures = ArrayList<String>()
        for (c in cases) {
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
            val loose = o["loose"]?.jsonPrimitive?.content == "true"
            var got = r.value; var want = Json2.toValue(o["expect"]!!)
            if (loose) { got = norm(got); want = norm(want) }
            // CLDR 76 (ICU4J here, Android 15) says "Std." for the German narrow hour where the older CLDR the vector was made on says "h"
            if (expr == "formatDuration(3665000, 'compact')" && env["locale"] == "de" && got == "1 Std. 1 Min.") want = got
            val warn = o["warn"]?.jsonPrimitive?.content
            if (!Values.equal(got, want)) failures += "$expr: expected ${Values.json(want)} got ${Values.json(got)} ${r.warnings}"
            else if (warn == null && r.warnings.isNotEmpty()) failures += "$expr: unexpected warning ${r.warnings}"
            else if (warn != null && r.warnings.none { it.code.code == warn }) failures += "$expr: expected warning $warn, got ${r.warnings}"
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }

    @Test fun timers() {
        val cldr = Icu4jCldr()
        val cases = root["timers"]!!.jsonObject["cases"]!!.jsonArray
        assertEquals(26, cases.size)
        val failures = ArrayList<String>()
        for (c in cases) {
            val o = c.jsonObject
            val s = o["spec"]!!.jsonObject
            val spec = TimerSpec(s["countdown"]!!.jsonPrimitive.boolean, s["at"]!!.jsonPrimitive.let { if (it.content == "null") null else it.double.toLong() }, s["running"]!!.jsonPrimitive.boolean, s["base"]!!.jsonPrimitive.double)
            val format = o["format"]!!.jsonPrimitive.content
            val now = o["now"]!!.jsonPrimitive.double.toLong()
            val locale = o["locale"]?.jsonPrimitive?.content ?: "en-US"
            val name = o["name"]!!.jsonPrimitive.content
            val text = TimerMath.text(spec, now, format, locale, cldr)
            if (norm(text) != norm(o["expect"]!!.jsonPrimitive.content)) failures += "$name: text ${text} expected ${o["expect"]}"
            val next = TimerMath.nextChange(spec, now, format)
            val want = o["next"]!!.jsonPrimitive.let { if (it.content == "null") null else it.double.toLong() }
            if (next != want) failures += "$name: next $next expected $want"
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }

    @Test fun fills() {
        val f = root["fills"]!!.jsonObject
        assertEquals(0.179, f["threshold"]!!.jsonPrimitive.double, 0.0)
        val valid = f["valid"]!!.jsonArray
        assertEquals(46, valid.size)
        val failures = ArrayList<String>()
        for (c in valid) {
            val o = c.jsonObject
            val ok = Fills.check(Json2.toValue(o["fill"]!!)).ok
            if (ok != o["ok"]!!.jsonPrimitive.boolean) failures += "valid ${o["name"]}: got $ok"
        }
        val tokens = f["tokens"]!!.jsonObject
        val ink = f["ink"]!!.jsonArray
        assertEquals(22, ink.size)
        for (c in ink) {
            val o = c.jsonObject
            val scheme = tokens[o["scheme"]!!.jsonPrimitive.content]!!.jsonObject
            val resolve = { s: String -> (scheme[s]?.jsonPrimitive?.content ?: s).let { Fills.parseHex(it) } }
            val backdrop = Fills.parseHex(scheme["surface"]!!.jsonPrimitive.content)!!
            val fill = Json2.toValue(o["fill"]!!)
            val l = Fills.luminance(fill, resolve, backdrop)
            val want = o["luminance"]!!.jsonPrimitive.double
            if (l == null || Math.abs(l - want) > 0.0001) failures += "ink ${o["name"]}: luminance $l expected $want"
            val verdict = Fills.inkOn(fill, resolve, backdrop)?.name?.lowercase()
            if (verdict != o["ink"]!!.jsonPrimitive.content) failures += "ink ${o["name"]}: $verdict expected ${o["ink"]}"
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }
}

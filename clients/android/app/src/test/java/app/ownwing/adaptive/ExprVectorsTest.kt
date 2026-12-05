package app.ownwing.adaptive

import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.expr.Values
import app.ownwing.adaptive.expr.WarningCode
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Every case of packages/contracts/ui/vectors.json, the `loose` ones compared after turning U+00A0, U+202F and U+2009 into spaces. */
class ExprVectorsTest {
    private val root = JsonObject(Json.parseToJsonElement(File(System.getProperty("ownwing.contracts"), "ui/vectors.json").readText()).jsonObject)

    @Test fun everyCasePasses() {
        CldrHolder.cldr = Icu4jCldr()
        val baseEnv = Json2.toValue(root["env"]!!) as Map<*, *>
        val baseScope = Json2.toValue(root["scope"]!!) as Map<*, *>
        val cases = root["cases"]!!.jsonArray
        assertEquals(718, cases.size)
        val failures = ArrayList<String>()
        var loose = 0
        for (c in cases) {
            val o = c.jsonObject
            val expr = o["expr"]!!.jsonPrimitive.content
            val env = LinkedHashMap<String, Any?>(); baseEnv.forEach { (k, v) -> env[k as String] = v }
            (o["env"]?.let { Json2.toValue(it) } as Map<*, *>?)?.forEach { (k, v) -> env[k as String] = v }
            val scope = LinkedHashMap<String, Any?>(); baseScope.forEach { (k, v) -> scope[k as String] = v }
            (o["scope"]?.let { Json2.toValue(it) } as Map<*, *>?)?.forEach { (k, v) -> scope[k as String] = v }
            val budget = o["budget"]?.jsonPrimitive?.content?.toInt() ?: 10000
            val r = Evaluator.evaluate(expr, scope, env, budget)
            val isLoose = o["loose"]?.jsonPrimitive?.content == "true"
            if (isLoose) loose++
            val label = "[${o["group"]!!.jsonPrimitive.content}] $expr"
            if (o["error"] != null) {
                if (r.warnings.none { it.code == WarningCode.PARSE }) failures += "$label: expected a parse error, got ${r.value}"
                continue
            }
            val expect = Json2.toValue(o["expect"]!!)
            val warn = o["warn"]?.jsonPrimitive?.content
            var got = r.value
            var want = expect
            if (isLoose) { got = norm(got); want = norm(want) }
            if (!Values.equal(got, want)) failures += "$label: expected ${Values.json(want)} got ${Values.json(got)} ${r.warnings}"
            else if (warn == null && r.warnings.isNotEmpty()) failures += "$label: unexpected warning ${r.warnings}"
            else if (warn != null && r.warnings.none { it.code.code == warn }) failures += "$label: expected warning $warn, got ${r.warnings}"
        }
        println("vectors: ${cases.size} cases, $loose loose, ${failures.size} failures")
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }

    private fun norm(v: Any?): Any? = if (v is String) v.replace(' ', ' ').replace(' ', ' ').replace(' ', ' ') else v
}

package app.ownwing.adaptive

import app.ownwing.adaptive.doc.JsonValues
import kotlinx.serialization.json.JsonElement

/** The tests' way to the evaluator's plain values. */
object Json2 {
    fun toValue(e: JsonElement): Any? = JsonValues.fromJson(e)
}

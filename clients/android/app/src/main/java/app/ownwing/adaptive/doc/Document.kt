package app.ownwing.adaptive.doc

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** JSON ⇄ the evaluator's plain values: null, Boolean, Double (every number), String, List, Map (ordered). */
object JsonValues {
    fun fromJson(e: JsonElement): Any? = when (e) {
        is JsonNull -> null
        is JsonPrimitive -> when {
            e.isString -> e.content
            e.content == "true" -> true
            e.content == "false" -> false
            else -> e.content.toDouble()
        }
        is JsonArray -> e.map { fromJson(it) }
        is JsonObject -> LinkedHashMap<String, Any?>().also { m -> for ((k, v) in e) m[k] = fromJson(v) }
    }

    fun toJson(v: Any?): JsonElement = when (v) {
        null -> JsonNull
        is Boolean -> JsonPrimitive(v)
        is Number -> { val d = v.toDouble(); if (d == Math.floor(d) && Math.abs(d) < 9e15) JsonPrimitive(d.toLong()) else JsonPrimitive(d) }
        is String -> JsonPrimitive(v)
        is List<*> -> JsonArray(v.map { toJson(it) })
        is Map<*, *> -> JsonObject(v.entries.associate { it.key as String to toJson(it.value) })
        else -> JsonNull
    }

    fun parse(text: String): Any? = fromJson(Json.parseToJsonElement(text))
    fun stringify(v: Any?): String = toJson(v).toString()
}

/** A block of a screen document: `{"type": …, …}`. The properties stay as the document sent them (expressions included). */
class Block(val raw: Map<String, Any?>) {
    val type: String get() = raw["type"] as? String ?: ""
    operator fun get(key: String): Any? = raw[key]
    fun has(key: String) = raw.containsKey(key)

    /** The blocks in a property that holds blocks (`children`, `tabs[].body` is read by the block itself). */
    fun blocks(key: String): List<Block> = (raw[key] as? List<*>)?.mapNotNull { asBlock(it) } ?: emptyList()
    fun block(key: String): Block? = asBlock(raw[key])

    companion object {
        fun asBlock(v: Any?): Block? = (v as? Map<*, *>)?.let { m -> @Suppress("UNCHECKED_CAST") Block(m as Map<String, Any?>) }
    }
}

/** One of a screen's data sources (README § 6.1). */
class SourceSpec(val name: String, val raw: Map<String, Any?>) {
    val url: Any? get() = raw["url"]
    val hasValue: Boolean get() = raw.containsKey("value")
    val value: Any? get() = raw["value"]
    val select: String? get() = raw["select"] as? String
    val pageItems: String? get() = (raw["page"] as? Map<*, *>)?.get("items") as? String
    val pageNext: String? get() = (raw["page"] as? Map<*, *>)?.get("next") as? String
    val pageParam: String? get() = (raw["page"] as? Map<*, *>)?.get("param") as? String
    val paged: Boolean get() = raw["page"] is Map<*, *>
    val interval: Double? get() = raw["interval"] as? Double
    val on: List<String> get() = (raw["on"] as? List<*>)?.filterIsInstance<String>() ?: emptyList()
    val cache: Boolean get() = raw["cache"] != false
}

/** A screen document (README § 2). */
class ScreenDocument(val raw: Map<String, Any?>, val text: String) {
    val version: Int get() = (raw["version"] as? Double)?.toInt() ?: 0
    val title: Any? get() = raw["title"]
    val subtitle: Any? get() = raw["subtitle"]
    val largeTitle: Boolean get() = raw["largeTitle"] == true
    val toolbar: List<Map<String, Any?>> get() = (raw["toolbar"] as? List<*>)?.mapNotNull { @Suppress("UNCHECKED_CAST") (it as? Map<String, Any?>) } ?: emptyList()
    val state: Map<String, Any?> get() = (raw["state"] as? Map<*, *>)?.entries?.associate { it.key as String to it.value } ?: emptyMap()
    val data: List<SourceSpec> get() = (raw["data"] as? Map<*, *>)?.entries?.mapNotNull { e -> (e.value as? Map<*, *>)?.let { @Suppress("UNCHECKED_CAST") SourceSpec(e.key as String, it as Map<String, Any?>) } } ?: emptyList()
    val eventsUrl: String? get() = (raw["events"] as? Map<*, *>)?.get("url") as? String
    val search: Map<String, Any?>? get() = (raw["search"] as? Map<*, *>)?.let { @Suppress("UNCHECKED_CAST") (it as Map<String, Any?>) }
    val onAppear: Any? get() = raw["onAppear"]
    /** Revision 3: the screen's colour (an expression), replacing the `accent` token on this screen. */
    val accent: Any? get() = raw["accent"]
    /** Revision 3: state key → `"screen"` or `"app"`. */
    val persist: Map<String, String> get() = (raw["persist"] as? Map<*, *>)?.entries?.mapNotNull { e -> (e.value as? String)?.takeIf { it == "screen" || it == "app" }?.let { (e.key as String) to it } }?.toMap() ?: emptyMap()
    /** Revision 3: `[{keys, action, label, if}]` shortcuts with no control of their own. */
    val shortcuts: List<Map<String, Any?>> get() = (raw["shortcuts"] as? List<*>)?.mapNotNull { @Suppress("UNCHECKED_CAST") (it as? Map<String, Any?>) } ?: emptyList()
    val cache: Boolean get() = raw["cache"] != false
    val body: Block get() = Block.asBlock(raw["body"]) ?: Block(mapOf("type" to "vstack"))
}

/** What opening a screen document's text came to. */
sealed interface Parsed {
    data class Ok(val doc: ScreenDocument) : Parsed
    /** A greater `version` than this renderer knows: the placeholder alone (§ 13). */
    data class TooNew(val version: Int) : Parsed
    /** Beyond § 15's limits ("This screen is too large"). */
    data object TooLarge : Parsed
    data class Invalid(val why: String) : Parsed
}

object Documents {
    const val VERSION = 1
    const val MAX_BYTES = 512 * 1024
    const val MAX_BLOCKS = 5000
    const val MAX_DEPTH = 48

    fun parse(text: String): Parsed {
        if (text.toByteArray().size > MAX_BYTES) return Parsed.TooLarge
        val v = try { JsonValues.parse(text) } catch (e: Exception) { return Parsed.Invalid(e.message ?: "not JSON") }
        val m = v as? Map<*, *> ?: return Parsed.Invalid("a screen document is an object")
        @Suppress("UNCHECKED_CAST") val raw = m as Map<String, Any?>
        val version = (raw["version"] as? Double)?.toInt() ?: return Parsed.Invalid("no version")
        if (version > VERSION) return Parsed.TooNew(version)
        var blocks = 0
        var deepest = 0
        fun walk(x: Any?, depth: Int) {
            when (x) {
                is Map<*, *> -> {
                    val isBlock = x["type"] is String
                    val d = if (isBlock) depth + 1 else depth
                    if (isBlock) { blocks++; if (d > deepest) deepest = d }
                    for (e in x.values) walk(e, d)
                }
                is List<*> -> for (e in x) walk(e, depth)
            }
        }
        walk(raw["body"], 0)
        if (blocks > MAX_BLOCKS || deepest > MAX_DEPTH) return Parsed.TooLarge
        return Parsed.Ok(ScreenDocument(raw, text))
    }
}

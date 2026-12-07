package app.ownwing.notes.yjs

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

/**
 * A place in a text that survives edits around it (Yjs' relative position, as y-prosemirror writes it
 * in an awareness state): [item] is the character it stands before (null: the end of the text), [type]
 * the text it is in, [tname] a root type's name instead.
 */
data class RelPos(val type: ID?, val tname: String?, val item: ID?, val assoc: Int = 0) {
    fun toJson(): JsonObject = buildJsonObject {
        type?.let { put("type", idJson(it)) }
        tname?.let { put("tname", it) }
        item?.let { put("item", idJson(it)) }
        put("assoc", assoc)
    }

    companion object {
        private fun idJson(id: ID) = buildJsonObject { put("client", id.client); put("clock", id.clock) }
        private fun id(e: JsonElement?): ID? = (e as? JsonObject)?.let { o ->
            val c = o["client"]?.jsonPrimitive?.longOrNull ?: return null
            val k = o["clock"]?.jsonPrimitive?.longOrNull ?: return null
            ID(c, k.toInt())
        }

        fun fromJson(e: JsonElement?): RelPos? {
            val o = e as? JsonObject ?: return null
            val r = RelPos(id(o["type"]), o["tname"]?.jsonPrimitive?.contentOrNull, id(o["item"]), o["assoc"]?.jsonPrimitive?.longOrNull?.toInt() ?: 0)
            return if (r.type == null && r.tname == null && r.item == null) null else r
        }
    }
}

/** One client's awareness: its [clock] (only a newer one counts) and state; a null [state] is "gone". */
class AwarenessEntry(val client: Long, val clock: Long, val state: JsonObject?)

/** Someone else's cursor (a name, a colour, where the selection starts and ends). */
class RemoteCursor(val client: Long, val name: String, val color: String?, val anchor: RelPos?, val head: RelPos?)

/**
 * y-protocols' awareness (`{"type":"awareness","update":b64}` of the live socket): who has a cursor
 * where. The update is a count, then per client its id, clock and its state as a JSON string.
 */
object Awareness {
    fun decode(bytes: ByteArray): List<AwarenessEntry> {
        val d = Decoder(bytes)
        val n = d.varUint().toInt()
        val out = ArrayList<AwarenessEntry>()
        repeat(n) {
            val client = d.varUint()
            val clock = d.varUint()
            val json = runCatching { app.ownwing.core.OwnWingJson.parseToJsonElement(d.varString()) }.getOrNull()
            out += AwarenessEntry(client, clock, json as? JsonObject)
        }
        return out
    }

    fun encode(entries: List<AwarenessEntry>): ByteArray {
        val e = Encoder()
        e.varUint(entries.size)
        for (x in entries) { e.varUint(x.client); e.varUint(x.clock); e.varString((x.state ?: JsonNull).toString()) }
        return e.toByteArray()
    }

    /** This phone's own state: its name and colour, and its selection (null: no cursor in the note). */
    fun state(name: String, color: String?, anchor: RelPos?, head: RelPos?): JsonObject = buildJsonObject {
        put("user", buildJsonObject { put("name", name); color?.let { put("color", it) } })
        put("cursor", if (anchor != null && head != null) buildJsonObject { put("anchor", anchor.toJson()); put("head", head.toJson()) } else JsonNull)
    }

    fun cursor(client: Long, state: JsonObject): RemoteCursor? {
        val user = state["user"] as? JsonObject ?: return null
        val c = state["cursor"] as? JsonObject
        return RemoteCursor(client, user["name"]?.jsonPrimitive?.contentOrNull ?: "", user["color"]?.jsonPrimitive?.contentOrNull, RelPos.fromJson(c?.get("anchor")), RelPos.fromJson(c?.get("head")))
    }
}

/** Everyone's latest awareness in a note, applied as y-protocols does: a newer clock replaces, a null state removes. */
class AwarenessStates {
    private val clocks = HashMap<Long, Long>()
    private val states = LinkedHashMap<Long, JsonObject>()

    fun apply(entries: List<AwarenessEntry>) {
        for (e in entries) {
            val known = clocks[e.client]
            if (known != null && (known > e.clock || (known == e.clock && !(e.state == null && e.client in states)))) continue
            clocks[e.client] = e.clock
            if (e.state == null) states.remove(e.client) else states[e.client] = e.state
        }
    }

    /** Takes the clients that are not in [here] (and not [except]) out: they left. */
    fun keepOnly(here: Set<Long>, except: Long) {
        states.keys.removeAll { it != except && it !in here }
    }

    fun clear() { states.clear(); clocks.clear() }

    fun cursors(except: Long): List<RemoteCursor> = states.mapNotNull { (c, s) -> if (c == except) null else Awareness.cursor(c, s) }
}

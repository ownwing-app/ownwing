package app.ownwing.notes

import app.ownwing.core.ApiClient
import app.ownwing.core.OwnWingJson
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

/** Someone else in the note right now (the live socket's `peers`). */
data class NotesPeer(val id: String, val name: String, val color: String?, val client: Long? = null)

/**
 * The note's live socket (contract § Live editing): who is here, the document (`hello`, then every
 * other person's `update`, as Yjs updates) and the phone's own typing sent as updates ([send]).
 * [start] returns at once; events come on a background thread.
 */
class NotesLive(private val client: ApiClient, private val http: okhttp3.OkHttpClient = app.ownwing.core.Http.client) {
    sealed interface Event {
        data class Peers(val peers: List<NotesPeer>) : Event
        data object Changed : Event
        /** the whole document, base64 (on connecting) */
        data class Hello(val doc: String, val role: String?) : Event
        /** someone else's change, base64 */
        data class Update(val update: String) : Event
        /** someone's cursor and name (y-protocols awareness, base64) */
        data class Awareness(val update: String) : Event
        /** the server has stored one of the phone's updates */
        data object Saved : Event
        /** the socket is gone (the phone is offline or the note was closed on the server) */
        data object Closed : Event
    }

    private var socket: WebSocket? = null
    @Volatile private var closed = false
    @Volatile var open = false
        private set

    /** Sends a Yjs update (base64) of the phone's own typing; false when the socket isn't there. */
    fun send(update: String): Boolean = open && socket?.send(buildJsonObject { put("type", "update"); put("update", update) }.toString()) == true

    /** This phone in the note's people (its name and colour), once the server has said. */
    @Volatile var you: NotesPeer? = null
        private set

    /** Sends this phone's awareness (its cursor) as base64; false when the socket isn't there. */
    fun sendAwareness(update: String): Boolean = open && socket?.send(buildJsonObject { put("type", "awareness"); put("update", update) }.toString()) == true

    fun start(noteID: String, on: (Event) -> Unit) {
        val req = Request.Builder().url(client.url("/api/notes/$noteID/live")).apply { client.authHeaders().forEach { (k, v) -> header(k, v) } }.build()
        var me: String? = null
        socket = http.newWebSocket(req, object : WebSocketListener() {
            override fun onMessage(webSocket: WebSocket, text: String) {
                if (closed) return
                val o = runCatching { OwnWingJson.parseToJsonElement(text).jsonObject }.getOrNull() ?: return
                when (o["type"]?.jsonPrimitive?.contentOrNull) {
                    "hello" -> {
                        me = o["you"]?.jsonPrimitive?.contentOrNull
                        open = true
                        o["doc"]?.jsonPrimitive?.contentOrNull?.let { on(Event.Hello(it, o["role"]?.jsonPrimitive?.contentOrNull)) }
                        you = self(o["peers"], me)
                        on(Event.Peers(peers(o["peers"], me)))
                    }
                    "saved" -> on(Event.Saved)
                    "peers" -> { you = self(o["peers"], me); on(Event.Peers(peers(o["peers"], me))) }
                    "awareness" -> if (o["from"]?.jsonPrimitive?.contentOrNull != me) o["update"]?.jsonPrimitive?.contentOrNull?.let { on(Event.Awareness(it)) }
                    "update" -> if (o["from"]?.jsonPrimitive?.contentOrNull != me) {
                        val u = o["update"]?.jsonPrimitive?.contentOrNull
                        if (u != null) on(Event.Update(u)) else on(Event.Changed)
                    }
                }
            }
            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) { open = false; if (!closed) on(Event.Closed) }
            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) { open = false; if (!closed) on(Event.Closed) }
        })
    }

    fun close() { closed = true; open = false; socket?.close(1001, null); socket = null }

    companion object {
        /** The others in the note, one per person. */
        fun peers(any: kotlinx.serialization.json.JsonElement?, me: String?): List<NotesPeer> {
            val list = any as? JsonArray ?: return emptyList()
            val seen = mutableSetOf<String>()
            return list.mapNotNull { e ->
                val p = e as? JsonObject ?: return@mapNotNull null
                val id = p["id"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
                if (id == me) return@mapNotNull null
                val sub = p["sub"]?.jsonPrimitive?.contentOrNull ?: id
                if (!seen.add(sub)) return@mapNotNull null
                NotesPeer(id, p["name"]?.jsonPrimitive?.contentOrNull ?: "", p["color"]?.jsonPrimitive?.contentOrNull, p["client"]?.jsonPrimitive?.longOrNull)
            }
        }

        /** This phone's own entry among [any] (its connection is [me]). */
        fun self(any: kotlinx.serialization.json.JsonElement?, me: String?): NotesPeer? {
            val p = (any as? JsonArray)?.firstOrNull { (it as? JsonObject)?.get("id")?.jsonPrimitive?.contentOrNull == me } as? JsonObject ?: return null
            return NotesPeer(me ?: "", p["name"]?.jsonPrimitive?.contentOrNull ?: "", p["color"]?.jsonPrimitive?.contentOrNull)
        }
    }
}

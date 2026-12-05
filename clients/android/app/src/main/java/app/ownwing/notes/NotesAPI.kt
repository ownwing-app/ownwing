package app.ownwing.notes

import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.Http
import app.ownwing.core.OwnWingJson
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody
import java.net.URLEncoder

/** Notes' server (packages/contracts/notes/README.md): the same endpoints the web and the iPhone use. */
class NotesAPI(val client: ApiClient) {
    init {
        client.writeHeaders = mapOf("X-Notes" to "1")
    }

    enum class ShareKind(val wire: String) { NOTE("note"), FOLDER("folder") }
    enum class ExportFormat(val wire: String) { MD("md"), PDF("pdf") }

    suspend fun signIn(ownwingToken: String): NotesSession = io {
        val s: NotesSession = client.send("POST", "/api/auth/phone", buildJsonObject { put("token", ownwingToken) })
        client.bearer = s.token
        s
    }

    suspend fun signOut() = io { runCatching { client.call("POST", "/api/logout") }; client.bearer = null }

    suspend fun me(): NotesMe = io { client.get("/api/me") }
    suspend fun folders(): List<NotesFolder> = io { client.get<NotesFolders>("/api/folders").folders }
    suspend fun notes(view: NotesView = NotesView.ALL, folder: String? = null, tag: String? = null): List<NotesSummary> = io {
        val q = linkedMapOf("view" to view.wire)
        folder?.let { q["folder"] = it }
        tag?.let { q["tag"] = it }
        client.get<NotesList>("/api/notes", q).notes
    }
    suspend fun note(id: String): NotesNote = io { locked { client.get<NotesNote>("/api/notes/$id") } }
    suspend fun tags(): List<NotesTag> = io { client.get<NotesTags>("/api/tags").tags }
    suspend fun search(q: String, limit: Int = 50): NotesSearch = io { client.get("/api/search", mapOf("q" to q, "limit" to limit.toString())) }
    suspend fun versions(id: String): List<NotesVersion> = io { locked { client.get<NotesVersions>("/api/notes/$id/versions").versions } }
    suspend fun version(id: String, v: String): NotesVersionContent = io { locked { client.get("/api/notes/$id/versions/$v") } }
    suspend fun shares(kind: ShareKind, id: String): NotesShares = io { client.get("/api/shares/${kind.wire}/$id") }

    // --- changes ---

    /** A new note, empty or from blocks, in a folder (null: at the top). */
    suspend fun create(folder: String?, blocks: List<NotesBlock> = emptyList()): NotesNote = io {
        client.send<NotesNoteAnswer>("POST", "/api/notes", buildJsonObject {
            folder?.let { put("folder", it) }
            put("blocks", blocksJson(blocks))
        }).note
    }

    /** Move ([folder] = "" is not used: pass [moveToTop]), pin, lock. Answers the summary. */
    suspend fun change(id: String, folder: String? = null, moveToTop: Boolean = false, pinned: Boolean? = null, locked: Boolean? = null): NotesSummary = io {
        val body = buildJsonObject {
            if (moveToTop) put("folder", JsonNull) else folder?.let { put("folder", it) }
            pinned?.let { put("pinned", it) }
            locked?.let { put("locked", it) }
        }
        locked { client.send<NotesSummaryAnswer>("PATCH", "/api/notes/$id", body).note }
    }

    /** The phone's edit: what it started from ([base]) and what it has now; the server merges three-way. */
    suspend fun putBlocks(id: String, base: List<NotesBlock>?, blocks: List<NotesBlock>): NotesNote = io {
        locked {
            ApiClient.decode<NotesNote>(client.call("PUT", "/api/notes/$id/blocks", buildJsonObject {
                base?.let { put("base", blocksJson(it)) }
                put("blocks", blocksJson(blocks))
            }))
        }
    }

    suspend fun trash(id: String) = io { client.call("POST", "/api/notes/$id/trash"); Unit }
    suspend fun restore(id: String) = io { client.call("POST", "/api/notes/$id/restore"); Unit }
    suspend fun purge(id: String) = io { client.call("DELETE", "/api/notes/$id"); Unit }
    suspend fun emptyTrash() = io { client.call("DELETE", "/api/trash"); Unit }
    suspend fun saveVersion(id: String) = io { locked { client.call("POST", "/api/notes/$id/versions") }; Unit }
    suspend fun restoreVersion(id: String, v: String): NotesNote = io { locked { client.send("POST", "/api/notes/$id/versions/$v/restore") } }

    suspend fun setShares(kind: ShareKind, id: String, grants: List<NotesGrant>): List<NotesGrant> = io {
        client.send<NotesGrants>("PUT", "/api/shares/${kind.wire}/$id", buildJsonObject {
            put("grants", OwnWingJson.encodeToJsonElement(ListSerializer(NotesGrant.serializer()), grants))
        }).grants
    }

    suspend fun createFolder(name: String, parent: String?): NotesFolder = io {
        client.send<NotesFolderAnswer>("POST", "/api/folders", buildJsonObject { put("name", name); parent?.let { put("parent", it) } }).folder
    }
    suspend fun renameFolder(id: String, name: String): NotesFolder = io { client.send<NotesFolderAnswer>("PATCH", "/api/folders/$id", buildJsonObject { put("name", name) }).folder }
    suspend fun moveFolder(id: String, parent: String?): NotesFolder = io { client.send<NotesFolderAnswer>("PATCH", "/api/folders/$id", buildJsonObject { put("parent", parent?.let { JsonPrimitive(it) } ?: JsonNull) }).folder }
    suspend fun deleteFolder(id: String) = io { client.call("DELETE", "/api/folders/$id"); Unit }

    /** A picture or a file for a note (a scanned page, a photo). */
    suspend fun upload(note: String, data: ByteArray, name: String, mime: String): NotesAttachment = io {
        ApiClient.decode<NotesAttachmentAnswer>(client.callRaw("POST", "/api/attachments", data.toRequestBody(mime.toMediaType()), mapOf("X-Filename" to URLEncoder.encode(name, "UTF-8").replace("+", "%20")), mapOf("note" to note))).attachment
    }

    suspend fun attachment(id: String): ByteArray = io { locked { client.bytes("/api/attachments/$id") } }
    suspend fun export(id: String, format: ExportFormat): ByteArray = io { locked { client.bytes("/api/notes/$id/export", mapOf("format" to format.wire)) } }

    /** A folder as one file: Markdown is a ZIP of Markdown files (folders inside as folders), PDF is one PDF. */
    suspend fun exportFolder(id: String, format: ExportFormat): ByteArray = io { client.bytes("/api/folders/$id/export", mapOf("format" to format.wire)) }

    /** Opens locked notes to this session for a while: a fresh check's step-up token ("notes"). Not encryption. */
    suspend fun unlock(stepUpToken: String) = io {
        client.callRaw("POST", "/api/unlock", "{}".toRequestBody(Http.JSON), mapOf("X-OwnWing-Step-Up" to stepUpToken)); Unit
    }

    // --- helpers ---

    private fun blocksJson(blocks: List<NotesBlock>): JsonArray = OwnWingJson.encodeToJsonElement(ListSerializer(NotesBlock.serializer()), blocks) as JsonArray

    /** A locked note's 403 `{stepUp: true}` becomes [NotesLockedError]. */
    private inline fun <T> locked(block: () -> T): T = try {
        block()
    } catch (e: ApiError.Server) {
        if (NotesRules.needsStepUp(e.status, e.body)) throw NotesLockedError(e.message ?: "") else throw e
    }

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }
}

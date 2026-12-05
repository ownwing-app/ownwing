package app.ownwing.files

import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.Http
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.OutputStream

/** Files' server (packages/contracts/files/README.md): the same endpoints the web and the iPhone use. */
class FilesAPI(val client: ApiClient) {
    init {
        client.writeHeaders = mapOf("X-Files" to "1")
    }

    /** Files' OwnWing token (from OwnWing ID's exchange) → Files' own session, kept as the Bearer. */
    suspend fun signIn(ownwingToken: String): FilesSession = io {
        val s: FilesSession = client.send("POST", "/api/auth/phone", buildJsonObject { put("token", ownwingToken) })
        client.bearer = s.token
        s
    }

    suspend fun signOut() = io {
        runCatching { client.call("POST", "/api/logout") }
        client.bearer = null
    }

    suspend fun me(): FilesMe = io { client.get("/api/me") }

    // --- browsing ---

    /** A folder (`null` = the space's root), every page of it. In a shared space the answer carries `role`. */
    suspend fun children(id: Int?, space: FilesSpace = FilesSpace.Own): FilesListing = io {
        val path = "${space.prefix}/nodes/${id ?: "root"}/children"
        var first: FilesListing = client.get(path, mapOf("limit" to "2000"))
        while (first.items.size < first.total) {
            val next: FilesListing = client.get(path, mapOf("limit" to "2000", "offset" to first.items.size.toString()))
            if (next.items.isEmpty()) break
            first = first.copy(items = first.items + next.items)
        }
        first
    }

    /** A shared folder: the listing with the person's role there and whether downloads are on. */
    suspend fun sharedChildren(key: String, id: Int?): FilesSharedListing = io {
        val path = "/api/shared/$key/nodes/${id ?: "root"}/children"
        var first: FilesSharedListing = client.get(path, mapOf("limit" to "2000"))
        while (first.items.size < first.total) {
            val next: FilesSharedListing = client.get(path, mapOf("limit" to "2000", "offset" to first.items.size.toString()))
            if (next.items.isEmpty()) break
            first = first.copy(items = first.items + next.items)
        }
        first
    }

    suspend fun details(id: Int): FilesDetails = io { client.get("/api/nodes/$id") }
    suspend fun recent(): List<FilesNode> = io { client.get<FilesItems>("/api/recent").items }
    suspend fun starred(): List<FilesNode> = io { client.get<FilesItems>("/api/starred").items }
    suspend fun trash(): List<FilesNode> = io { client.get<FilesItems>("/api/trash").items }

    /** Names, and words inside documents, with the web's filters. */
    suspend fun search(
        q: String, type: String? = null, after: Long? = null, before: Long? = null, within: Int? = null,
        minSize: Long? = null, starred: Boolean = false, tag: String? = null,
    ): List<FilesNode> = io {
        val query = linkedMapOf("q" to q)
        type?.let { query["type"] = it }
        after?.let { query["after"] = it.toString() }
        before?.let { query["before"] = it.toString() }
        within?.let { query["in"] = it.toString() }
        minSize?.let { query["minSize"] = it.toString() }
        if (starred) query["starred"] = "true"
        tag?.let { query["tag"] = it }
        client.get<FilesItems>("/api/search", query).items
    }

    // --- changes ---

    suspend fun mkdir(parent: Int?, name: String, keep: Boolean = false, space: FilesSpace = FilesSpace.Own): FilesNode = io {
        client.send<FilesNodeAnswer>("POST", "${space.prefix}/nodes", buildJsonObject {
            parent?.let { put("parent", it) }
            put("name", name)
            if (keep && space.own) put("keep", true)
        }).node
    }

    /** Makes (or reuses) folders one inside the other under [parent]. */
    suspend fun makeDirs(parent: Int?, dirs: List<String>): FilesNode = io {
        client.send<FilesNodeAnswer>("POST", "/api/nodes", buildJsonObject {
            parent?.let { put("parent", it) }
            putJsonArray("dirs") { dirs.forEach { add(JsonPrimitive(it)) } }
        }).node
    }

    private suspend fun patch(id: Int, body: JsonObject, space: FilesSpace = FilesSpace.Own): FilesNode = io {
        client.send<FilesNodeAnswer>("PATCH", "${space.prefix}/nodes/$id", body).node
    }

    suspend fun rename(id: Int, name: String, space: FilesSpace = FilesSpace.Own) = patch(id, buildJsonObject { put("name", name) }, space)
    suspend fun star(id: Int, on: Boolean) = patch(id, buildJsonObject { put("starred", on) })
    /** [color] ∈ red orange yellow green teal blue iris pink grey, or null to clear. */
    suspend fun colour(id: Int, color: String?) = patch(id, buildJsonObject { put("color", color?.let { JsonPrimitive(it) } ?: JsonNull) })
    suspend fun emoji(id: Int, emoji: String?) = patch(id, buildJsonObject { put("emoji", emoji?.let { JsonPrimitive(it) } ?: JsonNull) })

    suspend fun opened(id: Int) = io { runCatching { client.call("POST", "/api/nodes/$id/opened") }; Unit }

    private fun ids(ids: List<Int>, parent: Int? = null): JsonObject = buildJsonObject {
        putJsonArray("ids") { ids.forEach { add(JsonPrimitive(it)) } }
        parent?.let { put("parent", it) }
    }

    suspend fun move(ids: List<Int>, parent: Int): List<FilesNode> = io { client.send<FilesItems>("POST", "/api/nodes/move", ids(ids, parent)).items }
    suspend fun copy(ids: List<Int>, parent: Int): List<FilesNode> = io { client.send<FilesItems>("POST", "/api/nodes/copy", ids(ids, parent)).items }
    suspend fun trash(ids: List<Int>, space: FilesSpace = FilesSpace.Own) = io { client.call("POST", "${space.prefix}/nodes/trash", ids(ids)); Unit }
    suspend fun restore(ids: List<Int>): List<FilesNode> = io { client.send<FilesItems>("POST", "/api/trash/restore", ids(ids)).items }
    suspend fun purge(id: Int) = io { client.call("DELETE", "/api/trash/$id"); Unit }
    suspend fun emptyTrash() = io { client.call("DELETE", "/api/trash"); Unit }

    // --- tags ---

    suspend fun tags(): List<FilesTag> = io { client.get<FilesTags>("/api/tags").items }
    suspend fun setTags(id: Int, tags: List<String>): FilesNode = io {
        client.send<FilesNodeAnswer>("PUT", "/api/nodes/$id/tags", buildJsonObject { putJsonArray("tags") { tags.forEach { add(JsonPrimitive(it)) } } }).node
    }

    // --- the file itself ---

    fun filePath(node: FilesNode, space: FilesSpace = FilesSpace.Own) = "${space.prefix}/files/${node.id}"
    fun thumbPath(node: FilesNode, size: String, space: FilesSpace = FilesSpace.Own) = if (space.own) "/t/${node.id}/$size" else "${space.prefix}/t/${node.id}/$size"

    /** A thumbnail (WebP: s 320, m 720, l 2048 px). */
    suspend fun thumb(node: FilesNode, size: String = "m", space: FilesSpace = FilesSpace.Own): ByteArray =
        io { client.bytes(thumbPath(node, size, space), mapOf("v" to node.ver)) }

    /** The file itself, in memory (pictures). */
    suspend fun file(node: FilesNode, space: FilesSpace = FilesSpace.Own): ByteArray = io { client.bytes(filePath(node, space), mapOf("v" to node.ver)) }

    /** The first [limit] bytes of a file (text previews). */
    suspend fun head(node: FilesNode, limit: Int, space: FilesSpace = FilesSpace.Own): ByteArray = io {
        client.bytes(filePath(node, space), headers = mapOf("Range" to "bytes=0-${maxOf(0, limit - 1)}"))
    }

    /** Streams the file into [sink]; [progress] gets the bytes so far. */
    suspend fun download(node: FilesNode, sink: OutputStream, space: FilesSpace = FilesSpace.Own, progress: (Long) -> Unit = {}) = io {
        client.open(filePath(node, space), mapOf("download" to "1")).use { copy(it, sink, progress) }
    }

    /** Streams a ZIP of [ids] (a folder, a selection) into [sink]. */
    suspend fun zip(ids: List<Int>, sink: OutputStream, space: FilesSpace = FilesSpace.Own, progress: (Long) -> Unit = {}) = io {
        client.open("${space.prefix}/zip", mapOf("ids" to ids.joinToString(","))).use { copy(it, sink, progress) }
    }

    /** The 413 a ZIP would get, before anything is sent. */
    suspend fun zipCheck(ids: List<Int>, space: FilesSpace = FilesSpace.Own): FilesZipCheck = io {
        client.get("${space.prefix}/zip", mapOf("ids" to ids.joinToString(","), "check" to "1"))
    }

    /** Reads a Range of a file onto a stream: the Documents provider's own reads. */
    suspend fun range(node: FilesNode, from: Long, sink: OutputStream) = io {
        client.open(filePath(node), mapOf("download" to "1"), mapOf("Range" to "bytes=$from-")).use { copy(it, sink) {} }
    }

    private fun copy(res: okhttp3.Response, sink: OutputStream, progress: (Long) -> Unit) {
        val body = res.body ?: return
        var total = 0L
        val buf = ByteArray(64 * 1024)
        body.byteStream().use { input ->
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                sink.write(buf, 0, n)
                total += n
                progress(total)
            }
        }
    }

    // --- uploads (the resumable chunked protocol) ---

    suspend fun startUpload(parent: Int?, name: String, size: Long, mtime: Long? = null, dirs: List<String> = emptyList(), conflict: String = "keep", space: FilesSpace = FilesSpace.Own): FilesUploadPlan = io {
        client.send("POST", "${space.prefix}/uploads", buildJsonObject {
            parent?.let { put("parent", it) }
            put("name", name)
            put("size", size)
            mtime?.let { put("mtime", it) }
            if (dirs.isNotEmpty()) putJsonArray("dirs") { dirs.forEach { add(JsonPrimitive(it)) } }
            put("conflict", conflict)
        })
    }

    suspend fun uploadStatus(id: String, space: FilesSpace = FilesSpace.Own): FilesUploadPlan = io { client.get("${space.prefix}/uploads/$id") }

    suspend fun putChunk(id: String, n: Int, bytes: ByteArray, length: Int = bytes.size, space: FilesSpace = FilesSpace.Own): FilesChunkAnswer = io {
        val body = bytes.toRequestBody("application/octet-stream".toMediaType(), 0, length)
        ApiClient.decode(client.callRaw("PUT", "${space.prefix}/uploads/$id/$n", body, mapOf("Content-Digest" to FilesRules.digest(bytes, length))))
    }

    suspend fun cancelUpload(id: String, space: FilesSpace = FilesSpace.Own) = io { runCatching { client.call("DELETE", "${space.prefix}/uploads/$id") }; Unit }

    // --- versions, comments, content, previews ---

    suspend fun versions(id: Int): FilesVersions = io { client.get("/api/nodes/$id/versions") }
    suspend fun keepVersion(id: Int, vid: Int, keep: Boolean) = io { client.call("PATCH", "/api/nodes/$id/versions/$vid", buildJsonObject { put("keep", keep) }); Unit }
    suspend fun deleteVersion(id: Int, vid: Int) = io { client.call("DELETE", "/api/nodes/$id/versions/$vid"); Unit }
    suspend fun restoreVersion(id: Int, vid: Int): FilesNode = io { client.send<FilesNodeAnswer>("POST", "/api/nodes/$id/versions/$vid/restore").node }
    suspend fun versionFile(id: Int, vid: Int, sink: OutputStream) = io { client.open("/api/nodes/$id/versions/$vid/file").use { copy(it, sink) {} } }

    /** Saves text in place (UTF-8, 5 MB at most); 409 when the file changed since [ver]. */
    suspend fun saveContent(id: Int, text: String, ver: String): FilesNode = io {
        ApiClient.decode<FilesNodeAnswer>(client.callRaw("PUT", "/api/nodes/$id/content", text.toRequestBody("text/plain; charset=utf-8".toMediaType()), mapOf("If-Match" to "\"$ver\""))).node
    }

    suspend fun comments(id: Int): List<FilesComment> = io { client.get<FilesComments>("/api/nodes/$id/comments").items }
    suspend fun addComment(id: Int, body: String): FilesComment = io {
        client.send<FilesCommentAnswer>("POST", "/api/nodes/$id/comments", buildJsonObject { put("body", body) }).comment
    }
    suspend fun deleteComment(id: Int, cid: Int) = io { client.call("DELETE", "/api/nodes/$id/comments/$cid"); Unit }

    suspend fun officePreview(id: Int, space: FilesSpace = FilesSpace.Own): FilesOfficePreview = io { client.get<FilesOfficeAnswer>("${space.prefix}/nodes/$id/preview").preview }
    suspend fun previewMedia(url: String): ByteArray = io { client.bytes(url) }

    // --- the Vault ---

    suspend fun vault(): FilesVault = io { client.get("/api/vault") }
    suspend fun makeVault(): FilesVault = io { client.send("POST", "/api/vault") }
    suspend fun lockVault(): FilesVault = io { client.send("POST", "/api/vault/lock") }
    suspend fun unlockVault(stepUpToken: String): FilesVault = io {
        ApiClient.decode(client.callRaw("POST", "/api/vault/unlock", "{}".toRequestBody(Http.JSON), mapOf("X-OwnWing-Step-Up" to stepUpToken)))
    }

    // --- sharing ---

    suspend fun people(): FilesPeople = io { client.get("/api/people") }
    suspend fun sharing(id: Int, family: Boolean = false): FilesSharing = io { client.get(if (family) "/api/shared/family/nodes/$id/sharing" else "/api/nodes/$id/sharing") }
    suspend fun grant(id: Int, to: FilesGrantee, role: String): FilesGrant = io {
        client.send<FilesGrantAnswer>("POST", "/api/nodes/$id/grants", buildJsonObject {
            put("grantee", buildJsonObject { put("kind", to.kind); put("sub", to.sub) })
            put("role", role)
        }).grant
    }
    suspend fun setRole(grant: String, role: String) = io { client.call("PATCH", "/api/grants/$grant", buildJsonObject { put("role", role) }); Unit }
    suspend fun ungrant(grant: String) = io { client.call("DELETE", "/api/grants/$grant"); Unit }

    suspend fun shared(): FilesShared = io { client.get("/api/shared") }
    suspend fun shortcut(key: String, on: Boolean) = io { client.call(if (on) "PUT" else "DELETE", "/api/shared/$key/shortcut"); Unit }
    suspend fun activity(id: Int, key: String? = null): List<FilesActivityItem> = io {
        client.get<FilesActivityList>(if (key == null) "/api/nodes/$id/activity" else "/api/shared/$key/nodes/$id/activity").items
    }

    suspend fun links(): List<FilesLink> = io { client.get<FilesLinks>("/api/links").links }
    suspend fun makeLink(node: Int, family: Boolean = false, request: Boolean = false, expiresAt: Long? = null, password: String? = null, downloads: Boolean = true): FilesLink = io {
        client.send<FilesLinkAnswer>("POST", "/api/links", buildJsonObject {
            put("node", node)
            if (family) put("space", "family")
            put("kind", if (request) "request" else "view")
            expiresAt?.let { put("expiresAt", it) }
            if (!password.isNullOrEmpty()) put("password", password)
            if (!request) put("downloads", downloads)
        }).link
    }
    /** Each argument: not given = unchanged; [Clear] = removed. */
    suspend fun changeLink(id: String, expiresAt: Any? = Unchanged, password: Any? = Unchanged, downloads: Boolean? = null) = io {
        client.call("PATCH", "/api/links/$id", buildJsonObject {
            fun any(k: String, v: Any?) { when (v) { Unchanged -> {}; Clear -> put(k, JsonNull); is Long -> put(k, v); is String -> put(k, v) } }
            any("expiresAt", expiresAt); any("password", password)
            downloads?.let { put("downloads", it) }
        })
        Unit
    }
    suspend fun removeLink(id: String) = io { client.call("DELETE", "/api/links/$id"); Unit }

    // --- earlier days ---

    suspend fun snapshots(id: Int): FilesSnapshots = io { client.get("/api/nodes/$id/snapshots") }
    suspend fun snapshotDay(id: Int, snapshot: String): FilesSnapshotDay = io { client.get("/api/nodes/$id/snapshots/$snapshot") }
    suspend fun restoreSnapshot(id: Int, snapshot: String, names: List<String>? = null): FilesSnapshotRestored = io {
        client.send("POST", "/api/nodes/$id/snapshots/$snapshot/restore", buildJsonObject { names?.let { n -> putJsonArray("names") { n.forEach { add(JsonPrimitive(it)) } } } })
    }

    // --- events (the server-sent stream) ---

    /** Reads `/api/events` until it ends or [onEvent] returns false; a changed folder id (0 = trash) or a shared change. */
    suspend fun listen(onEvent: (type: String, folders: List<Int>, shared: String?) -> Boolean) = io {
        client.open("/api/events", headers = mapOf("Accept" to "text/event-stream")).use { res ->
            val reader = res.body?.source() ?: return@use
            while (!reader.exhausted()) {
                val line = reader.readUtf8Line() ?: break
                if (!line.startsWith("data:")) continue
                val obj = runCatching { app.ownwing.core.OwnWingJson.parseToJsonElement(line.removePrefix("data:").trim()) as? JsonObject }.getOrNull() ?: continue
                val type = (obj["type"] as? JsonPrimitive)?.content ?: continue
                val folders = (obj["folders"] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.content?.toIntOrNull() } ?: emptyList()
                val shared = (obj["shared"] as? JsonPrimitive)?.content
                if (!onEvent(type, folders, shared)) break
            }
        }
    }

    object Unchanged
    object Clear

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }
}

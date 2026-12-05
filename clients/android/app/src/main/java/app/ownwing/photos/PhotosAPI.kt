package app.ownwing.photos

import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.OwnWingJson
import app.ownwing.core.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.RequestBody.Companion.toRequestBody
import java.net.URLDecoder

/**
 * Photos' REST API (packages/contracts/photos/README.md; the iPhone's `PhotosAPI`): the same endpoints the web
 * uses. Sign-in is OwnWing ID: an OwnWing token becomes Photos' own session cookie, `photos_session`
 * (400 days), sent as a `Cookie` header with every call, media included.
 */
class PhotosAPI(val client: ApiClient) {
    @Serializable private data class IDs(val ids: List<Long>)
    @Serializable private data class Empty(val ok: Boolean? = null)

    // --- session ---

    suspend fun signIn(ownwingToken: String, deviceName: String?) = io {
        val body = buildJsonObject { put("token", ownwingToken); if (deviceName != null) put("deviceName", deviceName) }
        val r = client.raw("POST", "/api/auth/phone", body = body.toString().toRequestBody(app.ownwing.core.Http.JSON))
        val cookie = r.headers.values("Set-Cookie").firstNotNullOfOrNull { c ->
            c.substringBefore(';').split('=', limit = 2).takeIf { it.size == 2 && it[0].trim() == COOKIE }?.get(1)
        } ?: throw ApiError.Server(r.status, t("android.photos.api.no_session", "Photos didn't start a session."))
        client.cookieName = COOKIE
        client.bearer = cookie
        cookie
    }

    suspend fun signOut() = io {
        runCatching { client.call("POST", "/api/logout") }
        client.bearer = null
    }

    suspend fun session(): PhotosSession = io { client.get("/api/session") }
    suspend fun status(): PhotosStatus = io { client.get("/api/status") }

    // --- timelines ---

    /** The whole view in one binary answer; with the last ETag, null (304) when nothing changed. */
    suspend fun timeline(q: TimelineQuery, etag: String? = null): Pair<List<TimelineItem>, String?>? = io {
        if (q is TimelineQuery.SharedAlbum) return@io TimelineParser.parse(client.raw("GET", "/api/shared-albums/${q.id}/timeline").body) to null
        val r = client.raw("GET", "/api/timeline", q.params, etag?.let { mapOf("If-None-Match" to it) } ?: emptyMap(), allow = setOf(304))
        if (r.status == 304) null else TimelineParser.parse(r.body) to r.headers["ETag"]
    }

    suspend fun search(q: String, byDate: Boolean = false): Pair<List<TimelineItem>, SearchInfo> = io {
        val r = client.raw("GET", "/api/search", buildMap { put("q", q); if (byDate) put("sort", "date") })
        TimelineParser.parse(r.body) to searchInfo { r.headers[it] }
    }

    suspend fun home(): HomeFeed = io { client.get("/api/home") }
    suspend fun dayLabels(): Map<Long, String> = io {
        client.get<Map<String, String>>("/api/daylabels").mapNotNull { (k, v) -> k.toLongOrNull()?.let { it to v } }.toMap()
    }

    // --- one photo ---

    suspend fun asset(id: Long): Asset = io { client.get("/api/asset/$id") }

    @Serializable data class FlagsChange(val ids: List<Long>, val favorite: Boolean? = null, val archived: Boolean? = null, @kotlinx.serialization.SerialName("private") val isPrivate: Boolean? = null)
    suspend fun setFlags(change: FlagsChange): BatchResult = io { client.post("POST", "/api/assets/flags", change) }
    suspend fun setFavorite(ids: List<Long>, on: Boolean) = setFlags(FlagsChange(ids, favorite = on))
    suspend fun setArchived(ids: List<Long>, on: Boolean) = setFlags(FlagsChange(ids, archived = on))

    suspend fun trash(ids: List<Long>): BatchResult = io { client.post("POST", "/api/assets/trash", IDs(ids)) }
    suspend fun restore(ids: List<Long>): BatchResult = io { client.post("POST", "/api/assets/restore", IDs(ids)) }
    suspend fun emptyTrash(): BatchResult = io { client.send("POST", "/api/trash/empty") }

    /** Reverses a batch of file operations (`POST /api/ops/undo`). */
    suspend fun undo(batch: String) = io { client.call("POST", "/api/ops/undo", buildJsonObject { put("batch", batch) }) }

    suspend fun rename(id: Long, name: String): BatchResult = io { client.send("POST", "/api/asset/$id/rename", buildJsonObject { put("name", name) }) }

    /** The owner's caption, written into the file (`""` clears it). */
    suspend fun setCaption(ids: List<Long>, text: String): BatchResult = io {
        client.send("POST", "/api/assets/meta", buildJsonObject {
            put("ids", kotlinx.serialization.json.JsonArray(ids.map { kotlinx.serialization.json.JsonPrimitive(it) }))
            put("description", text)
        })
    }

    /** Quarter turns clockwise (negative: counter-clockwise). */
    suspend fun rotate(id: Long, quarterTurns: Int): BatchResult = io {
        client.send("POST", "/api/assets/meta", buildJsonObject {
            put("ids", kotlinx.serialization.json.JsonArray(listOf(kotlinx.serialization.json.JsonPrimitive(id))))
            put("rotate", quarterTurns)
        })
    }

    // --- folders, albums ---

    suspend fun folders(path: String = ""): FolderList = io { client.get("/api/folders", mapOf("path" to path)) }
    suspend fun albums(): List<Album> = io { client.get("/api/albums") }

    @Serializable private data class AlbumBody(val name: String? = null, val description: String? = null, val ids: List<Long>? = null)
    suspend fun createAlbum(name: String, ids: List<Long>? = null): Long = io { client.post<AlbumBody, Created>("POST", "/api/albums", AlbumBody(name = name, ids = ids)).id }
    suspend fun renameAlbum(id: Long, name: String) = io { client.post<AlbumBody, Empty>("PATCH", "/api/albums/$id", AlbumBody(name = name)); Unit }
    suspend fun deleteAlbum(id: Long) = io { client.send<Empty>("DELETE", "/api/albums/$id"); Unit }
    suspend fun addToAlbum(id: Long, ids: List<Long>): Int = io { client.post<IDs, AlbumChange>("POST", "/api/albums/$id/assets", IDs(ids)).added ?: 0 }
    suspend fun removeFromAlbum(id: Long, ids: List<Long>): Int = io { client.post<IDs, AlbumChange>("DELETE", "/api/albums/$id/assets", IDs(ids)).removed ?: 0 }
    @Serializable private data class AlbumChange(val added: Int? = null, val removed: Int? = null)

    // --- people ---

    suspend fun people(): List<Person> = io { client.get("/api/people") }
    suspend fun person(id: Long): Person = io { client.get("/api/people/$id") }
    @Serializable private data class PersonBody(val name: String? = null, val hidden: Boolean? = null)
    suspend fun renamePerson(id: Long, name: String) = io { client.post<PersonBody, Empty>("PATCH", "/api/people/$id", PersonBody(name = name)); Unit }
    suspend fun setPersonHidden(id: Long, hidden: Boolean) = io { client.post<PersonBody, Empty>("PATCH", "/api/people/$id", PersonBody(hidden = hidden)); Unit }
    @Serializable private data class MergeBody(val ids: List<Long>, val into: Long)
    suspend fun mergePeople(ids: List<Long>, into: Long) = io { client.post<MergeBody, Empty>("POST", "/api/people/merge", MergeBody(ids, into)); Unit }
    suspend fun peopleSuggestions(): PeopleSuggestions = io { client.get("/api/people/suggestions") }
    @Serializable private data class PairBody(val a: Long, val b: Long)
    suspend fun notSamePerson(a: Long, b: Long) = io { client.post<PairBody, Empty>("POST", "/api/people/not-same", PairBody(a, b)); Unit }

    // --- map, memories ---

    suspend fun mapPoints(): List<MapPoint> = io { client.get("/api/map") }
    suspend fun memories(): MemoryFeed = io { client.get("/api/memories/feed") }

    // --- settings ---

    suspend fun settings(): SettingsInfo = io { client.get("/api/settings") }
    @Serializable private data class SettingsBody(val trash_days: Int? = null)
    suspend fun setTrashDays(days: Int) = io { client.post<SettingsBody, Empty>("POST", "/api/settings", SettingsBody(trash_days = days)); Unit }

    // --- living together ---

    suspend fun family(): FamilyInfo = io { client.get("/api/family") }
    @Serializable private data class MoveBody(val ids: List<Long>, val to: String)
    suspend fun moveFamily(ids: List<Long>, to: LibrarySpace): Int = io { client.post<MoveBody, TogetherChange>("POST", "/api/family/move", MoveBody(ids, if (to == LibrarySpace.FAMILY) "family" else "personal")).moved ?: 0 }
    suspend fun familyRules(): FamilyRules = io { client.get("/api/family/auto") }
    suspend fun setFamilyRules(r: FamilyRules): FamilyRules = io { client.post("POST", "/api/family/auto", r) }

    suspend fun sharedAlbums(): List<SharedAlbum> = io { client.get<SharedAlbumList>("/api/shared-albums").albums }
    suspend fun sharedAlbum(id: Long): SharedAlbumDetail = io { client.get("/api/shared-albums/$id") }
    @Serializable private data class SharedNew(val name: String, val grants: List<Grant>)
    suspend fun createSharedAlbum(name: String, grants: List<Grant> = emptyList()): Long = io { client.post<SharedNew, Created>("POST", "/api/shared-albums", SharedNew(name, grants)).id }
    suspend fun deleteSharedAlbum(id: Long) = io { client.send<Empty>("DELETE", "/api/shared-albums/$id"); Unit }
    suspend fun leaveSharedAlbum(id: Long) = io { client.send<Empty>("POST", "/api/shared-albums/$id/leave"); Unit }
    suspend fun grant(id: Long, g: Grant): SharedAlbumDetail = io { client.post("POST", "/api/shared-albums/$id/grants", g) }
    @Serializable private data class RevokeBody(val grantee: Grantee)
    suspend fun revoke(id: Long, g: Grantee): SharedAlbumDetail = io { client.post("DELETE", "/api/shared-albums/$id/grants", RevokeBody(g)) }
    suspend fun addToShared(id: Long, ids: List<Long>): Int = io { client.post<IDs, TogetherChange>("POST", "/api/shared-albums/$id/items", IDs(ids)).added ?: 0 }
    suspend fun removeFromShared(id: Long, ids: List<Long>): Int = io { client.post<IDs, TogetherChange>("DELETE", "/api/shared-albums/$id/items", IDs(ids)).removed ?: 0 }
    suspend fun sharingPeople(): List<SharingPeople.Person> = io { client.get<SharingPeople>("/api/sharing/people").people }

    // --- phone backup ---

    suspend fun backupOverview(): BackupOverview = io { client.get("/api/backup") }

    @Serializable private data class DeviceBody(val install_id: String, val name: String, val model: String?)
    suspend fun registerBackupDevice(installId: String, name: String, model: String?): BackupDevice =
        io { client.post("POST", "/api/backup/devices", DeviceBody(installId, name, model)) }

    @Serializable private data class DevicePatch(val name: String? = null, val paused: Boolean? = null)
    suspend fun updateBackupDevice(id: Long, name: String? = null, paused: Boolean? = null): BackupDevice =
        io { client.post("PATCH", "/api/backup/devices/$id", DevicePatch(name, paused)) }
    suspend fun forgetBackupDevice(id: Long) = io { client.send<Empty>("DELETE", "/api/backup/devices/$id"); Unit }
    suspend fun reportBackup(device: Long, r: BackupReport): Boolean = io { client.post<BackupReport, BackupPaused>("POST", "/api/backup/devices/$device/report", r).paused }
    suspend fun backupGone(device: Long): List<BackupGone.Item> = io { client.get<BackupGone>("/api/backup/devices/$device/gone").gone }

    @Serializable private data class CheckBody(val device: Long, val items: List<BackupCheckItem>)
    suspend fun checkBackup(device: Long, items: List<BackupCheckItem>): Map<String, String> =
        io { client.post<CheckBody, BackupCheckAnswer>("POST", "/api/backup/check", CheckBody(device, items)).results.associate { it.key to it.state } }

    suspend fun beginBackup(m: BackupManifest): BackupAssetState = io { client.post("POST", "/api/backup/assets", m) }
    suspend fun backupAsset(id: Long): BackupAssetState = io { client.get("/api/backup/assets/$id") }

    /** One chunk, with its own SHA-256 (`Content-Digest`): resumable, in any order. */
    suspend fun uploadChunk(upload: String, index: Int, data: ByteArray, sha256: ByteArray): BackupChunkResult = io {
        val r = client.raw(
            "PUT", "/api/backup/uploads/$upload/$index",
            headers = mapOf("Accept" to "application/json", "Content-Digest" to BackupDigest.header(sha256)),
            body = data.toRequestBody("application/octet-stream".toMediaTypeOrNull()),
        )
        ApiClient.decode(String(r.body))
    }

    @Serializable private data class VerifyBody(val device: Long, val items: List<BackupHeldItem>)
    /** Right before "Free up space" deletes: what the library holds now, per file, in order. */
    suspend fun verifyBackup(device: Long, items: List<BackupHeldItem>): Map<String, List<Boolean>> =
        io { client.post<VerifyBody, BackupVerifyAnswer>("POST", "/api/backup/verify", VerifyBody(device, items)).results.associate { it.key to it.held } }

    // --- media (send [ApiClient.authHeaders] with them) ---

    enum class Size(val wire: String) { SMALL("s"), MEDIUM("m"), LARGE("l"), PREVIEW("p") }

    fun thumbPath(key: String, size: Size) = "/t/$key/${size.wire}"
    fun fullPath(id: Long) = "/api/full/$id"
    fun originalPath(id: Long) = "/api/original/$id"
    fun videoPath(id: Long) = "/api/video/$id"
    fun facePath(id: Long) = "/api/face/$id"
    fun sharedThumbPath(album: Long, key: String, size: Size) = "/api/shared-albums/$album/t/$key/${size.wire}"
    fun sharedFullPath(album: Long, id: Long) = "/api/shared-albums/$album/full/$id"
    fun sharedVideoPath(album: Long, id: Long) = "/api/shared-albums/$album/video/$id"

    fun url(path: String, query: Map<String, String> = emptyMap()) = client.url(path, query).toString()

    /** Asks for a video's first bytes: false while the server prepares a playable copy (202). */
    suspend fun prepareVideo(id: Long): Boolean = io {
        client.raw("GET", videoPath(id), mapOf("hevc" to "0"), mapOf("Range" to "bytes=0-1"), allow = setOf(202)).status != 202
    }

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }

    companion object {
        const val COOKIE = "photos_session"

        /** `x-search-count`, `-lang`, `-translated` (percent-encoded) and `-read` (percent-encoded JSON `{chips, rest}`). */
        fun searchInfo(header: (String) -> String?): SearchInfo {
            fun dec(s: String?) = s?.let { runCatching { URLDecoder.decode(it.replace("+", "%2B"), "UTF-8") }.getOrNull() }
            var chips = emptyList<SearchChip>()
            var rest: String? = null
            dec(header("x-search-read"))?.let { text ->
                runCatching {
                    val o = OwnWingJson.parseToJsonElement(text) as kotlinx.serialization.json.JsonObject
                    chips = o["chips"]?.let { OwnWingJson.decodeFromJsonElement(ListSerializer(SearchChip.serializer()), it) } ?: emptyList()
                    rest = (o["rest"] as? kotlinx.serialization.json.JsonPrimitive)?.content?.takeIf { it.isNotEmpty() && it != "null" }
                }
            }
            return SearchInfo(header("x-search-count")?.toIntOrNull(), header("x-search-lang"), dec(header("x-search-translated")), chips, rest)
        }
    }
}

object BackupDigest {
    /** `Content-Digest: sha-256=:<base64>:`. */
    fun header(sha256: ByteArray) = "sha-256=:${java.util.Base64.getEncoder().encodeToString(sha256)}:"
    fun hex(bytes: ByteArray) = bytes.joinToString("") { String.format(java.util.Locale.ROOT, "%02x", it) }
}

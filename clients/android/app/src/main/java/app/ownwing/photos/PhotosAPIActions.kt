package app.ownwing.photos

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * The file and sharing actions of Photos (the iPhone's `PhotosAPI` move, meta, share, maybe-faces
 * calls): the same endpoints the web uses. Bodies are built by [ActionBodies] so they are tested
 * without a server.
 */
object ActionBodies {
    private fun ids(ids: List<Long>) = JsonArray(ids.map { JsonPrimitive(it) })

    fun move(ids: List<Long>, folder: String) = buildJsonObject { put("ids", ids(ids)); put("folder", folder) }

    /** A new date as the wall-clock "YYYY-MM-DDTHH:MM:SS" and its offset in minutes east of UTC. */
    fun date(ids: List<Long>, local: String, offsetMinutes: Int?) = buildJsonObject {
        put("ids", ids(ids)); put("taken_local", local)
        if (offsetMinutes != null) put("tz", offset(offsetMinutes))
    }

    fun shift(ids: List<Long>, seconds: Long) = buildJsonObject { put("ids", ids(ids)); put("shift_secs", seconds) }
    fun location(ids: List<Long>, lat: Double, lon: Double) = buildJsonObject { put("ids", ids(ids)); put("gps", JsonArray(listOf(JsonPrimitive(lat), JsonPrimitive(lon)))) }
    fun clearLocation(ids: List<Long>) = buildJsonObject { put("ids", ids(ids)); put("clear_gps", true) }

    /** 120 -> "+02:00", -270 -> "-04:30". */
    fun offset(minutes: Int): String = (if (minutes < 0) "-" else "+") + String.format(java.util.Locale.ROOT, "%02d:%02d", Math.abs(minutes) / 60, Math.abs(minutes) % 60)

    fun share(title: String?, album: Long?, ids: List<Long>?, password: String?, days: Int?, allowDownload: Boolean): JsonObject = buildJsonObject {
        if (!title.isNullOrBlank()) put("title", title)
        if (album != null) put("album_id", album) else if (ids != null) put("ids", ids(ids))
        if (!password.isNullOrEmpty()) put("password", password)
        if (days != null && days > 0) put("expires_days", days)
        put("allow_download", allowDownload)
    }

    fun fileAs(ids: List<Long>, category: String) = buildJsonObject { put("ids", ids(ids)); put("category", category) }
    fun assign(personId: Long?) = buildJsonObject { if (personId != null) put("person_id", personId) else put("person_id", kotlinx.serialization.json.JsonNull) }
    fun faceNot(personId: Long) = buildJsonObject { put("person_id", personId) }
    fun assignNew(name: String) = buildJsonObject { put("name", name) }
}

/** The "File as" choices (the web's and the iPhone's: the sorter's categories and where each files). */
object FileAsOptions {
    data class Option(val key: String, val label: String, val folder: String)
    val all = listOf(
        Option("camera", "Camera", "Camera/YYYY/YYYY-MM"),
        Option("received", "Photos without camera info", "Photos without camera info"),
        Option("screenshot", "Screenshots", "Screenshots/YYYY"),
        Option("meme", "Memes & graphics", "Memes & graphics/YYYY"),
        Option("document", "Documents & receipts", "Documents & receipts/YYYY"),
    )
}

@Serializable
data class MaybeFace(val face: Long = 0, val asset: Long = 0, val sim: Double = 0.0)

@Serializable
data class MaybeFacesBox(val faces: List<MaybeFace> = emptyList())

@Serializable
data class ShareLink(val id: Long = 0, val token: String = "", val title: String? = null, val album_id: Long? = null, val allow_download: Boolean = true, val expires_at: Long? = null)

private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }

suspend fun PhotosAPI.move(ids: List<Long>, folder: String): BatchResult = io { client.send("POST", "/api/assets/move", ActionBodies.move(ids, folder)) }
suspend fun PhotosAPI.changeMeta(body: JsonObject): BatchResult = io { client.send("POST", "/api/assets/meta", body) }
suspend fun PhotosAPI.setPrivate(ids: List<Long>, on: Boolean) = setFlags(PhotosAPI.FlagsChange(ids, isPrivate = on))
suspend fun PhotosAPI.fileSorted(ids: List<Long>, category: String): BatchResult = io { client.send("POST", "/api/sorter/file", ActionBodies.fileAs(ids, category)) }

/** The link to a share: `<Photos' address>/s/<token>`. */
fun PhotosAPI.shareUrl(token: String): String = url("/s/$token")

/** `POST /api/shares`: a link to these photos or to an album. */
suspend fun PhotosAPI.createShare(title: String?, album: Long?, ids: List<Long>?, password: String?, days: Int?, allowDownload: Boolean): Created =
    io { client.send("POST", "/api/shares", ActionBodies.share(title, album, ids, password, days, allowDownload)) }

suspend fun PhotosAPI.maybeFaces(person: Long): List<MaybeFace> = io { client.get<MaybeFacesBox>("/api/people/$person/maybe").faces }
suspend fun PhotosAPI.assignFace(face: Long, person: Long?) = io { client.call("POST", "/api/faces/$face/assign", ActionBodies.assign(person)); Unit }
suspend fun PhotosAPI.faceIsNot(face: Long, person: Long) = io { client.call("POST", "/api/faces/$face/not", ActionBodies.faceNot(person)); Unit }

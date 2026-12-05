package app.ownwing.photos

import app.ownwing.core.RequestJson
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.RequestBody.Companion.toRequestBody

/** The editor's, Live Text's and the place picker's calls (the iPhone's `PhotosAPI` edits section). */

/** `GET /api/asset/{id}/edit`: the saved edit, null when untouched. */
suspend fun PhotosAPI.edit(id: Long): PhotoEdit? = withContext(Dispatchers.IO) { client.get<EditState>("/api/asset/$id/edit").edit }

/** `POST /api/asset/{id}/edit`: renders the edit into the file (the original is kept). */
suspend fun PhotosAPI.saveEdit(id: Long, edit: PhotoEdit) = withContext(Dispatchers.IO) {
    client.callRaw("POST", "/api/asset/$id/edit", RequestJson.encodeToString(PhotoEdit.serializer(), edit).toRequestBody(app.ownwing.core.Http.JSON)); Unit
}

/** `POST /api/asset/{id}/revert`: back to the original. */
suspend fun PhotosAPI.revertEdit(id: Long) = withContext(Dispatchers.IO) { client.call("POST", "/api/asset/$id/revert"); Unit }

/** `POST /api/asset/{id}/edit/preview`: a JPEG of the edit (an empty edit is the unedited, upright base). */
suspend fun PhotosAPI.previewEdit(id: Long, edit: PhotoEdit): ByteArray = withContext(Dispatchers.IO) {
    client.raw(
        "POST", "/api/asset/$id/edit/preview", headers = mapOf("Accept" to "image/jpeg"),
        body = RequestJson.encodeToString(PhotoEdit.serializer(), edit).toRequestBody(app.ownwing.core.Http.JSON),
    ).body
}

/** `GET /api/asset/{id}/lines`: where each line of text sits on the photo. */
suspend fun PhotosAPI.textLines(id: Long): List<TextLine> = withContext(Dispatchers.IO) { client.get<AssetLines>("/api/asset/$id/lines").lines }

/** `POST /api/assets/meta {ids, gps: [lat, lon]}`, or `clear_gps: true` without a spot. */
suspend fun PhotosAPI.setPlace(ids: List<Long>, lat: Double?, lon: Double?): BatchResult = withContext(Dispatchers.IO) {
    client.send("POST", "/api/assets/meta", buildJsonObject {
        put("ids", JsonArray(ids.map { JsonPrimitive(it) }))
        if (lat != null && lon != null) put("gps", JsonArray(listOf(JsonPrimitive(lat), JsonPrimitive(lon)))) else put("clear_gps", true)
    })
}

/** "45.50190, -73.56740" (or space separated) → latitude and longitude, null when it isn't a place. */
fun parseCoordinates(text: String): Pair<Double, Double>? {
    val parts = text.split(',', ' ', ';').filter { it.isNotBlank() }.mapNotNull { it.toDoubleOrNull() }
    if (parts.size != 2 || kotlin.math.abs(parts[0]) > 90 || kotlin.math.abs(parts[1]) > 180) return null
    return parts[0] to parts[1]
}

fun formatCoordinates(lat: Double, lon: Double) = String.format(java.util.Locale.ROOT, "%.5f, %.5f", lat, lon)

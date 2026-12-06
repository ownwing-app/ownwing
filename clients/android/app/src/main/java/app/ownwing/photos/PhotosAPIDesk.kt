package app.ownwing.photos

import app.ownwing.core.OwnWingJson
import app.ownwing.core.t
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

// The Desk (the sorter), Similar, share links and the rest of Settings (packages/contracts/photos/sorter*.json,
// similar.json, shares.json, settings.json; the iPhone's PhotosCore/Desk.swift). Calls are extensions
// on PhotosAPI so the main file stays small.

/** `GET /api/sorter`. */
@Serializable
data class SorterStatus(
    /** shadow (only logs), active (files new uploads) or off */
    val mode: String = "off",
    val inbox_exists: Boolean? = null,
    val recent: List<SorterDecision> = emptyList(),
    val review_count: Int? = null,
    val agreement: Agreement? = null,
    val learned: Metrics? = null,
    val confident: Int? = null,
    val categories: List<Category> = emptyList(),
) {
    @Serializable data class Category(val key: String = "", val folder: String = "")
    @Serializable data class Agreement(val checked: Int = 0, val agree: Int = 0)
    @Serializable data class Metrics(val photos: Int? = null, val held_out: Int? = null, val accuracy: Double? = null, val trusted_share: Double? = null, val trusted_precision: Double? = null)
}

@Serializable
data class SorterDecision(
    val path: String = "", val category: String = "", val reason: String = "", val dest: String = "", val final_path: String? = null,
    val applied: Boolean = false, val batch: String? = null, val at: Long = 0, val asset: Long? = null, val key: String? = null,
    val kind: String? = null, val duration_ms: Int? = null, val now_path: String? = null,
) {
    val name get() = path.substringAfterLast('/')
}

/** `POST /api/sorter/plan`: a dry run. */
@Serializable
data class SorterPlanItem(val id: Long = 0, val category: String = "", val dest: String = "", val reason: String = "", val folder: String = "", val moves: Boolean = false)

/** `GET /api/sorter/review`: the To review queue with the model's view of each photo. */
@Serializable
data class SorterReview(val items: List<Item> = emptyList(), val warming: Boolean = false) {
    @Serializable
    data class Item(
        val id: Long = 0, val name: String = "", val kind: String = "photo", val key: String? = null, val w: Int = 0, val h: Int = 0,
        val duration_ms: Int? = null, val taken_at: Long = 0, val make: String? = null, val size: Long? = null,
        /** likelihoods of photo, meme, screenshot, document; null until analysed */
        val scores: List<Double>? = null, val suggest: String = "unsure", val why: String = "", val confident: Boolean = false,
    )
}

/** `GET /api/similar`. */
@Serializable
data class SimilarGroups(val groups: List<SimilarGroup> = emptyList(), val extra: Int? = null)

@Serializable
data class SimilarGroup(val taken: Long = 0, val photos: List<SimilarPhoto> = emptyList()) {
    val id: Long get() = photos.firstOrNull()?.id ?: 0
}

@Serializable
data class SimilarPhoto(val id: Long = 0, val key: String = "", val w: Int? = null, val h: Int? = null, val sharp: Double? = null, val favorite: Boolean? = null) {
    val aspect: Float get() = if (w != null && h != null && h > 0) (w.toFloat() / h).coerceIn(0.5f, 1.8f) else 1f
}

/** `GET /api/shares`. */
@Serializable
data class Share(
    val id: Long = 0, val token: String = "", val title: String = "", val album_id: Long? = null, val count: Int? = null,
    val password: Boolean = false, val expires_at: Long? = null, val allow_download: Boolean = false, val created_at: Long = 0,
)

/** The rest of `GET /api/settings` (the part [SettingsInfo] doesn't keep). */
@Serializable
data class SettingsExtra(
    val ml: Boolean? = null, val version: String? = null, val started: Long? = null,
    val library: Lib = Lib(), val storage: Storage = Storage(),
) {
    @Serializable data class Lib(val path: String? = null, val shares: Int? = null)
    @Serializable data class Storage(val catalog: Long? = null, val thumbnails: Long? = null, val videos: Long? = null) {
        val total get() = (catalog ?: 0) + (thumbnails ?: 0) + (videos ?: 0)
    }
}

suspend fun PhotosAPI.sorter(): SorterStatus = withIO { client.get("/api/sorter") }
suspend fun PhotosAPI.setSorterMode(mode: String) = withIO { client.call("POST", "/api/sorter", buildJsonObject { put("mode", mode) }); Unit }
suspend fun PhotosAPI.sorterPlan(folder: String): List<SorterPlanItem> = withIO { client.send("POST", "/api/sorter/plan", buildJsonObject { put("folder", folder) }) }

/** Files photos by the sorter's rules, or into [category]'s folder (changes files; `batch` undoes it). */
suspend fun PhotosAPI.fileSorted(ids: List<Long>, category: String? = null): BatchResult = withIO {
    client.send("POST", "/api/sorter/file", buildJsonObject {
        putJsonArray("ids") { ids.forEach { add(JsonPrimitive(it)) } }
        if (category != null) put("category", category)
    })
}
suspend fun PhotosAPI.sorterReview(): SorterReview = withIO { client.get("/api/sorter/review") }
suspend fun PhotosAPI.similarGroups(): SimilarGroups = withIO { client.get("/api/similar") }
suspend fun PhotosAPI.shares(): List<Share> = withIO { client.get("/api/shares") }
suspend fun PhotosAPI.deleteShare(id: Long) = withIO { client.call("DELETE", "/api/shares/$id"); Unit }
suspend fun PhotosAPI.setNightlyHour(hour: Int) = withIO { client.call("POST", "/api/settings", buildJsonObject { put("nightly_hour", hour) }); Unit }
suspend fun PhotosAPI.rescan() = withIO { client.call("POST", "/api/settings/rescan"); Unit }
suspend fun PhotosAPI.settingsExtra(): SettingsExtra = withIO { client.get("/api/settings") }
/** A link's address: `<Photos>/s/<token>`. */
fun PhotosAPI.shareUrl(s: Share): String = url("/s/${s.token}")

private suspend fun <T> withIO(block: suspend () -> T): T = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { block() }

/** Where a folder crumb leads (the iPhone's `FolderPath`, from the web's folder title). */
class FolderPath(path: String) {
    val path: String = path.split('/').filter { it.isNotEmpty() }.joinToString("/")
    val parts: List<String> get() = path.split('/').filter { it.isNotEmpty() }
    val name: String get() = parts.lastOrNull() ?: ROOT

    data class Segment(val name: String, val path: String, val isCurrent: Boolean)

    val segments: List<Segment>
        get() {
            val p = parts
            return listOf(Segment(ROOT, "", p.isEmpty())) + p.indices.map { Segment(p[it], p.subList(0, it + 1).joinToString("/"), it == p.lastIndex) }
        }

    /** A folder above [other] (the root is above every folder). */
    fun contains(other: FolderPath): Boolean = path != other.path && (path.isEmpty() || other.path.startsWith("$path/"))

    companion object { const val ROOT = "Photos" }
}

/** What a tap on a crumb does to a stack of screens: [keep] screens stay, then the target is pushed when [push]. */
object FolderJump {
    data class Plan(val keep: Int, val push: Boolean)

    /** [stack] holds each pushed screen's folder path, or null for a screen that is not a folder. */
    fun plan(stack: List<String?>, target: String): Plan {
        val goal = FolderPath(target)
        val at = stack.indexOfLast { it != null && FolderPath(it).path == goal.path }
        if (at >= 0) return Plan(at + 1, false)
        val runStart = stack.indexOfLast { it == null } + 1
        var keep = runStart
        for (i in runStart until stack.size) {
            val f = stack[i] ?: break
            if (!FolderPath(f).contains(goal)) break
            keep = i + 1
        }
        return Plan(keep, true)
    }
}

/** The sorter's labels and the review deck's rules (Desk.tsx, Review.tsx; the iPhone's `SorterCategory` / `ReviewDeck`). */
object Sorting {
    data class Choice(val key: String, val label: String, val folder: String)

    val choices: List<Choice>
        get() = listOf(
            Choice("camera", t("android.photos.cat.camera", "Camera"), "Camera"),
            Choice("received", t("android.photos.cat.photo_no_camera", "Photo, no camera"), "Photos without camera info"),
            Choice("screenshot", t("android.photos.cat.screenshot", "Screenshot"), "Screenshots"),
            Choice("meme", t("android.photos.cat.meme", "Meme or graphic"), "Memes & graphics"),
            Choice("document", t("android.photos.cat.document_or_receipt", "Document or receipt"), "Documents & receipts"),
        )

    fun label(key: String): String = when (key) {
        "camera" -> t("android.photos.cat.camera", "Camera")
        "received" -> t("android.photos.cat.without_camera", "Without camera info")
        "screenshot" -> t("android.photos.cat.screenshot", "Screenshot")
        "meme" -> t("android.photos.cat.meme", "Meme or graphic")
        "document" -> t("android.photos.cat.document", "Document")
        "unsure" -> t("android.photos.cat.to_review", "To review")
        "duplicate" -> t("android.photos.cat.duplicate", "Duplicate")
        else -> key
    }

    /** "just now", "5 min ago", "3 h ago", "2 d ago". */
    fun ago(at: Long, now: Long = System.currentTimeMillis() / 1000): String {
        val s = now - at
        return when {
            s < 90 -> t("android.photos.ago.now", "just now")
            s < 3600 -> t("android.photos.ago.minutes", "{n} min ago", mapOf("n" to (s / 60.0).roundToLong()))
            s < 86400 -> t("android.photos.ago.h", "{n} h ago", mapOf("n" to (s / 3600.0).roundToLong()))
            else -> t("android.photos.ago.d", "{n} d ago", mapOf("n" to (s / 86400.0).roundToLong()))
        }
    }

    private fun Double.roundToLong() = Math.round(this)

    /** The review's labels, kept on the phone until Apply: `{"<id>": "<category>|trash"}`. */
    fun decodeLabels(s: String?): Map<String, String> =
        runCatching { OwnWingJson.decodeFromString(MapSerializer(String.serializer(), String.serializer()), s ?: "{}") }.getOrDefault(emptyMap())

    fun encodeLabels(m: Map<String, String>): String = OwnWingJson.encodeToString(MapSerializer(String.serializer(), String.serializer()), m)

    /** Picking the same label again takes it off; a photo with no label takes the new one. */
    fun toggled(labels: Map<String, String>, id: Long, category: String): Map<String, String> =
        if (labels[id.toString()] == category) labels - id.toString() else labels + (id.toString() to category)

    /** One move per category, `trash` last-agnostic: ids per label. */
    fun groups(labels: Map<String, String>): Map<String, List<Long>> =
        labels.entries.groupBy({ it.value }, { it.key }).mapValues { (_, v) -> v.mapNotNull { it.toLongOrNull() } }

    /** Labels the model is sure about, for the ones with none yet. */
    fun prefill(labels: Map<String, String>, items: List<SorterReview.Item>): Map<String, String> {
        val out = labels.toMutableMap()
        for (it in items) if (it.confident && out[it.id.toString()] == null) out[it.id.toString()] = it.suggest
        return out
    }

    /** What Tidy a folder would do, grouped by destination, biggest first. */
    fun byDestination(plan: List<SorterPlanItem>): List<Pair<String, Int>> =
        plan.filter { it.moves }.groupingBy { it.dest }.eachCount().toList().sortedByDescending { it.second }
}

/** Similar's rules: keep one per group (the first unless picked), trash the rest. */
object SimilarRules {
    fun keep(g: SimilarGroup, pick: Map<Long, Long>): Long = pick[g.id] ?: g.id
    fun extra(g: SimilarGroup, pick: Map<Long, Long>): List<Long> = g.photos.map { it.id }.filter { it != keep(g, pick) }
    fun visible(all: SimilarGroups?, keptWhole: Set<Long>): List<SimilarGroup> = (all?.groups ?: emptyList()).filter { it.id !in keptWhole && it.photos.size > 1 }
    fun totalExtra(groups: List<SimilarGroup>) = groups.sumOf { it.photos.size - 1 }
}

/** Settings' wording and rules. */
object SettingsText {
    val trashDayChoices = listOf(7, 14, 30, 60, 90)

    /** The five choices; a value set elsewhere shows as one more. */
    fun trashChoices(current: Int): List<Int> = if (current in trashDayChoices) trashDayChoices else (trashDayChoices + current).sorted()

    fun hour(h: Int): String = java.time.LocalTime.of(h.coerceIn(0, 23), 0).format(java.time.format.DateTimeFormatter.ofLocalizedTime(java.time.format.FormatStyle.SHORT))

    /** The line under a link: what it shares, when it was made, then its options. */
    fun shareNote(s: Share, date: (Long) -> String): String = buildList {
        if (s.album_id != null) add(t("android.photos.album", "Album")) else s.count?.let { add(t("android.photos.count.photos", "{n, plural, one {# photo} other {# photos}}", mapOf("n" to it))) }
        add(t("android.photos.share.made", "made {date}", mapOf("date" to date(s.created_at))))
        if (s.password) add(t("android.photos.share.password", "password"))
        s.expires_at?.let { add(t("android.photos.share.until", "until {date}", mapOf("date" to date(it)))) }
        if (s.allow_download) add(t("android.photos.share.downloads_on", "downloads on"))
    }.joinToString(" · ")
}

/** Deleted in Photos: what the server says of the phone's backed-up photos that are gone from its library. */
object GoneRules {
    /** The backup's mark on a photo that goes up again (with `again: true`, so the server takes it back). */
    const val AGAIN = "again"

    data class Photo(val key: String, val name: String, val asset: Long?) {
        val inTrash get() = asset != null
    }

    fun photos(gone: List<BackupGone.Item>, names: Map<String, String?>): List<Photo> =
        gone.distinctBy { it.key }.map { Photo(it.key, names[it.key] ?: t("android.photos.photo", "Photo"), it.asset) }

    fun summary(total: Int, trash: Int): String = when {
        total == 0 -> t("android.photos.nothing_deleted", "Nothing was deleted in OwnWing Photos.")
        trash == 0 -> t("android.photos.deleted_n", "{n, plural, one {# photo or video, deleted} other {# photos and videos, deleted}}", mapOf("n" to total))
        trash == total -> t("android.photos.in_trash_n", "{n, plural, one {# photo or video, in the trash} other {# photos and videos, in the trash}}", mapOf("n" to total))
        else -> t("android.photos.trash_and_deleted", "{total} photos and videos: {trash} in the trash, {rest} deleted", mapOf("total" to total, "trash" to trash, "rest" to total - trash))
    }
}

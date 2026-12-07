package app.ownwing.photos

import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * One photo in a timeline, from Photos' binary index: 32 bytes each, little-endian (apps/photos
 * server api.rs `write_record`; the iPhone's `TimelineItem`).
 */
data class TimelineItem(
    val id: Long,
    /** Thumbnail key; `/t/<keyHex>/<size>`. */
    val key: Long,
    /** Local wall-clock seconds when taken (not UTC). Day = taken / 86400. */
    val taken: Long,
    val width: Int,
    val height: Int,
    val duration: Int,
    val flags: Int,
    val flags2: Int,
    /** Average colour 0xRRGGBB, for placeholders. */
    val color: Long,
) {
    val keyHex: String get() = String.format(java.util.Locale.ROOT, "%016x", key)
    val isVideo get() = flags and 1 != 0
    val isLive get() = flags and 2 != 0
    val isFavorite get() = flags and 4 != 0
    val isArchived get() = flags and 8 != 0
    val isTrashed get() = flags and 16 != 0
    val hasThumb get() = flags and 32 == 0
    val isUndated get() = flags and 64 != 0
    val isScreenshot get() = flags2 and 1 != 0
    val isPrivate get() = flags2 and 2 != 0
    val aspect: Double get() = if (height == 0) 1.0 else (width.toDouble() / height).coerceIn(0.3, 3.5)
    val day: Long get() = Math.floorDiv(taken, 86400L)
}

object TimelineParser {
    const val RECORD = 32

    /**
     * One photo's record built from its details (`GET /api/asset/{id}`) the way the server writes it (`api.rs`
     * `write_record`; the iPhone's `TimelineItem(asset:)`), so the viewer can open that photo on its own: a hit on
     * Home opens it by its id, without waiting for a list that holds it. No average colour in the details: grey,
     * the server's own default.
     */
    fun record(a: Asset): TimelineItem {
        var w = a.width ?: 0
        var h = a.height ?: 0
        if (w <= 0 || h <= 0) { w = 4; h = 3 }
        while (w > 65535 || h > 65535) { w /= 2; h /= 2 }
        var flags = 0
        if (a.kind == "video") flags = flags or 1
        if (a.kind == "live") flags = flags or 2
        if (a.favorite) flags = flags or 4
        if (a.archived) flags = flags or 8
        if (a.status == "trashed") flags = flags or 16
        if (a.thumbs_ok == false) flags = flags or 32
        if (a.taken_src == "mtime") flags = flags or 64
        if (a.raw_id != null) flags = flags or 128
        val main = (a.files.firstOrNull { it.role == "main" } ?: a.files.firstOrNull())?.path.orEmpty()
        val folder = main.substringBeforeLast('/', "")
        val graphic = listOf("Screenshots", "Memes", "Documents").any { folder.startsWith(it) }
        return TimelineItem(
            id = a.id, key = a.key?.toULongOrNull(16)?.toLong() ?: 0L, taken = a.taken_at ?: 0L, width = w, height = h,
            duration = ((a.duration_ms ?: 0) / 1000).coerceIn(0, 65535), flags = flags,
            flags2 = (if (graphic) 1 else 0) or (if (a.isPrivateFlag) 2 else 0), color = 0x808080L,
        )
    }

    fun parse(data: ByteArray): List<TimelineItem> {
        val n = data.size / RECORD
        if (n == 0) return emptyList()
        val b = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN)
        val out = ArrayList<TimelineItem>(n)
        for (i in 0 until n) {
            val o = i * RECORD
            out += TimelineItem(
                id = b.getInt(o).toLong() and 0xFFFFFFFFL,
                key = b.getLong(o + 4),
                taken = b.getLong(o + 12),
                width = b.getShort(o + 20).toInt() and 0xFFFF,
                height = b.getShort(o + 22).toInt() and 0xFFFF,
                duration = b.getShort(o + 24).toInt() and 0xFFFF,
                flags = b.get(o + 26).toInt() and 0xFF,
                flags2 = b.get(o + 27).toInt() and 0xFF,
                color = b.getInt(o + 28).toLong() and 0xFFFFFFFFL,
            )
        }
        return out
    }

    fun encode(items: List<TimelineItem>): ByteArray {
        val b = ByteBuffer.allocate(items.size * RECORD).order(ByteOrder.LITTLE_ENDIAN)
        for (it in items) {
            b.putInt(it.id.toInt()); b.putLong(it.key); b.putLong(it.taken)
            b.putShort(it.width.toShort()); b.putShort(it.height.toShort()); b.putShort(it.duration.toShort())
            b.put(it.flags.toByte()); b.put(it.flags2.toByte()); b.putInt(it.color.toInt())
        }
        return b.array()
    }
}

/** A day of photos, newest first, as the library grid shows it. */
data class TimelineDay(val day: Long, val items: List<TimelineItem>) {
    val isUndated: Boolean get() = items.firstOrNull()?.isUndated == true

    companion object {
        /** Groups a newest-first timeline into days; undated photos make one group at the end. */
        fun group(items: List<TimelineItem>): List<TimelineDay> {
            val days = mutableListOf<TimelineDay>()
            val current = mutableListOf<TimelineItem>()
            val undated = mutableListOf<TimelineItem>()
            var currentDay = Long.MIN_VALUE
            for (it in items) {
                if (it.isUndated) { undated += it; continue }
                if (current.isNotEmpty() && it.day == currentDay) current += it
                else {
                    if (current.isNotEmpty()) days += TimelineDay(currentDay, current.toList())
                    current.clear(); current += it; currentDay = it.day
                }
            }
            if (current.isNotEmpty()) days += TimelineDay(currentDay, current.toList())
            if (undated.isNotEmpty()) days += TimelineDay(Long.MIN_VALUE / 86400, undated)
            return days
        }
    }
}

/** What a timeline request asks for (`/api/timeline?view=…`). */
sealed interface TimelineQuery {
    val params: Map<String, String>

    data object Library : TimelineQuery { override val params = mapOf("view" to "library") }
    data object Favorites : TimelineQuery { override val params = mapOf("view" to "favorites") }
    data object Archive : TimelineQuery { override val params = mapOf("view" to "archive") }
    data object Videos : TimelineQuery { override val params = mapOf("view" to "videos") }
    data object Live : TimelineQuery { override val params = mapOf("view" to "live") }
    data object Trash : TimelineQuery { override val params = mapOf("view" to "trash") }
    data object Private : TimelineQuery { override val params = mapOf("view" to "private") }
    data class Person(val id: Long) : TimelineQuery { override val params get() = mapOf("view" to "person", "person" to id.toString()) }
    data class Album(val id: Long) : TimelineQuery { override val params get() = mapOf("view" to "album", "album" to id.toString()) }
    data class Folder(val path: String) : TimelineQuery { override val params get() = mapOf("view" to "folder", "folder" to path) }
    data class Range(val from: Long, val to: Long) : TimelineQuery { override val params get() = mapOf("view" to "range", "from" to from.toString(), "to" to to.toString()) }
    data class Bbox(val s: Double, val n: Double, val w: Double, val e: Double) : TimelineQuery {
        override val params get() = mapOf("view" to "bbox", "s" to s.toString(), "n" to n.toString(), "w" to w.toString(), "e" to e.toString())
    }
    /** The library of a space: your own, the family's, or both. */
    data class Space(val space: LibrarySpace) : TimelineQuery {
        override val params get() = if (space == LibrarySpace.PERSONAL) mapOf("view" to "library") else mapOf("view" to "library", "space" to space.wire)
    }
    /** The photos that look like this one, the closest first (More like this). */
    data class Similar(val id: Long) : TimelineQuery { override val params get() = mapOf("view" to "similar", "id" to id.toString()) }
    data class SharedAlbum(val id: Long) : TimelineQuery { override val params get() = mapOf("shared" to id.toString()) }
}

package app.ownwing.photos

import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

// Shapes of Photos' JSON answers (packages/contracts/photos/; the iPhone's PhotosCore/Models.swift). Field
// names are the server's own snake_case; every field has a default so a missing one never breaks a
// screen. Asset ids are the timeline's record id (up to 2^32: Long here); people, albums, shares Long.

@Serializable
data class PhotosSession(
    val signed_in: Boolean = false,
    val theme: String? = null,
    val locale: String? = null,
    val user: User? = null,
    /** behind the gateway: takes part in shared albums */
    val sharing: Boolean = false,
    /** in the family: sees the family library */
    val family: Boolean = false,
) {
    @Serializable data class User(val name: String? = null, val username: String? = null, val sub: String? = null)
}

@Serializable
data class PhotosStatus(
    val photos: Int = 0, val videos: Int = 0, val favorites: Int = 0, val archived: Int = 0, val trashed: Int = 0, val missing: Int = 0,
    val generation: Int = 0, val last_scan: Long? = null,
)

@Serializable
data class Place(val name: String? = null, val admin1: String? = null, val country: String? = null) {
    val label: String?
        get() = listOfNotNull(name, admin1.takeIf { it != name }, country).filter { it.isNotEmpty() }.take(2).joinToString(", ").ifEmpty { null }
}

@Serializable
data class AssetFace(val id: Long = 0, val person_id: Long? = null, val name: String? = null, val x: Double = 0.0, val y: Double = 0.0, val w: Double = 0.0, val h: Double = 0.0)

@Serializable
data class AssetFile(val path: String = "", val size: Long? = null, val role: String? = null, val mtime: Long? = null)

@Serializable
data class AlbumRef(val id: Long = 0, val name: String = "")

@Serializable
data class AssetSource(val device: String = "", val at: Long = 0)

/** `GET /api/asset/{id}`. */
@Serializable
data class Asset(
    val id: Long = 0,
    val kind: String? = null,
    val status: String? = null,
    val taken_at: Long? = null,
    val tz_offset: Int? = null,
    val taken_src: String? = null,
    val width: Int? = null,
    val height: Int? = null,
    val duration_ms: Int? = null,
    val mime: String? = null,
    val make: String? = null,
    val model: String? = null,
    val lens: String? = null,
    val fnumber: Double? = null,
    val exposure: Double? = null,
    val iso: Int? = null,
    val focal: Double? = null,
    val lat: Double? = null,
    val lon: Double? = null,
    val place: Place? = null,
    val description: String? = null,
    val caption: String? = null,
    val favorite: Boolean = false,
    val archived: Boolean = false,
    val key: String? = null,
    val live_video_id: Long? = null,
    val trashed_at: Long? = null,
    /** False while its thumbnails aren't made yet. */
    val thumbs_ok: Boolean? = null,
    /** The RAW file stacked under this photo. */
    val raw_id: Long? = null,
    @kotlinx.serialization.SerialName("private") val isPrivateFlag: Boolean = false,
    val text: String? = null,
    /** Saved with an edit (Revert puts the original back). */
    val edited: Boolean? = null,
    /** The text can be selected on the photo itself (`GET /api/asset/{id}/lines`). */
    val lines: Boolean? = null,
    val faces: List<AssetFace> = emptyList(),
    val files: List<AssetFile> = emptyList(),
    val albums: List<AlbumRef> = emptyList(),
    val backup: AssetSource? = null,
) {
    val isVideo get() = kind == "video"
    val isLive get() = kind == "live"
    val mainFile: AssetFile? get() = files.firstOrNull { it.role == "main" } ?: files.firstOrNull()
    val fileName: String? get() = mainFile?.path?.substringAfterLast('/')
    val folder: String? get() = mainFile?.path?.takeIf { it.contains('/') }?.substringBeforeLast('/')
    val camera: String?
        get() {
            val m = model?.takeIf { it.isNotEmpty() } ?: return null
            return if (!make.isNullOrEmpty() && !m.lowercase().startsWith(make.lowercase())) "$make $m" else m
        }
    /** "1/125 s", "2 s". */
    val shutter: String?
        get() {
            val e = exposure?.takeIf { it > 0 } ?: return null
            return if (e < 1) "1/${Math.round(1 / e)} s" else if (e == Math.rint(e)) "${e.toInt()} s" else String.format(java.util.Locale.ROOT, "%.1f s", e)
        }
    val exif: String?
        get() = listOfNotNull(
            focal?.let { "${Math.round(it)} mm" },
            fnumber?.let { String.format(java.util.Locale.ROOT, "ƒ/%.1f", it) },
            shutter,
            iso?.let { "ISO $it" },
        ).takeIf { it.isNotEmpty() }?.joinToString(" · ")
}

@Serializable
data class BatchResult(
    val batch: String? = null, val trashed: Int? = null, val restored: Int? = null, val moved: Int? = null,
    val changed: Int? = null, val deleted: Int? = null, val path: String? = null,
) {
    val count get() = trashed ?: restored ?: moved ?: changed ?: deleted ?: 0
}

@Serializable
data class Created(val id: Long = 0, val token: String? = null)

@Serializable
data class FolderEntry(val name: String = "", val path: String = "", val count: Int? = null, val latest: Long? = null, val cover: String? = null)

@Serializable
data class FolderList(val path: String = "", val count: Int? = null, val folders: List<FolderEntry> = emptyList())

// --- albums, people, memories, home, map ---

@Serializable
data class Album(
    val id: Long = 0, val name: String = "", val description: String? = null, val count: Int? = null,
    val from: Long? = null, val to: Long? = null, val cover: String? = null, val color: Long? = null, val cover_asset_id: Long? = null,
)

@Serializable
data class Person(val id: Long = 0, val name: String? = null, val hidden: Boolean = false, val count: Int? = null, val face: Long? = null)

@Serializable
data class PeopleSuggestions(val pairs: List<Pair> = emptyList()) {
    @Serializable data class Pair(val a: Person = Person(), val b: Person = Person(), val sim: Double = 0.0)
}

@Serializable
data class MemoryCover(val key: String = "", val color: Long? = null, val id: Long? = null)

/** An id that is a string for most kinds and a number for some. */
object LooseId : KSerializer<String> {
    override val descriptor: SerialDescriptor = kotlinx.serialization.descriptors.PrimitiveSerialDescriptor("LooseId", kotlinx.serialization.descriptors.PrimitiveKind.STRING)
    override fun deserialize(decoder: Decoder): String = ((decoder as JsonDecoder).decodeJsonElement() as? JsonPrimitive)?.content ?: ""
    override fun serialize(encoder: Encoder, value: String) = encoder.encodeString(value)
}

@Serializable
data class Memory(
    val kind: String = "",
    @Serializable(with = LooseId::class) val id: String = "",
    val title: String = "",
    val count: Int? = null,
    val from: Long? = null,
    val to: Long? = null,
    val covers: List<MemoryCover> = emptyList(),
    val place: String? = null,
    val years_ago: Int? = null,
    val person: Long? = null,
    val face: Long? = null,
    val query: String? = null,
    val season: String? = null,
) {
    val timeline: TimelineQuery?
        get() = when {
            kind == "person" && person != null -> TimelineQuery.Person(person)
            from != null && to != null -> TimelineQuery.Range(from, to)
            else -> null
        }
}

@Serializable
data class MemoryShelf(val id: String = "", val title: String = "", val memories: List<Memory> = emptyList())

/** `featured` is one memory (or null) or a list: both decode. */
@Serializable
data class MemoryFeed(
    @Serializable(with = FeaturedSerializer::class) val featured: List<Memory> = emptyList(),
    val shelves: List<MemoryShelf> = emptyList(),
)

object FeaturedSerializer : KSerializer<List<Memory>> {
    override val descriptor: SerialDescriptor = kotlinx.serialization.descriptors.buildClassSerialDescriptor("Featured")
    override fun deserialize(decoder: Decoder): List<Memory> {
        val d = decoder as JsonDecoder
        return when (val e: JsonElement = d.decodeJsonElement()) {
            is JsonArray -> e.map { d.json.decodeFromJsonElement(Memory.serializer(), it) }
            is kotlinx.serialization.json.JsonObject -> listOf(d.json.decodeFromJsonElement(Memory.serializer(), e))
            else -> emptyList()
        }
    }
    override fun serialize(encoder: Encoder, value: List<Memory>) = throw UnsupportedOperationException()
}

@Serializable
data class HomeFeed(
    val marquee: List<MemoryCover> = emptyList(),
    val recent_days: List<Day> = emptyList(),
    val categories: Categories = Categories(),
    val places: List<PlaceCard> = emptyList(),
    val people: List<Memory> = emptyList(),
) {
    @Serializable data class Day(val from: Long = 0, val to: Long = 0, val count: Int = 0, val place: String? = null, val covers: List<MemoryCover> = emptyList())
    @Serializable data class Category(val count: Int = 0, val covers: List<MemoryCover> = emptyList())
    @Serializable data class Categories(val recent: Category? = null, val favorites: Category? = null, val videos: Category? = null, val live: Category? = null)
    @Serializable data class PlaceCard(
        val name: String = "", val country: String? = null, val count: Int = 0,
        val s: Double = 0.0, val n: Double = 0.0, val w: Double = 0.0, val e: Double = 0.0, val covers: List<MemoryCover> = emptyList(),
    )
}

/** `[id, lat, lon, key, taken]`. */
@Serializable(with = MapPointSerializer::class)
data class MapPoint(val id: Long, val lat: Double, val lon: Double, val key: String, val taken: Long)

object MapPointSerializer : KSerializer<MapPoint> {
    override val descriptor: SerialDescriptor = kotlinx.serialization.descriptors.buildClassSerialDescriptor("MapPoint")
    override fun deserialize(decoder: Decoder): MapPoint {
        val a = (decoder as JsonDecoder).decodeJsonElement() as JsonArray
        return MapPoint(a[0].jsonPrimitive.longOrNull ?: 0, a[1].jsonPrimitive.doubleOrNull ?: 0.0, a[2].jsonPrimitive.doubleOrNull ?: 0.0, a[3].jsonPrimitive.contentOrNull ?: "", a[4].jsonPrimitive.longOrNull ?: 0)
    }
    override fun serialize(encoder: Encoder, value: MapPoint) = throw UnsupportedOperationException()
}

// --- search ---

@Serializable
data class SearchChip(val kind: String = "", val label: String = "", val source: String? = null, val code: String? = null, val year: Int? = null, val year_to: Int? = null, val month: Int? = null, val season: String? = null)

/** How a search was read, from its response headers. */
data class SearchInfo(val count: Int? = null, val lang: String? = null, val translated: String? = null, val chips: List<SearchChip> = emptyList(), val rest: String? = null)

@Serializable
data class SettingsInfo(val trash_days: Int = 30, val nightly_hour: Int = 1, val library: Library = Library()) {
    @Serializable data class Library(val photos: Int = 0, val videos: Int = 0, val albums: Int = 0, val people: Int = 0, val missing: Int = 0, val trashed: Int = 0, val last_scan: Long? = null)
}

// --- living together ---

@Serializable
data class Grantee(val kind: String = "person", val sub: String = "")

@Serializable
data class Grant(val grantee: Grantee = Grantee(), val role: String = "viewer")

@Serializable
data class SharedAlbum(
    val id: Long = 0, val name: String = "", val owner: Owner = Owner(), val role: String = "viewer", val count: Int = 0,
    val cover: String? = null, val color: Long? = null, val from: Long? = null, val to: Long? = null, val updated_at: Long = 0,
) {
    @Serializable data class Owner(val sub: String = "", val name: String? = null)
}

@Serializable
data class SharedAlbumList(val albums: List<SharedAlbum> = emptyList())

@Serializable
data class SharedAlbumDetail(
    val id: Long = 0, val name: String = "", val owner: String = "", val role: String = "viewer",
    val grants: List<Grant> = emptyList(), val items: List<Item> = emptyList(), val names: Map<String, String?> = emptyMap(),
) {
    @Serializable data class Item(val id: Long = 0, val added_by: String = "", val added_at: Long = 0)
    fun name(sub: String): String? = names[sub]
    val added: Map<String, Int> get() = items.groupingBy { it.added_by }.eachCount()
}

@Serializable
data class SharingPeople(val people: List<Person> = emptyList()) {
    @Serializable data class Person(val sub: String = "", val name: String? = null, val username: String = "")
}

@Serializable
data class FamilyInfo(val photos: Int = 0, val videos: Int = 0)

@Serializable
data class FamilyRules(val on: Boolean = false, val home: Home? = null, val people: List<Long> = emptyList()) {
    @Serializable data class Home(val lat: Double = 0.0, val lon: Double = 0.0, val radius_m: Double = 200.0)
}

@Serializable
data class TogetherChange(val moved: Int? = null, val added: Int? = null, val removed: Int? = null)

/** The two spaces' libraries: your own, the family's (ids carry [FAMILY_BIT]) or both. */
enum class LibrarySpace(val wire: String) { PERSONAL("personal"), FAMILY("family"), BOTH("both") }

const val FAMILY_BIT = 0x8000_0000L
fun isFamilyId(id: Long) = id and FAMILY_BIT != 0L

// --- phone backup (packages/contracts/photos/backup*.json) ---

@Serializable
data class BackupStorage(val free: Long = 0, val floor: Long = 0, val quota: Long? = null, val used: Long = 0)

@Serializable
data class BackupReport(val state: String = "idle", val pending: Int = 0, val pending_bytes: Long = 0, val issues: Int = 0, val current: String? = null)

@Serializable
data class BackupDevice(
    val id: Long = 0, val name: String = "", val folder: String = "", val model: String? = null, val created: Long = 0,
    val last_seen: Long = 0, val paused: Boolean = false, val report: BackupReport? = null, val report_at: Long? = null,
    val backed_up: Int = 0, val bytes: Long = 0, val last_backup: Long? = null, val in_flight: Int = 0, val failed: Int = 0,
)

@Serializable
data class BackupOverview(
    val destination: String = "", val sorter_mode: String = "", val chunk_size: Long = 16L shl 20, val max_parallel: Int = 2,
    val max_file: Long = 0, val storage: BackupStorage = BackupStorage(), val devices: List<BackupDevice> = emptyList(),
)

@Serializable
data class BackupCheckItem(val key: String, val sha256: String? = null, val name: String? = null, val taken: Long? = null, val w: Int? = null, val h: Int? = null, val kind: String? = null)

@Serializable
data class BackupCheckAnswer(val results: List<Result> = emptyList()) {
    @Serializable data class Result(val key: String = "", val state: String = "missing")
}

@Serializable
data class BackupResource(val role: String, val name: String, val size: Long, val sha256: String)

@Serializable
data class BackupManifest(
    val device: Long, val key: String, val taken: Long? = null, val tz: Int? = null, val lat: Double? = null, val lon: Double? = null,
    val favorite: Boolean = false, val resources: List<BackupResource>, val again: Boolean? = null,
)

@Serializable
data class BackupUploadState(
    val upload: String = "", val role: String = "photo", val name: String = "", val size: Long = 0,
    val chunk_size: Long = 0, val chunks: Int = 0, val missing: List<Int> = emptyList(), val path: String? = null,
)

@Serializable
data class BackupAssetState(
    val id: Long? = null, val device: Long? = null, val state: String = "", val error: String? = null,
    val asset_id: Long? = null, val resources: List<BackupUploadState> = emptyList(),
) {
    val isBackedUp get() = state in setOf("placed", "filed", "done", "have")
    val isFailed get() = state == "failed"
}

@Serializable
data class BackupChunkResult(val received: Int = 0, val chunks: Int = 0, val state: String = "")

@Serializable
data class BackupGone(val gone: List<Item> = emptyList()) {
    @Serializable data class Item(val key: String = "", val why: String = "", val asset: Long? = null)
}

@Serializable
data class BackupPaused(val paused: Boolean = false)

@Serializable
data class BackupHeldFile(val role: String, val size: Long, val sha256: String)

@Serializable
data class BackupHeldItem(val key: String, val files: List<BackupHeldFile>)

@Serializable
data class BackupVerifyAnswer(val results: List<Result> = emptyList()) {
    @Serializable data class Result(val key: String = "", val held: List<Boolean> = emptyList())
}

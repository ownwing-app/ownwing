package app.ownwing.notes

import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonEncoder
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

// What the Notes server answers (packages/contracts/notes/README.md), as the iPhone's NotesCore reads it. Lenient:
// a field a newer server adds is ignored, a missing optional one defaults.

@Serializable
data class NotesOwner(val sub: String = "", val name: String = "")

/** Your part in a note or a folder; a role a newer server adds reads as viewer (the safe side). */
enum class NotesRole {
    OWNER, EDITOR, VIEWER;
    val canEdit: Boolean get() = this != VIEWER
    companion object { fun of(s: String?) = when (s) { "owner" -> OWNER; "editor" -> EDITOR; else -> VIEWER } }
}

@Serializable
data class NotesFolder(
    val id: String,
    val parent: String? = null,
    val name: String = "",
    val count: Int = 0,
    val createdAt: Long = 0,
    val updatedAt: Long = 0,
    val role: String = "owner",
    val shared: Boolean = false,
    val owner: NotesOwner? = null,
) {
    val roleKind: NotesRole get() = NotesRole.of(role)
}

@Serializable
data class NotesSummary(
    val id: String,
    val folder: String? = null,
    val title: String = "",
    val snippet: String = "",
    val tags: List<String> = emptyList(),
    val pinned: Boolean = false,
    val locked: Boolean = false,
    val createdAt: Long = 0,
    val updatedAt: Long = 0,
    val trashedAt: Long? = null,
    /** an attachment id: the note's first image */
    val thumb: String? = null,
    val role: String = "owner",
    val shared: Boolean = false,
    val owner: NotesOwner? = null,
    val words: Int = 0,
) {
    val roleKind: NotesRole get() = NotesRole.of(role)
}

/** One stretch of text with the same marks. */
@Serializable(with = NotesRunSerializer::class)
data class NotesRun(
    val text: String,
    val bold: Boolean = false,
    val italic: Boolean = false,
    val underline: Boolean = false,
    val strike: Boolean = false,
    val code: Boolean = false,
    /** `#RRGGBB` */
    val color: String? = null,
    val link: String? = null,
) {
    fun withText(t: String) = copy(text = t)
    /** The same marks, whatever the text. */
    val marks: NotesRun get() = copy(text = "")
}

/** Only the marks that are on, as the server writes them. */
object NotesRunSerializer : KSerializer<NotesRun> {
    override val descriptor: SerialDescriptor = JsonObject.serializer().descriptor
    override fun deserialize(decoder: Decoder): NotesRun {
        val o = (decoder as JsonDecoder).decodeJsonElement().jsonObject
        fun b(k: String) = o[k]?.jsonPrimitive?.booleanOrNull ?: false
        return NotesRun(o["text"]?.jsonPrimitive?.contentOrNull ?: "", b("bold"), b("italic"), b("underline"), b("strike"), b("code"), o["color"]?.jsonPrimitive?.contentOrNull, o["link"]?.jsonPrimitive?.contentOrNull)
    }
    override fun serialize(encoder: Encoder, value: NotesRun) {
        (encoder as JsonEncoder).encodeJsonElement(buildJsonObject {
            put("text", value.text)
            if (value.bold) put("bold", true)
            if (value.italic) put("italic", true)
            if (value.underline) put("underline", true)
            if (value.strike) put("strike", true)
            if (value.code) put("code", true)
            value.color?.let { put("color", it) }
            value.link?.let { put("link", it) }
        })
    }
}

/**
 * One block of a note (contract § Block): what the phone edits, what exports and imports read. A kind
 * a newer server adds is kept as it came (shown as text) and sent back unchanged.
 */
@Serializable(with = NotesBlockSerializer::class)
data class NotesBlock(
    val type: String,
    val level: Int? = null,
    val indent: Int? = null,
    val checked: Boolean? = null,
    val runs: List<NotesRun>? = null,
    val language: String? = null,
    val text: String? = null,
    val attachment: String? = null,
    val name: String? = null,
    val size: Long? = null,
    val mime: String? = null,
    val rows: List<List<String>>? = null,
) {
    /** Blocks whose words live in `runs`. */
    val hasRuns: Boolean get() = type !in setOf("code", "divider", "image", "file", "table")
    val isListItem: Boolean get() = type == "bullet" || type == "ordered" || type == "check"

    /** Its words as plain text (runs joined, a code block's text, a table's cells). */
    val plainText: String get() = when (type) {
        "code" -> text ?: ""
        "table" -> (rows ?: emptyList()).joinToString("\n") { it.joinToString(" ") }
        "image", "file" -> name ?: ""
        "divider" -> ""
        else -> (runs ?: emptyList()).joinToString("") { it.text }
    }

    companion object {
        fun paragraph(text: String) = NotesBlock("paragraph", runs = if (text.isEmpty()) emptyList() else listOf(NotesRun(text)))
        fun heading(text: String, level: Int = 1) = NotesBlock("heading", level = level, runs = listOf(NotesRun(text)))
        fun check(text: String, checked: Boolean = false, indent: Int = 0) = NotesBlock("check", indent = indent, checked = checked, runs = if (text.isEmpty()) emptyList() else listOf(NotesRun(text)))
    }
}

object NotesBlockSerializer : KSerializer<NotesBlock> {
    override val descriptor: SerialDescriptor = JsonObject.serializer().descriptor
    private val json = Json { ignoreUnknownKeys = true; explicitNulls = false }
    override fun deserialize(decoder: Decoder): NotesBlock {
        val o = (decoder as JsonDecoder).decodeJsonElement().jsonObject
        fun s(k: String) = o[k]?.takeIf { it is JsonPrimitive }?.jsonPrimitive?.contentOrNull
        fun i(k: String) = o[k]?.takeIf { it is JsonPrimitive }?.jsonPrimitive?.intOrNull
        return NotesBlock(
            type = s("type") ?: "paragraph", level = i("level"), indent = i("indent"),
            checked = o["checked"]?.takeIf { it is JsonPrimitive }?.jsonPrimitive?.booleanOrNull,
            runs = (o["runs"] as? JsonArray)?.map { json.decodeFromJsonElement(NotesRunSerializer, it) },
            language = s("language"), text = s("text"), attachment = s("attachment"), name = s("name"),
            size = o["size"]?.takeIf { it is JsonPrimitive }?.jsonPrimitive?.longOrNull, mime = s("mime"),
            rows = (o["rows"] as? JsonArray)?.map { r -> r.jsonArray.map { it.jsonPrimitive.contentOrNull ?: "" } },
        )
    }
    override fun serialize(encoder: Encoder, value: NotesBlock) {
        (encoder as JsonEncoder).encodeJsonElement(buildJsonObject {
            put("type", value.type)
            value.level?.let { put("level", it) }
            value.indent?.let { put("indent", it) }
            value.checked?.let { put("checked", it) }
            value.runs?.let { put("runs", JsonArray(it.map { r -> json.encodeToJsonElement(NotesRunSerializer, r) })) }
            value.language?.let { put("language", it) }
            value.text?.let { put("text", it) }
            value.attachment?.let { put("attachment", it) }
            value.name?.let { put("name", it) }
            value.size?.let { put("size", it) }
            value.mime?.let { put("mime", it) }
            value.rows?.let { rows -> put("rows", JsonArray(rows.map { r -> JsonArray(r.map { JsonPrimitive(it) }) })) }
        })
    }
}

/** A whole note (`note.json`): its summary fields, the blocks, and the server's Yjs document (`doc`, which the phone doesn't read) with its state vector. */
@Serializable
data class NotesNote(
    val id: String,
    val folder: String? = null,
    val title: String = "",
    val snippet: String = "",
    val tags: List<String> = emptyList(),
    val pinned: Boolean = false,
    val locked: Boolean = false,
    val createdAt: Long = 0,
    val updatedAt: Long = 0,
    val trashedAt: Long? = null,
    val thumb: String? = null,
    val role: String = "owner",
    val shared: Boolean = false,
    val owner: NotesOwner? = null,
    val words: Int = 0,
    val blocks: List<NotesBlock> = emptyList(),
    val doc: String = "",
    val version: String = "",
) {
    val roleKind: NotesRole get() = NotesRole.of(role)
    val summary: NotesSummary get() = NotesSummary(id, folder, title, snippet, tags, pinned, locked, createdAt, updatedAt, trashedAt, thumb, role, shared, owner, words)
}

@Serializable data class NotesNoteAnswer(val note: NotesNote)
@Serializable data class NotesSummaryAnswer(val note: NotesSummary)
@Serializable data class NotesFolderAnswer(val folder: NotesFolder)
@Serializable data class NotesFolders(val folders: List<NotesFolder> = emptyList())
@Serializable data class NotesList(val notes: List<NotesSummary> = emptyList())

@Serializable
data class NotesMe(
    val person: Person,
    val scopes: List<String> = emptyList(),
    val theme: String? = null,
    val locale: String? = null,
    val storage: Storage? = null,
    val trashDays: Int? = null,
) {
    @Serializable data class Person(val sub: String = "", val username: String = "", val name: String = "")
    @Serializable data class Storage(val used: Long = 0, val notes: Long = 0, val attachments: Long = 0, val versions: Long = 0)
    /** Sharing needs `share` in the person's scopes at OwnWing ID. */
    val canShare: Boolean get() = "share" in scopes
}

@Serializable
data class NotesVersion(val id: String, val createdAt: Long = 0, val by: NotesOwner? = null, val title: String = "", val words: Int = 0)
@Serializable data class NotesVersions(val versions: List<NotesVersion> = emptyList())
@Serializable data class NotesVersionContent(val version: NotesVersion, val blocks: List<NotesBlock> = emptyList())
@Serializable data class NotesVersionAnswer(val version: NotesVersion)

@Serializable data class NotesGrantee(val kind: String = "person", val sub: String = "") {
    companion object { val family = NotesGrantee("family", "family") }
}
@Serializable data class NotesGrant(val grantee: NotesGrantee, val role: String = "viewer")
@Serializable data class NotesPerson(val sub: String, val username: String = "", val name: String = "")
@Serializable data class NotesShares(val grants: List<NotesGrant> = emptyList(), val people: List<NotesPerson> = emptyList())
@Serializable data class NotesGrants(val grants: List<NotesGrant> = emptyList())

@Serializable
data class NotesSearch(val app: String = "notes", val items: List<Item> = emptyList()) {
    @Serializable data class Item(val id: String, val title: String = "", val subtitle: String? = null, val kind: String = "note", val url: String? = null, val date: Long? = null)
}

@Serializable data class NotesTag(val tag: String, val count: Int = 0)
@Serializable data class NotesTags(val tags: List<NotesTag> = emptyList())
@Serializable data class NotesAttachment(val id: String, val name: String = "", val mime: String = "", val size: Long = 0)
@Serializable data class NotesAttachmentAnswer(val attachment: NotesAttachment)
@Serializable data class NotesSession(val token: String)

/** The lists the server keeps (`/api/notes?view=`). */
enum class NotesView(val wire: String) { ALL("all"), PINNED("pinned"), RECENT("recent"), TRASH("trash"), SHARED("shared"), LOCKED("locked") }

/** A locked note asked for while this session isn't unlocked (403 `{error, stepUp: true}`). */
class NotesLockedError(message: String) : Exception(message)

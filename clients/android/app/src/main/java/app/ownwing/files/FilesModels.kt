package app.ownwing.files

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import app.ownwing.core.appLocale

// Files' shapes (packages/contracts/files/README.md), as the iPhone's FilesCore reads them.

/** What a file is, for its glyph and how it opens. */
@Serializable
enum class FilesKind {
    @SerialName("folder") FOLDER,
    @SerialName("image") IMAGE,
    @SerialName("video") VIDEO,
    @SerialName("audio") AUDIO,
    @SerialName("pdf") PDF,
    @SerialName("doc") DOC,
    @SerialName("sheet") SHEET,
    @SerialName("slides") SLIDES,
    @SerialName("text") TEXT,
    @SerialName("code") CODE,
    @SerialName("archive") ARCHIVE,
    @SerialName("other") OTHER,
}

/** One file or folder. Times are milliseconds since 1970; `ver` changes with the content. */
@Serializable
data class FilesNode(
    val id: Int,
    val parent: Int? = null,
    val name: String,
    val folder: Boolean = false,
    val size: Long = 0,
    val mtime: Long = 0,
    val added: Long = 0,
    val kind: FilesKind = FilesKind.OTHER,
    val mime: String = "",
    val starred: Boolean = false,
    val color: String? = null,
    val emoji: String? = null,
    @SerialName("trashed_at") val trashedAt: Long? = null,
    @SerialName("opened_at") val openedAt: Long? = null,
    val ver: String = "",
    val thumb: Boolean = false,
    val app: String? = null,
    val readonly: Boolean = false,
    val folderName: String? = null,
    val tags: List<String> = emptyList(),
    val vault: Boolean = false,
    /** a search hit for words inside the file: the passage, matches between U+0002 and U+0003 */
    val snippet: String? = null,
    /** search by meaning: `words`, `meaning` or `both`; absent in a words-only search */
    val match: String? = null,
    /** the document type the server's rules found (`FilesDocType`) */
    val doctype: String? = null,
    /** why the sensitive-file guard flagged it: `id`, `iban`, `card`; empty when it didn't */
    val sensitive: List<String> = emptyList(),
    /** Similar files: how alike (0..1) and whether it is an exact copy */
    val similarity: Double? = null,
    val copy: Boolean = false,
) {
    /** Found by its meaning alone (the "By meaning" mark). */
    val byMeaning: Boolean get() = match == "meaning"

    /** How the viewer shows it; [FilesPreview.NONE]: details and "Open with…" only. */
    val preview: FilesPreview get() = when {
        folder -> FilesPreview.NONE
        kind == FilesKind.IMAGE -> FilesPreview.IMAGE
        kind == FilesKind.VIDEO -> FilesPreview.VIDEO
        kind == FilesKind.AUDIO -> FilesPreview.AUDIO
        kind == FilesKind.PDF -> FilesPreview.PDF
        kind == FilesKind.TEXT || kind == FilesKind.CODE -> FilesPreview.TEXT
        kind == FilesKind.DOC || kind == FilesKind.SHEET || kind == FilesKind.SLIDES -> if (FilesRules.officeExtension(name)) FilesPreview.OFFICE else FilesPreview.NONE
        else -> FilesPreview.NONE
    }

    /** Text, Markdown and code can be edited in place. */
    val editable: Boolean get() = !folder && !readonly && (kind == FilesKind.TEXT || kind == FilesKind.CODE) && size <= 5_000_000
}

enum class FilesPreview { IMAGE, VIDEO, AUDIO, PDF, TEXT, OFFICE, NONE }

@Serializable
data class FilesCrumb(val id: Int, val name: String)

/** `GET /api/nodes/{id|root}/children`: a page of a folder (`total` says how many). */
@Serializable
data class FilesListing(
    val folder: FilesNode,
    val path: List<FilesCrumb> = emptyList(),
    val items: List<FilesNode> = emptyList(),
    val total: Int = 0,
    val offset: Int = 0,
)

@Serializable
data class FilesItems(val items: List<FilesNode> = emptyList())

@Serializable
data class FilesDetails(
    val node: FilesNode,
    val path: List<FilesCrumb> = emptyList(),
    val where: String = "",
    val contents: Contents? = null,
) {
    @Serializable
    data class Contents(val files: Int, val folders: Int, val bytes: Long)
}

@Serializable
data class FilesMe(
    val person: Person,
    val scopes: List<String> = emptyList(),
    val drive: Boolean = true,
    val storage: Storage? = null,
    val location: String? = null,
    val trashDays: Int? = null,
    val chunk: Long? = null,
    val theme: String? = null,
) {
    @Serializable
    data class Person(val sub: String, val username: String, val name: String, val scopes: List<String> = emptyList())
    @Serializable
    data class Storage(val used: Long, val trash: Long = 0, val quota: Long? = null, val diskFree: Long = 0, val diskTotal: Long = 0)
}

/** `POST /api/auth/phone {token}`: Files' own session for this device. */
@Serializable
data class FilesSession(val token: String, val person: FilesMe.Person)

/** Folders first, then by name as people read it (case-insensitive, numbers in order). */
object FilesOrder {
    private val digits = Regex("\\d+|\\D+")
    fun byName(a: String, b: String): Int {
        val x = digits.findAll(a.lowercase()).map { it.value }.toList()
        val y = digits.findAll(b.lowercase()).map { it.value }.toList()
        for (i in 0 until minOf(x.size, y.size)) {
            val p = x[i]; val q = y[i]
            val c = if (p[0].isDigit() && q[0].isDigit()) p.trimStart('0').length.compareTo(q.trimStart('0').length).takeIf { it != 0 } ?: p.trimStart('0').compareTo(q.trimStart('0')) else p.compareTo(q)
            if (c != 0) return c
        }
        return x.size.compareTo(y.size)
    }
    val comparator: Comparator<FilesNode> = Comparator { a, b ->
        if (a.folder != b.folder) (if (a.folder) -1 else 1) else byName(a.name, b.name)
    }
}

/** Sizes as people read them, in the phone's language (1 kB = 1000 bytes, like the web). */
object FilesFormat {
    fun size(bytes: Long, locale: java.util.Locale = appLocale): String {
        if (bytes < 1000) return "$bytes B"
        val units = listOf("kB", "MB", "GB", "TB", "PB")
        var v = bytes / 1000.0
        var i = 0
        while (v >= 1000 && i < units.lastIndex) { v /= 1000; i++ }
        val n = java.text.NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = if (v < 10) 1 else 0 }
        return "${n.format(v)} ${units[i]}"
    }
}

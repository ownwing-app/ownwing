package app.ownwing.files

import app.ownwing.core.t
import java.security.MessageDigest
import java.text.Normalizer
import java.util.Base64

/** What the phone decides the same way the server and the web do (JVM-tested; the iPhone's `FilesRules`). */
object FilesRules {
    /** A name people may give (the server's `names::clean`): null when fine, else why not. */
    fun problem(name: String): String? {
        val n = clean(name)
        return when {
            n.isEmpty() -> t("android.files.name.empty", "Give it a name.")
            n == "." || n == ".." -> t("android.files.name.reserved", "That name is reserved.")
            n.contains('/') || n.contains('\\') -> t("android.files.name.slash", "A name can't contain / or \\.")
            n.any { it.isISOControl() } -> t("android.files.name.control", "A name can't contain control characters.")
            n.toByteArray(Charsets.UTF_8).size > 255 -> t("android.files.name.long", "That name is too long.")
            else -> null
        }
    }

    fun clean(name: String): String = Normalizer.normalize(name, Normalizer.Form.NFC).trim()

    /** At My Drive's top, names starting with . # @ belong to the NAS (`.files`, `#recycle`). */
    fun hiddenAtTop(name: String): Boolean = clean(name).firstOrNull()?.let { it == '.' || it == '#' || it == '@' } ?: false

    /** Can't be renamed, moved or trashed: read-only, or an app's own top folder (`Photos`). */
    fun fixed(n: FilesNode): Boolean = n.readonly || n.vault || (n.parent == 1 && n.folder && n.app != null)

    /** The part of a name selected for renaming: without its extension, as in Finder. */
    fun stem(name: String, folder: Boolean): String {
        val dot = name.lastIndexOf('.')
        if (folder || dot <= 0) return name
        val ext = name.substring(dot + 1)
        return if (ext.isEmpty() || ext.length > 9) name else name.substring(0, dot)
    }

    /** How many chunks a file of [size] bytes takes (an empty file is one empty chunk). */
    fun chunks(size: Long, chunk: Long): Int = if (chunk <= 0 || size == 0L) 1 else ((size + chunk - 1) / chunk).toInt()

    /** The byte range of chunk [n]: start inclusive, end exclusive. */
    fun range(n: Int, size: Long, chunk: Long): LongRange {
        val start = n * chunk
        return start until minOf(size, start + chunk)
    }

    /** `Content-Digest: sha-256=:<base64>:` */
    fun digest(bytes: ByteArray, length: Int = bytes.size): String =
        "sha-256=:" + Base64.getEncoder().encodeToString(MessageDigest.getInstance("SHA-256").also { it.update(bytes, 0, length) }.digest()) + ":"

    /** A file name safe on this phone (a name from the server can't climb out of a folder). */
    fun safeFileName(name: String): String {
        val s = name.replace('/', '_').replace(':', '_')
        return if (s.isEmpty() || s == "." || s == "..") "file" else s
    }

    private val officeExt = setOf("docx", "xlsx", "pptx", "odt", "ods", "odp")
    fun officeExtension(name: String): Boolean = name.contains('.') && name.substringAfterLast('.').lowercase() in officeExt

    /** A tag as the server keeps it (trimmed, 1 to 40 characters), or null. */
    fun cleanTag(tag: String): String? {
        val s = tag.filter { !it.isISOControl() }.trim()
        return if (s.isEmpty() || s.length > 40) null else s
    }

    /** [tags] with [tag] added (once, ignoring case). */
    fun adding(tag: String, tags: List<String>): List<String> {
        val c = cleanTag(tag) ?: return tags
        return if (tags.any { it.equals(c, ignoreCase = true) }) tags else tags + c
    }

    /** A name for a copy when it is taken: "report.pdf" → "report (2).pdf". */
    fun numbered(name: String, n: Int, folder: Boolean): String {
        val stem = stem(name, folder)
        return stem + " ($n)" + name.substring(stem.length)
    }

    /** A search hit's passage split into plain and matched parts (the server marks a match with U+0002 … U+0003). */
    data class Part(val text: String, val hit: Boolean)

    fun snippetParts(s: String): List<Part> {
        val out = mutableListOf<Part>()
        val cur = StringBuilder()
        var hit = false
        for (ch in s) {
            if (ch == '\u0002' || ch == '\u0003') {
                if (cur.isNotEmpty()) out += Part(cur.toString(), hit)
                cur.clear()
                hit = ch == '\u0002'
            } else cur.append(ch)
        }
        if (cur.isNotEmpty()) out += Part(cur.toString(), hit)
        return out
    }

    /** Where a listed item is, for a row's second line: its folder, "My Drive", or a trashed folder. */
    fun whereLabel(n: FilesNode, hasFolderName: Boolean): String? = when {
        !hasFolderName -> null
        n.folderName == null -> t("android.files.row.in_trashed", "In a trashed folder")
        else -> n.folderName
    }

    /** A link's settings in a few words: "No expiry · Password · Downloads off". */
    fun linkSummary(l: FilesLink, now: Long = System.currentTimeMillis(), date: (Long) -> String = { java.text.DateFormat.getDateInstance(java.text.DateFormat.MEDIUM).format(java.util.Date(it)) }): String {
        val parts = mutableListOf<String>()
        val e = l.expiresAt
        when {
            l.expired || (e != null && e <= now) -> parts += t("android.files.link.expired", "Expired")
            e != null -> parts += t("android.files.link.expires", "Expires {date}", mapOf("date" to date(e)))
            else -> parts += t("android.files.link.no_expiry", "No expiry")
        }
        if (l.password) parts += t("android.files.link.password", "Password")
        if (!l.isRequest && !l.downloads) parts += t("android.files.link.downloads_off", "Downloads off")
        return parts.joinToString(" · ")
    }

    /** Who may still be picked in the share sheet: people not yet granted, and the family when it isn't. */
    fun shareChoices(people: FilesPeople, grants: List<FilesGrant>): List<FilesGrantee> {
        val taken = grants.map { "${it.grantee.kind}:${it.grantee.sub}" }.toSet()
        val out = mutableListOf<FilesGrantee>()
        if (people.family && "family:_family" !in taken) out += FilesGrantee.family
        for (p in people.people) if ("person:${p.sub}" !in taken) out += FilesGrantee("person", p.sub, p.name)
        return out
    }

    /** What a storage line says: what's used of what there is. */
    fun storageLine(s: FilesMe.Storage): Pair<Long, Long> {
        val used = s.used + s.trash
        return used to (s.quota ?: (used + s.diskFree))
    }

    /** Sort keys the same as the web's `pages/sort.ts` and the iPhone's `FilesSortChoices`. */
    enum class SortKey { NAME, MODIFIED, SIZE, KIND, STARRED }

    /** Modified and Size start newest or largest first, the others A to Z; [reversed] flips it. Folders (shown first) stay first. */
    fun sorted(items: List<FilesNode>, key: SortKey, reversed: Boolean, foldersFirst: Boolean = true): List<FilesNode> {
        val base: Comparator<FilesNode> = when (key) {
            SortKey.NAME -> Comparator { a, b -> FilesOrder.byName(a.name, b.name) }
            SortKey.MODIFIED -> Comparator { a, b -> b.mtime.compareTo(a.mtime) }
            SortKey.SIZE -> Comparator { a, b -> b.size.compareTo(a.size) }
            SortKey.KIND -> Comparator { a, b -> a.kind.name.compareTo(b.kind.name).takeIf { it != 0 } ?: FilesOrder.byName(a.name, b.name) }
            SortKey.STARRED -> Comparator { a, b -> b.starred.compareTo(a.starred).takeIf { it != 0 } ?: FilesOrder.byName(a.name, b.name) }
        }
        val dir = if (reversed) base.reversed() else base
        return if (foldersFirst) items.sortedWith(Comparator { a, b -> if (a.folder != b.folder) (if (a.folder) -1 else 1) else dir.compare(a, b) })
        else items.sortedWith(dir)
    }
}

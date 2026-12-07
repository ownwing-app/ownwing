package app.ownwing.files

import app.ownwing.core.t
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// Files' sharing, versions, comments, previews, Vault and uploads (packages/contracts/files/README.md § Sharing, § Phase 3),
// as the iPhone's FilesCore reads them. Lenient: a field a newer server adds is ignored.

@Serializable
data class FilesGrantee(val kind: String = "person", val sub: String = "", val name: String? = null) {
    companion object {
        const val FAMILY_SUB = "_family"
        val family = FilesGrantee("family", FAMILY_SUB)
    }
}

@Serializable
data class FilesGrant(val id: String? = null, val grantee: FilesGrantee, val role: String = "viewer", val createdAt: Long = 0)

@Serializable
data class FilesLinkNode(val id: Int = 0, val name: String = "", val folder: Boolean = false, val kind: String = "")

@Serializable
data class FilesLink(
    val id: String,
    val kind: String = "view",
    val node: FilesLinkNode? = null,
    val expiresAt: Long? = null,
    val password: Boolean = false,
    val downloads: Boolean = true,
    val opened: Int = 0,
    val uploads: Int = 0,
    val by: String? = null,
    val createdAt: Long = 0,
    val expired: Boolean = false,
    val space: String? = null,
    /** only on the answer that makes it: shown once */
    val url: String? = null,
    val token: String? = null,
) {
    val isRequest: Boolean get() = kind == "request"
}

@Serializable data class FilesLinks(val links: List<FilesLink> = emptyList())
@Serializable data class FilesLinkAnswer(val link: FilesLink)
@Serializable data class FilesGrantAnswer(val grant: FilesGrant)

@Serializable
data class FilesSharing(
    val grants: List<FilesGrant> = emptyList(),
    val links: List<FilesLink> = emptyList(),
    val canShare: Boolean = false,
    val canLink: Boolean = false,
)

@Serializable
data class FilesPerson(val sub: String, val username: String = "", val name: String = "", val family: Boolean = false)

@Serializable
data class FilesPeople(val people: List<FilesPerson> = emptyList(), val family: Boolean = false)

@Serializable
data class FilesOwner(val sub: String = "", val name: String = "")

@Serializable
data class FilesSharedItem(
    val id: String,
    val role: String = "viewer",
    val owner: FilesOwner = FilesOwner(),
    val node: FilesNode,
    val sharedAt: Long = 0,
    val shortcut: Boolean = false,
    val viaFamily: Boolean = false,
)

@Serializable
data class FilesShared(val items: List<FilesSharedItem> = emptyList(), val family: Boolean = false)

/** A folder inside a shared item (or the family space): its `role` says what this person may do. */
@Serializable
data class FilesSharedListing(
    val folder: FilesNode,
    val path: List<FilesCrumb> = emptyList(),
    val items: List<FilesNode> = emptyList(),
    val total: Int = 0,
    val role: String = "viewer",
    val downloads: Boolean = true,
)

@Serializable
data class FilesActivityItem(
    val id: Int,
    val at: Long = 0,
    val node: Int = 0,
    val item: String = "",
    val who: Who = Who(),
    val what: String = "",
    val detail: String? = null,
    val via: String? = null,
) {
    @Serializable
    data class Who(val sub: String? = null, val name: String = "", val link: Boolean? = null)

    /** The line, in words (the web's Activity.tsx `sentence`, the iPhone's `FilesActivity.sentence`). */
    val sentence: String get() {
        val w = who.name.ifEmpty { t("android.files.activity.someone", "Someone") } + (via?.let { " ($it)" } ?: "")
        val v = mapOf("who" to w, "item" to item, "before" to (detail ?: ""), "whom" to (detail ?: ""), "day" to (detail ?: ""))
        return when (what) {
            "upload" -> t("android.files.activity.upload", "{who} added {item}", v)
            "request" -> t("android.files.activity.request", "{who} sent {item} through a file request", v)
            "folder" -> t("android.files.activity.folder", "{who} made the folder {item}", v)
            "rename" -> t("android.files.activity.rename", "{who} renamed {before} to {item}", v)
            "move" -> t("android.files.activity.move", "{who} moved {item}", v)
            "trash" -> t("android.files.activity.trash", "{who} moved {item} to the trash", v)
            "restore" -> t("android.files.activity.restore", "{who} restored {item}", v)
            "version" -> t("android.files.activity.version", "{who} restored an earlier version of {item}", v)
            "snapshot" -> t("android.files.activity.snapshot", "{who} brought back {item} as it was on {day}", v)
            "share" -> t("android.files.activity.share", "{who} shared {item} with {whom}", v)
            "unshare" -> t("android.files.activity.unshare", "{who} stopped sharing {item} with {whom}", v)
            "link" ->
                if (detail == "request") t("android.files.activity.link_request", "{who} made a file request for {item}", v)
                else t("android.files.activity.link", "{who} made a link to {item}", v)
            "unlink" -> t("android.files.activity.unlink", "{who} removed a link to {item}", v)
            else -> t("android.files.activity.other", "{who} changed {item}", v)
        }
    }
}

@Serializable data class FilesActivityList(val items: List<FilesActivityItem> = emptyList())

@Serializable
data class FilesVersion(
    val id: Int,
    val size: Long = 0,
    val mtime: Long = 0,
    val created: Long = 0,
    val by: String? = null,
    val keep: Boolean = false,
    /** the way in when it wasn't Files itself: "WebDAV (Laptop)", "Claude Code" */
    val via: String? = null,
)

@Serializable
data class FilesVersions(val items: List<FilesVersion> = emptyList(), val keepDays: Int = 30, val max: Int = 100)

@Serializable
data class FilesCommentAuthor(val sub: String = "", val name: String = "", val username: String = "")

@Serializable
data class FilesComment(val id: Int, val body: String = "", val created: Long = 0, val author: FilesCommentAuthor = FilesCommentAuthor(), val mine: Boolean = false)

@Serializable data class FilesCommentAnswer(val comment: FilesComment)
@Serializable data class FilesComments(val items: List<FilesComment> = emptyList())

@Serializable data class FilesTag(val tag: String, val count: Int = 0)
@Serializable data class FilesTags(val items: List<FilesTag> = emptyList())

@Serializable
data class FilesVault(val node: FilesNode? = null, val open: Boolean = false, val until: Long? = null, val openMinutes: Int = 10)

@Serializable data class FilesNodeAnswer(val node: FilesNode)

/** `POST /api/uploads` and `GET /api/uploads/{id}`: the chunks the server wants (or has). */
@Serializable
data class FilesUploadPlan(val id: String, val size: Long = 0, val chunk: Long = 16L shl 20, val chunks: Int = 1, val received: List<Int> = emptyList(), val node: FilesNode? = null)

@Serializable data class FilesChunkAnswer(val done: Boolean = false, val node: FilesNode? = null)

@Serializable data class FilesZipCheck(val items: Int = 0, val bytes: Long = 0)

// --- the server's light Office preview (preview-docx.json, preview-xlsx.json, preview-pptx.json) ---

@Serializable data class FilesRun(val text: String = "", val bold: Boolean = false, val italic: Boolean = false)

/** heading (level), paragraph, item (ordered, level) or table (rows). */
@Serializable
data class FilesOfficeBlock(
    val type: String = "paragraph",
    val level: Int = 0,
    val ordered: Boolean = false,
    val runs: List<FilesRun> = emptyList(),
    val rows: List<List<String>> = emptyList(),
) {
    val text: String get() = runs.joinToString("") { it.text }
}

@Serializable data class FilesSheet(val name: String = "", val rows: List<List<String>> = emptyList(), val totalRows: Int = 0)
@Serializable data class FilesSlideImage(val name: String = "", val url: String = "")
@Serializable data class FilesSlide(val n: Int = 0, val title: String? = null, val blocks: List<FilesOfficeBlock> = emptyList(), val images: List<FilesSlideImage> = emptyList())

@Serializable
data class FilesOfficePreview(
    val kind: String = "doc",
    val format: String = "",
    val blocks: List<FilesOfficeBlock> = emptyList(),
    val sheets: List<FilesSheet> = emptyList(),
    val slides: List<FilesSlide> = emptyList(),
    val truncated: Boolean = false,
)

@Serializable data class FilesOfficeAnswer(val node: FilesNode, val preview: FilesOfficePreview)

// --- earlier days (snapshots) ---

@Serializable data class FilesSnapshotDayInfo(val day: String, val snapshot: String = "", val items: Int = 0)
@Serializable data class FilesSnapshots(val enabled: Boolean = false, val days: List<FilesSnapshotDayInfo> = emptyList())
@Serializable data class FilesSnapshotItem(val name: String, val folder: Boolean = false, val size: Long = 0, val mtime: Long = 0, val state: String = "same")
@Serializable data class FilesSnapshotDay(val day: String = "", val snapshot: String = "", val items: List<FilesSnapshotItem> = emptyList())
@Serializable data class FilesSnapshotRestored(val day: String = "", val restored: Int = 0, val replaced: Int = 0, val skipped: Int = 0)

/** Which space a call is in: the person's own drive, or a shared item / the family space by its key. */
@JvmInline
value class FilesSpace(val key: String?) {
    val own: Boolean get() = key == null
    val prefix: String get() = if (key == null) "/api" else "/api/shared/$key"
    companion object {
        val Own = FilesSpace(null)
        const val FAMILY_KEY = "family"
    }
}

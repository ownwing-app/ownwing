package app.ownwing.files.ui

import android.content.ClipData
import androidx.compose.ui.unit.dp
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import androidx.documentfile.provider.DocumentFile
import androidx.lifecycle.viewModelScope
import app.ownwing.app.AppModel
import app.ownwing.app.sentence
import app.ownwing.core.ModuleID
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.files.FilesFolderWalk
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesRules
import app.ownwing.files.FilesSource
import app.ownwing.files.FilesSpace
import app.ownwing.files.FilesTransfer
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileInputStream

/** A line at the bottom of the screen: what happened, with Undo while it can still be undone (7 s). */
data class FilesToast(val text: String, val undo: (suspend () -> Unit)? = null, val error: Boolean = false, val id: Long = System.nanoTime())

/** One file on its way up. */
class UploadJob(val name: String, val size: Long, val destination: String) {
    var sent by mutableStateOf(0L)
    var state by mutableStateOf(State.WAITING)
    var error by mutableStateOf<String?>(null)
    @Volatile var cancelled = false
    @Volatile var uploadID: String? = null
    enum class State { WAITING, SENDING, DONE, FAILED, CANCELLED }
}

/** What the open file list is asked to do, so a screen can react without knowing who asked. */
sealed interface FilesSheet {
    data class Details(val node: FilesNode, val space: FilesSpace = FilesSpace.Own) : FilesSheet
    /** A row's `⋮`: what can be done with it. */
    data class Actions(val node: FilesNode, val space: FilesSpace, val canEdit: Boolean, val trash: Boolean) : FilesSheet
    data class Share(val node: FilesNode) : FilesSheet
    data class Rename(val node: FilesNode, val space: FilesSpace = FilesSpace.Own) : FilesSheet
    data class NewFolder(val parent: Int?, val space: FilesSpace = FilesSpace.Own) : FilesSheet
    data class Move(val nodes: List<FilesNode>, val copy: Boolean) : FilesSheet
    data class Colour(val node: FilesNode) : FilesSheet
    data class ConfirmPurge(val nodes: List<FilesNode>) : FilesSheet
    data object ConfirmEmptyTrash : FilesSheet
    data class Scan(val parent: Int?, val parentName: String) : FilesSheet
    data class Pick(val parent: Int?, val parentName: String, val space: FilesSpace) : FilesSheet
}

/**
 * Files' state that outlives one screen: toasts with Undo, the upload queue, the open sheet and the
 * calls every screen shares (the iPhone's `FilesModel`). It lives as long as the app, so an upload
 * goes on when you go back to Home.
 */
class FilesController private constructor(val app: AppModel) : FilesHost {
    val api get() = app.files
    private val scope: CoroutineScope get() = app.viewModelScope
    private val context: Context get() = app.getApplication()
    private val transfer by lazy { FilesTransfer(api) }

    var toast by mutableStateOf<FilesToast?>(null)
    /** Bumped when something changed on the server (ours or an event): lists reload. */
    override var changed by mutableIntStateOf(0)
    /** 112 dp for the FAB and the selection toolbar; while the upload pill shows (96 dp up, about 72 tall), its top plus 16. */
    override val listBottom: androidx.compose.ui.unit.Dp
        get() = if (uploads.any { it.state == UploadJob.State.WAITING || it.state == UploadJob.State.SENDING || it.state == UploadJob.State.FAILED }) 184.dp else 112.dp
    override var sheet by mutableStateOf<FilesSheet?>(null)
    val uploads = mutableStateListOf<UploadJob>()
    var showUploads by mutableStateOf(false)
    /** The Vault's state on this phone: open until (ms), or null. */
    var vaultError by mutableStateOf<String?>(null)

    // --- prefs (the web's and the iPhone's "Browsing": sort, order, view) ---

    override var viewGrid by mutableStateOf(app.prefs.string("files.view") == "grid")
    override var sortKey by mutableStateOf(runCatching { FilesRules.SortKey.valueOf(app.prefs.string("files.sort") ?: "NAME") }.getOrDefault(FilesRules.SortKey.NAME))
    override var sortReversed by mutableStateOf(app.prefs.string("files.reversed") == "1")
    var foldersFirst by mutableStateOf(app.prefs.string("files.foldersFirst") != "0")

    override fun chooseView(grid: Boolean) { viewGrid = grid; app.prefs.set("files.view", if (grid) "grid" else "list") }
    /** Picking the current key again flips it. */
    override fun sortBy(key: FilesRules.SortKey) {
        if (key == sortKey) sortReversed = !sortReversed else { sortKey = key; sortReversed = false }
        app.prefs.set("files.sort", sortKey.name); app.prefs.set("files.reversed", if (sortReversed) "1" else "0")
    }
    fun chooseFoldersFirst(on: Boolean) { foldersFirst = on; app.prefs.set("files.foldersFirst", if (on) "1" else "0") }

    // --- the system's pickers, wired by FilesApp (they need an activity result registry) ---

    override var createDoc: (nodes: List<FilesNode>, space: FilesSpace) -> Unit = { _, _ -> }
    var pickFiles: (parent: Int?, name: String, space: FilesSpace) -> Unit = { _, _, _ -> }
    var pickTree: (parent: Int?, name: String, space: FilesSpace) -> Unit = { _, _, _ -> }

    override suspend fun thumbnail(n: FilesNode, size: String, space: FilesSpace): ByteArray = api.thumb(n, size, space)

    // --- running things ---

    fun launch(block: suspend () -> Unit): Job = scope.launch {
        try { block() } catch (e: CancellationException) { throw e } catch (e: Exception) { fail(e) }
    }

    fun fail(e: Throwable) {
        if (e is app.ownwing.security.BiometricCancelled) return // the person backed out of the step-up
        toast = FilesToast(e.sentence, error = true)
        if (e.isUnauthorized) app.handleUnauthorized(ModuleID.FILES)
    }

    fun say(text: String, undo: (suspend () -> Unit)? = null) { toast = FilesToast(text, undo) }

    fun undo() {
        val u = toast?.undo ?: return
        toast = null
        launch { u(); changed++ }
    }

    /** Runs the undo of [t] (the snackbar's action) when it is still the current toast. */
    fun undo(t: FilesToast) {
        val u = t.undo ?: return
        if (toast?.id == t.id) toast = null
        launch { u(); changed++ }
    }

    // --- the changes, each with its Undo ---

    override fun trash(nodes: List<FilesNode>, space: FilesSpace) = launch {
        api.trash(nodes.map { it.id }, space)
        changed++
        say(if (nodes.size == 1) t("android.files.toast.trashed_one", "Moved {name} to the trash", mapOf("name" to nodes[0].name)) else t("android.files.toast.trashed_many", "Moved {count, plural, one {# item} other {# items}} to the trash", mapOf("count" to nodes.size)),
            undo = if (space.own) ({ api.restore(nodes.map { it.id }) }) else null)
    }

    override fun restore(nodes: List<FilesNode>) = launch {
        api.restore(nodes.map { it.id }); changed++
        say(t("android.files.toast.restored", "Restored {count, plural, one {# item} other {# items}}", mapOf("count" to nodes.size)))
    }

    fun purge(nodes: List<FilesNode>) = launch {
        nodes.forEach { api.purge(it.id) }; changed++
        say(t("android.files.toast.deleted", "Deleted {count, plural, one {# item} other {# items}} for good", mapOf("count" to nodes.size)))
    }

    fun emptyTrash() = launch { api.emptyTrash(); changed++; say(t("android.files.toast.emptied", "The trash is empty")) }

    override fun star(nodes: List<FilesNode>, on: Boolean) = launch {
        nodes.forEach { api.star(it.id, on) }; changed++
        say(if (on) t("android.files.toast.starred", "Starred {count, plural, one {# item} other {# items}}", mapOf("count" to nodes.size)) else t("android.files.toast.unstarred", "Unstarred {count, plural, one {# item} other {# items}}", mapOf("count" to nodes.size)),
            undo = { nodes.forEach { api.star(it.id, !on) } })
    }

    fun move(nodes: List<FilesNode>, to: Int, name: String) = launch {
        val from = nodes.first().parent
        api.move(nodes.map { it.id }, to); changed++
        say(t("android.files.toast.moved", "Moved {count, plural, one {# item} other {# items}} to {folder}", mapOf("count" to nodes.size, "folder" to name)),
            undo = from?.let { f -> { api.move(nodes.map { it.id }, f); Unit } })
    }

    fun copy(nodes: List<FilesNode>, to: Int, name: String) = launch {
        val made = api.copy(nodes.map { it.id }, to); changed++
        say(t("android.files.toast.copied", "Copied {count, plural, one {# item} other {# items}} to {folder}", mapOf("count" to nodes.size, "folder" to name)),
            undo = { api.trash(made.map { it.id }) })
    }

    fun rename(n: FilesNode, name: String, space: FilesSpace = FilesSpace.Own) = launch {
        val old = n.name
        api.rename(n.id, name, space); changed++
        say(t("android.files.toast.renamed", "Renamed to {name}", mapOf("name" to name)), undo = { api.rename(n.id, old, space) })
    }

    fun newFolder(parent: Int?, name: String, space: FilesSpace = FilesSpace.Own) = launch {
        val made = api.mkdir(parent, name, space = space); changed++
        say(t("android.files.toast.folder_made", "Made the folder {name}", mapOf("name" to name)), undo = { api.trash(listOf(made.id), space) })
    }

    fun colour(n: FilesNode, color: String?) = launch { api.colour(n.id, color); changed++ }
    fun emoji(n: FilesNode, emoji: String?) = launch { api.emoji(n.id, emoji); changed++ }

    // --- uploads ---

    /** A file chosen on the phone (a content URI), read in chunks. */
    class UriSource(private val context: Context, private val uri: Uri) : FilesSource {
        override val size: Long = context.contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { if (it.moveToFirst() && !it.isNull(0)) it.getLong(0) else null }
            ?: runCatching { context.contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length } }.getOrNull()?.takeIf { it >= 0 } ?: 0L
        override val mtime: Long? = if (uri.scheme == "file") uri.path?.let { File(it).lastModified().takeIf { m -> m > 0 } } else null
        override fun read(offset: Long, len: Int): ByteArray {
            if (len == 0) return ByteArray(0)
            val pfd = context.contentResolver.openFileDescriptor(uri, "r") ?: throw java.io.IOException("Can't read the file")
            pfd.use {
                FileInputStream(it.fileDescriptor).use { input ->
                    val ch = input.channel
                    ch.position(offset)
                    val buf = ByteArray(len)
                    var got = 0
                    val bb = java.nio.ByteBuffer.wrap(buf)
                    while (got < len) { val n = ch.read(bb); if (n < 0) break; got += n }
                    return if (got == len) buf else buf.copyOf(got)
                }
            }
        }
    }

    class FileSource(private val file: File) : FilesSource {
        override val size get() = file.length()
        override val mtime: Long? get() = file.lastModified().takeIf { it > 0 }
        override fun read(offset: Long, len: Int): ByteArray = java.io.RandomAccessFile(file, "r").use { f -> f.seek(offset); ByteArray(len).also { f.readFully(it) } }
    }

    fun displayName(uri: Uri): String = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
        ?: uri.lastPathSegment?.substringAfterLast('/') ?: "file"

    private val queue = Mutex()

    /** Queues one upload; they go one after another, three chunk calls never at once. */
    fun upload(source: FilesSource, name: String, parent: Int?, destination: String, dirs: List<String> = emptyList(), space: FilesSpace = FilesSpace.Own, replace: Boolean = false, onDone: (FilesNode?) -> Unit = {}) {
        val job = UploadJob(name, source.size, destination)
        uploads.add(job)
        scope.launch {
            queue.withLock {
                if (job.cancelled) { job.state = UploadJob.State.CANCELLED; return@withLock }
                job.state = UploadJob.State.SENDING
                try {
                    val node = withContext(Dispatchers.IO) {
                        transfer.upload(source, FilesRules.clean(name), parent, dirs, if (replace) FilesTransfer.Conflict.REPLACE else FilesTransfer.Conflict.KEEP, space,
                            started = { job.uploadID = it }, progress = { job.sent = it }, cancelled = { job.cancelled })
                    }
                    job.state = if (node == null) UploadJob.State.CANCELLED else UploadJob.State.DONE
                    changed++
                    onDone(node)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    job.state = UploadJob.State.FAILED
                    job.error = e.sentence
                    if (e.isUnauthorized) app.handleUnauthorized(ModuleID.FILES)
                }
            }
            if (uploads.all { it.state == UploadJob.State.DONE || it.state == UploadJob.State.CANCELLED }) {
                val n = uploads.count { it.state == UploadJob.State.DONE }
                if (n > 0) say(t("android.files.toast.uploaded", "Added {count, plural, one {# file} other {# files}} to {folder}", mapOf("count" to n, "folder" to destination)))
                uploads.clear()
            }
        }
    }

    fun uploadUris(uris: List<Uri>, parent: Int?, destination: String, space: FilesSpace = FilesSpace.Own) {
        for (u in uris) upload(UriSource(context, u), displayName(u), parent, destination, space = space)
    }

    /** A whole folder picked with the system's folder picker: its tree is walked, the folders made, the files sent. */
    fun uploadTree(tree: Uri, parent: Int?, destination: String, space: FilesSpace = FilesSpace.Own) = launch {
        val root = DocumentFile.fromTreeUri(context, tree) ?: return@launch
        class N(val d: DocumentFile) : FilesFolderWalk.Node<DocumentFile> {
            override val name get() = d.name ?: "folder"
            override val isDirectory get() = d.isDirectory
            override val handle get() = d
            override fun children() = d.listFiles().map { N(it) }
        }
        val plan = withContext(Dispatchers.IO) { FilesFolderWalk.plan(N(root)) }
        for (dirs in plan.emptyDirs) api.makeDirs(parent, dirs)
        for (f in plan.files) upload(UriSource(context, f.handle.uri), f.name, parent, destination, f.dirs, space)
        if (plan.tooDeep > 0) say(t("android.files.toast.too_deep", "Folders nested more than 64 levels deep were left out."))
    }

    fun cancel(job: UploadJob) {
        job.cancelled = true
        if (job.state == UploadJob.State.WAITING) job.state = UploadJob.State.CANCELLED
    }

    // --- getting a file out ---

    private fun cacheFile(n: FilesNode): File = File(context.cacheDir, "files-open/${n.id}-${n.ver}/${FilesRules.safeFileName(n.name)}")

    /** The file on the phone (downloaded once per version), for a player, a viewer or another app. */
    suspend fun local(n: FilesNode, space: FilesSpace = FilesSpace.Own): File = withContext(Dispatchers.IO) {
        val f = cacheFile(n)
        if (f.exists() && f.length() == n.size) return@withContext f
        f.parentFile?.mkdirs()
        val tmp = File(f.path + ".part")
        tmp.outputStream().use { api.download(n, it, space) }
        tmp.renameTo(f)
        f
    }

    fun uriFor(f: File): Uri = FileProvider.getUriForFile(context, "${context.packageName}.files", f)

    /** "Open with…": another app opens it. */
    fun openWith(n: FilesNode, space: FilesSpace = FilesSpace.Own) = launch {
        val f = local(n, space)
        val i = Intent(Intent.ACTION_VIEW).setDataAndType(uriFor(f), n.mime.ifEmpty { "*/*" }).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(Intent.createChooser(i, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** The share sheet with the file. */
    override fun shareFile(n: FilesNode, space: FilesSpace) = launch {
        val f = local(n, space)
        val i = Intent(Intent.ACTION_SEND).setType(n.mime.ifEmpty { "*/*" }).putExtra(Intent.EXTRA_STREAM, uriFor(f)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        i.clipData = ClipData.newRawUri(n.name, uriFor(f))
        context.startActivity(Intent.createChooser(i, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** Writes the file (or a folder as a ZIP) to the place the person picked. */
    fun saveTo(nodes: List<FilesNode>, uri: Uri, space: FilesSpace = FilesSpace.Own) = launch {
        withContext(Dispatchers.IO) {
            context.contentResolver.openOutputStream(uri)?.use { out ->
                if (nodes.size == 1 && !nodes[0].folder) api.download(nodes[0], out, space) else api.zip(nodes.map { it.id }, out, space)
            }
        }
        say(t("android.files.toast.saved", "Saved {name}", mapOf("name" to nodes.first().name)))
    }

    companion object {
        @Volatile private var instance: FilesController? = null
        fun of(app: AppModel): FilesController = instance?.takeIf { it.app === app } ?: FilesController(app).also { instance = it }
        /** Another person signed in or this one signed out: the next screen starts from nothing. */
        fun forget() { instance = null }
    }
}

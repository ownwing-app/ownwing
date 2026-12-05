package app.ownwing.files

import android.app.AuthenticationRequiredException
import android.app.PendingIntent
import android.content.Intent
import android.content.res.AssetFileDescriptor
import android.database.Cursor
import android.database.MatrixCursor
import android.graphics.Point
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract.Document
import android.provider.DocumentsContract.Root
import android.provider.DocumentsProvider
import app.ownwing.R
import app.ownwing.app.AppModel
import app.ownwing.app.MainActivity
import app.ownwing.app.Prefs
import app.ownwing.app.SecureStore
import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.ModuleID
import app.ownwing.core.ServerSettings
import app.ownwing.files.ui.FilesController
import kotlinx.coroutines.runBlocking
import java.io.File

/**
 * OwnWing in every app's file picker (the iPhone's File Provider): My Drive, browsed, opened,
 * created in, renamed, moved, copied and trashed, through the same Files API as the app. It reads
 * the Files session the app keeps; when that has ended it asks to open OwnWing (which reconnects
 * through OwnWing ID once: the provider never refreshes a sign-in itself). The Vault is never
 * listed: it is hidden here and the server answers 423 under it anyway.
 *
 * Document ids are `n:<node id>`; `n:1` is My Drive.
 */
class FilesDocumentsProvider : DocumentsProvider() {
    private val ctx: android.content.Context get() = requireNotNull(context)
    private val secrets by lazy { SecureStore(ctx) }
    private val servers by lazy { ServerSettings(Prefs(ctx)) }
    private val api: FilesAPI by lazy { FilesAPI(ApiClient(servers.url(ModuleID.FILES))) }

    /** The session as the app last stored it (re-read each call: the app may have refreshed it). */
    private fun session(): FilesAPI {
        val url = servers.url(ModuleID.FILES)
        val bearer = secrets.load(AppModel.credKey(ModuleID.FILES))
        if (url == null || bearer == null) throw authRequired()
        api.client.baseUrl = url
        api.client.bearer = bearer
        return api
    }

    private fun authRequired(): AuthenticationRequiredException {
        val pi = PendingIntent.getActivity(ctx, 0, Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)
        return AuthenticationRequiredException(IllegalStateException("Open OwnWing to sign in"), pi)
    }

    /** Runs a call; a 401 asks for the app to reconnect, any other refusal is an I/O error with the server's sentence. */
    private fun <T> call(block: suspend (FilesAPI) -> T): T = try {
        runBlocking { block(session()) }
    } catch (e: ApiError.Unauthorized) {
        throw authRequired()
    } catch (e: ApiError) {
        throw java.io.FileNotFoundException(e.message)
    }

    override fun onCreate(): Boolean = true

    override fun queryRoots(projection: Array<out String>?): Cursor {
        val c = MatrixCursor(projection ?: ROOT_COLUMNS)
        val signedIn = servers.url(ModuleID.FILES) != null && secrets.load(AppModel.credKey(ModuleID.FILES)) != null
        if (signedIn) c.newRow().apply {
            add(Root.COLUMN_ROOT_ID, ROOT)
            add(Root.COLUMN_TITLE, "OwnWing")
            add(Root.COLUMN_SUMMARY, servers.url(ModuleID.FILES)?.host)
            add(Root.COLUMN_DOCUMENT_ID, id(1))
            add(Root.COLUMN_ICON, R.mipmap.ic_launcher)
            add(Root.COLUMN_FLAGS, Root.FLAG_SUPPORTS_CREATE or Root.FLAG_SUPPORTS_IS_CHILD or Root.FLAG_SUPPORTS_SEARCH)
        }
        return c
    }

    override fun queryDocument(documentId: String, projection: Array<out String>?): Cursor {
        val c = MatrixCursor(projection ?: DOC_COLUMNS)
        val n = nodeOf(documentId)
        row(c, n)
        return c
    }

    override fun queryChildDocuments(parentDocumentId: String, projection: Array<out String>?, sortOrder: String?): Cursor {
        val c = MatrixCursor(projection ?: DOC_COLUMNS)
        val items = call { it.children(nodeId(parentDocumentId)).items }
        for (n in items) if (!n.vault && !FilesRules.hiddenAtTop(n.name)) row(c, n)
        return c
    }

    override fun querySearchDocuments(rootId: String, query: String, projection: Array<out String>?): Cursor {
        val c = MatrixCursor(projection ?: DOC_COLUMNS)
        for (n in call { it.search(query) }.take(50)) row(c, n)
        return c
    }

    override fun isChildDocument(parentDocumentId: String, documentId: String): Boolean = runCatching {
        val parent = nodeId(parentDocumentId)
        call { api -> api.details(nodeId(documentId)).path.any { it.id == parent } }
    }.getOrDefault(false)

    override fun openDocument(documentId: String, mode: String, signal: CancellationSignal?): ParcelFileDescriptor {
        val n = nodeOf(documentId)
        val cache = File(ctx.cacheDir, "documents/${n.id}")
        cache.mkdirs()
        val f = File(cache, FilesRules.safeFileName(n.name))
        val write = mode.any { it == 'w' || it == 'a' }
        if (!write) {
            // read: the file as it is now
            if (!(f.exists() && f.length() == n.size)) call { api -> f.outputStream().use { api.download(n, it) } }
            return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
        }
        // "w" and "wt" start empty; "rw" and "wa" start from what is there
        if (mode == "w" || mode.contains('t')) f.writeBytes(ByteArray(0)) else if (!f.exists() || f.length() != n.size) call { api -> f.outputStream().use { api.download(n, it) } }
        // write: sent as a new version (the file keeps its id) when the other app closes it
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.parseMode(mode), Handler(Looper.getMainLooper())) { e ->
            if (e == null) Thread {
                runCatching { call { api -> FilesTransfer(api).upload(FilesController.FileSource(f), n.name, n.parent, conflict = FilesTransfer.Conflict.REPLACE) } }
            }.start()
        }
    }

    override fun openDocumentThumbnail(documentId: String, sizeHint: Point?, signal: CancellationSignal?): AssetFileDescriptor {
        val n = nodeOf(documentId)
        val bytes = call { it.thumb(n, "s") }
        val f = File(ctx.cacheDir, "documents/thumb-${n.id}-${n.ver}.webp").also { it.parentFile?.mkdirs(); it.writeBytes(bytes) }
        return AssetFileDescriptor(ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY), 0, AssetFileDescriptor.UNKNOWN_LENGTH)
    }

    override fun createDocument(parentDocumentId: String, mimeType: String, displayName: String): String {
        val parent = nodeId(parentDocumentId)
        val made = if (mimeType == Document.MIME_TYPE_DIR) call { it.mkdir(parent, FilesRules.clean(displayName), keep = true) }
        else call { api ->
            val empty = object : FilesSource { override val size = 0L; override val mtime: Long? = null; override fun read(offset: Long, len: Int) = ByteArray(0) }
            FilesTransfer(api).upload(empty, FilesRules.clean(displayName), parent) ?: throw java.io.FileNotFoundException()
        }
        return id(made.id)
    }

    override fun deleteDocument(documentId: String) { call { it.trash(listOf(nodeId(documentId))) } }

    override fun renameDocument(documentId: String, displayName: String): String? {
        call { it.rename(nodeId(documentId), FilesRules.clean(displayName)) }
        return null
    }

    override fun moveDocument(sourceDocumentId: String, sourceParentDocumentId: String, targetParentDocumentId: String): String {
        call { it.move(listOf(nodeId(sourceDocumentId)), nodeId(targetParentDocumentId)) }
        return sourceDocumentId
    }

    override fun copyDocument(sourceDocumentId: String, targetParentDocumentId: String): String {
        val made = call { it.copy(listOf(nodeId(sourceDocumentId)), nodeId(targetParentDocumentId)) }
        return id(made.firstOrNull()?.id ?: throw java.io.FileNotFoundException())
    }

    // --- helpers ---

    private fun nodeOf(documentId: String): FilesNode = call { it.details(nodeId(documentId)).node }.also { if (it.vault) throw java.io.FileNotFoundException() }

    private fun row(c: MatrixCursor, n: FilesNode) {
        val flags = when {
            n.folder && !n.readonly -> Document.FLAG_DIR_SUPPORTS_CREATE or Document.FLAG_SUPPORTS_DELETE or Document.FLAG_SUPPORTS_RENAME or Document.FLAG_SUPPORTS_MOVE or Document.FLAG_SUPPORTS_COPY
            n.folder -> 0
            n.readonly -> Document.FLAG_SUPPORTS_COPY
            else -> Document.FLAG_SUPPORTS_WRITE or Document.FLAG_SUPPORTS_DELETE or Document.FLAG_SUPPORTS_RENAME or Document.FLAG_SUPPORTS_MOVE or Document.FLAG_SUPPORTS_COPY or (if (n.thumb) Document.FLAG_SUPPORTS_THUMBNAIL else 0)
        }
        c.newRow().apply {
            add(Document.COLUMN_DOCUMENT_ID, id(n.id))
            add(Document.COLUMN_DISPLAY_NAME, if (n.id == 1) "My Drive" else n.name)
            add(Document.COLUMN_MIME_TYPE, if (n.folder) Document.MIME_TYPE_DIR else n.mime.ifEmpty { "application/octet-stream" })
            add(Document.COLUMN_SIZE, n.size)
            add(Document.COLUMN_LAST_MODIFIED, n.mtime)
            add(Document.COLUMN_FLAGS, flags)
        }
    }

    companion object {
        const val ROOT = "ownwing"
        private val ROOT_COLUMNS = arrayOf(Root.COLUMN_ROOT_ID, Root.COLUMN_TITLE, Root.COLUMN_SUMMARY, Root.COLUMN_DOCUMENT_ID, Root.COLUMN_ICON, Root.COLUMN_FLAGS)
        private val DOC_COLUMNS = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED, Document.COLUMN_FLAGS)
        fun id(node: Int) = "n:$node"
        fun nodeId(documentId: String): Int = documentId.removePrefix("n:").toIntOrNull() ?: throw java.io.FileNotFoundException(documentId)
    }
}

package app.ownwing.files

import app.ownwing.core.ApiError
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.yield

/** Where an upload's bytes come from: a content URI on the phone, a file in tests. */
interface FilesSource {
    val size: Long
    val mtime: Long?
    /** Up to [len] bytes from [offset]. */
    fun read(offset: Long, len: Int): ByteArray
}

/**
 * Sending a file to the drive on the resumable protocol (a manifest, then chunks with a digest), for
 * the app's uploads, the share target, the scanner and the Documents provider alike. A chunk that
 * fails on the way (Wi-Fi to cellular) is sent again, twice; the chunks the server already has are
 * skipped. The iPhone's `FilesTransfer`.
 */
class FilesTransfer(private val api: FilesAPI) {
    enum class Conflict(val wire: String) { KEEP("keep"), REPLACE("replace") }

    /**
     * Sends [source] as [name] into [parent] (under [dirs], made first). [started] gets the upload's id,
     * [progress] the bytes the server has, [cancelled] is asked between chunks. Answers the placed file;
     * null when cancelled.
     */
    suspend fun upload(
        source: FilesSource, name: String, parent: Int?, dirs: List<String> = emptyList(),
        conflict: Conflict = Conflict.KEEP, space: FilesSpace = FilesSpace.Own,
        started: (String) -> Unit = {}, progress: (Long) -> Unit = {}, cancelled: () -> Boolean = { false },
    ): FilesNode? {
        val plan = api.startUpload(parent, name, source.size, source.mtime, dirs, conflict.wire, space)
        started(plan.id)
        var sent = 0L
        var answer: FilesChunkAnswer? = null
        for (n in 0 until plan.chunks) {
            yield()
            if (cancelled()) { api.cancelUpload(plan.id, space); return null }
            val r = FilesRules.range(n, source.size, plan.chunk)
            val len = if (source.size == 0L) 0 else (r.last - r.first + 1).toInt()
            if (n in plan.received) { sent += len; progress(sent); continue }
            val bytes = source.read(r.first, len)
            answer = retrying { api.putChunk(plan.id, n, bytes, bytes.size, space) }
            sent = r.first + len
            progress(sent)
        }
        answer?.node?.let { return it }
        // every chunk was already there: the server's own record has the file
        return api.uploadStatus(plan.id, space).node
    }

    companion object {
        suspend fun <T> retrying(block: suspend () -> T): T {
            var tries = 0
            while (true) {
                try {
                    return block()
                } catch (e: CancellationException) {
                    throw e
                } catch (e: ApiError.Transport) {
                    if (tries >= 2) throw e
                    tries++
                    delay(tries * 2000L)
                }
            }
        }
    }
}

/** A folder picked on the phone, as the files to send: each with the folders to make under the destination. */
object FilesFolderWalk {
    data class Entry<T>(val handle: T, val name: String, val dirs: List<String>)
    data class Plan<T>(val files: List<Entry<T>> = emptyList(), val emptyDirs: List<List<String>> = emptyList(), val tooDeep: Int = 0)

    /** A node of a tree on the phone: the DocumentFile tree in the app, maps in tests. */
    interface Node<T> {
        val name: String
        val isDirectory: Boolean
        val handle: T
        fun children(): List<Node<T>>
    }

    /** Everything under [root], in name order, the picked folder's name first; hidden files (`.DS_Store`) stay behind. */
    fun <T> plan(root: Node<T>): Plan<T> {
        val files = mutableListOf<Entry<T>>()
        val empty = mutableListOf<List<String>>()
        var deep = 0
        fun walk(dir: Node<T>, path: List<String>) {
            if (path.size > 64) { deep++; return }
            var any = false
            for (k in dir.children().filter { !it.name.startsWith(".") }.sortedWith { a, b -> FilesOrder.byName(a.name, b.name) }) {
                any = true
                if (k.isDirectory) walk(k, path + FilesRules.safeFileName(k.name)) else files += Entry(k.handle, k.name, path)
            }
            if (!any) empty.add(path)
        }
        walk(root, listOf(FilesRules.safeFileName(root.name)))
        return Plan(files, empty, deep)
    }
}

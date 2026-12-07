package app.ownwing.notes

import app.ownwing.core.OwnWingJson
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import java.io.File
import java.util.UUID

/**
 * One note's edits waiting to reach the server: the blocks the phone started from ([base], the server's
 * at the last sync; null for a note made on the phone) and the blocks it has now.
 */
@Serializable
data class NotesPendingEdit(
    /** the server's id, or `local_…` for a note made while offline */
    val noteID: String,
    val base: List<NotesBlock>? = null,
    val blocks: List<NotesBlock>,
    /** a note made on the phone: its folder (sent once, when the note is made) */
    val folder: String? = null,
    val savedAt: Long = 0,
) {
    val isNew: Boolean get() = noteID.startsWith(NotesOutboxQueue.LOCAL_PREFIX)
}

/**
 * The phone's offline edits (no Yjs on the phone: the server merges three-way, contract § Merging). The
 * iPhone's rules, tested on the JVM: one entry per note (a later edit keeps the first one's `base` and
 * replaces its blocks); an edit that changes nothing is dropped; once sent the entry goes, unless the note
 * changed again meanwhile (then what was sent becomes its new `base`); entries go in the order first saved.
 */
@Serializable
data class NotesOutboxQueue(val entries: List<NotesPendingEdit> = emptyList()) {
    val isEmpty: Boolean get() = entries.isEmpty()
    fun pending(noteID: String): NotesPendingEdit? = entries.firstOrNull { it.noteID == noteID }

    /** Saves the note's blocks for sending. [base]: the blocks the editor started from (used only for the note's first pending edit). */
    fun enqueue(noteID: String, base: List<NotesBlock>?, blocks: List<NotesBlock>, folder: String? = null, now: Long = System.currentTimeMillis()): NotesOutboxQueue {
        val i = entries.indexOfFirst { it.noteID == noteID }
        if (i >= 0) {
            val e = entries[i].copy(blocks = blocks, savedAt = now)
            val b = e.base
            return if (b != null && b == blocks && !e.isNew) copy(entries = entries.filterIndexed { j, _ -> j != i }) else copy(entries = entries.toMutableList().also { it[i] = e })
        }
        if (base != null && base == blocks && !noteID.startsWith(LOCAL_PREFIX)) return this
        return copy(entries = entries + NotesPendingEdit(noteID, base, blocks, folder, now))
    }

    /** A new note, written on the phone (a quick note): sent with POST. Answers the queue and the local id. */
    fun enqueueNew(blocks: List<NotesBlock>, folder: String?, now: Long = System.currentTimeMillis()): Pair<NotesOutboxQueue, String> {
        val id = LOCAL_PREFIX + UUID.randomUUID().toString().lowercase()
        return copy(entries = entries + NotesPendingEdit(id, null, blocks, folder, now)) to id
    }

    /** The server took [sent] for [noteID] (a new note became [serverID]). */
    fun sent(noteID: String, sent: List<NotesBlock>, serverID: String? = null): NotesOutboxQueue {
        val i = entries.indexOfFirst { it.noteID == noteID }
        if (i < 0) return this
        val e = entries[i]
        return if (e.blocks == sent) copy(entries = entries.filterIndexed { j, _ -> j != i })
        else copy(entries = entries.toMutableList().also { it[i] = if (serverID != null) e.copy(base = sent, noteID = serverID, folder = null) else e.copy(base = sent) })
    }

    /** Forgets a note's pending edit (it was refused for good). */
    fun drop(noteID: String): NotesOutboxQueue = copy(entries = entries.filter { it.noteID != noteID })

    companion object { const val LOCAL_PREFIX = "local_" }
}

/** The outbox on disk (the app's private files), sent when the phone is back online. [file] null: in memory only (tests). */
class NotesOutbox(private val file: File?) {
    @Volatile var queue: NotesOutboxQueue = file?.takeIf { it.exists() }?.let { runCatching { OwnWingJson.decodeFromString<NotesOutboxQueue>(it.readText()) }.getOrNull() } ?: NotesOutboxQueue()
        private set
    private val lock = Mutex()
    private var flushing = false

    val count: Int get() = queue.entries.size

    suspend fun enqueue(noteID: String, base: List<NotesBlock>?, blocks: List<NotesBlock>) = lock.withLock { queue = queue.enqueue(noteID, base, blocks); save() }
    suspend fun enqueueNew(blocks: List<NotesBlock>, folder: String?): String = lock.withLock { val (q, id) = queue.enqueueNew(blocks, folder); queue = q; save(); id }
    fun pending(noteID: String) = queue.pending(noteID)
    suspend fun clear() = lock.withLock { queue = NotesOutboxQueue(); save() }

    /** What one flush did. */
    class Report(val saved: List<Pair<String, NotesNote>>, val refused: List<Pair<String, String>>, val offline: Boolean)

    /** Sends every pending edit, in order; stops at the first one that fails for now. */
    suspend fun flush(api: NotesAPI): Report {
        val saved = mutableListOf<Pair<String, NotesNote>>()
        val refused = mutableListOf<Pair<String, String>>()
        var offline = false
        if (flushing) return Report(saved, refused, false)
        flushing = true
        try {
            while (true) {
                val e = queue.entries.firstOrNull() ?: break
                try {
                    val note = if (e.isNew) api.create(e.folder, e.blocks) else api.putBlocks(e.noteID, e.base, e.blocks)
                    lock.withLock { queue = queue.sent(e.noteID, e.blocks, if (e.isNew) note.id else null); save() }
                    saved += e.noteID to note
                } catch (x: kotlinx.coroutines.CancellationException) {
                    throw x
                } catch (x: Exception) {
                    if (NotesRules.isPermanent(x)) {
                        lock.withLock { queue = queue.drop(e.noteID); save() }
                        refused += e.noteID to (x.message ?: "")
                    } else { offline = true; break }
                }
            }
        } finally { flushing = false }
        return Report(saved, refused, offline)
    }

    private fun save() {
        val f = file ?: return
        runCatching {
            val tmp = File(f.path + ".tmp")
            tmp.writeText(OwnWingJson.encodeToString(NotesOutboxQueue.serializer(), queue))
            tmp.renameTo(f)
        }
    }
}

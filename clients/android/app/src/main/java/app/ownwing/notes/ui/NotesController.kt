package app.ownwing.notes.ui

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import app.ownwing.app.AppModel
import app.ownwing.app.sentence
import app.ownwing.core.ModuleID
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.notes.NotesAPI
import app.ownwing.notes.NotesBlock
import app.ownwing.notes.NotesFolder
import app.ownwing.notes.NotesMe
import app.ownwing.notes.NotesNote
import app.ownwing.notes.NotesOutbox
import app.ownwing.notes.NotesRules
import app.ownwing.notes.NotesSummary
import app.ownwing.notes.NotesTag
import app.ownwing.notes.NotesView
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import java.io.File

/** Where a list of notes comes from: one of the server's views, a folder or a tag. */
sealed interface NotesPlace {
    data class View(val view: NotesView) : NotesPlace
    data class Folder(val id: String, val name: String) : NotesPlace
    data class Tag(val tag: String) : NotesPlace
}

/** Every page Notes' stacks can show (the lists of notes are Notes' own tabs, they aren't pushed). */
sealed interface NotesRoute {
    data class Note(val id: String) : NotesRoute
    data object Settings : NotesRoute
    /** A tab's own first page. */
    data object Root : NotesRoute
}

/** A snackbar message; [undo] is what its Undo button does. */
class NotesToast(val text: String, val undo: (() -> Unit)? = null)

/** Sheets and dialogs over Notes (one at a time, from the root). */
sealed interface NotesSheet {
    data class NewFolder(val parent: String?) : NotesSheet
    data class RenameFolder(val folder: NotesFolder) : NotesSheet
    data class Move(val note: NotesSummary) : NotesSheet
    data class Share(val folder: Boolean, val id: String, val title: String) : NotesSheet
    data class Versions(val noteID: String) : NotesSheet
    data class ConfirmDeleteFolder(val folder: NotesFolder) : NotesSheet
    data object ConfirmEmptyTrash : NotesSheet
}

/**
 * Notes' state that outlives one screen (the iPhone's `NotesModel`): the person, folders and tags, the
 * outbox of edits made offline, toasts, and the actions. It lives as long as the app.
 */
class NotesController private constructor(val app: AppModel) {
    val api get() = app.notes
    private val scope: CoroutineScope get() = app.viewModelScope
    val outbox = NotesOutbox(File(app.getApplication<Application>().filesDir, "notes-outbox-${app.person?.username ?: "_"}.json") /* each person on the phone their own */)

    var me by mutableStateOf<NotesMe?>(null)
    var folders by mutableStateOf<List<NotesFolder>>(emptyList())
    var tags by mutableStateOf<List<NotesTag>>(emptyList())
    /** Bumped when something changed (ours or a sync): lists reload. */
    var changed by mutableIntStateOf(0)
    /** A message for the snackbar, with Undo when something can be taken back; the screen shows it and clears it. */
    var toast by mutableStateOf<NotesToast?>(null)
    var sheet by mutableStateOf<NotesSheet?>(null)
    var pendingCount by mutableIntStateOf(outbox.count)
    var offline by mutableStateOf(false)
    /** a note made on the phone got its server id: local id → server id (open editors follow it) */
    val renamed = mutableMapOf<String, String>()
    /** The grid of cards (the default) or the list. */
    var gallery by mutableStateOf(app.prefs.string("notes.gallery") != "0")

    fun chooseGallery(on: Boolean) { gallery = on; app.prefs.set("notes.gallery", if (on) "1" else "0") }

    fun launch(block: suspend () -> Unit): Job = scope.launch {
        try { block() } catch (e: CancellationException) { throw e } catch (e: Exception) { fail(e) }
    }

    fun say(text: String, undo: (() -> Unit)? = null) { toast = NotesToast(text, undo) }

    fun fail(e: Throwable) {
        if (e is app.ownwing.security.BiometricCancelled) return // the person backed out of the step-up
        say(e.sentence)
        if (e.isUnauthorized) app.handleUnauthorized(ModuleID.NOTES)
    }

    suspend fun start() {
        runCatching { me = api.me() }.onFailure { if (it.isUnauthorized) app.handleUnauthorized(ModuleID.NOTES) }
        loadFolders()
        flush()
        loadTags()
    }

    suspend fun loadFolders() { folders = runCatching { api.folders() }.getOrDefault(folders) }
    suspend fun loadTags() { tags = runCatching { api.tags() }.getOrDefault(tags) }

    fun subfolders(parent: String?): List<NotesFolder> = folders.filter { it.parent == parent }.sortedBy { it.name.lowercase() }

    /** Everything seen is read again (after a change). */
    fun refresh() = scope.launch { loadFolders(); loadTags(); changed++ }

    // --- the outbox ---

    /** Sends the edits made on the phone; answers what the server merged, by the id the phone used. */
    suspend fun flush(): Map<String, NotesNote> {
        val r = outbox.flush(api)
        val out = mutableMapOf<String, NotesNote>()
        for ((phone, note) in r.saved) { out[phone] = note; if (phone != note.id) renamed[phone] = note.id }
        for ((_, why) in r.refused) say(t("android.notes.outbox.refused", "A change couldn't be saved: {reason}", mapOf("reason" to why)))
        offline = r.offline
        pendingCount = outbox.count
        if (r.saved.isNotEmpty()) refresh()
        return out
    }

    /** Keeps a note's blocks for the server and sends them now if it can. */
    suspend fun save(noteID: String, base: List<NotesBlock>?, blocks: List<NotesBlock>): NotesNote? {
        outbox.enqueue(noteID, base, blocks)
        pendingCount = outbox.count
        return flush()[noteID]
    }

    // --- notes ---

    /** A new note in [folder]. Offline, it is made on the phone and sent later. */
    suspend fun newNote(folder: String?, blocks: List<NotesBlock> = emptyList()): String = try {
        val n = api.create(folder, blocks)
        refresh()
        n.id
    } catch (e: Exception) {
        if (e is CancellationException || e.isUnauthorized) throw e
        val id = outbox.enqueueNew(blocks, folder)
        pendingCount = outbox.count
        offline = true
        id
    }

    fun setPinned(n: NotesSummary, on: Boolean) = launch { api.change(n.id, pinned = on); refresh() }
    fun move(n: NotesSummary, folder: String?) = launch {
        api.change(n.id, folder = folder, moveToTop = folder == null)
        say(t("android.notes.moved", "Moved to {name}", mapOf("name" to (folders.firstOrNull { it.id == folder }?.name ?: t("android.notes.top_level", "Notes (no folder)")))), undo = { launch { api.change(n.id, folder = n.folder, moveToTop = n.folder == null); refresh() } })
        refresh()
    }
    fun trash(n: NotesSummary) = launch { api.trash(n.id); say(t("android.notes.trashed", "Moved to the trash"), undo = { restore(n) }); refresh() }
    fun restore(n: NotesSummary) = launch { api.restore(n.id); refresh() }
    fun purge(n: NotesSummary) = launch { api.purge(n.id); refresh() }
    fun emptyTrash() = launch { api.emptyTrash(); refresh() }

    /** Locking needs nothing; taking the lock off needs this session unlocked first. */
    fun setLocked(id: String, on: Boolean, done: (Boolean) -> Unit = {}) = launch {
        if (!on) unlockSession()
        api.change(id, locked = on)
        refresh()
        done(true)
    }

    /** A fingerprint or face, or the passcode (OwnWing ID's step-up for "notes"), then the server opens locked notes to this session for a while. Not encryption. */
    suspend fun unlockSession() { api.unlock(app.stepUpToken("notes", t("android.notes.lock.reason", "Open your locked notes"))) }

    // --- folders ---

    fun createFolder(name: String, parent: String?) = launch { api.createFolder(name, parent); loadFolders() }
    fun renameFolder(f: NotesFolder, name: String) = launch { api.renameFolder(f.id, name); loadFolders() }
    fun deleteFolder(f: NotesFolder) = launch { api.deleteFolder(f.id); say(t("android.notes.folder_trashed", "The folder's notes are in the trash")); refresh() }

    /** A quick note from the hub: its text as paragraphs, at the top. */
    suspend fun quickNote(text: String): Boolean {
        val blocks = NotesRules.blocks(text)
        if (blocks.isEmpty()) return false
        newNote(null, blocks)
        return true
    }

    companion object {
        @Volatile private var instance: NotesController? = null
        fun of(app: AppModel): NotesController = instance?.takeIf { it.app === app } ?: NotesController(app).also { instance = it }
        /** Another person signed in or this one signed out: the next screen starts from nothing. */
        fun forget() { instance = null }
    }
}

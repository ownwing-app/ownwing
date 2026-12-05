package app.ownwing.notes.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import app.ownwing.app.sentence
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.notes.NotesBlock
import app.ownwing.notes.NotesEditing
import app.ownwing.notes.yjs.NotesDoc
import app.ownwing.notes.NotesTables
import app.ownwing.notes.NotesLive
import app.ownwing.notes.yjs.Awareness
import app.ownwing.notes.yjs.AwarenessEntry
import app.ownwing.notes.yjs.AwarenessStates
import app.ownwing.notes.yjs.RelPos
import app.ownwing.notes.NotesLockedError
import app.ownwing.notes.NotesOutboxQueue
import app.ownwing.notes.NotesPeer
import app.ownwing.notes.NotesRole
import app.ownwing.notes.NotesRun
import app.ownwing.notes.NotesSummary
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** One block in the editor, with an identity for focus. */
/** Someone else's cursor in block [item]: [from] to [to] are offsets into its text. */
class BlockCursor(val item: Long, val from: Int, val to: Int, val name: String, val color: String?)

class EditorItem(val id: Long, block: NotesBlock) {
    var block by mutableStateOf(block)
    var field by mutableStateOf(TextFieldValue(if (block.type == "code") block.text ?: "" else block.plainText))
}

/**
 * An open note on the phone. It edits plain blocks and keeps what the server last gave it ([base]).
 * While the live socket is open it also holds the note's Yjs document ([NotesDoc]): what others type
 * arrives as updates and shows at once, and typing inside a paragraph goes out as an update at once.
 * Anything else (a Return, a mark, a table, a picture) is saved through the outbox a second later,
 * where the server merges three-way (`PUT /blocks`), and comes back to everyone as an update. Without
 * the socket (offline) everything goes through the outbox. The iPhone's `NoteEditorModel`, plus Yjs.
 */
class NoteEditorModel(val ctl: NotesController, var noteID: String, private val scope: CoroutineScope) {
    enum class Phase { LOADING, LOCKED, FAILED, READY }

    var phase by mutableStateOf(Phase.LOADING)
    var message by mutableStateOf("")
    var summary by mutableStateOf<NotesSummary?>(null)
    /** the blocks the server had when this phone last synced */
    var base: List<NotesBlock>? = null
        private set
    val items = mutableStateListOf<EditorItem>()
    var peers by mutableStateOf<List<NotesPeer>>(emptyList())
    /** Where the others' cursors are in the blocks shown (the live socket's awareness). */
    var cursors by mutableStateOf<List<BlockCursor>>(emptyList())
        private set
    private val awareness = AwarenessStates()
    private var awarenessClock = 0L
    var dirty = false
        private set
    var saving by mutableStateOf(false)
        private set
    var waiting by mutableStateOf(false)
        private set
    /** the block that has the keyboard */
    var focused by mutableStateOf<Long?>(null)
    /** a block the editor wants focused next (after a Return or a new block) */
    var focusRequest by mutableStateOf<Long?>(null)
    private var nextId = 1L
    private var saveJob: Job? = null
    private var refetch: Job? = null
    private var live: NotesLive? = null
    private var nd: NotesDoc? = null
    private var closing = false
    /** updates typed here that the server hasn't confirmed, and the blocks before the first of them */
    private var unconfirmed = 0
    private var confirmed: List<NotesBlock>? = null

    val canEdit: Boolean get() = summary?.roleKind?.canEdit ?: true
    val isOwner: Boolean get() = summary == null || summary?.roleKind == NotesRole.OWNER

    /** What is sent: the blocks, without trailing empty paragraphs (the editor's empty line). */
    val blocks: List<NotesBlock> get() {
        val b = items.map { it.block }.toMutableList()
        while (b.isNotEmpty() && b.last().type == "paragraph" && b.last().plainText.isEmpty()) b.removeAt(b.lastIndex)
        return b
    }

    private fun item(b: NotesBlock) = EditorItem(nextId++, b)

    // --- loading ---

    suspend fun load() {
        val p = ctl.outbox.pending(noteID)
        if (p != null) {
            // edits made here that the server hasn't taken yet: they are the note
            base = p.base
            show(p.blocks)
            phase = Phase.READY
            waiting = true
            if (!p.isNew) runCatching { ctl.api.note(noteID) }.getOrNull()?.let { summary = it.summary }
            connect()
            return
        }
        try {
            val n = ctl.api.note(noteID)
            summary = n.summary
            base = n.blocks
            show(n.blocks)
            phase = Phase.READY
            connect()
        } catch (e: NotesLockedError) {
            phase = Phase.LOCKED
            message = e.message ?: ""
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            phase = Phase.FAILED
            message = e.sentence
            if (e.isUnauthorized) ctl.app.handleUnauthorized(app.ownwing.core.ModuleID.NOTES)
        }
    }

    /** Shows [blocks], keeping each unchanged block's identity (and so the focus). */
    private fun show(blocks: List<NotesBlock>) {
        val out = mutableListOf<EditorItem>()
        blocks.forEachIndexed { i, b ->
            val had = items.getOrNull(i)
            out.add(when {
                had == null -> item(b)
                had.block == b -> had
                // the same kind of block with other words (someone typed in it): it stays the one with the keyboard, its cursor kept
                had.block.type == b.type && had.block.hasRuns && b.hasRuns -> had.also {
                    val text = b.plainText
                    val sel = it.field.selection
                    it.block = b
                    it.field = TextFieldValue(text, TextRange(sel.start.coerceAtMost(text.length), sel.end.coerceAtMost(text.length)))
                }
                else -> item(b)
            })
        }
        val last = out.lastOrNull()
        if (canEdit && (last == null || last.block.type != "paragraph" || last.block.plainText.isNotEmpty())) out.add(item(NotesBlock.paragraph("")))
        items.clear(); items.addAll(out)
    }

    suspend fun unlock() {
        try {
            ctl.unlockSession()
            phase = Phase.LOADING
            load()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            ctl.fail(e)
        }
    }

    // --- saving ---

    /** Something changed: saved a second after the last keystroke. */
    fun changed() {
        if (typedLive()) return
        dirty = true
        saveJob?.cancel()
        saveJob = scope.launch { delay(1000); save() }
    }

    /** Typing inside one paragraph goes straight out as a Yjs update when the socket is up and nothing waits. */
    private fun typedLive(): Boolean {
        val d = nd ?: return false
        val l = live ?: return false
        if (!l.open || !canEdit || dirty || waiting || saving) return false
        val sent = blocks
        val before = runCatching { d.blocks() }.getOrNull() ?: return false
        val update = runCatching { d.typed(sent) }.getOrNull() ?: return false
        if (!l.send(java.util.Base64.getEncoder().encodeToString(update))) return false
        if (unconfirmed++ == 0) confirmed = before
        base = d.blocks()
        resolveCursors()
        return true
    }

    suspend fun save() {
        if (!dirty || !canEdit) return
        dirty = false
        saving = true
        val sent = blocks
        val id = noteID
        val merged = try { ctl.save(id, base, sent) } finally { saving = false }
        ctl.renamed[id]?.let { noteID = it }
        waiting = ctl.outbox.pending(noteID) != null
        if (merged == null) return
        summary = merged.summary
        base = merged.blocks
        // what others wrote meanwhile came back merged in: show it, if nothing was typed since
        if (!dirty && merged.blocks != sent) show(merged.blocks)
        if (live == null) connect()
    }

    /** Leaving the note: whatever is typed goes now. */
    suspend fun close() {
        saveJob?.cancel()
        closing = true
        live?.close()
        live = null
        nd = null
        if (unconfirmed > 0) { confirmed?.let { base = it }; unconfirmed = 0; dirty = true }
        save()
    }

    // --- live ---

    private fun connect() {
        if (live != null || closing || noteID.startsWith(NotesOutboxQueue.LOCAL_PREFIX)) return
        val l = NotesLive(ctl.api.client)
        live = l
        l.start(noteID) { e -> scope.launch { if (live === l) onLive(e) } }
    }

    private fun onLive(e: NotesLive.Event) {
        when (e) {
            is NotesLive.Event.Peers -> {
                peers = e.peers
                // someone who left takes their cursor with them
                awareness.keepOnly(e.peers.mapNotNull { it.client }.toSet(), nd?.doc?.clientID ?: -1)
                resolveCursors()
            }
            is NotesLive.Event.Awareness -> {
                awareness.apply(runCatching { Awareness.decode(java.util.Base64.getDecoder().decode(e.update)) }.getOrDefault(emptyList()))
                resolveCursors()
            }
            is NotesLive.Event.Hello -> {
                val d = NotesDoc()
                if (runCatching { d.applyBase64(e.doc) }.isFailure) return
                nd = d
                unconfirmed = 0; confirmed = null
                adopt(d)
                resolveCursors()
                selectionChanged()
            }
            is NotesLive.Event.Update -> {
                val d = nd
                if (d == null || runCatching { d.applyBase64(e.update) }.isFailure) { refetchSoon(); return }
                adopt(d)
                resolveCursors()
            }
            NotesLive.Event.Changed -> refetchSoon()
            NotesLive.Event.Saved -> if (unconfirmed > 0 && --unconfirmed == 0) confirmed = null
            NotesLive.Event.Closed -> {
                live = null; nd = null
                awareness.clear(); cursors = emptyList()
                if (unconfirmed > 0) { confirmed?.let { base = it }; unconfirmed = 0; dirty = true; changed() }
                if (!closing) refetch = scope.launch { delay(3000); connect() }
            }
        }
    }

    /** The others' cursors where they are in the document now, on the blocks shown (when the two agree). */
    private fun resolveCursors() {
        val d = nd
        if (d == null) { cursors = emptyList(); return }
        val blocks = runCatching { d.read() }.getOrNull()
        if (blocks == null || blocks.size != items.size) { cursors = emptyList(); return }
        cursors = awareness.cursors(d.doc.clientID).mapNotNull { c ->
            val at = runCatching { d.place(c, blocks) }.getOrNull() ?: return@mapNotNull null
            BlockCursor(items[at.block].id, at.anchor, at.head, c.name, c.color)
        }
    }

    /** The keyboard moved, or the selection did: tell the others where this phone's cursor is (no cursor when no block has the keyboard). */
    fun selectionChanged() {
        val d = nd ?: return
        val l = live ?: return
        if (!l.open) return
        val ei = items.firstOrNull { it.id == focused }
        val blocks = runCatching { d.read() }.getOrNull() ?: return
        var anchor: RelPos? = null
        var head: RelPos? = null
        if (ei != null && blocks.size == items.size && !dirty) {
            val i = items.indexOf(ei)
            val sel = ei.field.selection
            anchor = d.relPos(i, sel.start, blocks)
            head = d.relPos(i, sel.end, blocks)
        }
        val you = l.you
        val state = Awareness.state(you?.name ?: "", you?.color, anchor, head)
        l.sendAwareness(java.util.Base64.getEncoder().encodeToString(Awareness.encode(listOf(AwarenessEntry(d.doc.clientID, ++awarenessClock, state)))))
    }

    /** Shows what the document says now, unless something typed here is still on its way. */
    private fun adopt(d: NotesDoc) {
        if (dirty || saving || waiting) return
        val now = runCatching { d.blocks() }.getOrNull() ?: return
        base = now
        if (now != blocks) show(now)
    }

    /** Someone else typed and this phone has no document for it: read the note again once they pause, unless something here waits. */
    private fun refetchSoon() {
        refetch?.cancel()
        refetch = scope.launch {
            delay(800)
            if (dirty || saving || waiting) return@launch
            runCatching { ctl.api.note(noteID) }.getOrNull()?.let { n ->
                if (!dirty) { summary = n.summary; base = n.blocks; if (n.blocks != blocks) show(n.blocks) }
            }
        }
    }

    // --- editing ---

    private fun index(it: EditorItem) = items.indexOf(it)

    /** Typed text: a Return splits the block (a list goes on), anything else keeps the marks. */
    fun setText(it: EditorItem, text: String) {
        val i = index(it)
        if (i < 0) return
        val b = it.block
        if (b.type == "code") { it.block = b.copy(text = text); changed(); return }
        if (text == b.plainText) return
        val parts = NotesEditing.splitAtReturn(b, text)
        it.block = parts[0]
        if (parts.size > 1) {
            it.field = TextFieldValue(parts[0].plainText, TextRange(parts[0].plainText.length))
            val more = parts.drop(1).map { p -> item(p).also { n -> n.field = TextFieldValue(p.plainText, TextRange(0)) } }
            items.addAll(i + 1, more)
            focusRequest = more.last().id
        }
        changed()
    }

    fun setKind(it: EditorItem, kind: String, level: Int? = null) {
        val b = it.block
        val text = b.plainText
        val hasRuns = b.hasRuns
        val runs = if (hasRuns) b.runs ?: emptyList() else if (text.isEmpty()) emptyList() else listOf(NotesRun(text))
        val nb = NotesBlock(kind, runs = if (kind == "code") null else runs, level = if (kind == "heading") level ?: 1 else null,
            indent = if (kind == "bullet" || kind == "ordered" || kind == "check") b.indent ?: 0 else null, checked = if (kind == "check") false else null,
            language = if (kind == "code") "" else null, text = if (kind == "code") text else null)
        it.block = nb
        it.field = TextFieldValue(if (kind == "code") text else nb.plainText, it.field.selection)
        changed()
    }

    fun toggle(it: EditorItem, mark: NotesEditing.Mark) {
        if (!it.block.hasRuns) return
        it.block = it.block.copy(runs = NotesEditing.toggle(mark, it.block.runs ?: emptyList()))
        changed()
    }

    fun color(it: EditorItem, hex: String?) {
        if (!it.block.hasRuns) return
        it.block = it.block.copy(runs = NotesEditing.color(hex, it.block.runs ?: emptyList()))
        changed()
    }

    /** A link on the selected words (the whole block with no selection, or the link under the cursor); null takes it off. */
    fun link(it: EditorItem, url: String?) {
        if (!it.block.hasRuns || !canEdit) return
        val sel = it.field.selection
        it.block = it.block.copy(runs = NotesEditing.link(url, it.block.runs ?: emptyList(), sel.min, sel.max))
        changed()
    }

    /** The link at the field's selection, if any. */
    fun linkAt(it: EditorItem): String? = it.block.runs?.let { runs -> NotesEditing.linkAt(runs, it.field.selection.min, it.field.selection.max) }

    // --- tables ---

    private fun setRows(it: EditorItem, rows: List<List<String>>) {
        if (rows.isEmpty()) { delete(it); return }
        it.block = it.block.copy(rows = rows)
        changed()
    }
    fun setCell(it: EditorItem, r: Int, c: Int, text: String) { if (canEdit) setRows(it, NotesTables.setCell(it.block.rows ?: emptyList(), r, c, text)) }
    fun addRow(it: EditorItem, after: Int) { if (canEdit) setRows(it, NotesTables.addRow(it.block.rows ?: emptyList(), after)) }
    fun addColumn(it: EditorItem, after: Int) { if (canEdit) setRows(it, NotesTables.addColumn(it.block.rows ?: emptyList(), after)) }
    fun removeRow(it: EditorItem, at: Int) { if (canEdit) setRows(it, NotesTables.removeRow(it.block.rows ?: emptyList(), at)) }
    fun removeColumn(it: EditorItem, at: Int) { if (canEdit) setRows(it, NotesTables.removeColumn(it.block.rows ?: emptyList(), at)) }
    fun insertTable(after: EditorItem?) = insert(NotesBlock("table", rows = NotesTables.blank()), after)

    fun toggleCheck(it: EditorItem) {
        if (!canEdit || it.block.type != "check") return
        it.block = it.block.copy(checked = !(it.block.checked ?: false))
        changed()
    }

    fun indent(it: EditorItem, by: Int) {
        if (!it.block.isListItem) return
        it.block = it.block.copy(indent = ((it.block.indent ?: 0) + by).coerceIn(0, 6))
        changed()
    }

    fun delete(it: EditorItem) {
        items.remove(it)
        if (items.isEmpty()) items.add(item(NotesBlock.paragraph("")))
        changed()
    }

    /** A new block after [after] (at the end when null), focused when it takes text. */
    fun insert(block: NotesBlock, after: EditorItem?) {
        val at = after?.let { index(it) + 1 } ?: endIndex()
        val n = item(block)
        items.add(at, n)
        if (block.hasRuns || block.type == "code") focusRequest = n.id
        if (block.type == "divider" || block.type == "image") {
            // writing goes on below it
            if (at + 1 >= items.size || items[at + 1].block.type != "paragraph") items.add(at + 1, item(NotesBlock.paragraph("")))
        }
        changed()
    }

    /** Where an added block goes: before the empty line at the end. */
    private fun endIndex(): Int {
        val last = items.lastOrNull()
        return if (last != null && last.block.type == "paragraph" && last.block.plainText.isEmpty()) items.size - 1 else items.size
    }

    /** Pictures (a scan, the photo library) uploaded and placed after [after]. */
    suspend fun addPictures(images: List<Triple<ByteArray, String, String>>, after: EditorItem?) {
        if (noteID.startsWith(NotesOutboxQueue.LOCAL_PREFIX)) { dirty = true; save() }
        if (noteID.startsWith(NotesOutboxQueue.LOCAL_PREFIX)) { ctl.say(t("android.notes.pictures_offline", "Pictures go in once your server answers.")); return }
        var where = after
        for ((data, name, mime) in images) {
            try {
                val a = ctl.api.upload(noteID, data, name, mime)
                val block = if (mime.startsWith("image/")) NotesBlock("image", attachment = a.id, name = a.name)
                    else NotesBlock("file", attachment = a.id, name = a.name, size = a.size, mime = a.mime.ifEmpty { mime })
                insert(block, where)
                where = items.firstOrNull { it.block == block }
            } catch (e: CancellationException) { throw e } catch (e: Exception) { ctl.fail(e); return }
        }
        save()
    }
}

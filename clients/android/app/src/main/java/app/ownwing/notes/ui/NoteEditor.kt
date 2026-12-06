package app.ownwing.notes.ui

import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.files.FilesFormat
import app.ownwing.notes.NotesAPI
import app.ownwing.notes.NotesBlock
import app.ownwing.notes.NotesEditing
import app.ownwing.notes.NotesPeer
import app.ownwing.notes.NotesRun
import app.ownwing.notes.NotesSummary
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.IconTile
import app.ownwing.ui.LoadingState
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch
import java.io.File

/** The text colours the editor offers (the web's palette, contract `color`). */
private val TEXT_COLOURS: List<Pair<String, String>> by lazy {
    listOf("#E5484D" to t("android.notes.color.red", "Red"), "#F2711C" to t("android.notes.color.orange", "Orange"), "#D9A400" to t("android.notes.color.yellow", "Yellow"),
        "#30A46C" to t("android.notes.color.green", "Green"), "#0090FF" to t("android.notes.color.blue", "Blue"), "#8E4EC6" to t("android.notes.color.purple", "Purple"), "#8B8D98" to t("android.notes.color.grey", "Grey"))
}

private fun parseColor(hex: String?): Color? = hex?.takeIf { it.length == 7 && it[0] == '#' }?.substring(1)?.toLongOrNull(16)?.let { Color(0xFF000000 or it) }

/** Marks drawn on the typed text (same length: the field's cursor maps one to one). */
private class RunsTransformation(private val runs: List<NotesRun>, private val codeBg: Color, private val linkColor: Color) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        if (runs.sumOf { it.text.length } != text.length || runs.isEmpty()) return TransformedText(text, OffsetMapping.Identity)
        val b = AnnotatedString.Builder(text.text)
        var pos = 0
        for (r in runs) {
            val end = pos + r.text.length
            val deco = buildList { if (r.underline || r.link != null) add(TextDecoration.Underline); if (r.strike) add(TextDecoration.LineThrough) }.let { if (it.isEmpty()) null else TextDecoration.combine(it) }
            b.addStyle(SpanStyle(
                fontWeight = if (r.bold) androidx.compose.ui.text.font.FontWeight.Bold else null, fontStyle = if (r.italic) FontStyle.Italic else null, textDecoration = deco,
                fontFamily = if (r.code) FontFamily.Monospace else null, background = if (r.code) codeBg else Color.Unspecified,
                color = parseColor(r.color) ?: if (r.link != null) linkColor else Color.Unspecified,
            ), pos, end)
            pos = end
        }
        return TransformedText(b.toAnnotatedString(), OffsetMapping.Identity)
    }
}

/** What the editor does to the note (the model's edits), so the same editor can be drawn without a model. */
interface EditorOps {
    fun setText(ei: EditorItem, text: String)
    fun toggleCheck(ei: EditorItem)
    fun focus(id: Long)
    fun focusConsumed()
    fun selectionChanged()
    fun setCell(ei: EditorItem, r: Int, c: Int, text: String)
    fun addRow(ei: EditorItem, after: Int)
    fun addColumn(ei: EditorItem, after: Int)
    fun removeRow(ei: EditorItem, at: Int)
    fun removeColumn(ei: EditorItem, at: Int)
    fun delete(ei: EditorItem)
    fun toggle(ei: EditorItem, mark: NotesEditing.Mark)
    fun color(ei: EditorItem, hex: String?)
    fun setKind(ei: EditorItem, kind: String, level: Int? = null)
    fun indent(ei: EditorItem, by: Int)
    fun insert(block: NotesBlock, after: EditorItem?)
    fun insertTable(ei: EditorItem)
    fun link(ei: EditorItem, url: String?)
    fun linkAt(ei: EditorItem): String?
}

private class ModelOps(val m: NoteEditorModel) : EditorOps {
    override fun setText(ei: EditorItem, text: String) = m.setText(ei, text)
    override fun toggleCheck(ei: EditorItem) = m.toggleCheck(ei)
    override fun focus(id: Long) { m.focused = id }
    override fun focusConsumed() { m.focusRequest = null }
    override fun selectionChanged() = m.selectionChanged()
    override fun setCell(ei: EditorItem, r: Int, c: Int, text: String) = m.setCell(ei, r, c, text)
    override fun addRow(ei: EditorItem, after: Int) = m.addRow(ei, after)
    override fun addColumn(ei: EditorItem, after: Int) = m.addColumn(ei, after)
    override fun removeRow(ei: EditorItem, at: Int) = m.removeRow(ei, at)
    override fun removeColumn(ei: EditorItem, at: Int) = m.removeColumn(ei, at)
    override fun delete(ei: EditorItem) = m.delete(ei)
    override fun toggle(ei: EditorItem, mark: NotesEditing.Mark) = m.toggle(ei, mark)
    override fun color(ei: EditorItem, hex: String?) = m.color(ei, hex)
    override fun setKind(ei: EditorItem, kind: String, level: Int?) = m.setKind(ei, kind, level)
    override fun indent(ei: EditorItem, by: Int) = m.indent(ei, by)
    override fun insert(block: NotesBlock, after: EditorItem?) = m.insert(block, after)
    override fun insertTable(ei: EditorItem) = m.insertTable(ei)
    override fun link(ei: EditorItem, url: String?) = m.link(ei, url)
    override fun linkAt(ei: EditorItem): String? = m.linkAt(ei)
}

/** Nothing happens: what a screenshot's editor does. */
object NoEditorOps : EditorOps {
    override fun setText(ei: EditorItem, text: String) {}
    override fun toggleCheck(ei: EditorItem) {}
    override fun focus(id: Long) {}
    override fun focusConsumed() {}
    override fun selectionChanged() {}
    override fun setCell(ei: EditorItem, r: Int, c: Int, text: String) {}
    override fun addRow(ei: EditorItem, after: Int) {}
    override fun addColumn(ei: EditorItem, after: Int) {}
    override fun removeRow(ei: EditorItem, at: Int) {}
    override fun removeColumn(ei: EditorItem, at: Int) {}
    override fun delete(ei: EditorItem) {}
    override fun toggle(ei: EditorItem, mark: NotesEditing.Mark) {}
    override fun color(ei: EditorItem, hex: String?) {}
    override fun setKind(ei: EditorItem, kind: String, level: Int?) {}
    override fun indent(ei: EditorItem, by: Int) {}
    override fun insert(block: NotesBlock, after: EditorItem?) {}
    override fun insertTable(ei: EditorItem) {}
    override fun link(ei: EditorItem, url: String?) {}
    override fun linkAt(ei: EditorItem): String? = null
}

/** What the editor shows. */
class EditorUi(
    val phase: NoteEditorModel.Phase,
    val message: String = "",
    val summary: NotesSummary? = null,
    val items: List<EditorItem> = emptyList(),
    val canEdit: Boolean = true,
    val isOwner: Boolean = true,
    val focused: Long? = null,
    val focusRequest: Long? = null,
    val cursors: List<BlockCursor> = emptyList(),
    val peers: List<NotesPeer> = emptyList(),
    val status: String = "",
    /** the ⋮ menu and the pin (not for a note still only on this phone) */
    val menu: Boolean = true,
)

/** What the bar, the menu and the insert button do. */
class EditorChrome(
    val back: () -> Unit = {},
    val pin: () -> Unit = {},
    val move: () -> Unit = {},
    val share: () -> Unit = {},
    val lock: () -> Unit = {},
    val versions: () -> Unit = {},
    val exportMd: () -> Unit = {},
    val exportPdf: () -> Unit = {},
    val trash: () -> Unit = {},
    val unlock: () -> Unit = {},
    val pictures: () -> Unit = {},
    val files: () -> Unit = {},
    val scan: () -> Unit = {},
    val canShare: Boolean = true,
)

/** A note, edited as blocks: each its own field, a floating toolbar over the keyboard, saved a second after the last keystroke through the server's merge. */
@Composable
fun NoteEditorScreen(ctl: NotesController, noteID: String, nav: NotesNav, snackbarHost: @Composable () -> Unit = {}) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val model = remember(noteID) { NoteEditorModel(ctl, noteID, scope) }
    LaunchedEffect(model) { model.load() }
    DisposableEffect(model) { onDispose { kotlinx.coroutines.GlobalScope.launch { model.close() } } }
    androidx.activity.compose.BackHandler { scope.launch { model.close(); nav.pop() } }
    val summary = model.summary

    val gallery = rememberLauncherForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris ->
        scope.launch {
            val list = uris.mapNotNull { u -> runCatching { context.contentResolver.openInputStream(u)?.use { it.readBytes() }?.let { Triple(it, "Picture ${System.currentTimeMillis() % 100000}.jpg", context.contentResolver.getType(u) ?: "image/jpeg") } }.getOrNull() }
            model.addPictures(list, model.items.firstOrNull { it.id == model.focused })
        }
    }
    val files = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        scope.launch {
            val list = uris.mapNotNull { u -> runCatching { context.contentResolver.openInputStream(u)?.use { it.readBytes() }?.let { Triple(it, fileName(context, u), context.contentResolver.getType(u) ?: "application/octet-stream") } }.getOrNull() }
            model.addPictures(list, model.items.firstOrNull { it.id == model.focused })
        }
    }
    var shot by remember { mutableStateOf<File?>(null) }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
        val f = shot; shot = null
        if (f != null) scope.launch { if (ok && f.length() > 0) model.addPictures(listOf(Triple(f.readBytes(), "Scan ${System.currentTimeMillis() % 100000}.jpg", "image/jpeg")), model.items.firstOrNull { it.id == model.focused }); f.delete() }
    }
    val status = when { model.saving -> t("android.notes.saving", "Saving…"); model.waiting || ctl.offline -> t("android.notes.waiting_short", "Waiting for your server"); else -> "" }
    val ui = EditorUi(
        model.phase, model.message, summary, model.items, model.canEdit, model.isOwner, model.focused, model.focusRequest, model.cursors, model.peers, status,
        menu = model.phase == NoteEditorModel.Phase.READY && summary != null && !noteID.startsWith(app.ownwing.notes.NotesOutboxQueue.LOCAL_PREFIX),
    )
    val chrome = EditorChrome(
        back = { scope.launch { model.close(); nav.pop() } },
        pin = { if (summary != null) { scope.launch { model.save() }; ctl.setPinned(summary.copy(), !summary.pinned); model.summary = summary.copy(pinned = !summary.pinned) } },
        move = { if (summary != null) ctl.sheet = NotesSheet.Move(summary) },
        share = { if (summary != null) ctl.sheet = NotesSheet.Share(false, model.noteID, summary.title) },
        lock = { if (summary != null) { scope.launch { model.save() }; ctl.setLocked(model.noteID, !summary.locked) { model.summary = summary.copy(locked = !summary.locked) } } },
        versions = { scope.launch { model.save() }; ctl.sheet = NotesSheet.Versions(model.noteID) },
        exportMd = { export(ctl, context, model.noteID, NotesAPI.ExportFormat.MD, summary?.title ?: "") },
        exportPdf = { export(ctl, context, model.noteID, NotesAPI.ExportFormat.PDF, summary?.title ?: "") },
        trash = { if (summary != null) { ctl.trash(summary); nav.pop() } },
        unlock = { scope.launch { model.unlock() } },
        pictures = { gallery.launch("image/*") }, files = { files.launch(arrayOf("*/*")) },
        scan = {
            val f = File(File(context.cacheDir, "scan").also { it.mkdirs() }, "note-${System.nanoTime()}.jpg"); shot = f
            camera.launch(androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", f))
        },
        canShare = ctl.me?.canShare != false,
    )
    NoteEditorContent(ui, remember(model) { ModelOps(model) }, chrome, snackbarHost)
}

/** A picked document's name (the provider's display name). */
private fun fileName(context: android.content.Context, uri: android.net.Uri): String =
    runCatching { context.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null } }.getOrNull()
        ?: "File ${System.currentTimeMillis() % 100000}"

private fun export(ctl: NotesController, context: android.content.Context, id: String, format: NotesAPI.ExportFormat, title: String) = ctl.launch {
    shareExport(context, ctl.api.export(id, format), title, format.wire)
}

/** A folder exported (Markdown: a ZIP of Markdown files; PDF: one PDF), through the share sheet. */
fun exportFolder(ctl: NotesController, context: android.content.Context, id: String, format: NotesAPI.ExportFormat, name: String) = ctl.launch {
    shareExport(context, ctl.api.exportFolder(id, format), name, if (format == NotesAPI.ExportFormat.PDF) "pdf" else "zip")
}

private fun shareExport(context: android.content.Context, bytes: ByteArray, title: String, extension: String) {
    val safe = title.ifEmpty { "note" }.replace(Regex("[^\\p{L}\\p{N} _.-]"), "_").take(60)
    val f = File(File(context.cacheDir, "notes-export").also { it.mkdirs() }, "$safe.$extension").also { it.writeBytes(bytes) }
    val uri = androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", f)
    val mime = when (extension) { "pdf" -> "application/pdf"; "zip" -> "application/zip"; else -> "text/markdown" }
    context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType(mime).putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

/** Someone else in the note: a coloured circle with their initial (the colour of their cursor). */
@Composable
private fun PeerDot(peer: NotesPeer, overlap: Boolean) {
    val c = MaterialTheme.colorScheme
    val bg = parseColor(peer.color) ?: c.tertiaryContainer
    Box(
        Modifier.offset(x = if (overlap) (-8).dp else 0.dp).size(32.dp).clip(CircleShape).background(bg).border(2.dp, c.surface, CircleShape),
        contentAlignment = Alignment.Center,
    ) { Text(peer.name.take(1).uppercase(), style = MaterialTheme.typography.labelLarge, color = if (bg.luminance() > 0.45f) Color.Black else Color.White) }
}

/** The editor, stateless: the top bar, then the note (or why it isn't there), the floating toolbar over the keyboard. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun NoteEditorContent(ui: EditorUi, ops: EditorOps, chrome: EditorChrome, snackbarHost: @Composable () -> Unit = {}) {
    val c = MaterialTheme.colorScheme
    var menu by remember { mutableStateOf(false) }
    val s = ui.summary
    Column(Modifier.fillMaxSize().background(c.surface)) {
        TopAppBar(
            title = { if (ui.status.isNotEmpty()) Text(ui.status, style = MaterialTheme.typography.labelLarge, color = c.onSurfaceVariant) },
            navigationIcon = { IconButton(chrome.back) { Icon(Sym.ArrowBack, t("android.notes.back", "Back")) } },
            actions = {
                if (ui.peers.isNotEmpty()) Row(Modifier.padding(end = 4.dp).semantics { contentDescription = t("android.notes.peers", "Also here: {names}", mapOf("names" to ui.peers.joinToString(", ") { it.name })) }, verticalAlignment = Alignment.CenterVertically) {
                    ui.peers.take(3).forEachIndexed { i, p -> PeerDot(p, i > 0) }
                }
                if (ui.menu && s != null) {
                    if (ui.isOwner) IconToggleButton(s.pinned, { chrome.pin() }) {
                        Icon(if (s.pinned) Sym.PushPinFill else Sym.PushPin, if (s.pinned) t("android.notes.menu.unpin", "Unpin") else t("android.notes.menu.pin", "Pin"), tint = if (s.pinned) c.primary else c.onSurfaceVariant)
                    }
                    Box {
                        IconButton({ menu = true }) { Icon(Sym.MoreVert, t("android.notes.more", "More")) }
                        DropdownMenu(menu, { menu = false }) {
                            if (ui.isOwner) NoteMenuItem(t("android.notes.menu.move", "Move to…"), Sym.DriveFileMove) { menu = false; chrome.move() }
                            if (ui.isOwner && chrome.canShare) NoteMenuItem(t("android.notes.share", "Share…"), Sym.Share) { menu = false; chrome.share() }
                            if (ui.isOwner) NoteMenuItem(if (s.locked) t("android.notes.menu.unlock", "Take the lock off") else t("android.notes.menu.lock", "Lock this note"), if (s.locked) Sym.LockOpen else Sym.Lock) { menu = false; chrome.lock() }
                            NoteMenuItem(t("android.notes.menu.versions", "Version history"), Sym.History) { menu = false; chrome.versions() }
                            NoteMenuItem(t("android.notes.menu.export_md", "Export as Markdown"), Sym.FileDownload) { menu = false; chrome.exportMd() }
                            NoteMenuItem(t("android.notes.menu.export_pdf", "Export as PDF"), Sym.PictureAsPdf) { menu = false; chrome.exportPdf() }
                            if (s.roleKind.canEdit) NoteMenuItem(t("android.notes.menu.trash", "Move to trash"), Sym.Delete, true) { menu = false; chrome.trash() }
                        }
                    }
                }
            },
            colors = TopAppBarDefaults.topAppBarColors(containerColor = c.surface, scrolledContainerColor = c.surface),
        )
        when (ui.phase) {
            NoteEditorModel.Phase.LOADING -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { LoadingState() }
            NoteEditorModel.Phase.FAILED -> ErrorBanner(ui.message, Modifier.padding(16.dp))
            NoteEditorModel.Phase.LOCKED -> LockedHero(chrome.unlock)
            NoteEditorModel.Phase.READY -> Box(Modifier.weight(1f).fillMaxWidth()) {
                Editor(ui, ops)
                val focus = ui.items.firstOrNull { it.id == ui.focused }
                if (ui.canEdit && focus != null) Box(Modifier.align(Alignment.BottomCenter).padding(bottom = 12.dp)) { EditorToolbar(ops, focus, chrome) }
                Box(Modifier.align(Alignment.BottomCenter)) { snackbarHost() }
            }
        }
    }
}

/** A locked note: a `MaterialShapes` lock, why, and the fingerprint. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LockedHero(unlock: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxSize().padding(horizontal = 32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically)) {
        Box(Modifier.size(160.dp).clip(MaterialShapes.Cookie12Sided.toShape()).background(c.primaryContainer), contentAlignment = Alignment.Center) {
            Icon(Sym.Lock, null, tint = c.onPrimaryContainer, modifier = Modifier.size(72.dp))
        }
        Text(t("android.notes.locked_title", "This note is locked"), style = MaterialTheme.typography.headlineSmall, color = c.onSurface)
        Text(t("android.notes.locked_note", "Confirm it's you with your fingerprint or face unlock. A lock, not encryption: the server can read your notes."), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        Button(unlock, Modifier.heightIn(min = ButtonDefaults.MediumContainerHeight).testTag("notes.unlock"), contentPadding = ButtonDefaults.contentPaddingFor(ButtonDefaults.MediumContainerHeight)) {
            Icon(Sym.Fingerprint, null, Modifier.size(ButtonDefaults.iconSizeFor(ButtonDefaults.MediumContainerHeight)))
            Box(Modifier.width(ButtonDefaults.iconSpacingFor(ButtonDefaults.MediumContainerHeight)))
            Text(t("android.notes.unlock", "Unlock"), style = MaterialTheme.typography.titleMedium)
        }
    }
}

@Composable
private fun Editor(ui: EditorUi, ops: EditorOps) {
    val c = MaterialTheme.colorScheme
    val items = ui.items
    // the numbers of an ordered list restart after anything that isn't one
    val numbers = remember(items.map { it.block.type to (it.block.indent ?: 0) }) {
        val out = IntArray(items.size)
        val counters = IntArray(8)
        items.forEachIndexed { i, it ->
            val b = it.block
            if (b.type == "ordered") { val ind = (b.indent ?: 0).coerceIn(0, 7); counters[ind]++; for (k in ind + 1..7) counters[k] = 0; out[i] = counters[ind] }
            else if (b.type != "bullet" && b.type != "check") counters.fill(0)
        }
        out
    }
    val listState = rememberLazyListState()
    LazyColumn(Modifier.fillMaxSize().testTag("notes.editor"), state = listState, contentPadding = PaddingValues(start = 24.dp, end = 24.dp, top = 4.dp, bottom = 140.dp)) {
        itemsIndexed(items, key = { _, it -> it.id }) { i, it -> BlockView(ui, ops, it, numbers[i]) }
        item {
            val s = ui.summary
            if (s != null) Text(t("android.notes.footer", "{words, plural, one {# word} other {# words}} · {date}", mapOf("words" to s.words, "date" to longWhen(s.updatedAt))), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant, modifier = Modifier.padding(vertical = 24.dp))
        }
    }
}

@Composable
private fun BlockView(ui: EditorUi, ops: EditorOps, ei: EditorItem, number: Int) {
    val c = MaterialTheme.colorScheme
    val type = MaterialTheme.typography
    val b = ei.block
    val canEdit = ui.canEdit
    val indent = ((b.indent ?: 0) * 24).dp
    when (b.type) {
        "divider" -> HorizontalDivider(Modifier.padding(vertical = 12.dp), color = c.outlineVariant)
        "image" -> b.attachment?.let { a -> Attachment(a, Modifier.fillMaxWidth().padding(vertical = 8.dp).clip(MaterialTheme.shapes.large), ContentScale.FillWidth, 1400) }
        "file" -> Row(Modifier.fillMaxWidth().padding(vertical = 6.dp).clip(MaterialTheme.shapes.large).background(c.surfaceContainerLow).padding(12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            IconTile(Sym.AttachFile)
            Column(Modifier.weight(1f)) {
                Text(b.name ?: "", style = type.bodyLarge, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                b.size?.let { s -> Text(FilesFormat.size(s), style = type.bodySmall, color = c.onSurfaceVariant) }
            }
        }
        "table" -> TableView(ops, ei, canEdit)
        else -> Row(Modifier.fillMaxWidth().padding(start = indent, top = if (b.type == "heading") 14.dp else 0.dp, bottom = if (b.type == "heading") 4.dp else 0.dp), verticalAlignment = Alignment.Top) {
            val base = when (b.type) {
                "heading" -> when (b.level) { 1 -> type.headlineSmallEmphasized; 2 -> type.titleLargeEmphasized; else -> type.titleMediumEmphasized }
                "code" -> type.bodyMedium
                else -> type.bodyLarge
            }
            val lineHeight = with(androidx.compose.ui.platform.LocalDensity.current) { base.lineHeight.toDp() }
            when (b.type) {
                "bullet" -> Box(Modifier.width(24.dp).height(lineHeight), contentAlignment = Alignment.CenterStart) { Box(Modifier.padding(start = 6.dp).size(6.dp).clip(CircleShape).background(c.onSurfaceVariant)) }
                "ordered" -> Text("$number.", style = base.merge(app.ownwing.ui.TabularNumbers), color = c.onSurfaceVariant, modifier = Modifier.width(32.dp).padding(top = 4.dp))
                "check" -> RoundCheck(b.checked == true, { ops.toggleCheck(ei) }, canEdit, if (b.checked == true) t("android.notes.check.done", "Done") else t("android.notes.check.todo", "Not done"), Modifier.offset(x = (-8).dp, y = (lineHeight - 40.dp) / 2 + 4.dp).padding(end = 0.dp))
                "quote" -> Box(Modifier.padding(end = 12.dp, top = 4.dp).width(4.dp).height(lineHeight).clip(CircleShape).background(c.primary))
            }
            val struck = b.type == "check" && b.checked == true
            val style = base.copy(
                color = if (struck) c.onSurfaceVariant else c.onSurface, fontStyle = if (b.type == "quote") FontStyle.Italic else null,
                fontFamily = if (b.type == "code") FontFamily.Monospace else base.fontFamily, textDecoration = if (struck) TextDecoration.LineThrough else null,
            )
            val requester = remember { FocusRequester() }
            LaunchedEffect(ui.focusRequest) { if (ui.focusRequest == ei.id) { runCatching { requester.requestFocus() }; ops.focusConsumed() } }
            val transformation = if (b.type == "code" || b.runs == null) VisualTransformation.None else remember(b.runs, c.surfaceContainerHigh, c.primary) { RunsTransformation(b.runs, c.surfaceContainerHigh, c.primary) }
            var layout by remember { mutableStateOf<androidx.compose.ui.text.TextLayoutResult?>(null) }
            val accent = c.tertiary
            val here = ui.cursors.filter { it.item == ei.id }
            // tell the others where the cursor is when it moves, or the keyboard comes or goes
            val focusedHere = ui.focused == ei.id
            LaunchedEffect(focusedHere, ei.field.selection) { if (focusedHere) ops.selectionChanged() }
            Box(Modifier.weight(1f).drawWithContent {
                drawContent()
                val l = layout ?: return@drawWithContent
                for (cur in here) {
                    val color = parseColor(cur.color) ?: accent
                    val len = l.layoutInput.text.length
                    val a = minOf(cur.from, cur.to).coerceIn(0, len)
                    val z = maxOf(cur.from, cur.to).coerceIn(0, len)
                    if (a != z) drawPath(l.getPathForRange(a, z), color.copy(alpha = 0.25f))
                    val r = l.getCursorRect(cur.to.coerceIn(0, len))
                    drawRect(color, androidx.compose.ui.geometry.Offset(r.left - 1f, r.top), androidx.compose.ui.geometry.Size(2.dp.toPx(), r.height))
                    // the flag with their name above the cursor
                    val tag = cur.name.take(1).uppercase()
                    if (tag.isNotEmpty()) {
                        drawRect(color, androidx.compose.ui.geometry.Offset(r.left - 1f, r.top - 3.dp.toPx()), androidx.compose.ui.geometry.Size(6.dp.toPx(), 3.dp.toPx()))
                    }
                }
            }.let { m -> if (b.type == "code") m.clip(MaterialTheme.shapes.medium).background(c.surfaceContainerHigh).padding(12.dp) else m }) {
                if (ei.field.text.isEmpty() && b.type != "code") Text(
                    when { b.type == "heading" && b.level == 1 -> t("android.notes.kind.h1", "Title"); b.type == "paragraph" -> t("android.notes.placeholder", "Write something"); else -> "" },
                    style = style, color = c.onSurfaceVariant.copy(alpha = 0.7f),
                )
                BasicTextField(
                    ei.field, { v -> ei.field = v; ops.setText(ei, v.text) }, readOnly = !canEdit, textStyle = style, cursorBrush = SolidColor(c.primary), visualTransformation = transformation, onTextLayout = { layout = it },
                    keyboardOptions = KeyboardOptions(capitalization = androidx.compose.ui.text.input.KeyboardCapitalization.Sentences),
                    modifier = Modifier.fillMaxWidth().focusRequester(requester).onFocusChanged { f -> if (f.isFocused) ops.focus(ei.id) },
                )
            }
        }
    }
}

/**
 * The formatting tools in a `HorizontalFloatingToolbar` that floats above the keyboard: marks, colour, text
 * style, lists and links scroll inside it; the round button beside it inserts a table, a picture, a file, a scan, a divider.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun EditorToolbar(ops: EditorOps, ei: EditorItem, chrome: EditorChrome) {
    val c = MaterialTheme.colorScheme
    var colours by remember { mutableStateOf(false) }
    var kinds by remember { mutableStateOf(false) }
    var insert by remember { mutableStateOf(false) }
    var linking by remember { mutableStateOf(false) }
    val b = ei.block
    if (linking) LinkDialog(ops.linkAt(ei), { linking = false }) { url -> linking = false; ops.link(ei, url) }
    @Composable fun Tool(icon: ImageVector, label: String, on: Boolean = false, enabled: Boolean = true, click: () -> Unit) =
        IconToggleButton(on, { click() }, enabled = enabled, colors = IconButtonDefaults.iconToggleButtonColors(checkedContainerColor = c.secondaryContainer, checkedContentColor = c.onSecondaryContainer)) { Icon(icon, label) }
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 16.dp), contentAlignment = Alignment.BottomCenter) {
        val room = maxWidth
        HorizontalFloatingToolbar(
            expanded = true,
            floatingActionButton = {
                Box {
                    FloatingToolbarDefaults.StandardFloatingActionButton({ insert = true }) { Icon(Sym.Add, t("android.notes.insert", "Insert")) }
                    DropdownMenu(insert, { insert = false }) {
                        NoteMenuItem(t("android.notes.fmt.table", "Insert a table"), Sym.TableChart) { insert = false; ops.insertTable(ei) }
                        NoteMenuItem(t("android.notes.fmt.picture", "Add a picture"), Sym.AddPhotoAlternate) { insert = false; chrome.pictures() }
                        NoteMenuItem(t("android.notes.fmt.file", "Attach a file"), Sym.AttachFile) { insert = false; chrome.files() }
                        NoteMenuItem(t("android.notes.fmt.scan", "Scan a page"), Sym.DocumentScanner) { insert = false; chrome.scan() }
                        NoteMenuItem(t("android.notes.fmt.divider", "Divider"), Sym.HorizontalRule) { insert = false; ops.insert(NotesBlock("divider"), ei) }
                        NoteMenuItem(t("android.notes.fmt.delete_block", "Delete this block"), Sym.Delete, true) { insert = false; ops.delete(ei) }
                    }
                }
            },
        ) {
            Row(Modifier.widthIn(max = room - 112.dp).horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
                val runs = b.runs ?: emptyList()
                val rich = b.hasRuns
                Tool(Sym.FormatBold, t("android.notes.fmt.bold", "Bold"), NotesEditing.all(NotesEditing.Mark.BOLD, runs), rich) { ops.toggle(ei, NotesEditing.Mark.BOLD) }
                Tool(Sym.FormatItalic, t("android.notes.fmt.italic", "Italic"), NotesEditing.all(NotesEditing.Mark.ITALIC, runs), rich) { ops.toggle(ei, NotesEditing.Mark.ITALIC) }
                Tool(Sym.FormatUnderlined, t("android.notes.fmt.underline", "Underline"), NotesEditing.all(NotesEditing.Mark.UNDERLINE, runs), rich) { ops.toggle(ei, NotesEditing.Mark.UNDERLINE) }
                Box {
                    Tool(Sym.Title, t("android.notes.fmt.style", "Text style"), b.type != "paragraph") { kinds = true }
                    DropdownMenu(kinds, { kinds = false }) {
                        NoteMenuItem(t("android.notes.kind.text", "Text"), Sym.TextFields) { kinds = false; ops.setKind(ei, "paragraph") }
                        NoteMenuItem(t("android.notes.kind.h1", "Title"), Sym.Title) { kinds = false; ops.setKind(ei, "heading", 1) }
                        NoteMenuItem(t("android.notes.kind.h2", "Heading"), Sym.Title) { kinds = false; ops.setKind(ei, "heading", 2) }
                        NoteMenuItem(t("android.notes.kind.h3", "Subheading"), Sym.Title) { kinds = false; ops.setKind(ei, "heading", 3) }
                        NoteMenuItem(t("android.notes.kind.quote", "Quote"), Sym.FormatQuote) { kinds = false; ops.setKind(ei, "quote") }
                        NoteMenuItem(t("android.notes.kind.code", "Code block"), Sym.Code) { kinds = false; ops.setKind(ei, "code") }
                    }
                }
                Tool(Sym.FormatListBulleted, t("android.notes.kind.bullet", "Bulleted list"), b.type == "bullet", b.hasRuns || b.isListItem) { ops.setKind(ei, if (b.type == "bullet") "paragraph" else "bullet") }
                Tool(Sym.CheckBox, t("android.notes.kind.check", "Checklist"), b.type == "check", b.hasRuns || b.isListItem) { ops.setKind(ei, if (b.type == "check") "paragraph" else "check") }
                Tool(Sym.FormatListNumbered, t("android.notes.kind.ordered", "Numbered list"), b.type == "ordered", b.hasRuns || b.isListItem) { ops.setKind(ei, if (b.type == "ordered") "paragraph" else "ordered") }
                Tool(if (ops.linkAt(ei) != null) Sym.LinkOff else Sym.Link, t("android.notes.fmt.link", "Link"), ops.linkAt(ei) != null, rich) { linking = true }
                Box {
                    Tool(Sym.FormatColorText, t("android.notes.fmt.color", "Text colour"), runs.any { r -> r.color != null }, rich) { colours = true }
                    DropdownMenu(colours, { colours = false }) {
                        NoteMenuItem(t("android.notes.color.none", "No colour"), Sym.TextFields) { colours = false; ops.color(ei, null) }
                        for ((hex, name) in TEXT_COLOURS) DropdownMenuItem(text = { Text(name) }, leadingIcon = { Box(Modifier.size(20.dp).clip(CircleShape).background(parseColor(hex) ?: Color.Gray)) }, onClick = { colours = false; ops.color(ei, hex) })
                    }
                }
                Tool(Sym.FormatStrikethrough, t("android.notes.fmt.strike", "Strikethrough"), NotesEditing.all(NotesEditing.Mark.STRIKE, runs), rich) { ops.toggle(ei, NotesEditing.Mark.STRIKE) }
                Tool(Sym.Code, t("android.notes.fmt.code", "Code"), NotesEditing.all(NotesEditing.Mark.CODE, runs), rich) { ops.toggle(ei, NotesEditing.Mark.CODE) }
                Tool(Sym.FormatIndentIncrease, t("android.notes.fmt.indent", "Indent"), false, b.isListItem) { ops.indent(ei, 1) }
                Tool(Sym.FormatIndentDecrease, t("android.notes.fmt.outdent", "Outdent"), false, b.isListItem) { ops.indent(ei, -1) }
            }
        }
    }
}

/** Asks for a web address (empty or Remove takes the link off). */
@Composable
private fun LinkDialog(current: String?, dismiss: () -> Unit, apply: (String?) -> Unit) {
    var text by remember { mutableStateOf(current ?: "") }
    val valid = text.isBlank() || NotesEditing.normalizedURL(text) != null
    AlertDialog(
        onDismissRequest = dismiss,
        icon = { Icon(Sym.Link, null) },
        title = { Text(t("android.notes.link.title", "Link")) },
        text = {
            OutlinedTextField(text, { text = it }, singleLine = true, isError = !valid, placeholder = { Text(t("android.notes.link.placeholder", "https://example.com")) },
                keyboardOptions = KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Uri), modifier = Modifier.fillMaxWidth().testTag("notes.link"))
        },
        confirmButton = { TextButton(onClick = { apply(if (text.isBlank()) null else NotesEditing.normalizedURL(text)) }, enabled = valid) { Text(t("android.notes.link.apply", "Done")) } },
        dismissButton = { Row { if (current != null) TextButton(onClick = { apply(null) }) { Text(t("android.notes.link.remove", "Remove link")) }; TextButton(onClick = dismiss) { Text(t("android.notes.cancel", "Cancel")) } } },
    )
}

/** A table you edit: a field per cell (the first row is the header on a tonal band); "Edit table" opens a sheet to add or remove a row or column. */
@Composable
private fun TableView(ops: EditorOps, ei: EditorItem, canEdit: Boolean) {
    val c = MaterialTheme.colorScheme
    val rows = ei.block.rows ?: emptyList()
    var cell by remember { mutableStateOf(0 to 0) }
    var sheet by remember { mutableStateOf(false) }
    if (sheet) TableSheet(ops, ei, cell, { sheet = false })
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Column(Modifier.clip(MaterialTheme.shapes.medium).border(1.dp, c.outlineVariant, MaterialTheme.shapes.medium).horizontalScroll(rememberScrollState())) {
            rows.forEachIndexed { r, row ->
                Row(Modifier.background(if (r == 0) c.surfaceContainerHigh else c.surface)) {
                    row.forEachIndexed { col, v ->
                        BasicTextField(v, { ops.setCell(ei, r, col, it) }, readOnly = !canEdit, textStyle = (if (r == 0) MaterialTheme.typography.labelLarge else MaterialTheme.typography.bodyMedium).copy(color = c.onSurface),
                            cursorBrush = SolidColor(c.primary), modifier = Modifier.width(128.dp).heightIn(min = 48.dp).border(0.5.dp, c.outlineVariant).padding(12.dp).onFocusChanged { f -> if (f.isFocused) { cell = r to col; ops.focus(ei.id) } }.testTag("notes.cell.$r.$col"))
                    }
                }
            }
        }
        if (canEdit) TextButton({ sheet = true }) { Icon(Sym.TableChart, null, Modifier.size(18.dp)); Box(Modifier.width(8.dp)); Text(t("android.notes.table.edit", "Edit table")) }
    }
}

@Composable
private fun TableSheet(ops: EditorOps, ei: EditorItem, cell: Pair<Int, Int>, close: () -> Unit) {
    val c = MaterialTheme.colorScheme
    ModalBottomSheet(close, containerColor = c.surfaceContainerLow) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(bottom = 24.dp)) {
            Text(t("android.notes.table.edit", "Edit table"), style = MaterialTheme.typography.titleLarge, color = c.onSurface, modifier = Modifier.padding(start = 16.dp, bottom = 12.dp))
            app.ownwing.ui.OwnWingGroup {
                app.ownwing.ui.OwnWingRow(t("android.notes.table.row_below", "Add a row below"), icon = { IconTile(Sym.Add) }, onClick = { close(); ops.addRow(ei, cell.first) })
                app.ownwing.ui.OwnWingRow(t("android.notes.table.col_after", "Add a column after"), icon = { IconTile(Sym.Add) }, onClick = { close(); ops.addColumn(ei, cell.second) })
                app.ownwing.ui.OwnWingRow(t("android.notes.table.row_delete", "Delete this row"), titleColor = c.error, icon = { IconTile(Sym.Close, container = c.errorContainer, content = c.onErrorContainer) }, onClick = { close(); ops.removeRow(ei, cell.first) })
                app.ownwing.ui.OwnWingRow(t("android.notes.table.col_delete", "Delete this column"), titleColor = c.error, icon = { IconTile(Sym.Close, container = c.errorContainer, content = c.onErrorContainer) }, onClick = { close(); ops.removeColumn(ei, cell.second) })
                app.ownwing.ui.OwnWingRow(t("android.notes.table.delete", "Delete the table"), titleColor = c.error, icon = { IconTile(Sym.Delete, container = c.errorContainer, content = c.onErrorContainer) }, onClick = { close(); ops.delete(ei) })
            }
        }
    }
}

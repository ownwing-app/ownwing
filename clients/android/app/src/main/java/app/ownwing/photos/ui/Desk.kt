package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.FilledTonalButton
import app.ownwing.ui.EmptyState
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.sentence
import app.ownwing.core.t
import app.ownwing.photos.BackupText
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.SorterPlanItem
import app.ownwing.photos.SorterReview
import app.ownwing.photos.SorterStatus
import app.ownwing.photos.Sorting
import app.ownwing.photos.TimelineQuery
import app.ownwing.photos.fileSorted
import app.ownwing.photos.setSorterMode
import app.ownwing.photos.sorter
import app.ownwing.photos.sorterPlan
import app.ownwing.photos.sorterReview
import app.ownwing.ui.symbols.Sym

private const val DESK_FILE = "photos-ui"
private const val LABELS_KEY = "review-labels"

private fun loadLabels(ctx: android.content.Context): Map<String, String> =
    Sorting.decodeLabels(runCatching { ctx.getSharedPreferences(DESK_FILE, 0).getString(LABELS_KEY, null) }.getOrNull())

private fun saveLabels(ctx: android.content.Context, m: Map<String, String>) {
    runCatching { ctx.getSharedPreferences(DESK_FILE, 0).edit().putString(LABELS_KEY, Sorting.encodeLabels(m)).apply() }
}

@Composable
private fun DeskCard(title: String, content: @Composable () -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(Modifier.padding(horizontal = 16.dp).fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(p.surfaceContainer).padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(title, color = p.onSurface, style = MaterialTheme.typography.titleMedium)
        content()
    }
}

@Composable
private fun Note(text: String) = Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)

/**
 * The Desk (the iPhone's `DeskScreen`, the web's Desk page): the inbox sorter, Similar, Tidy a
 * folder, the latest moves and the To review queue with File as.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun DeskScreen(model: PhotosModel, push: Push, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    var status by remember { mutableStateOf<SorterStatus?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var waiting by remember { mutableIntStateOf(loadLabels(ctx).size) }
    val review = rememberTimeline(model, TimelineQuery.Folder("To review"))
    val selection = remember { Selection() }

    suspend fun load() { try { status = model.api.sorter(); error = null } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence; model.fail(e) } }
    LaunchedEffect(model.version) { load(); waiting = loadLabels(ctx).size }

    fun setMode(m: String) = model.act {
        model.api.setSorterMode(m); load()
        model.say(when (m) { "active" -> t("android.photos.sorter_now_files", "The sorter now files new uploads"); "shadow" -> t("android.photos.shadow_mode", "Shadow mode: deciding, not moving"); else -> t("android.photos.sorter_paused", "Sorter paused") })
    }

    PhotosScreen(t("android.photos.desk", "Desk"), back, selection = selection, toolbar = { DeskToolbar(model, selection) }) {
        DeskContent(model, status, error, review.orEmpty(), selection, waiting, push, ::setMode)
    }
}

/** The Desk's cards and lists: the sorter, Similar, Tidy a folder, the latest moves and what needs your eye. */
@Composable
fun DeskContent(
    model: PhotosModel, status: SorterStatus?, error: String?, review: List<app.ownwing.photos.TimelineItem>, selection: Selection,
    waiting: Int, push: Push, setMode: (String) -> Unit,
) {
    val p = MaterialTheme.colorScheme
    var folder by remember { mutableStateOf("To review") }
    var tidy by remember { mutableStateOf<Pair<String, List<SorterPlanItem>>?>(null) }
        LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(14.dp), contentPadding = PaddingValues(top = 4.dp, bottom = 96.dp)) {
            item { Text(t("android.photos.desk.note", "New phone uploads arrive in Camera Uploads; the sorter files them into Camera, Screenshots, Memes & graphics, Documents & receipts or Photos without camera info, by date. What it cannot tell waits below."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 16.dp)) }
            val s = status
            if (s == null) {
                item { if (error != null) Text(error!!, color = p.error, modifier = Modifier.padding(16.dp)) else LoadingState() }
                return@LazyColumn
            }
            item { SorterCard(s, setMode) }
            item {
                DeskCard(t("android.photos.similar_photos", "Similar photos")) {
                    Note(t("android.photos.similar.card", "Bursts and retakes of the same moment, with the best shot of each picked out. Keep the best, trash the rest, with undo."))
                    FilledTonalButton(onClick = { push(PhotosPlace.Similar) }) { Text(t("android.photos.open", "Open")) }
                }
            }
            item {
                DeskCard(t("android.photos.tidy_folder", "Tidy a folder")) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        OutlinedTextField(folder, { folder = it }, singleLine = true, label = { Text(t("android.photos.folder_to_tidy", "Folder to tidy")) }, modifier = Modifier.weight(1f))
                        FilledTonalButton(onClick = { val f = folder.trim(); if (f.isNotEmpty()) model.act { tidy = f to model.api.sorterPlan(f) } }) { Text(t("android.photos.preview", "Preview")) }
                    }
                    tidy?.let { (f, plan) ->
                        val moving = plan.filter { it.moves }
                        if (moving.isEmpty()) Note(t("android.photos.tidy.nothing", "Everything in {folder} is already where the sorter would put it.", mapOf("folder" to f)))
                        else {
                            Sorting.byDestination(plan).take(8).forEach { (dest, n) ->
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) { Text(dest, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, maxLines = 1, modifier = Modifier.weight(1f)); Text("$n", color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge) }
                            }
                            Note(t("android.photos.desk.moves_real", "Moves real files."))
                            Row(horizontalArrangement = Arrangement.SpaceBetween, modifier = Modifier.fillMaxWidth()) {
                                TextButton(onClick = { tidy = null }) { Text(t("android.photos.cancel", "Cancel")) }
                                Button(onClick = {
                                    val ids = moving.map { it.id }; tidy = null
                                    model.act { val r = model.api.fileSorted(ids); model.bump(); model.say(t("android.photos.n_filed", "{n, plural, one {# photo filed} other {# photos filed}}", mapOf("n" to r.count)), r.batch) }
                                }) { Text(t("android.photos.move_n", "Move {n}", mapOf("n" to moving.size))) }
                            }
                        }
                    }
                }
            }
            if (s.recent.isNotEmpty()) {
                item { Text(t("android.photos.latest_moves", "Latest moves"), color = p.onSurface, style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(horizontal = 16.dp)) }
                item {
                    OwnWingGroup(modifier = Modifier.padding(horizontal = 16.dp)) {
                        s.recent.take(12).forEach { r ->
                            MoveRow(model, r, push) { r.batch?.let { b -> model.act { model.api.undo(b); model.bump(); model.say(t("android.photos.moved_back", "Moved back to Camera Uploads")) } } }
                        }
                    }
                }
            }
            item {
                val n = s.review_count ?: 0
                Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(t("android.photos.needs_your_eye", "Needs your eye"), color = p.onSurface, style = MaterialTheme.typography.titleLarge)
                    Text(if (n > 0) t("android.photos.in_to_review", "{n} in To review. Go through them one by one with the model's view of each, or hold a photo below and choose File as.", mapOf("n" to n)) else t("android.photos.nothing_in_to_review", "Nothing waiting in To review."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                    if (n > 0) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = { push(PhotosPlace.Review()) }) { Text(t("android.photos.review_one_by_one", "Review one by one") + if (waiting > 0) t("android.photos.n_labelled", " · {n} labelled", mapOf("n" to waiting)) else "") }
                        val c = s.confident ?: 0
                        if (c > 0) FilledTonalButton(onClick = { push(PhotosPlace.Review(prefill = true)) }) { Text(t("android.photos.pre_label", "Pre-label {n} it is sure about", mapOf("n" to c))) }
                    }
                }
            }
            val list = review
            items(list.take(80).chunked(4)) { row ->
                Row(Modifier, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                    row.forEachIndexed { _, it ->
                        Box(Modifier.weight(1f)) { Thumb(model, it, PhotosAPI.Size.MEDIUM, selection, { push(PhotosPlace.Review(start = it.id)) }) }
                    }
                    repeat(4 - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
}

/** On the Desk a selection is filed as a folder's kind or trashed. */
@Composable
private fun BoxScope.DeskToolbar(model: PhotosModel, selection: Selection) {
    var filing by remember { mutableStateOf(false) }
    val ids = selection.ids.toList()
    PhotosToolbar {
        Box {
            IconButton(onClick = { filing = true }) { Icon(Sym.MoveToInbox, t("android.photos.file_as_short", "File as")) }
            DropdownMenu(filing, { filing = false }) {
                Sorting.choices.forEach { c ->
                    DropdownMenuItem(text = { Text(c.label) }, onClick = {
                        filing = false
                        model.act { val r = model.api.fileSorted(ids, c.key); selection.clear(); model.bump(); model.say(t("android.photos.n_filed", "{n, plural, one {# photo filed} other {# photos filed}}", mapOf("n" to r.count)), r.batch) }
                    })
                }
            }
        }
        IconButton(onClick = { model.act { val r = model.api.trash(ids); selection.clear(); model.bump(); model.say(t("android.photos.trashed", "{n, plural, one {# moved to Trash} other {# moved to Trash}}", mapOf("n" to ids.size)), r.batch) } }) { Icon(Sym.Delete, t("android.photos.trash", "Move to Trash")) }
    }
}

@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun SorterCard(s: SorterStatus, setMode: (String) -> Unit) {
    val p = MaterialTheme.colorScheme
    DeskCard(t("android.photos.inbox_sorter", "Inbox sorter")) {
        val modes = listOf("active" to t("android.photos.files_uploads", "Files uploads"), "shadow" to t("android.photos.shadow", "Shadow"), "off" to t("android.photos.gate.paused", "Paused"))
        val big = androidx.compose.ui.platform.LocalDensity.current.fontScale > 1.3f
        val colors = androidx.compose.material3.ToggleButtonDefaults.colors(containerColor = MaterialTheme.colorScheme.surfaceContainerHighest)
        // a connected group in a row; at a large font each choice gets its own line
        @Composable fun mode(i: Int, k: String, label: String, mod: Modifier) {
            val shapes = when (i) {
                0 -> androidx.compose.material3.ButtonGroupDefaults.connectedLeadingButtonShapes()
                modes.lastIndex -> androidx.compose.material3.ButtonGroupDefaults.connectedTrailingButtonShapes()
                else -> androidx.compose.material3.ButtonGroupDefaults.connectedMiddleButtonShapes()
            }
            if (big) androidx.compose.material3.ToggleButton(checked = s.mode == k, onCheckedChange = { setMode(k) }, modifier = mod, colors = colors) { Text(label, maxLines = 1, style = MaterialTheme.typography.labelLarge) }
            else androidx.compose.material3.ToggleButton(checked = s.mode == k, onCheckedChange = { setMode(k) }, modifier = mod, shapes = shapes, colors = colors) { Text(label, maxLines = 1, style = MaterialTheme.typography.labelLarge) }
        }
        if (big) Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) { modes.forEachIndexed { i, (k, label) -> mode(i, k, label, Modifier.fillMaxWidth()) } }
        else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(androidx.compose.material3.ButtonGroupDefaults.ConnectedSpaceBetween)) { modes.forEachIndexed { i, (k, label) -> mode(i, k, label, Modifier.weight(1f)) } }
        Note(sorterNote(s.mode, desk = true))
        s.learned?.accuracy?.let { acc ->
            val l = s.learned!!
            Note(t("android.photos.learned_from_folders", "Learned from your folders: {accuracy}% right on {held} photos it had not seen, sure about {share}% of them ({precision}% right when sure).",
                mapOf("accuracy" to Math.round(acc * 100), "held" to (l.held_out ?: 0), "share" to Math.round((l.trusted_share ?: 0.0) * 100), "precision" to Math.round((l.trusted_precision ?: 0.0) * 100))))
        }
        s.agreement?.takeIf { it.checked > 0 }?.let { a -> Note(t("android.photos.agreement", "{agree} of {checked} uploads the old service filed went where this sorter would have put them.", mapOf("agree" to a.agree, "checked" to a.checked))) }
    }
}

/** What the chosen sorter mode does (the Desk's and Settings' words). */
fun sorterNote(mode: String, desk: Boolean): String = when (mode) {
    "shadow" -> if (desk) t("android.photos.desk_shadow_note", "Shadow: it decides for every upload but moves nothing, so you can compare it with the old inbox service before switching over.") else t("android.photos.sorter_shadow_note", "Shadow: it decides for every upload but moves nothing, so you can compare it with the old inbox service.")
    "active" -> if (desk) t("android.photos.desk_active_note", "It files every upload once it has been untouched for two minutes. Live Photo halves move together; exact copies go to Duplicates.") else t("android.photos.sorter_active_note", "It files every new upload into its folder by date; unsure ones wait in To review on the Desk.")
    else -> t("android.photos.sorter_paused_note", "Paused: uploads stay in Camera Uploads.")
}

/** One line of the sorter's log: the photo, file name, category and folder, why, when, put back. */
@Composable
private fun MoveRow(model: PhotosModel, r: app.ownwing.photos.SorterDecision, push: Push, putBack: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val dupe = r.category == "duplicate"
    val why = if (dupe) t("android.photos.same_as", "Same as {name}", mapOf("name" to (r.now_path ?: r.reason.removePrefix("exact copy of ")))) else r.reason
    val `when` = if (r.applied) Sorting.ago(r.at) else t("android.photos.would_file", "would file, {when}", mapOf("when" to Sorting.ago(r.at)))
    OwnWingRow(
        r.name, supporting = Sorting.label(r.category) + "  →  " + r.dest + "\n" + why + " · " + `when`,
        icon = { Box(Modifier.size(48.dp).clip(MaterialTheme.shapes.medium).background(p.surfaceContainerHigh)) { if (r.key != null) RemoteImage(model.client, model.api.thumbPath(r.key, PhotosAPI.Size.MEDIUM), Modifier.fillMaxSize()) } },
        onClick = if (r.applied) ({ push(PhotosPlace.FolderPage(r.dest)) }) else null,
        trailing = if (r.applied && r.batch != null) ({ IconButton(onClick = putBack) { Icon(Sym.Undo, t("android.photos.put_back", "Put back in Camera Uploads")) } }) else null,
    )
}

/**
 * The review deck (the iPhone's `ReviewDeck`, the web's Review page): one photo at a time with the
 * model's view of it; a label per photo, kept on this phone until Apply, then one move per folder
 * and one Undo for all.
 */
@Composable
fun ReviewScreen(model: PhotosModel, start: Long?, prefill: Boolean, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    var review by remember { mutableStateOf<SorterReview?>(null) }
    var labels by remember { mutableStateOf(loadLabels(ctx)) }
    var index by remember { mutableIntStateOf(0) }
    var history by remember { mutableStateOf(listOf<Int>()) }
    var tab by remember { mutableIntStateOf(0) }
    var confirming by remember { mutableStateOf(false) }
    var applying by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    fun setLabels(m: Map<String, String>) { labels = m; saveLabels(ctx, m) }

    LaunchedEffect(Unit) {
        try {
            var r = model.api.sorterReview()
            review = r
            start?.let { s -> r.items.indexOfFirst { it.id == s }.takeIf { it >= 0 }?.let { index = it } }
            if (prefill) { setLabels(Sorting.prefill(labels, r.items)); tab = 1 }
            var tries = 0
            while (r.warming && tries++ < 10) { kotlinx.coroutines.delay(2000); r = model.api.sorterReview(); review = r }
        } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence; model.fail(e) }
    }
    val items = review?.items.orEmpty()
    val current = items.getOrNull(index)

    fun next() { if (index < items.size) { history = history + index; index++ } }
    fun prev() { history.lastOrNull()?.let { index = it; history = history.dropLast(1) } }
    fun label(it: SorterReview.Item, cat: String) { val l = Sorting.toggled(labels, it.id, cat); setLabels(l); if (l.containsKey(it.id.toString())) next() }
    fun close() {
        if (labels.isNotEmpty()) model.say(t("android.photos.labels_kept", "{n, plural, one {# label is kept for later: apply them from the review} other {# labels are kept for later: apply them from the review}}", mapOf("n" to labels.size)))
        back()
    }
    fun apply() {
        applying = true
        val l = labels
        model.act {
            val batches = mutableListOf<String>()
            var done = 0
            try {
                for ((cat, ids) in Sorting.groups(l)) {
                    val r = if (cat == "trash") model.api.trash(ids) else model.api.fileSorted(ids, cat)
                    r.batch?.let { batches += it }
                    done += ids.size
                }
                setLabels(emptyMap()); model.bump()
                model.say(t("android.photos.n_filed", "{n, plural, one {# photo filed} other {# photos filed}}", mapOf("n" to done)), batches.joinToString(","))
                back()
            } finally { applying = false }
        }
    }

    Column(Modifier.fillMaxSize()) {
        PhotosBar(if (items.isEmpty()) t("android.photos.review", "Review") else t("android.photos.n_of_m", "{n} of {total}", mapOf("n" to minOf(index + 1, items.size), "total" to items.size)), { close() }, actions = {
            TextButton(onClick = { confirming = true }, enabled = labels.isNotEmpty() && !applying) { Text(t("android.photos.apply_n", "Apply {n}", mapOf("n" to labels.size))) }
        })
        Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            androidx.compose.material3.FilterChip(tab == 0, { tab = 0 }, label = { Text(t("android.photos.photo", "Photo")) }, leadingIcon = if (tab == 0) ({ Icon(Sym.Check, null, Modifier.size(18.dp)) }) else null)
            androidx.compose.material3.FilterChip(tab == 1, { tab = 1 }, label = { Text(t("android.photos.history_n", "History · {n}", mapOf("n" to labels.size))) }, leadingIcon = if (tab == 1) ({ Icon(Sym.Check, null, Modifier.size(18.dp)) }) else null)
        }
        Box(Modifier.weight(1f)) {
            if (tab == 1) HistoryList(model, items, labels, { id -> items.indexOfFirst { it.id.toString() == id }.takeIf { it >= 0 }?.let { index = it; tab = 0 } }) { id -> setLabels(labels - id) }
            else if (current != null) Deck(model, review!!, current, labels, ::label, ::prev, ::next, history.isNotEmpty(), { setLabels(labels - items.getOrNull(history.lastOrNull() ?: -1)?.id.toString()); prev() })
            else if (error != null) Text(error!!, color = p.error, modifier = Modifier.padding(16.dp))
            else if (review != null) EmptyState(Sym.MoveToInbox, if (labels.isEmpty()) t("android.photos.nothing_in_to_review", "Nothing waiting in To review.") else t("android.photos.last_one", "That was the last one. Apply your labels when you're ready."), modifier = Modifier.fillMaxSize())
            else LoadingState(Modifier.fillMaxSize())
        }
    }
    if (confirming) AlertDialog(
        onDismissRequest = { confirming = false },
        icon = { Icon(Sym.Delete, null) },
        title = { Text(t("android.photos.apply_labels", "Apply {n, plural, one {# label} other {# labels}}?", mapOf("n" to labels.size))) },
        text = { Text(Sorting.groups(labels).entries.sortedByDescending { it.value.size }.joinToString("\n") { (k, v) -> "${v.size} → " + if (k == "trash") t("android.photos.trash_short", "Trash") else Sorting.choices.firstOrNull { it.key == k }?.folder ?: k }) },
        confirmButton = { TextButton(onClick = { confirming = false; apply() }) { Text(t("android.photos.move_and_trash_them", "Move and trash them")) } },
        dismissButton = { TextButton(onClick = { confirming = false }) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}

@OptIn(androidx.compose.material3.ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Deck(
    model: PhotosModel, review: SorterReview, it: SorterReview.Item, labels: Map<String, String>,
    label: (SorterReview.Item, String) -> Unit, prev: () -> Unit, next: () -> Unit, canBack: Boolean, undoLast: () -> Unit,
) {
    val p = MaterialTheme.colorScheme
    val mine = labels[it.id.toString()]
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Box(Modifier.fillMaxWidth().height(340.dp).clip(MaterialTheme.shapes.extraLarge).background(Color.Black)) {
            if (it.key != null) RemoteImage(model.client, model.api.thumbPath(it.key, PhotosAPI.Size.PREVIEW), Modifier.fillMaxSize(), Color.Black, ContentScale.Fit, maxPixel = 1400)
        }
        Column(Modifier.padding(horizontal = 4.dp)) {
            Text(it.name, color = p.onSurface, style = MaterialTheme.typography.titleMedium, maxLines = 1)
            Text(listOfNotNull(dayTitle(Math.floorDiv(it.taken_at, 86400L)), it.make, it.size?.let { s -> BackupText.bytes(s) }).joinToString(" · "), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        }
        Column(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(p.surfaceContainer).padding(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(t("android.photos.what_the_model_sees", "What the model sees"), color = p.onSurface, style = MaterialTheme.typography.titleSmall)
            val names = listOf(t("android.photos.photo", "Photo"), t("android.photos.meme", "Meme"), t("android.photos.screenshot", "Screenshot"), t("android.photos.document", "Document"))
            names.forEachIndexed { i, n ->
                val v = it.scores?.getOrNull(i) ?: 0.0
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(n, color = p.onSurface, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.width(92.dp), maxLines = 1)
                    androidx.compose.material3.LinearWavyProgressIndicator(progress = { v.toFloat().coerceIn(0f, 1f) }, Modifier.weight(1f), color = p.primary, trackColor = p.surfaceContainerHighest)
                    Text("${Math.round(v * 100)}%", color = p.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, modifier = Modifier.width(44.dp))
                }
            }
            Text(it.why, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        }
        Sorting.choices.chunked(2).forEach { pair ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                pair.forEach { c ->
                    val on = mine == c.key
                    val suggested = it.suggest == c.key && !on
                    androidx.compose.material3.ToggleButton(
                        checked = on, onCheckedChange = { _ -> label(it, c.key) }, modifier = Modifier.weight(1f),
                        colors = if (suggested) androidx.compose.material3.ToggleButtonDefaults.colors(containerColor = p.primaryContainer, contentColor = p.onPrimaryContainer) else androidx.compose.material3.ToggleButtonDefaults.colors(containerColor = p.surfaceContainerHigh),
                    ) {
                        if (on) Icon(Sym.Check, null, Modifier.size(18.dp).padding(end = 0.dp))
                        Text(c.label, maxLines = 1, style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(start = if (on) 6.dp else 0.dp))
                    }
                }
                if (pair.size == 1) Spacer(Modifier.weight(1f))
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            IconButton(onClick = prev, enabled = canBack) { Icon(Sym.ArrowBack, t("android.photos.previous", "Previous")) }
            TextButton(onClick = next) { Text(t("android.photos.skip", "Skip")); Icon(Sym.ArrowForward, null, modifier = Modifier.padding(start = 4.dp).size(18.dp)) }
            Spacer(Modifier.weight(1f))
            TextButton(onClick = { label(it, "trash") }) { Icon(Sym.Delete, null, tint = if (mine == "trash") p.error else p.onSurfaceVariant); Text(t("android.photos.trash_short", "Trash"), color = if (mine == "trash") p.error else p.onSurfaceVariant, modifier = Modifier.padding(start = 4.dp)) }
            IconButton(onClick = undoLast, enabled = labels.isNotEmpty() && canBack) { Icon(Sym.Undo, t("android.photos.take_back_label", "Take back the last label")) }
        }
    }
}

@Composable
private fun HistoryList(model: PhotosModel, items: List<SorterReview.Item>, labels: Map<String, String>, open: (String) -> Unit, remove: (String) -> Unit) {
    val p = MaterialTheme.colorScheme
    if (labels.isEmpty()) { EmptyState(Sym.MoveToInbox, t("android.photos.no_labels_yet", "No labels yet. Pick a folder for a photo and it shows up here."), modifier = Modifier.fillMaxSize()); return }
    val byId = items.associateBy { it.id.toString() }
    LazyColumn(Modifier.fillMaxSize()) {
        items(labels.entries.sortedBy { it.key.toLongOrNull() ?: 0 }, key = { it.key }) { (id, cat) ->
            val it = byId[id]
            Row(Modifier.fillMaxWidth().clickable { open(id) }.padding(horizontal = 16.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(Modifier.size(48.dp).clip(MaterialTheme.shapes.medium).background(p.surfaceContainerHigh)) { it?.key?.let { k -> RemoteImage(model.client, model.api.thumbPath(k, PhotosAPI.Size.SMALL), Modifier.fillMaxSize()) } }
                Column(Modifier.weight(1f)) {
                    Text(it?.name ?: t("android.photos.photo_n", "Photo {id}", mapOf("id" to id)), color = p.onSurface, style = MaterialTheme.typography.bodyLarge, maxLines = 1)
                    Text(if (cat == "trash") t("android.photos.trash_short", "Trash") else Sorting.choices.firstOrNull { c -> c.key == cat }?.folder ?: cat, color = if (cat == "trash") p.error else p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                }
                IconButton(onClick = { remove(id) }) { Icon(Sym.Close, t("android.photos.remove_the_label", "Remove the label"), tint = p.onSurfaceVariant) }
            }
        }
    }
}

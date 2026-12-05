package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.MediaStore
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextAlign
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.symbols.Sym
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.foundation.layout.Spacer
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.photos.ActionBodies
import app.ownwing.photos.FileAsOptions
import app.ownwing.photos.FolderList
import app.ownwing.photos.TimelineItem
import app.ownwing.photos.TimelineQuery
import app.ownwing.photos.changeMeta
import app.ownwing.photos.createShare
import app.ownwing.photos.fileSorted
import app.ownwing.photos.move
import app.ownwing.photos.setPrivate
import app.ownwing.photos.shareUrl
import app.ownwing.ui.OwnWingSwitch
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

/** A sheet over some photos (the iPhone's `PhotoSheet`). */
sealed interface PhotoSheet {
    data class Share(val ids: List<Long>, val album: Long? = null, val title: String = "") : PhotoSheet
    data class Move(val ids: List<Long>) : PhotoSheet
    data class Date(val ids: List<Long>) : PhotoSheet
    data class Place(val ids: List<Long>) : PhotoSheet
    data class Caption(val ids: List<Long>, val current: String = "") : PhotoSheet
    data class FileAs(val ids: List<Long>) : PhotoSheet
    data class Rename(val id: Long, val name: String) : PhotoSheet
}

/** Which sheet is open, and what to do when it is done (clear a selection, close the viewer). */
class PhotoSheets {
    var sheet by mutableStateOf<PhotoSheet?>(null)
    var then: () -> Unit = {}
    fun open(s: PhotoSheet, done: () -> Unit = {}) { sheet = s; then = done }
}

/** Draws whichever sheet is open. Put one in every screen that lists photos. */
@Composable
fun PhotoSheetHost(model: PhotosModel, sheets: PhotoSheets) {
    val s = sheets.sheet ?: return
    val close = { sheets.sheet = null }
    val finish = { sheets.sheet = null; sheets.then(); model.bump() }
    when (s) {
        is PhotoSheet.Share -> ShareLinkSheet(model, s, close)
        is PhotoSheet.Move -> MoveSheet(model, s.ids, close, finish)
        is PhotoSheet.Date -> DateDialog(model, s.ids, close, finish)
        is PhotoSheet.Place -> PlacePickerSheet(model, s.ids, onDone = finish, onDismiss = close)
        is PhotoSheet.Caption -> CaptionDialog(model, s, close, finish)
        is PhotoSheet.FileAs -> FileAsSheet(model, s.ids, close, finish)
        is PhotoSheet.Rename -> NameDialog(t("android.photos.rename_file", "Rename"), s.name, onDismiss = close) { n ->
            model.act { val r = model.api.rename(s.id, n); model.say(t("android.photos.renamed", "Renamed"), r.batch); finish() }
        }
    }
}

/** The sheet's frame: a drag handle, a title, the content. Every Photos action sheet is one. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PhotoActionSheet(title: String, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = false)) { SheetColumn(title, content) }
}

/** What a sheet holds under its drag handle: the title, then the content, scrolling. */
@Composable
fun SheetColumn(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp)) {
        Text(title, style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp))
        content()
    }
}

/** A share or action target as Google Photos draws it: a tonal circle over its label, in a row. */
@Composable
fun SheetTarget(icon: ImageVector, label: String, onClick: () -> Unit) {
    Column(Modifier.width(80.dp).clip(MaterialTheme.shapes.large).clickable(onClick = onClick).padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        FilledTonalIconButton(onClick = onClick, modifier = Modifier.size(56.dp)) { Icon(icon, null, Modifier.size(24.dp)) }
        Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurface, maxLines = 2, textAlign = TextAlign.Center)
    }
}

/** The row of [SheetTarget]s at the top of a sheet. */
@Composable
fun SheetTargets(content: @Composable RowScope.() -> Unit) {
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(bottom = 8.dp), horizontalArrangement = Arrangement.spacedBy(4.dp), content = content)
}

/** A sheet's row: a plain 24 dp glyph, the label; [danger] in the error colour. */
@Composable
fun SheetRow(icon: ImageVector, label: String, danger: Boolean = false, onClick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).clickable(onClick = onClick).heightIn(min = 56.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        PlainIcon(icon, if (danger) c.error else c.onSurfaceVariant)
        Text(label, style = MaterialTheme.typography.bodyLarge, color = if (danger) c.error else c.onSurface)
    }
}

/** The "More" sheet over a selection or one photo: everything the iPhone's bar and viewer menu hold. */
@Composable
fun PhotoMoreMenu(
    model: PhotosModel, items: List<TimelineItem>, sheets: PhotoSheets, expanded: Boolean, onDismiss: () -> Unit,
    removeFromAlbum: Long? = null, done: () -> Unit = {}, extra: @Composable ColumnScope.() -> Unit = {},
) {
    if (!expanded) return
    PhotoActionSheet(t("android.photos.more", "More"), onDismiss) { PhotoMoreContent(model, items, sheets, onDismiss, removeFromAlbum, done, extra) }
}

/** The "More" sheet's targets and rows (drawn by a screenshot without the sheet's window). */
@Composable
fun ColumnScope.PhotoMoreContent(
    model: PhotosModel, items: List<TimelineItem>, sheets: PhotoSheets, onDismiss: () -> Unit,
    removeFromAlbum: Long? = null, done: () -> Unit = {}, extra: @Composable ColumnScope.() -> Unit = {},
) {
    val ids = items.map { it.id }
    val ctx = LocalContext.current
    val allArchived = items.isNotEmpty() && items.all { it.isArchived }
    val allPrivate = items.isNotEmpty() && items.all { it.isPrivate }
    run {
        SheetTargets {
            SheetTarget(Sym.Share, t("android.photos.share_link", "Share link")) { onDismiss(); sheets.open(PhotoSheet.Share(ids), done) }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) SheetTarget(Sym.Download, t("android.photos.save_to_phone", "Save to this phone")) {
                onDismiss()
                model.act { val n = SaveToPhone.save(ctx, model, ids); model.say(t("android.photos.saved_to_phone", "{n, plural, one {# saved to Pictures} other {# saved to Pictures}}", mapOf("n" to n))); done() }
            }
            SheetTarget(Sym.DriveFileMove, t("android.photos.move_to_folder", "Move to a folder")) { onDismiss(); sheets.open(PhotoSheet.Move(ids), done) }
        }
        extra()
        if (removeFromAlbum != null) SheetRow(Sym.Remove, t("android.photos.remove_from_album", "Remove from album"), danger = true) {
            onDismiss(); model.act { model.api.removeFromAlbum(removeFromAlbum, ids); model.bump(); done() }
        }
        SheetRow(Sym.Event, t("android.photos.dates", "Dates")) { onDismiss(); sheets.open(PhotoSheet.Date(ids), done) }
        SheetRow(Sym.LocationOn, t("android.photos.place", "Place")) { onDismiss(); sheets.open(PhotoSheet.Place(ids), done) }
        SheetRow(Sym.EditNote, t("android.photos.caption", "Caption")) { onDismiss(); sheets.open(PhotoSheet.Caption(ids), done) }
        SheetRow(Sym.Folder, t("android.photos.file_as", "File as…")) { onDismiss(); sheets.open(PhotoSheet.FileAs(ids), done) }
        SheetRow(Sym.Archive, if (allArchived) t("android.photos.back_to_library", "Back to the library") else t("android.photos.archive", "Archive")) {
            onDismiss(); model.act { val r = model.api.setArchived(ids, !allArchived); model.bump(); model.say(if (allArchived) t("android.photos.unarchived", "Back in the library") else t("android.photos.archived", "Archived"), r.batch); done() }
        }
        SheetRow(if (allPrivate) Sym.LockOpen else Sym.Lock, if (allPrivate) t("android.photos.not_private", "Not private") else t("android.photos.make_private", "Make private")) {
            onDismiss(); model.act { val r = model.api.setPrivate(ids, !allPrivate); model.bump(); model.say(if (allPrivate) t("android.photos.now_not_private", "No longer private") else t("android.photos.now_private", "Made private"), r.batch); done() }
        }
    }
}

// --- share link ---

@Composable
private fun ShareLinkSheet(model: PhotosModel, s: PhotoSheet.Share, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var title by remember { mutableStateOf(s.title) }
    var days by remember { mutableStateOf(7) }
    var password by remember { mutableStateOf("") }
    var download by remember { mutableStateOf(true) }
    var busy by remember { mutableStateOf(false) }
    var link by remember { mutableStateOf<String?>(null) }
    val ctx = LocalContext.current
    val clip = LocalClipboardManager.current
    val l = link
    val title0 = if (l != null) t("android.photos.link_ready", "Your link") else if (s.album != null) t("android.photos.share_this_album", "Share this album") else t("android.photos.share_photos", "{n, plural, one {Share # photo} other {Share # photos}}", mapOf("n" to s.ids.size))
    PhotoActionSheet(title0, close) {
        if (l != null) {
            Text(l, color = p.onSurface, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp))
            SheetTargets {
                SheetTarget(Sym.ContentCopy, t("android.photos.copy_link", "Copy the link")) { clip.setText(AnnotatedString(l)); model.say(t("android.photos.link_copied", "Link copied")) }
                SheetTarget(Sym.Share, t("android.photos.share", "Share…")) {
                    ctx.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, l), null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }
            }
            Text(t("android.photos.link_works", "The link works for anyone who has it and can reach your server."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp))
            FilledTonalButton(onClick = close, modifier = Modifier.align(Alignment.End)) { Text(t("android.photos.done", "Done")) }
        } else {
            Column(Modifier.padding(horizontal = 8.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(title, { title = it }, label = { Text(t("android.photos.title_shown", "Title shown to them")) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                Text(t("android.photos.expires", "Expires"), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(1 to t("android.photos.in_a_day", "in a day"), 7 to t("android.photos.in_a_week", "in a week"), 30 to t("android.photos.in_a_month", "in a month"), 0 to t("android.photos.never", "never")).forEach { (d, label) ->
                        FilterChip(selected = days == d, onClick = { days = d }, label = { Text(label) })
                    }
                }
                OutlinedTextField(password, { password = it }, label = { Text(t("android.photos.password_optional", "Password (optional)")) }, singleLine = true, modifier = Modifier.fillMaxWidth(), visualTransformation = androidx.compose.ui.text.input.PasswordVisualTransformation())
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(t("android.photos.allow_originals", "Allow downloading the originals"), color = p.onSurface, modifier = Modifier.weight(1f))
                    OwnWingSwitch(download, { download = it })
                }
                Text(t("android.photos.link_works", "The link works for anyone who has it and can reach your server."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                Button(enabled = !busy, modifier = Modifier.align(Alignment.End), onClick = {
                    busy = true
                    model.act {
                        try {
                            val r = model.api.createShare(title, s.album, if (s.album == null) s.ids else null, password, days, download)
                            link = model.api.shareUrl(r.token ?: "")
                        } finally { busy = false }
                    }
                }) { Icon(Sym.Link, null, Modifier.size(20.dp)); Spacer(Modifier.width(8.dp)); Text(t("android.photos.create_link", "Create the link")) }
            }
        }
    }
}

// --- move ---

@Composable
private fun MoveSheet(model: PhotosModel, ids: List<Long>, close: () -> Unit, finish: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var path by remember { mutableStateOf("") }
    var list by remember { mutableStateOf<FolderList?>(null) }
    var newName by remember { mutableStateOf("") }
    LaunchedEffect(path) { list = runCatching { model.api.folders(path) }.getOrNull() }
    val target = if (newName.isBlank()) path else listOf(path, newName.trim()).filter { it.isNotEmpty() }.joinToString("/")
    PhotoActionSheet(t("android.photos.move_to_folder", "Move to a folder"), close) {
        Text(t("android.photos.moving_changes_files", "Moving changes the real files. Other apps that watch the folder may see a moved file as new."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 8.dp))
        Text(if (path.isEmpty()) t("android.photos.library_root", "Library") else path, color = p.onSurface, style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp))
        if (path.isNotEmpty()) SheetRow(Sym.ArrowBack, t("android.photos.up", "Up")) { path = path.substringBeforeLast('/', "") }
        list?.folders.orEmpty().filter { it.path != "Camera Uploads" && it.path != "Duplicates" }.forEach { f ->
            SheetRow(Sym.Folder, f.name) { path = f.path }
        }
        OutlinedTextField(newName, { newName = it }, label = { Text(t("android.photos.new_folder_here", "New folder here")) }, singleLine = true, modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp))
        Button(enabled = target.isNotEmpty(), modifier = Modifier.align(Alignment.End), onClick = {
            model.act { val r = model.api.move(ids, target); model.say(t("android.photos.moved_n", "{n, plural, one {# moved} other {# moved}}", mapOf("n" to r.count)), r.batch); finish() }
        }) { Text(t("android.photos.move_here", "Move here")) }
    }
}

// --- dates ---

@Composable
private fun DateDialog(model: PhotosModel, ids: List<Long>, close: () -> Unit, finish: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val now = remember { java.time.LocalDateTime.now() }
    var date by remember { mutableStateOf(now.toLocalDate().toString()) }
    var time by remember { mutableStateOf(String.format(java.util.Locale.ROOT, "%02d:%02d", now.hour, now.minute)) }
    var shiftMode by remember { mutableStateOf(false) }
    var hours by remember { mutableStateOf("0") }
    val parsed = remember(date, time) { DateInput.local(date, time) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text(t("android.photos.dates", "Dates")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilterChip(!shiftMode, { shiftMode = false }, { Text(t("android.photos.set_date", "Set the date")) })
                    FilterChip(shiftMode, { shiftMode = true }, { Text(t("android.photos.shift_dates", "Shift every date")) })
                }
                if (!shiftMode) {
                    OutlinedTextField(date, { date = it }, label = { Text(t("android.photos.date_field", "Date (YYYY-MM-DD)")) }, singleLine = true, isError = parsed == null)
                    OutlinedTextField(time, { time = it }, label = { Text(t("android.photos.time_field", "Time (HH:MM)")) }, singleLine = true, isError = parsed == null)
                } else {
                    OutlinedTextField(hours, { hours = it }, label = { Text(t("android.photos.shift_hours", "Hours (negative: earlier)")) }, singleLine = true)
                    Text(t("android.photos.shift_note", "For a camera whose clock was wrong: every date moves by the same time."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                }
            }
        },
        confirmButton = {
            TextButton(enabled = if (shiftMode) hours.toDoubleOrNull() != null else parsed != null, onClick = {
                val body = if (shiftMode) ActionBodies.shift(ids, DateInput.shiftSeconds(hours)!!) else ActionBodies.date(ids, parsed!!, null)
                model.act { val r = model.api.changeMeta(body); model.say(t("android.photos.dates_changed", "Dates changed"), r.batch); finish() }
            }) { Text(t("android.photos.save", "Save")) }
        },
        dismissButton = { TextButton(onClick = close) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}

/** What a typed date and time mean; pure, tested. */
object DateInput {
    /** "2026-12-03" + "14:05" -> "2026-12-03T14:05:00", or null when it isn't a date. */
    fun local(date: String, time: String): String? = runCatching {
        val d = LocalDate.parse(date.trim())
        val tm = LocalTime.parse(time.trim().let { if (it.length == 5) "$it:00" else it })
        "${d}T${String.format(java.util.Locale.ROOT, "%02d:%02d:%02d", tm.hour, tm.minute, tm.second)}"
    }.getOrNull()

    fun shiftSeconds(hours: String): Long? = hours.trim().toDoubleOrNull()?.let { Math.round(it * 3600) }
}

// --- place ---

@Composable
private fun PlaceDialog(model: PhotosModel, ids: List<Long>, close: () -> Unit, finish: () -> Unit) {
    var text by remember { mutableStateOf("") }
    val parsed = remember(text) { Coordinates.parse(text) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text(t("android.photos.place", "Place")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(text, { text = it }, label = { Text(t("android.photos.place_coords", "Latitude, longitude")) }, singleLine = true, isError = text.isNotBlank() && parsed == null, modifier = Modifier.fillMaxWidth())
                Text(t("android.photos.place_paste", "Paste a spot from a map app, like 33.9716, -6.8498."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                TextButton(onClick = {
                    model.act { val r = model.api.changeMeta(ActionBodies.clearLocation(ids)); model.say(t("android.photos.place_removed", "Place removed"), r.batch); finish() }
                }) { Text(t("android.photos.remove_place", "Remove the place"), color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = {
            TextButton(enabled = parsed != null, onClick = {
                val (lat, lon) = parsed!!
                model.act { val r = model.api.changeMeta(ActionBodies.location(ids, lat, lon)); model.say(t("android.photos.place_set", "Place set"), r.batch); finish() }
            }) { Text(t("android.photos.save", "Save")) }
        },
        dismissButton = { TextButton(onClick = close) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}

object Coordinates {
    /** "33.97, -6.85" (or with a semicolon or spaces) -> latitude, longitude; null when out of range. */
    fun parse(s: String): Pair<Double, Double>? {
        val parts = s.trim().split(Regex("[,;\\s]+")).filter { it.isNotEmpty() }
        if (parts.size != 2) return null
        val lat = parts[0].toDoubleOrNull() ?: return null
        val lon = parts[1].toDoubleOrNull() ?: return null
        return if (lat in -90.0..90.0 && lon in -180.0..180.0) lat to lon else null
    }
}

// --- caption, file as ---

@Composable
private fun CaptionDialog(model: PhotosModel, s: PhotoSheet.Caption, close: () -> Unit, finish: () -> Unit) {
    var text by remember { mutableStateOf(s.current) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text(t("android.photos.caption", "Caption")) },
        text = { OutlinedTextField(text, { text = it }, modifier = Modifier.fillMaxWidth(), minLines = 3) },
        confirmButton = { TextButton(onClick = { model.act { val r = model.api.setCaption(s.ids, text.trim()); model.say(t("android.photos.saved", "Saved"), r.batch); finish() } }) { Text(t("android.photos.save", "Save")) } },
        dismissButton = { TextButton(onClick = close) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}

@Composable
private fun FileAsSheet(model: PhotosModel, ids: List<Long>, close: () -> Unit, finish: () -> Unit) {
    val p = MaterialTheme.colorScheme
    PhotoActionSheet(t("android.photos.file_photos_as", "{n, plural, one {File # photo as} other {File # photos as}}", mapOf("n" to ids.size)), close) {
        Text(t("android.photos.each_photo_goes", "Each photo goes to the folder for its year (and month for Camera), as the sorter would file it."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp))
        FileAsOptions.all.forEach { o ->
            Row(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).clickable {
                model.act { val r = model.api.fileSorted(ids, o.key); model.say(t("android.photos.filed", "Filed"), r.batch); finish() }
            }.padding(horizontal = 8.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                PlainIcon(Sym.Folder)
                Column {
                    Text(fileAsLabel(o.key), color = p.onSurface, style = MaterialTheme.typography.bodyLarge)
                    Text(o.folder, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}

fun fileAsLabel(key: String): String = when (key) {
    "camera" -> t("android.photos.cat.camera", "Camera")
    "received" -> t("android.photos.cat.received", "Photos without camera info")
    "screenshot" -> t("android.photos.cat.screenshots", "Screenshots")
    "meme" -> t("android.photos.cat.memes", "Memes & graphics")
    else -> t("android.photos.cat.documents", "Documents & receipts")
}

// --- save originals to the phone ---

/** Originals into the phone's Pictures/OwnWing (Android 10 and later, no permission needed). */
object SaveToPhone {
    suspend fun save(ctx: Context, model: PhotosModel, ids: List<Long>): Int = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return@withContext 0
        var n = 0
        for (id in ids) {
            val a = model.api.asset(id)
            val bytes = model.client.bytes(model.api.originalPath(id))
            val mime = a.mime ?: "image/jpeg"
            val video = mime.startsWith("video/")
            val values = ContentValues().apply {
                put(MediaStore.MediaColumns.DISPLAY_NAME, a.fileName ?: "photo-$id")
                put(MediaStore.MediaColumns.MIME_TYPE, mime)
                put(MediaStore.MediaColumns.RELATIVE_PATH, (if (video) "Movies/" else "Pictures/") + "OwnWing")
            }
            val res = ctx.contentResolver
            val uri = res.insert(if (video) MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: continue
            res.openOutputStream(uri)?.use { it.write(bytes) }
            n++
        }
        n
    }
}

/** What only the viewer's sheet adds: more like this, show in its folder, rename. */
@Composable
fun ColumnScope.ViewerMoreItems(model: PhotosModel, item: TimelineItem, sheets: PhotoSheets, push: (PhotosPlace) -> Unit, close: () -> Unit, dismiss: () -> Unit) {
    SheetRow(Sym.AutoAwesome, t("android.photos.more_like_this", "More like this")) {
        dismiss()
        push(PhotosPlace.Collection(t("android.photos.more_like_this", "More like this"), TimelineQuery.Similar(item.id), t("android.photos.photos_that_look_like", "Photos that look like this one, the closest first.")))
    }
    SheetRow(Sym.FolderOpen, t("android.photos.show_in_folder", "Show in folder")) {
        dismiss()
        model.act { val f = model.api.asset(item.id).folder; if (f != null) push(PhotosPlace.FolderPage(f)) }
    }
    SheetRow(Sym.DriveFileRenameOutline, t("android.photos.rename_file", "Rename")) {
        dismiss()
        model.act { val n = model.api.asset(item.id).fileName ?: return@act; sheets.open(PhotoSheet.Rename(item.id, n)) }
    }
}

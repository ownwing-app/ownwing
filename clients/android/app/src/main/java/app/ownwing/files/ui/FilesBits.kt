package app.ownwing.files.ui

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.sentence
import app.ownwing.core.ModuleID
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.files.FilesFormat
import app.ownwing.files.FilesKind
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesRules
import app.ownwing.files.FilesSpace
import app.ownwing.ui.EmptyState
import app.ownwing.ui.LoadingState
import app.ownwing.ui.PushedTopBar
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.text.DateFormat
import java.util.Date

/** What a load says: its value (kept while it reloads), its error, whether it is running. */
class Loaded<T>(val value: T?, val error: String?, val loading: Boolean)

/** Loads something from Files, again whenever [key] or the server's changes move; a 401 hands the module back to OwnWing ID. */
@Composable
fun <T> rememberLoad(ctl: FilesController, key: Any?, load: suspend () -> T): Loaded<T> {
    var value by remember(key) { mutableStateOf<T?>(null) }
    var error by remember(key) { mutableStateOf<String?>(null) }
    var loading by remember(key) { mutableStateOf(true) }
    LaunchedEffect(key, ctl.changed, ctl.app.connected[ModuleID.FILES]) {
        loading = true
        try {
            value = load()
            error = null
        } catch (e: Exception) {
            if (e is kotlinx.coroutines.CancellationException) throw e
            error = e.sentence
            if (e.isUnauthorized) ctl.app.handleUnauthorized(ModuleID.FILES)
        }
        loading = false
    }
    return Loaded(value, error, loading)
}

/** A pushed screen's bar: start-aligned title, back arrow (the shared [PushedTopBar]). */
@Composable
fun TopBar(title: String, onBack: (() -> Unit)?, actions: @Composable RowScope.() -> Unit = {}) =
    PushedTopBar(title, onBack, actions = actions)

/** A button's leading glyph: 20 dp and a gap of 8 dp (chips use 18 dp, icon buttons and rows 24 dp). */
@Composable
fun RowScope.ButtonGlyph(icon: ImageVector) {
    Icon(icon, null, Modifier.size(20.dp))
    Spacer(Modifier.width(8.dp))
}

/** The folder colours as the web names them (`color` on a node). */
val FOLDER_COLOURS: List<Pair<String, Color>> = listOf(
    "red" to Color(0xFFFF453A), "orange" to Color(0xFFFF9F0A), "yellow" to Color(0xFFFFD60A), "green" to Color(0xFF30D158),
    "teal" to Color(0xFF40C8E0), "blue" to Color(0xFF0A84FF), "iris" to Color(0xFF5E5CE6), "pink" to Color(0xFFFF375F), "grey" to Color(0xFF8E8E93),
)

/** The colour a folder was given (the web's names), or null for the module's own. */
fun folderColor(name: String?): Color? = FOLDER_COLOURS.firstOrNull { it.first == name }?.second

/** A small in-memory cache of decoded thumbnails, keyed by space, id and version. */
private object Thumbs {
    val cache = android.util.LruCache<String, ImageBitmap>(300)
}

/** A node's thumbnail (its picture, cached), or null while it loads or when it has none. [large] asks the server for the bigger size. */
@Composable
fun rememberNodeThumb(ctl: FilesHost, n: FilesNode, space: FilesSpace = FilesSpace.Own, large: Boolean = false): ImageBitmap? {
    val key = "${space.key}:${n.id}:${n.ver}:${if (large) "m" else "s"}"
    var img by remember(key) { mutableStateOf<ImageBitmap?>(Thumbs.cache.get(key)) }
    if (n.thumb && !n.folder) {
        LaunchedEffect(key) {
            if (img == null) img = runCatching {
                withContext(Dispatchers.Default) { ctl.thumbnail(n, if (large) "m" else "s", space).let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() } }
            }.getOrNull()?.also { Thumbs.cache.put(key, it) }
        }
    }
    return img
}

/**
 * A node's leading glyph, Drive's way: a folder is the plain folder glyph (in its own colour, or its emoji), a picture its
 * thumbnail in a small rounded square, anything else its kind's symbol on a tonal circle ([typeTone], [icon]). [size] is
 * 40 dp in a row, with the 24 dp symbol; [large] asks for the bigger thumbnail.
 */
@Composable
fun NodeGlyph(
    ctl: FilesHost, n: FilesNode, space: FilesSpace = FilesSpace.Own, size: Dp = 40.dp, large: Boolean = false,
    modifier: Modifier = Modifier.size(size), iconSize: Dp = if (size >= 40.dp) 24.dp else size * 0.6f,
) {
    val own = folderColor(n.color)
    val img = rememberNodeThumb(ctl, n, space, large)
    when {
        n.folder -> Box(modifier, contentAlignment = Alignment.Center) {
            if (n.emoji != null) Text(n.emoji, fontSize = (iconSize.value * 0.9f).sp)
            else Icon(Sym.Folder, null, tint = own ?: MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(iconSize))
        }
        img != null -> Image(img, null, contentScale = ContentScale.Crop, modifier = modifier.clip(MaterialTheme.shapes.small).fileThumbTransition(n))
        else -> {
            val tone = typeTone(n.kind)
            Box(modifier.clip(CircleShape).background(tone.container), contentAlignment = Alignment.Center) {
                Icon(n.kind.icon(), null, tint = tone.content, modifier = Modifier.size(iconSize))
            }
        }
    }
}

/** A search hit's passage with each match in bold. */
@Composable
fun SnippetText(snippet: String, modifier: Modifier = Modifier) {
    val p = MaterialTheme.colorScheme
    val text = buildAnnotatedString {
        for (part in FilesRules.snippetParts(snippet)) {
            if (part.hit) withStyle(SpanStyle(fontWeight = FontWeight.Bold, color = p.onSurface)) { append(part.text) } else append(part.text)
        }
    }
    Text(text, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = modifier)
}

fun dateOf(ms: Long): String = DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(ms))
fun dateTimeOf(ms: Long): String = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(ms))

@Composable
fun NameDialog(title: String, initial: String, confirm: String, selectStem: Boolean = false, folder: Boolean = true, onDismiss: () -> Unit, onDone: (String) -> Unit) {
    var text by remember { mutableStateOf(androidx.compose.ui.text.input.TextFieldValue(initial, if (selectStem) androidx.compose.ui.text.TextRange(0, FilesRules.stem(initial, folder).length) else androidx.compose.ui.text.TextRange(initial.length))) }
    val problem = if (text.text.isBlank()) null else FilesRules.problem(text.text)
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            OutlinedTextField(text, { text = it }, singleLine = true, isError = problem != null, supportingText = problem?.let { { Text(it) } }, modifier = Modifier.focusRequester(focus))
            LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
        },
        confirmButton = { TextButton(onClick = { onDone(FilesRules.clean(text.text)) }, enabled = text.text.isNotBlank() && problem == null) { Text(confirm) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(t("android.files.cancel", "Cancel")) } },
    )
}

/** A confirmation: a destructive one ([danger]) carries its icon and a confirm button in `error`. */
@Composable
fun ConfirmDialog(title: String, message: String, confirm: String, danger: Boolean = false, onDismiss: () -> Unit, onConfirm: () -> Unit) {
    val p = MaterialTheme.colorScheme
    AlertDialog(
        onDismissRequest = onDismiss,
        icon = if (danger) ({ Icon(Sym.DeleteForever, null) }) else null,
        title = { Text(title) },
        text = { Text(message) },
        confirmButton = { TextButton(onClick = { onConfirm(); onDismiss() }) { Text(confirm, color = if (danger) p.error else p.primary) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(t("android.files.cancel", "Cancel")) } },
        iconContentColor = p.error,
    )
}

/** Something small to say under a row's title: "12 kB · Dec 3, 2026". */
fun FilesNode.subtitle(): String = if (folder) dateOf(mtime) else "${FilesFormat.size(size)} · ${dateOf(mtime)}"

/** A row's tags: small tonal labels (the Details sheet edits them as input chips). */
@Composable
fun Chips(items: List<String>, modifier: Modifier = Modifier) {
    val p = MaterialTheme.colorScheme
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        for (c in items) Text(c, color = p.onSecondaryContainer, style = MaterialTheme.typography.labelSmall, maxLines = 1, modifier = Modifier.clip(MaterialTheme.shapes.small).background(p.secondaryContainer).padding(horizontal = 8.dp, vertical = 2.dp))
    }
}

/** What another OwnWing app does with a folder: a read-only one only reads here, Photos' Photos shows changes, another app's keeps its name and place (the web's `AppNote`). */
@Composable
fun AppNote(app: String, readonly: Boolean, modifier: Modifier = Modifier) {
    val p = MaterialTheme.colorScheme
    val (icon, lead, text) = when {
        readonly -> Triple(Sym.Lock, t("android.files.note.managed_lead", "Managed by its app."), t("android.files.note.managed", "Open and download these files here; the app keeps them in order, so they change only in the app."))
        app == "photos" -> Triple(Sym.PhotoLibrary, t("android.files.note.photos_lead", "The Photos library."), t("android.files.note.photos", "Changes here show in Photos too."))
        else -> Triple(Sym.Apps, t("android.files.note.app_lead", "An app's folder."), t("android.files.note.app", "Changes here show in its app too; the folder keeps its name and place."))
    }
    Row(modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).background(p.secondaryContainer).padding(horizontal = 16.dp, vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Icon(icon, null, tint = p.onSecondaryContainer, modifier = Modifier.size(20.dp))
        Text(buildAnnotatedString { withStyle(SpanStyle(fontWeight = FontWeight.SemiBold)) { append(lead) }; append(" $text") }, color = p.onSecondaryContainer, style = MaterialTheme.typography.bodyMedium)
    }
}

/** Files isn't open yet: "Opening your files…" while OwnWing ID hands over, or "Files can't open" with the server's sentence and Try again (the web's sign-in, waiting and error pages, natively). */
@Composable
fun ConnectPage(ctl: FilesController, error: String?, back: () -> Unit) {
    Column(Modifier.fillMaxSize()) {
        TopBar(t("android.files.title", "Files"), back)
        Column(Modifier.weight(1f).fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            if (error == null) {
                EmptyState(Sym.Folder, t("android.files.connect.opening", "Opening your files…"))
                LoadingState()
            } else {
                EmptyState(
                    Sym.Folder, t("android.files.connect.cant_open", "Files can't open"), error,
                    action = t("android.files.connect.try_again", "Try again") to { ctl.launch { ctl.app.connect(ModuleID.FILES) } },
                )
            }
        }
    }
}

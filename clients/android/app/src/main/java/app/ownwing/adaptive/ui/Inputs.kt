@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)

package app.ownwing.adaptive.ui

import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.InputChipDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.ownwing.adaptive.FieldRules
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Values
import app.ownwing.core.t
import app.ownwing.scan.DocumentScan
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

// --- secret (README § 4.12.1) ------------------------------------------------------------------

/**
 * `kind: "secret"`: masked, with an eye that shows it; no autocorrect, capitals or suggestions. Never written to the cache or
 * persisted, and emptied when its screen goes ([clear]); `autocomplete` is the password managers' hint (`ContentType`).
 */
@Composable
fun SecretField(label: String, value: String, placeholder: String?, error: String?, enabled: Boolean, autocomplete: String, host: ScreenHost, onChange: (String) -> Unit, clear: () -> Unit) {
    var shown by remember { mutableStateOf(false) }
    DisposableEffect(Unit) { onDispose { clear() } }
    OutlinedTextField(
        value = value, onValueChange = onChange,
        label = { Text(label) }, placeholder = placeholder?.let { { Text(it) } },
        isError = error != null, singleLine = true, enabled = enabled,
        visualTransformation = if (shown) VisualTransformation.None else PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false, capitalization = KeyboardCapitalization.None),
        trailingIcon = {
            val l = if (shown) t("android.ui.secret.hide", "Hide password") else t("android.ui.secret.show", "Show password")
            IconButton(onClick = { shown = !shown }) { Icon(AdaptiveIcons.of(if (shown) "eyeOff" else "eye"), l) }
        },
        modifier = Modifier.fillMaxWidth().trackTextFocus(host).semantics {
            // password managers fill and save it (README § 4.12.1)
            when (autocomplete) {
                "current-password" -> contentType = ContentType.Password
                "one-time-code" -> contentType = ContentType.SmsOtpCode
                "off" -> {}
                else -> contentType = ContentType.NewPassword
            }
        },
        shape = MaterialTheme.shapes.large,
    )
}

// --- tokens (README § 4.12.2) --------------------------------------------------------------------

/** A choice offered while typing or picked from a list: its value, label, a second line and an icon. */
class PickerOption(val value: Any?, val label: String, val subtitle: String? = null, val icon: String? = null)

/** The options of a `picker` or the suggestions of `tokens`: the static `options`/`suggestions`, or the items of `optionsFrom`'s source. */
fun pickerOptions(ctx: Ctx, b: Block, staticKey: String): List<PickerOption> {
    val from = b["optionsFrom"] as? Map<*, *>
    if (from != null) {
        val source = from["source"] as? String ?: return emptyList()
        val items = (ctx.scope["data"] as? Map<*, *>)?.get(source) as? List<*> ?: return emptyList()
        return items.mapIndexed { i, item ->
            val c = ctx.child("item" to item, "index" to i.toDouble())
            PickerOption(c.v(from["value"]), Values.str(c.v(from["label"])), from["subtitle"]?.let { c.v(it) }?.let { Values.str(it) }, c.v(from["icon"]) as? String)
        }
    }
    return (ctx.p(b, staticKey) as? List<*>)?.mapNotNull { o ->
        val m = o as? Map<*, *> ?: return@mapNotNull null
        PickerOption(m["value"], Values.str(m["label"]), null, m["icon"] as? String)
    } ?: emptyList()
}

/** `kind: "tokens"`: chips in a wrapping row and the text being typed; Enter, comma (space for email) makes a chip, Backspace in empty text removes the last. */
@Composable
fun TokensField(b: Block, ctx: Ctx, label: String, value: Any?, error: String?, enabled: Boolean, onChange: (List<String>) -> Unit) {
    val tokens = (value as? List<*>)?.filterIsInstance<String>() ?: emptyList()
    val kind = ctx.str(b, "tokenKind") ?: "text"
    val max = (ctx.num(b, "maxItems")?.toInt() ?: 100).coerceIn(1, 100)
    val placeholder = ctx.str(b, "placeholder")
    var text by remember { mutableStateOf("") }
    val suggestions = pickerOptions(ctx, b, "suggestions")
    val shown = if (text.isBlank()) emptyList() else suggestions.filter { FieldRules.matches(it.label, text) && Values.str(it.value) !in tokens }.take(6)
    val scheme = MaterialTheme.colorScheme
    fun commit(raw: String = text) { onChange(FieldRules.add(tokens, raw, max)); text = "" }
    Column(Modifier.fillMaxWidth()) {
      Column(Modifier.fillMaxWidth().border(1.dp, if (error != null) scheme.error else scheme.outline, MaterialTheme.shapes.large).padding(horizontal = 16.dp, vertical = 10.dp)) {
        Text(label, style = MaterialTheme.typography.bodySmall, color = if (error != null) scheme.error else scheme.onSurfaceVariant, modifier = Modifier.padding(bottom = 4.dp))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp), modifier = Modifier.fillMaxWidth()) {
            tokens.forEach { tk ->
                val bad = !FieldRules.tokenOk(kind, tk)
                InputChip(
                    selected = false, onClick = {}, enabled = enabled,
                    label = { Text(tk, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (bad) scheme.error else scheme.onSurface) },
                    trailingIcon = {
                        Icon(AdaptiveIcons.of("close"), t("android.ui.tokens.remove", "Remove {item}", mapOf("item" to tk)), Modifier.size(InputChipDefaults.IconSize).clickable { onChange(tokens - tk) })
                    },
                    border = InputChipDefaults.inputChipBorder(enabled = true, selected = false, borderColor = if (bad) scheme.error else scheme.outlineVariant),
                    modifier = Modifier.semantics { contentDescription = tk },
                )
            }
            if (tokens.size < max) androidx.compose.foundation.text.BasicTextField(
                value = text,
                onValueChange = { s ->
                    val i = s.indexOfFirst { FieldRules.ends(it, kind) }
                    if (i >= 0) { commit(s.substring(0, i)); val rest = s.substring(i + 1); text = rest } else text = s
                },
                enabled = enabled, singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = scheme.onSurface),
                cursorBrush = androidx.compose.ui.graphics.SolidColor(scheme.primary),
                keyboardOptions = KeyboardOptions(keyboardType = when (kind) { "email" -> KeyboardType.Email; "url" -> KeyboardType.Uri; else -> KeyboardType.Text }, imeAction = ImeAction.Done, autoCorrectEnabled = false),
                keyboardActions = KeyboardActions(onDone = { commit() }),
                decorationBox = { inner -> Box(Modifier.heightIn(min = 32.dp).widthIn(min = 200.dp), contentAlignment = Alignment.CenterStart) { if (text.isEmpty() && tokens.isEmpty() && placeholder != null) Text(placeholder, color = scheme.onSurfaceVariant, maxLines = 1, softWrap = false); inner() } },
                modifier = Modifier.onPreviewKeyEvent { e ->
                    if (e.type == KeyEventType.KeyDown && e.key == Key.Backspace && text.isEmpty() && tokens.isNotEmpty()) { onChange(tokens.dropLast(1)); true } else false
                },
            )
        }
      }
        for (s in shown) ListItem(
            headlineContent = { Text(s.label) },
            supportingContent = { Text(Values.str(s.value)) },
            modifier = Modifier.clickable { commit(Values.str(s.value)) },
        )
    }
}

// --- searchable pickers (README § 4.12.2) --------------------------------------------------------

/**
 * A picker with a search, over static options or an `optionsFrom` source: a full-screen list. With `search` the typed text is written to
 * that state path 300 ms after the last key and the server filters; else the options are filtered here (case and accents ignored).
 * The field shows the chosen option's label even when the current results no longer hold it.
 */
@Composable
fun SearchablePicker(b: Block, ctx: Ctx, label: String, value: Any?, error: String?, help: String?, onPick: (Any?) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val opts = pickerOptions(ctx, b, "options")
    val searchPath = ctx.str(b, "search")
    val from = b["optionsFrom"] as? Map<*, *>
    val source = from?.get("source") as? String
    val status = source?.let { (ctx.scope["status"] as? Map<*, *>)?.get(it) as? Map<*, *> }
    val loading = status?.get("loading") == true
    val more = status?.get("more") == true
    val labels = remember { HashMap<String, String>() }
    for (o in opts) labels[Values.json(o.value)] = o.label
    val current = labels[Values.json(value)]
    var open by remember { mutableStateOf(false) }
    var query by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    LaunchedEffect(query, open) { if (open && searchPath != null) { delay(300); ctx.model.state.set(searchPath, query) } }
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
        // a read-only field that opens the full-screen search: the transparent layer over it takes the tap
        Box {
            OutlinedTextField(
                value = current ?: "", onValueChange = {}, readOnly = true, singleLine = true,
                label = { Text(label) }, placeholder = ctx.str(b, "placeholder")?.let { { Text(it) } },
                isError = error != null, shape = MaterialTheme.shapes.large,
                trailingIcon = { Icon(AdaptiveIcons.of("search"), null) },
                modifier = Modifier.fillMaxWidth(),
            )
            Box(Modifier.matchParentSize().clickable { query = ""; open = true }.semantics { contentDescription = label + (current?.let { ", $it" } ?: "") })
        }
        if (error != null) Text(error, color = scheme.error, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 4.dp, top = 4.dp))
        else if (help != null) Text(help, color = scheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 4.dp, top = 4.dp))
    }
    if (open) Dialog(onDismissRequest = { open = false }, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        androidx.compose.material3.Surface(Modifier.fillMaxSize(), color = scheme.surface) {
            Column(Modifier.fillMaxSize().safeDrawingPadding()) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp)) {
                    IconButton(onClick = { open = false }) { Icon(AdaptiveIcons.of("close"), t("android.adaptive.cancel", "Cancel")) }
                    val focus = remember { FocusRequester() }
                    app.ownwing.ui.OwnWingSearchBar(query, { query = it }, t("android.adaptive.search", "Search"), Modifier.weight(1f).focusRequester(focus))
                    LaunchedEffect(Unit) { focus.requestFocus() }
                }
                val shown = if (searchPath != null) opts else opts.filter { FieldRules.matches(it.label, query) }
                val state = rememberLazyListState()
                LazyColumn(Modifier.fillMaxSize(), state = state) {
                    itemsIndexed(shown) { i, o ->
                        ListItem(
                            headlineContent = { Text(o.label) },
                            supportingContent = o.subtitle?.takeIf { it.isNotEmpty() }?.let { { Text(it) } },
                            leadingContent = o.icon?.let { { Icon(AdaptiveIcons.of(it), null) } },
                            trailingContent = if (Values.equal(o.value, value)) ({ Icon(AdaptiveIcons.of("check"), null, tint = scheme.primary) }) else null,
                            modifier = Modifier.clickable { onPick(o.value); open = false },
                        )
                        if (i == shown.lastIndex && more && source != null) LaunchedEffect(shown.size) { ctx.host.launch { ctx.host.more(source) } }
                    }
                    if (loading) item { app.ownwing.ui.LoadingState() }
                }
            }
        }
    }
}

// --- photo: the camera and the document scanner (README § 4.12.3) ----------------------------------

/**
 * `kind: "photo"`: `source` any (a menu), `camera` or `library`; `scan: true` the document scanner. No Google scanner (it needs Play
 * services): the phone's camera takes each page, the paper is found and straightened, the pages joined (`app.ownwing.scan`).
 * The camera needs no permission (`TakePicture`); the `capture` action opens it through [ScreenHostImpl.registerCapture].
 */
@Composable
fun PhotoField(b: Block, ctx: Ctx, label: String, value: Any?, error: String?, onPick: (List<Any?>) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val context = LocalContext.current
    val multiple = ctx.bool(b, "multiple")
    val source = ctx.str(b, "source") ?: "any"
    val scan = ctx.bool(b, "scan")
    val pdf = (ctx.str(b, "scanFormat") ?: "pdf") != "jpeg"
    val picked = (value as? List<*>) ?: emptyList<Any?>()
    val dir = remember { File(context.cacheDir, "adaptive-capture").also { it.mkdirs() } }
    val scope = rememberCoroutineScope()
    var shot by remember { mutableStateOf<File?>(null) }
    val pages = remember { mutableStateListOf<File>() }
    var asking by remember { mutableStateOf(false) }
    var working by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    var menu by remember { mutableStateOf(false) }
    fun stamp() = SimpleDateFormat("yyyy-MM-dd HH.mm", Locale.US).format(Date())
    fun uriFor(f: File) = androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", f)
    fun describe(f: File, name: String, type: String) = linkedMapOf<String, Any?>("name" to name, "size" to f.length().toDouble(), "type" to type, "uri" to uriFor(f).toString())
    fun describeUris(uris: List<android.net.Uri>) = uris.map { u ->
        var name = u.lastPathSegment ?: "file"; var size = 0.0
        context.contentResolver.query(u, null, null, null, null)?.use { c ->
            if (c.moveToFirst()) {
                c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME).takeIf { it >= 0 }?.let { name = c.getString(it) }
                c.getColumnIndex(android.provider.OpenableColumns.SIZE).takeIf { it >= 0 }?.let { size = c.getLong(it).toDouble() }
            }
        }
        linkedMapOf<String, Any?>("name" to name, "size" to size, "type" to (context.contentResolver.getType(u) ?: "application/octet-stream"), "uri" to u.toString())
    }
    fun finishScan() {
        val photos = pages.toList(); pages.clear(); asking = false; working = true
        scope.launch {
            val out = withContext(Dispatchers.Default) { DocumentScan.pages(photos, dir, "Scan " + stamp(), pdf) }
            photos.forEach { it.delete() }
            working = false
            onPick(out.map { describe(it, it.name, if (it.name.endsWith(".pdf")) "application/pdf" else "image/jpeg") })
        }
    }
    val hasRegistry = LocalActivityResultRegistryOwner.current != null
    var takePhoto: (() -> Unit)? = null
    var chooseLibrary: (() -> Unit)? = null
    if (hasRegistry) {
        val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
            val f = shot; shot = null
            if (f != null) {
                if (ok && f.length() > 0) { if (scan) { pages.add(f); asking = true } else onPick(listOf(describe(f, "Photo ${stamp()}.jpg", "image/jpeg"))) } else f.delete()
            }
        }
        val library = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia()) { if (it.isNotEmpty()) onPick(if (multiple) picked + describeUris(it) else describeUris(it.take(1))) }
        takePhoto = {
            val f = File(dir, "page-${System.nanoTime()}.jpg"); shot = f
            try { camera.launch(uriFor(f)) } catch (_: android.content.ActivityNotFoundException) { shot = null; problem = t("android.ui.photo.no_camera", "No camera is available here. You can choose from your photos instead.") }
        }
        chooseLibrary = { library.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }
    }
    // the `capture` action opens the camera, the scanner or the library as if the person had chosen it
    val form = ctx.inForm
    val keys = listOfNotNull(ctx.str(b, "bind"), if (form?.id != null && ctx.str(b, "name") != null) form.id + "." + ctx.str(b, "name") else null)
    val start: () -> Unit = { when { scan || source == "camera" -> takePhoto?.invoke(); source == "library" -> chooseLibrary?.invoke(); else -> menu = true } }
    val latestStart by androidx.compose.runtime.rememberUpdatedState(start)
    val h = ctx.host as? ScreenHostImpl
    DisposableEffect(keys, h) { keys.forEach { k -> h?.registerCapture(k) { latestStart() } }; onDispose { keys.forEach { h?.unregisterCapture(it) } } }

    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(label, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
            Box {
                TextButton(onClick = start, enabled = !working && (takePhoto != null || chooseLibrary != null)) {
                    Icon(AdaptiveIcons.of(if (scan || source == "camera") "camera" else "photo"), null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp))
                    Text(when { scan -> t("android.ui.photo.scan", "Scan"); source == "camera" -> t("android.ui.photo.take", "Take photo"); source == "library" -> t("android.adaptive.choose_photo", "Choose photos"); else -> t("android.ui.photo.add", "Add photo") })
                }
                DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                    DropdownMenuItem(text = { Text(t("android.ui.photo.take", "Take photo")) }, leadingIcon = { Icon(AdaptiveIcons.of("camera"), null) }, onClick = { menu = false; takePhoto?.invoke() })
                    DropdownMenuItem(text = { Text(t("android.ui.photo.library", "Choose from library")) }, leadingIcon = { Icon(AdaptiveIcons.of("photo"), null) }, onClick = { menu = false; chooseLibrary?.invoke() })
                }
            }
        }
        if (working) Row(verticalAlignment = Alignment.CenterVertically) { androidx.compose.material3.LoadingIndicator(Modifier.size(24.dp)); Spacer(Modifier.width(8.dp)); Text(t("android.ui.photo.scanning", "Preparing the scan…"), color = scheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium) }
        for (f in picked) Text((f as? Map<*, *>)?.get("name")?.toString() ?: "", color = scheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        problem?.let { pr -> Text(pr, color = scheme.error, style = MaterialTheme.typography.bodySmall); if (chooseLibrary != null) TextButton(onClick = { problem = null; chooseLibrary?.invoke() }) { Text(t("android.ui.photo.library", "Choose from library")) } }
        if (error != null) Text(error, color = scheme.error, style = MaterialTheme.typography.bodySmall)
    }
    if (asking) AlertDialog(
        onDismissRequest = { pages.forEach { it.delete() }; pages.clear(); asking = false },
        title = { Text(t("android.ui.photo.pages", "{n, plural, one {# page scanned} other {# pages scanned}}", mapOf("n" to pages.size))) },
        text = { Text(t("android.ui.photo.more", "Scan another page, or finish.")) },
        confirmButton = { TextButton(onClick = { finishScan() }) { Text(t("android.ui.photo.done", "Done")) } },
        dismissButton = { Row { TextButton(onClick = { asking = false; takePhoto?.invoke() }) { Text(t("android.ui.photo.another", "Add a page")) }; TextButton(onClick = { pages.forEach { it.delete() }; pages.clear(); asking = false }) { Text(t("android.adaptive.cancel", "Cancel")) } } },
    )
}

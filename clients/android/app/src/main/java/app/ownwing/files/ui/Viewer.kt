package app.ownwing.files.ui

import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.LoadingIndicator
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.style.TextOverflow

import androidx.compose.material3.MaterialTheme
import android.graphics.BitmapFactory
import android.graphics.pdf.PdfRenderer
import android.media.MediaPlayer
import android.os.ParcelFileDescriptor
import android.widget.MediaController
import android.widget.VideoView
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.viewinterop.AndroidView
import app.ownwing.app.sentence
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.files.FilesFormat
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesOfficeBlock
import app.ownwing.files.FilesOfficePreview
import app.ownwing.files.FilesPreview
import app.ownwing.files.FilesSpace
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.ModuleLook
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File

/**
 * The viewer, edge to edge on black: swipe between the files of a folder; pictures, video, audio, PDF, text and
 * the light Office preview drawn natively. A scrim under the status bar holds the back arrow and the name; a
 * vibrant floating toolbar holds Star, Details, Send, Download and More. [pane] draws it beside the list (840 dp up).
 */
@Composable
fun ViewerScreen(ctl: FilesController, items: List<FilesNode>, start: Int, space: FilesSpace, role: String, pane: Boolean = false, close: () -> Unit) {
    val pager = rememberPagerState(initialPage = start.coerceIn(0, (items.size - 1).coerceAtLeast(0))) { items.size }
    var zoomed by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf(false) }
    BackHandler { if (editing) editing = false else close() }
    val node = items.getOrNull(pager.currentPage) ?: return close()
    LaunchedEffect(node.id) { if (space.own) ctl.api.opened(node.id); zoomed = false; editing = false }
    // black behind the bars: light status and navigation icons while the viewer is open
    if (!pane) app.ownwing.ui.SystemBarIcons(darkIcons = false)
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        HorizontalPager(pager, Modifier.fillMaxSize(), userScrollEnabled = !zoomed && !editing, beyondViewportPageCount = 0, key = { items[it].id }) { page ->
            val n = items[page]
            val edge = n.preview == FilesPreview.IMAGE || n.preview == FilesPreview.VIDEO
            Box(Modifier.fillMaxSize().let { if (edge) it else it.statusBarsPadding().navigationBarsPadding().padding(top = 64.dp, bottom = 96.dp) }) {
                when (n.preview) {
                    FilesPreview.IMAGE -> ZoomableImage(ctl, n, space, onZoom = { zoomed = it })
                    FilesPreview.VIDEO -> VideoPage(ctl, n, space)
                    FilesPreview.AUDIO -> AudioPage(ctl, n, space)
                    FilesPreview.PDF -> PdfPage(ctl, n, space)
                    FilesPreview.TEXT -> TextPage(ctl, n, space, editing && page == pager.currentPage, role != "viewer") { editing = it }
                    FilesPreview.OFFICE -> OfficePage(ctl, n, space)
                    FilesPreview.NONE -> NoPreview(ctl, n, space)
                }
            }
        }
        ViewerChrome(
            node.name, if (items.size > 1) "${pager.currentPage + 1} / ${items.size}" else null, node.starred, space.own, editing,
            onBack = close, onStar = { ctl.star(listOf(node), !node.starred) }, onDetails = { ctl.sheet = FilesSheet.Details(node, space) },
            onSend = { ctl.shareFile(node, space) }, onDownload = { ctl.createDoc(listOf(node), space) },
        ) { dismiss ->
            if (node.editable && role != "viewer" && node.preview == FilesPreview.TEXT) MenuItem(t("android.files.viewer.edit", "Edit"), Sym.Edit) { dismiss(); editing = true }
            MenuItem(t("android.files.viewer.open_with", "Open with…"), Sym.OpenInNew) { dismiss(); ctl.openWith(node, space) }
        }
    }
}

/**
 * The viewer's own controls over the picture: a scrim under the status bar with the back arrow, the name and
 * "3 / 12", and a vibrant floating toolbar at the bottom (Star, Details, Send, Download, More with [menu]).
 */
@Composable
fun BoxScope.ViewerChrome(
    name: String, counter: String?, starred: Boolean, canStar: Boolean, editing: Boolean,
    onBack: () -> Unit, onStar: () -> Unit, onDetails: () -> Unit, onSend: () -> Unit, onDownload: () -> Unit,
    menu: @Composable androidx.compose.foundation.layout.ColumnScope.(dismiss: () -> Unit) -> Unit,
) {
    var more by remember { mutableStateOf(false) }
    val onDark = Color.White
    Row(
        Modifier.align(Alignment.TopCenter).fillMaxWidth().background(Brush.verticalGradient(listOf(Color(0xB3000000), Color.Transparent))).statusBarsPadding().padding(start = 4.dp, end = 16.dp, top = 4.dp, bottom = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(onClick = onBack) { Icon(Sym.ArrowBack, t("android.files.back", "Back"), tint = onDark) }
        Column(Modifier.weight(1f)) {
            Text(name, color = onDark, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (counter != null) Text(counter, color = onDark.copy(alpha = 0.72f), style = MaterialTheme.typography.labelMedium)
        }
    }
    if (!editing) Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().navigationBarsPadding().padding(bottom = 16.dp), contentAlignment = Alignment.Center) {
        HorizontalFloatingToolbar(expanded = true, colors = FloatingToolbarDefaults.vibrantFloatingToolbarColors()) {
            if (canStar) IconButton(onClick = onStar) { Icon(if (starred) Sym.StarFill else Sym.Star, t("android.files.menu.star", "Star")) }
            IconButton(onClick = onDetails) { Icon(Sym.Info, t("android.files.menu.details", "Details")) }
            IconButton(onClick = onSend) { Icon(Sym.Share, t("android.files.menu.share_file", "Send to another app")) }
            IconButton(onClick = onDownload) { Icon(Sym.Download, t("android.files.menu.download", "Download")) }
            Box {
                IconButton(onClick = { more = true }) { Icon(Sym.MoreVert, t("android.files.more", "More")) }
                DropdownMenu(more, { more = false }) { menu { more = false } }
            }
        }
    }
}

@Composable
private fun Centered(content: @Composable () -> Unit) = Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { content() }

@Composable
private fun <T> loadWith(key: Any, ctl: FilesController, load: suspend () -> T): Loaded<T> = rememberLoadOnce(ctl, key, load)

/** Like [rememberLoad], but not again when the server's changes move (a viewer holds what it opened). */
@Composable
private fun <T> rememberLoadOnce(ctl: FilesController, key: Any, load: suspend () -> T): Loaded<T> {
    var value by remember(key) { mutableStateOf<T?>(null) }
    var error by remember(key) { mutableStateOf<String?>(null) }
    var loading by remember(key) { mutableStateOf(true) }
    LaunchedEffect(key) {
        try { value = load() } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence; if (e is app.ownwing.core.ApiError.Unauthorized) ctl.app.handleUnauthorized(ModuleID.FILES) }
        loading = false
    }
    return Loaded(value, error, loading)
}

@Composable
private fun ZoomableImage(ctl: FilesController, n: FilesNode, space: FilesSpace, onZoom: (Boolean) -> Unit) {
    val state = loadWith("img:${space.key}:${n.id}:${n.ver}", ctl) {
        withContext(Dispatchers.Default) {
            val bytes = if (n.thumb) ctl.api.thumb(n, "l", space) else ctl.api.file(n, space)
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap() ?: throw IllegalStateException(t("android.files.cant_show", "This file can't be shown here."))
        }
    }
    var scale by remember { mutableFloatStateOf(1f) }
    var ox by remember { mutableFloatStateOf(0f) }
    var oy by remember { mutableFloatStateOf(0f) }
    val img = state.value
    // the box is the transition's target: it is there from the first frame, while the picture still loads
    Box(Modifier.fillMaxSize().viewerThumbTransition(n)) { when {
        img != null -> Image(
            img, n.name, contentScale = ContentScale.Fit,
            modifier = Modifier.fillMaxSize().testTag("files.preview.image")
                .pointerInput(Unit) {
                    detectTransformGestures { _, pan, zoom, _ ->
                        scale = (scale * zoom).coerceIn(1f, 8f)
                        if (scale > 1f) { ox += pan.x; oy += pan.y } else { ox = 0f; oy = 0f }
                        onZoom(scale > 1.02f)
                    }
                }
                .graphicsLayer { scaleX = scale; scaleY = scale; translationX = ox; translationY = oy },
        )
        state.error != null -> ErrorBanner(state.error, Modifier.padding(16.dp))
        else -> Centered { LoadingIndicator() }
    } }
}

@Composable
private fun VideoPage(ctl: FilesController, n: FilesNode, space: FilesSpace) {
    val uri = remember(n.id, n.ver) { android.net.Uri.parse(ctl.api.client.url(ctl.api.filePath(n, space), mapOf("v" to n.ver)).toString()) }
    val headers = ctl.api.client.authHeaders()
    AndroidView(factory = { c ->
        VideoView(c).apply {
            setMediaController(MediaController(c).also { it.setAnchorView(this) })
            setVideoURI(uri, headers)
            setOnPreparedListener { it.isLooping = false; start() }
        }
    }, modifier = Modifier.fillMaxSize().testTag("files.preview.video"), onRelease = { it.stopPlayback() })
}

@Composable
private fun AudioPage(ctl: FilesController, n: FilesNode, space: FilesSpace) {
    val p = MaterialTheme.colorScheme
    val context = androidx.compose.ui.platform.LocalContext.current
    val player = remember(n.id, n.ver) { MediaPlayer() }
    var ready by remember(player) { mutableStateOf(false) }
    var playing by remember(player) { mutableStateOf(false) }
    var pos by remember(player) { mutableFloatStateOf(0f) }
    var error by remember(player) { mutableStateOf<String?>(null) }
    LaunchedEffect(player) {
        try {
            val uri = android.net.Uri.parse(ctl.api.client.url(ctl.api.filePath(n, space), mapOf("v" to n.ver)).toString())
            withContext(Dispatchers.IO) { player.setDataSource(context, uri, ctl.api.client.authHeaders()); player.prepare() }
            ready = true
        } catch (e: Exception) { error = e.sentence }
    }
    LaunchedEffect(playing) { while (playing) { pos = player.currentPosition.toFloat(); kotlinx.coroutines.delay(300); if (!player.isPlaying) playing = false } }
    DisposableEffect(player) { onDispose { runCatching { player.release() } } }
    Column(Modifier.fillMaxSize().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        Icon(n.kind.icon(), null, tint = Color.White, modifier = Modifier.size(96.dp))
        error?.let { ErrorBanner(it, Modifier.padding(top = 16.dp)) }
        if (ready) {
            Slider(pos, { pos = it; player.seekTo(it.toInt()) }, valueRange = 0f..player.duration.toFloat().coerceAtLeast(1f), modifier = Modifier.padding(top = 24.dp))
            IconButton(onClick = { if (player.isPlaying) { player.pause(); playing = false } else { player.start(); playing = true } }, modifier = Modifier.size(64.dp)) {
                Icon(if (playing) Sym.Pause else Sym.PlayArrow, null, tint = Color.White, modifier = Modifier.size(48.dp))
            }
        } else if (error == null) LoadingIndicator(Modifier.padding(top = 24.dp))
        Text(n.name, color = p.outline, fontSize = 13.sp)
    }
}

@Composable
private fun PdfPage(ctl: FilesController, n: FilesNode, space: FilesSpace) {
    val file = loadWith("pdf:${space.key}:${n.id}:${n.ver}", ctl) { ctl.local(n, space) }
    val f = file.value
    if (f == null) { if (file.error != null) ErrorBanner(file.error, Modifier.padding(16.dp)) else Centered { LoadingIndicator() }; return }
    val mutex = remember { Mutex() }
    val renderer = remember(f) { PdfRenderer(ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)) }
    DisposableEffect(renderer) { onDispose { runCatching { renderer.close() } } }
    LazyColumn(Modifier.fillMaxSize().testTag("files.preview.pdf"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(renderer.pageCount) { i ->
            var bmp by remember(i) { mutableStateOf<ImageBitmap?>(null) }
            LaunchedEffect(i) {
                bmp = withContext(Dispatchers.Default) {
                    mutex.withLock {
                        renderer.openPage(i).use { page ->
                            val w = 1400
                            val h = (w.toFloat() * page.height / page.width).toInt()
                            val b = android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.ARGB_8888).also { it.eraseColor(android.graphics.Color.WHITE) }
                            page.render(b, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                            b.asImageBitmap()
                        }
                    }
                }
            }
            val shown = bmp
            if (shown != null) Image(shown, null, contentScale = ContentScale.FillWidth, modifier = Modifier.fillMaxWidth())
            else Box(Modifier.fillMaxWidth().size(300.dp), contentAlignment = Alignment.Center) { LoadingIndicator() }
        }
    }
}

/** Text, Markdown and code; edited in place (a version is kept; a change made elsewhere meanwhile is refused). */
@Composable
private fun TextPage(ctl: FilesController, n: FilesNode, space: FilesSpace, editing: Boolean, canEdit: Boolean, setEditing: (Boolean) -> Unit) {
    val p = MaterialTheme.colorScheme
    val state = loadWith("txt:${space.key}:${n.id}:${n.ver}", ctl) { String(if (n.size <= TEXT_EDIT_LIMIT) ctl.api.file(n, space) else ctl.api.head(n, TEXT_VIEW_LIMIT, space), Charsets.UTF_8) }
    val text = state.value
    var draft by remember(text, editing) { mutableStateOf(text ?: "") }
    when {
        text == null -> if (state.error != null) ErrorBanner(state.error, Modifier.padding(16.dp)) else Centered { LoadingIndicator() }
        editing -> Column(Modifier.fillMaxSize().padding(8.dp)) {
            androidx.compose.foundation.text.BasicTextField(draft, { draft = it }, textStyle = androidx.compose.ui.text.TextStyle(color = p.onSurface, fontFamily = FontFamily.Monospace, fontSize = 13.sp), cursorBrush = androidx.compose.ui.graphics.SolidColor(p.primary),
                modifier = Modifier.weight(1f).fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(p.surfaceContainer).padding(12.dp).testTag("files.editor"))
            Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = { setEditing(false) }) { Text(t("android.files.cancel", "Cancel")) }
                Button(onClick = { ctl.launch { ctl.api.saveContent(n.id, draft, n.ver); ctl.changed++; setEditing(false); ctl.say(t("android.files.toast.saved_text", "Saved")) } }) { Text(t("android.files.sheet.save", "Save")) }
            }
        }
        else -> SelectionContainer(Modifier.fillMaxSize().padding(8.dp).clip(RoundedCornerShape(14.dp)).background(p.surfaceContainer).verticalScroll(rememberScrollState()).padding(14.dp)) {
            Text(text + if (n.size > TEXT_EDIT_LIMIT) "\n…" else "", color = p.onSurface, fontFamily = FontFamily.Monospace, fontSize = 13.sp, modifier = Modifier.testTag("files.preview.text"))
        }
    }
}

private const val TEXT_VIEW_LIMIT = 256 * 1024
private const val TEXT_EDIT_LIMIT = 5_000_000L

@Composable
private fun OfficePage(ctl: FilesController, n: FilesNode, space: FilesSpace) {
    val state = loadWith("office:${space.key}:${n.id}:${n.ver}", ctl) { ctl.api.officePreview(n.id, space) }
    val prev = state.value
    when {
        prev == null -> if (state.error != null) Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) { ErrorBanner(state.error); OutlinedButton(onClick = { ctl.openWith(n, space) }) { Text(t("android.files.viewer.open_with", "Open with…")) } } else Centered { LoadingIndicator() }
        else -> OfficeBody(ctl, prev)
    }
}

@Composable
private fun OfficeBody(ctl: FilesController, prev: FilesOfficePreview) {
    val p = MaterialTheme.colorScheme
    Column(Modifier.fillMaxSize().padding(8.dp).clip(RoundedCornerShape(14.dp)).background(p.surfaceContainer)) {
        when (prev.kind) {
            "sheet" -> SheetView(prev)
            "slides" -> LazyColumn(Modifier.fillMaxSize().padding(12.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                items(prev.slides) { s ->
                    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(p.surfaceContainerHigh).padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("${s.n}", color = p.outline, fontSize = 12.sp)
                        s.title?.let { Text(it, color = p.onSurface, fontSize = 20.sp, fontWeight = FontWeight.Bold) }
                        s.blocks.forEach { OfficeBlockView(it) }
                        s.images.forEach { im -> SlideImage(ctl, im.url) }
                    }
                }
            }
            else -> LazyColumn(Modifier.fillMaxSize().padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(prev.blocks) { OfficeBlockView(it) }
                if (prev.truncated) item { Text(t("android.files.office.truncated", "The preview shows the start of the document."), color = p.onSurfaceVariant, fontSize = 12.sp) }
            }
        }
    }
}

@Composable
private fun OfficeBlockView(b: FilesOfficeBlock) {
    val p = MaterialTheme.colorScheme
    when (b.type) {
        "heading" -> Text(b.text, color = p.onSurface, fontSize = when (b.level) { 1 -> 24.sp; 2 -> 20.sp; else -> 17.sp }, fontWeight = FontWeight.Bold)
        "item" -> Text("${"    ".repeat(b.level)}${if (b.ordered) "–" else "•"} ${b.text}", color = p.onSurface, fontSize = 15.sp)
        "table" -> Column(Modifier.horizontalScroll(rememberScrollState())) {
            b.rows.forEachIndexed { r, row ->
                Row { row.forEach { c -> Text(c, color = p.onSurface, fontSize = 13.sp, fontWeight = if (r == 0) FontWeight.Bold else FontWeight.Normal, modifier = Modifier.size(width = 110.dp, height = 30.dp).padding(4.dp), maxLines = 1) } }
            }
        }
        else -> Text(androidx.compose.ui.text.buildAnnotatedString {
            for (r in b.runs) withStyle(androidx.compose.ui.text.SpanStyle(fontWeight = if (r.bold) FontWeight.Bold else null, fontStyle = if (r.italic) androidx.compose.ui.text.font.FontStyle.Italic else null)) { append(r.text) }
        }, color = p.onSurface, fontSize = 15.sp)
    }
}

@Composable
private fun SheetView(prev: FilesOfficePreview) {
    val p = MaterialTheme.colorScheme
    var tab by remember { mutableStateOf(0) }
    val sheet = prev.sheets.getOrNull(tab)
    Row(Modifier.horizontalScroll(rememberScrollState()).padding(8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        prev.sheets.forEachIndexed { i, s -> FilterChip(tab == i, { tab = i }, { Text(s.name, fontSize = 13.sp) }) }
    }
    if (sheet != null) Column(Modifier.fillMaxSize().horizontalScroll(rememberScrollState()).verticalScroll(rememberScrollState())) {
        sheet.rows.forEachIndexed { r, row ->
            Row(Modifier.background(if (r % 2 == 0) p.surfaceContainer else p.surfaceContainerHigh)) {
                row.forEach { c -> Text(c, color = p.onSurface, fontSize = 13.sp, maxLines = 1, modifier = Modifier.size(width = 120.dp, height = 30.dp).padding(horizontal = 6.dp, vertical = 5.dp)) }
            }
        }
        if (sheet.totalRows > sheet.rows.size) Text(t("android.files.office.rows", "{shown} of {total} rows", mapOf("shown" to sheet.rows.size, "total" to sheet.totalRows)), color = p.onSurfaceVariant, fontSize = 12.sp, modifier = Modifier.padding(8.dp))
    }
}

@Composable
private fun SlideImage(ctl: FilesController, url: String) {
    val state = loadWith("slide:$url", ctl) { withContext(Dispatchers.Default) { ctl.api.previewMedia(url.substringAfter("://").let { if (url.contains("://")) "/" + it.substringAfter('/') else url }).let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() } } }
    state.value?.let { Image(it, null, contentScale = ContentScale.FillWidth, modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp))) }
}

@Composable
private fun NoPreview(ctl: FilesController, n: FilesNode, space: FilesSpace) {
    Column(Modifier.fillMaxSize().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically)) {
        Icon(n.kind.icon(), null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(72.dp))
        Text(n.name, color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
        Text("${FilesFormat.size(n.size)} · ${dateOf(n.mtime)}", color = Color(0xB3FFFFFF), fontSize = 14.sp)
        Button(onClick = { ctl.openWith(n, space) }) { Text(t("android.files.viewer.open_with", "Open with…")) }
        TextButton(onClick = { ctl.createDoc(listOf(n), space) }) { Text(t("android.files.menu.download", "Download")) }
    }
}

@file:OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)

package app.ownwing.adaptive.ui

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.pdf.PdfDocument
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.print.PageRange
import android.print.PrintAttributes
import android.print.PrintDocumentAdapter
import android.print.PrintDocumentInfo
import android.print.PrintManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.doc.PdfFile
import app.ownwing.adaptive.net.NotReachable
import app.ownwing.adaptive.net.Paths
import app.ownwing.core.t
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.util.UUID

private const val MAX_PDF = 25L * 1024 * 1024
private const val MAX_IMAGE = 10L * 1024 * 1024

private sealed interface DocState {
    data object Loading : DocState
    class Error(val reason: String?) : DocState
    class Pdf(val pdf: PdfFile) : DocState
    class Img(val bmp: Bitmap, val file: File, val mime: String) : DocState
    /** Paparazzi and previews: no PdfRenderer (it is native), so the chrome with blank pages. */
    data object Plate : DocState
}

private fun fileName(title: String, ext: String): String {
    val base = title.replace(Regex("[\\\\/:*?\"<>|\\u0000-\\u001f]"), "_").trim().ifEmpty { "document" }.take(80)
    return "$base.$ext"
}

/** A document's `src`: a path (`GET`) or, from revision 3, a request `{path, method, body}` with its body evaluated. */
private class DocRequest(val path: String, val method: String, val body: Any?) {
    val valid: Boolean get() = path.isNotEmpty() && Paths.valid(path) && method in setOf("GET", "POST", "PUT", "PATCH")
    val key: String get() = "$method $path " + app.ownwing.adaptive.doc.JsonValues.stringify(body)
}

private fun docRequest(v: Any?): DocRequest? = when (v) {
    is String -> DocRequest(v, "GET", null)
    is Map<*, *> -> (v["path"] as? String)?.let { DocRequest(it, ((v["method"] as? String) ?: "GET").uppercase(), v["body"]) }
    else -> null
}

private suspend fun loadDocument(ctx: Ctx, req: DocRequest, headers: Map<String, String>, kind: String, title: String, cache: File): DocState = withContext(Dispatchers.IO) {
    try {
        val pdf = kind == "pdf"
        val a = ctx.host.transport.file(req.path, if (pdf) "application/pdf" else "image/*", if (pdf) MAX_PDF else MAX_IMAGE, req.method, req.body, headers)
        val type = a.contentType.substringBefore(';').trim().lowercase()
        if (a.tooLarge) return@withContext DocState.Error(t("android.adaptive.doc_too_large", "Too large (limit {mb} MB)", mapOf("mb" to (if (pdf) "25" else "10"))))
        if (a.status !in 200..299) return@withContext DocState.Error(null)
        val dir = File(File(cache, "adaptive-docs"), UUID.randomUUID().toString())
        if (pdf) {
            if (type != "application/pdf") return@withContext DocState.Error(null)
            try { DocState.Pdf(PdfFile.open(dir, fileName(title, "pdf"), a.body)) }
            catch (e: PdfFile.Companion.Failed) {
                DocState.Error(when (e.why) {
                    PdfFile.Companion.Failure.Password -> t("android.adaptive.doc_password", "Password-protected documents can't be shown")
                    else -> null
                })
            }
        } else {
            val ext = when (type) { "image/png" -> "png"; "image/jpeg" -> "jpg"; "image/gif" -> "gif"; "image/webp" -> "webp"; else -> return@withContext DocState.Error(null) }
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(a.body, 0, a.body.size, o)
            var sample = 1
            while (o.outWidth / sample > 4096 || o.outHeight / sample > 4096) sample *= 2
            val bmp = BitmapFactory.decodeByteArray(a.body, 0, a.body.size, BitmapFactory.Options().apply { inSampleSize = sample }) ?: return@withContext DocState.Error(null)
            dir.mkdirs()
            val f = File(dir, fileName(title, ext)); f.writeBytes(a.body)
            DocState.Img(bmp, f, type)
        }
    } catch (e: NotReachable) {
        DocState.Error(t("android.adaptive.doc_offline", "You're offline"))
    } catch (e: Throwable) {
        DocState.Error(null)
    }
}

private fun toolbarFlags(ctx: Ctx, b: Block): Map<String, Boolean>? {
    val v = if (b.has("toolbar")) ctx.p(b, "toolbar") else null
    if (v == false) return null
    val m = v as? Map<*, *>
    fun f(k: String) = if (m == null || !m.containsKey(k)) true else app.ownwing.adaptive.expr.Values.truthy(ctx.v(m[k]))
    return mapOf("zoom" to f("zoom"), "pages" to f("pages"), "download" to f("download"), "share" to f("share"), "print" to f("print"))
}

/** `document` (README § 4.8): a PDF or an image inside the page, fetched with the module's token. */
@Composable
fun DocumentBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val kind = ctx.str(b, "kind")
    val request = docRequest(ctx.p(b, "src"))
    val src = request?.path
    val title = ctx.str(b, "title") ?: ""
    val label = ((b["a11y"] as? Map<*, *>)?.get("label"))?.let { ctx.v(it) as? String } ?: title
    val heightProp = ctx.p(b, "height")
    val fixed = heightProp is Double || heightProp == "fill"
    val bar = toolbarFlags(ctx, b)
    val context = LocalContext.current
    val preview = isPreview()
    var attempt by remember { mutableIntStateOf(0) }
    var near by remember(src) { mutableStateOf(preview) }
    val screenH = LocalConfiguration.current.screenHeightDp * LocalDensity.current.density
    var state by remember(attempt) { mutableStateOf<DocState>(DocState.Loading) }
    val valid = request != null && request.valid && (kind == "pdf" || kind == "image")
    val stepUp = ctx.bool(b, "stepUp")
    val reason = ctx.str(b, "reason") ?: ""
    // fetched when the block first comes near the screen; a changed `src` is fetched 250 ms after its last change, the old pages stay until the new ones arrive
    LaunchedEffect(request?.key, kind, attempt, near, valid) {
        if (!near || !valid) return@LaunchedEffect
        if (state !is DocState.Loading) kotlinx.coroutines.delay(250)
        if (preview) { state = DocState.Plate; return@LaunchedEffect }
        // a step-up is asked when the block first becomes visible (README § 4.5.2); backing out is the error state with a Retry
        val headers = HashMap<String, String>()
        if (stepUp) {
            val token = ctx.host.stepUp(reason)
            if (token == null) { state = DocState.Error(t("android.adaptive.doc_not_unlocked", "Not unlocked")); return@LaunchedEffect }
            headers["X-OwnWing-Step-Up"] = token
        }
        state = loadDocument(ctx, request!!, headers, kind!!, title, context.cacheDir)
    }
    DisposableEffect(state) { val s = state; onDispose { when (s) { is DocState.Pdf -> s.pdf.close(); is DocState.Img -> s.file.parentFile?.deleteRecursively(); else -> {} } } }
    val box = Modifier.fillMaxWidth().semantics { contentDescription = label }
        .onGloballyPositioned { val r = it.boundsInWindow(); if (r.bottom > -screenH && r.top < 2 * screenH) near = true }
    if (!valid) { DocMessage(box, p, null, null); return }
    when (val s = state) {
        DocState.Loading -> Box(box.height(240.dp).background(Tokens.color("surface2", p, null)!!, RoundedCornerShape(16.dp)), contentAlignment = Alignment.Center) { androidx.compose.material3.LoadingIndicator() }
        is DocState.Error -> DocMessage(box, p, s.reason) { attempt++ }
        else -> {
            val actions = if (preview) null else rememberDocActions(s, title)
            Column(box.let { if (fixed) it.let { m -> if (heightProp == "fill") m.fillMaxHeight() else m } else it }) {
                DocViewer(s, bar, actions, fixed, label, ctx, b)
            }
        }
    }
}

@Composable
private fun DocMessage(modifier: Modifier, p: androidx.compose.material3.ColorScheme, reason: String?, retry: (() -> Unit)?) {
    Column(modifier.background(Tokens.color("surface2", p, null)!!, RoundedCornerShape(16.dp)).padding(16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Icon(AdaptiveIcons.of("doc"), null, tint = Tokens.color("ink3", p, null)!!, modifier = Modifier.size(32.dp))
        Text(t("android.adaptive.doc_error", "Can't show this document"), color = p.onSurface, fontSize = 16.sp, textAlign = TextAlign.Center)
        if (reason != null) Text(reason, color = Tokens.color("ink2", p, null)!!, fontSize = 13.sp, textAlign = TextAlign.Center)
        if (retry != null) Button(retry) { Text(t("android.adaptive.doc_retry", "Retry")) }
    }
}

// --- toolbar actions: save, share and print go through Android -------------------------------

private class DocActions(val download: () -> Unit, val share: () -> Unit, val print: () -> Unit)

@Composable
private fun rememberDocActions(s: DocState, title: String): DocActions? {
    val context = LocalContext.current
    val file = when (s) { is DocState.Pdf -> s.pdf.file; is DocState.Img -> s.file; else -> return null }
    val mime = if (s is DocState.Img) s.mime else "application/pdf"
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(mime)) { uri ->
        if (uri != null) try { context.contentResolver.openOutputStream(uri)?.use { out -> file.inputStream().use { it.copyTo(out) } } } catch (_: Exception) {}
    }
    return remember(file) {
        DocActions(
            download = { save.launch(file.name) },
            // a content URI of our own FileProvider, read-granted for the one app that takes it; the token never leaves
            share = {
                val uri = FileProvider.getUriForFile(context, context.packageName + ".files", file)
                val send = Intent(Intent.ACTION_SEND).setType(mime).putExtra(Intent.EXTRA_STREAM, uri).putExtra(Intent.EXTRA_SUBJECT, title).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                context.startActivity(Intent.createChooser(send, title).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            },
            print = {
                val pm = context.getSystemService(Context.PRINT_SERVICE) as PrintManager
                val pdf = if (s is DocState.Img) imageAsPdf(s.bmp, File(file.parentFile, "print.pdf")) else file
                pm.print(title.ifEmpty { "document" }, FilePrintAdapter(pdf, title.ifEmpty { "document" }), null)
            },
        )
    }
}

/** One page of A4 with the picture fit inside, so an image prints through the same adapter. */
private fun imageAsPdf(bmp: Bitmap, out: File): File {
    val doc = PdfDocument()
    val page = doc.startPage(PdfDocument.PageInfo.Builder(595, 842, 1).create())
    val k = Math.min(555f / bmp.width, 802f / bmp.height)
    val w = bmp.width * k; val h = bmp.height * k
    page.canvas.drawBitmap(bmp, null, android.graphics.RectF((595 - w) / 2, (842 - h) / 2, (595 + w) / 2, (842 + h) / 2), null)
    doc.finishPage(page)
    FileOutputStream(out).use { doc.writeTo(it) }
    doc.close()
    return out
}

private class FilePrintAdapter(val file: File, val name: String) : PrintDocumentAdapter() {
    override fun onLayout(old: PrintAttributes?, new: PrintAttributes?, cancel: CancellationSignal?, callback: LayoutResultCallback, extras: Bundle?) {
        if (cancel?.isCanceled == true) { callback.onLayoutCancelled(); return }
        callback.onLayoutFinished(PrintDocumentInfo.Builder(name).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).setPageCount(PrintDocumentInfo.PAGE_COUNT_UNKNOWN).build(), true)
    }
    override fun onWrite(pages: Array<out PageRange>?, dest: ParcelFileDescriptor, cancel: CancellationSignal?, callback: WriteResultCallback) {
        try {
            FileOutputStream(dest.fileDescriptor).use { out -> file.inputStream().use { it.copyTo(out) } }
            callback.onWriteFinished(arrayOf(PageRange.ALL_PAGES))
        } catch (e: Exception) { callback.onWriteFailed(e.message) }
    }
}

// --- the viewer ---------------------------------------------------------------------------------

private const val MIN_ZOOM = 0.5f
private const val MAX_ZOOM = 5f

/** Two fingers zoom (and pan); one finger is left to the scroll. */
private fun Modifier.pinch(onZoom: (Float) -> Unit, onPan: (Offset) -> Unit): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false)
        do {
            val ev = awaitPointerEvent(PointerEventPass.Initial)
            if (ev.changes.size >= 2) {
                val z = ev.calculateZoom(); val pan = ev.calculatePan()
                if (z != 1f) onZoom(z)
                if (pan != Offset.Zero) onPan(pan)
                ev.changes.forEach { if (it.positionChanged()) it.consume() }
            }
        } while (ev.changes.any { it.pressed })
    }
}

@Composable
private fun DocViewer(s: DocState, bar: Map<String, Boolean>?, actions: DocActions?, fixed: Boolean, label: String, ctx: Ctx, b: Block) {
    val p = palette()
    var zoom by remember { mutableFloatStateOf(1f) }
    var current by remember { mutableIntStateOf(1) }
    val total = when (s) { is DocState.Pdf -> s.pdf.count; DocState.Plate -> 2; else -> 1 }
    val pagePath = (b["page"] as? String)?.takeIf { s is DocState.Pdf || s == DocState.Plate }
    val scrollTo = remember { mutableStateOf<((Int) -> Unit)?>(null) }

    // `page`: two-way (README § 4.8); a `set` scrolls, scrolling writes
    if (pagePath != null) {
        val bound = (readPath(ctx.model.state, pagePath) as? Double)?.toInt()
        LaunchedEffect(bound, scrollTo.value) {
            val want = (bound ?: return@LaunchedEffect).coerceIn(1, total)
            if (want != current) scrollTo.value?.invoke(want)
        }
        LaunchedEffect(current) { if (current != (readPath(ctx.model.state, pagePath) as? Double)?.toInt()) ctx.model.state.set(pagePath, current.toDouble()) }
    }
    Column(Modifier.fillMaxWidth().let { if (fixed) it.fillMaxHeight() else it }) {
        // the page controls are an M3 floating toolbar: over the page at the bottom of a fixed viewer, above it in a scrolling one
        if (bar != null && !fixed) Box(Modifier.fillMaxWidth().padding(bottom = 8.dp), contentAlignment = Alignment.Center) { Toolbar(bar, s, zoom, { zoom = it }, current, total, actions) }
        Box(Modifier.fillMaxWidth().let { if (fixed) it.weight(1f) else it }.clipToBounds().background(p.surfaceContainerHigh)) {
            when (s) {
                is DocState.Img -> ImageViewer(s, zoom, { zoom = it }, fixed, label)
                else -> PdfViewer(s, zoom, { zoom = it }, fixed, current, { current = it }, scrollTo, total)
            }
            if (bar != null && fixed) Box(Modifier.align(Alignment.BottomCenter).padding(bottom = 16.dp)) { Toolbar(bar, s, zoom, { zoom = it }, current, total, actions) }
        }
    }
}

@Composable
private fun Toolbar(flags: Map<String, Boolean>, s: DocState, zoom: Float, setZoom: (Float) -> Unit, page: Int, total: Int, a: DocActions?) {
    HorizontalFloatingToolbar(expanded = true, colors = FloatingToolbarDefaults.standardFloatingToolbarColors()) {
        if (flags["zoom"] == true) {
            IconButton({ setZoom((zoom / 1.25f).coerceIn(MIN_ZOOM, MAX_ZOOM)) }) { Icon(AdaptiveIcons.of("remove"), t("android.adaptive.zoom_out", "Zoom out")) }
            IconButton({ setZoom((zoom * 1.25f).coerceIn(MIN_ZOOM, MAX_ZOOM)) }) { Icon(AdaptiveIcons.of("add"), t("android.adaptive.zoom_in", "Zoom in")) }
            IconButton({ setZoom(1f) }) { Icon(Sym.FitScreen, t("android.adaptive.zoom_fit", "Fit to width")) }
        }
        if (flags["pages"] == true && s !is DocState.Img) Text("$page / $total", style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(horizontal = 8.dp))
        if (a != null) {
            if (flags["download"] == true) IconButton(a.download) { Icon(AdaptiveIcons.of("download"), t("android.adaptive.save_file", "Save to Files")) }
            if (flags["share"] == true) IconButton(a.share) { Icon(AdaptiveIcons.of("share"), t("android.adaptive.share_file", "Share")) }
            if (flags["print"] == true) IconButton(a.print) { Icon(Sym.Print, t("android.adaptive.print_file", "Print")) }
        }
    }
}

@Composable
private fun PageChip(page: Int, total: Int, visible: Boolean, modifier: Modifier) {
    if (!visible) return
    val p = palette()
    Text("$page / $total", color = p.inverseOnSurface, style = MaterialTheme.typography.labelLarge, modifier = modifier.background(p.inverseSurface.copy(alpha = 0.9f), RoundedCornerShape(50)).padding(horizontal = 12.dp, vertical = 4.dp))
}

@Composable
private fun PdfViewer(s: DocState, zoom: Float, setZoom: (Float) -> Unit, fixed: Boolean, current: Int, setCurrent: (Int) -> Unit, scrollTo: androidx.compose.runtime.MutableState<((Int) -> Unit)?>, total: Int) {
    val pdf = (s as? DocState.Pdf)?.pdf
    val sizes = pdf?.sizes ?: List(total) { 612 to 792 }
    val scope = rememberCoroutineScope()
    val hs = rememberScrollState()
    val listState = rememberLazyListState()
    var chip by remember { mutableStateOf(false) }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val blockW = maxWidth
        val pageW = blockW * zoom
        val density = LocalDensity.current
        val screenH = LocalConfiguration.current.screenHeightDp * density.density
        val tops = remember { HashMap<Int, Float>() }
        val requesters = remember { HashMap<Int, androidx.compose.foundation.relocation.BringIntoViewRequester>() }
        fun page(i: Int, mod: Modifier): @Composable () -> Unit = {
            val req = remember { androidx.compose.foundation.relocation.BringIntoViewRequester() }
            DisposableEffect(i) { requesters[i] = req; onDispose { requesters.remove(i); tops.remove(i) } }
            PdfPage(pdf, i, sizes[i], pageW, total, mod.then(Modifier.androidx_bring(req)), screenH) { top ->
                if (!fixed) { tops[i] = top; val ref = screenH * 0.4f; val c = (tops.filter { it.value <= ref }.keys.maxOrNull() ?: tops.keys.minOrNull() ?: 0) + 1; if (c != current) setCurrent(c) }
            }
        }
        val gesture = Modifier.pinch({ z -> setZoom((zoom * z).coerceIn(MIN_ZOOM, MAX_ZOOM)) }, { pan -> scope.launch { hs.scrollBy(-pan.x) } })
            .pointerInput(Unit) { detectTapGestures(onDoubleTap = { setZoom(if (zoom > 1.01f) 1f else 2f) }) }
        if (fixed) {
            LaunchedEffect(listState) { snapshotFlow { listState.firstVisibleItemIndex }.collect { setCurrent(it + 1) } }
            LaunchedEffect(listState) { snapshotFlow { listState.isScrollInProgress }.collect { if (it) chip = true else { delay(1500); chip = false } } }
            DisposableEffect(listState) { scrollTo.value = { n -> scope.launch { listState.animateScrollToItem(n - 1) } }; onDispose { scrollTo.value = null } }
            Box(Modifier.fillMaxSize().horizontalScroll(hs).then(gesture)) {
                LazyColumn(Modifier.width(pageW).fillMaxHeight(), state = listState, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(sizes.size) { i -> page(i, Modifier)() }
                }
            }
        } else {
            DisposableEffect(requesters) { scrollTo.value = { n -> scope.launch { requesters[n - 1]?.bringIntoView() } }; onDispose { scrollTo.value = null } }
            LaunchedEffect(current) { chip = true; delay(1500); chip = false }
            Box(Modifier.fillMaxWidth().horizontalScroll(hs).then(gesture)) {
                Column(Modifier.width(pageW), verticalArrangement = Arrangement.spacedBy(8.dp)) { for (i in sizes.indices) page(i, Modifier)() }
            }
        }
        PageChip(current, total, chip && total > 1, Modifier.align(Alignment.TopCenter).padding(top = 12.dp))
    }
}

private fun Modifier.androidx_bring(r: androidx.compose.foundation.relocation.BringIntoViewRequester) = this.then(Modifier.bringIntoViewRequester(r))

@Composable
private fun PdfPage(pdf: PdfFile?, i: Int, size: Pair<Int, Int>, width: Dp, total: Int, modifier: Modifier, screenH: Float, onTop: (Float) -> Unit) {
    val density = LocalDensity.current.density
    val widthPx = ((width.value * density / 64).toInt() + 1) * 64
    var bmp by remember(i) { mutableStateOf<Bitmap?>(null) }
    var near by remember(i) { mutableStateOf(false) }
    LaunchedEffect(near, widthPx, pdf) {
        if (pdf == null) return@LaunchedEffect
        if (near) bmp = try { pdf.render(i, widthPx) } catch (_: Exception) { null } else bmp = null
    }
    Box(
        modifier.width(width).aspectRatio(size.first.toFloat() / size.second).background(Color.White)
            .semantics { contentDescription = t("android.adaptive.page_of", "Page {n} of {total}", mapOf("n" to (i + 1).toString(), "total" to total.toString())) }
            .onGloballyPositioned { val r = it.boundsInWindow(); near = r.bottom > -screenH && r.top < 2 * screenH; onTop(r.top) },
        contentAlignment = Alignment.Center,
    ) {
        val bm = bmp
        if (bm != null) Image(bm.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds)
        else if (pdf == null) Text("${i + 1}", color = Color(0xFFB0B0B8), fontSize = 28.sp)
    }
}

@Composable
private fun ImageViewer(s: DocState.Img, zoom: Float, setZoom: (Float) -> Unit, fixed: Boolean, label: String) {
    var pan by remember { mutableStateOf(Offset.Zero) }
    val ratio = s.bmp.width.toFloat() / s.bmp.height
    Box(
        Modifier.fillMaxWidth().let { if (fixed) it.fillMaxHeight() else it.aspectRatio(ratio.coerceIn(0.3f, 4f)) }.clipToBounds()
            .pinch({ z -> setZoom((zoom * z).coerceIn(MIN_ZOOM, MAX_ZOOM)) }, { d -> pan += d })
            .pointerInput(Unit) { detectTapGestures(onDoubleTap = { setZoom(if (zoom > 1.01f) 1f else 2f); pan = Offset.Zero }) }
            .pointerInput(zoom) {
                // a finger pans only once zoomed in; at fit it is the scroll's
                if (zoom > 1.01f) awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false)
                    do { val ev = awaitPointerEvent(); if (ev.changes.size == 1) { val d = ev.calculatePan(); if (d != Offset.Zero) { pan += d; ev.changes.forEach { it.consume() } } } } while (ev.changes.any { it.pressed })
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        Image(s.bmp.asImageBitmap(), label, Modifier.fillMaxSize().graphicsLayer { scaleX = zoom; scaleY = zoom; translationX = pan.x; translationY = pan.y }, contentScale = ContentScale.Fit)
    }
}

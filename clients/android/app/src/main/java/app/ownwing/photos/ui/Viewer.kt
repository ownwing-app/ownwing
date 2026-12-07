package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animate
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.plus
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.LoadingIndicator
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.graphics.Brush
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch
import android.net.Uri
import android.widget.MediaController
import android.widget.VideoView
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import app.ownwing.core.t
import app.ownwing.photos.Asset
import app.ownwing.photos.TimelineItem
import kotlinx.coroutines.delay

/**
 * A photo full screen: black, edge to edge, light status icons. It opens out of the grid cell that was tapped and goes
 * back into it; swipe through the list, pinch or double-tap to zoom (full resolution past 1.4x), drag down to leave (the
 * picture follows the finger, the black fades), a video plays in place. Over the picture: a scrim with Back and the
 * date, and a vibrant floating toolbar: Favorite, Share, Edit, Info, Trash and More (the iPhone's `ViewerScreen`).
 */
@OptIn(ExperimentalFoundationApi::class, ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun Viewer(model: PhotosModel, req: ViewerRequest, onClose: () -> Unit, push: (PhotosPlace) -> Unit) {
    val pager = rememberPagerState(initialPage = req.index.coerceIn(0, (req.items.size - 1).coerceAtLeast(0))) { req.items.size }
    var chrome by remember { mutableStateOf(true) }
    var zoomed by remember { mutableStateOf(false) }
    val favorites = remember { mutableStateMapOf<Long, Boolean>() }
    val turns = remember { mutableStateMapOf<Long, Int>() }
    var info by remember { mutableStateOf(false) }
    var albumPick by remember { mutableStateOf(false) }
    var more by remember { mutableStateOf(false) }
    var liveText by remember { mutableStateOf<Asset?>(null) }
    val sheets = remember { PhotoSheets() }
    val scope = rememberCoroutineScope()
    if (req.items.isEmpty()) { onClose(); return }
    val item = req.items[pager.currentPage.coerceIn(0, req.items.lastIndex)]
    val isFavorite = favorites[item.id] ?: item.isFavorite
    val c = MaterialTheme.colorScheme

    // the open and close motion: 0 = the grid cell, 1 = the whole window; a drag down moves it too
    val spec = MaterialTheme.motionScheme.defaultSpatialSpec<Float>()
    val fastSpatial = MaterialTheme.motionScheme.fastSpatialSpec<Float>()
    val fastEffects = MaterialTheme.motionScheme.fastEffectsSpec<Float>()
    val open = remember { Animatable(if (req.origin != null) 0f else 1f) }
    var dragY by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Unit) { if (open.value < 1f) open.animateTo(1f, spec) }
    fun close() {
        scope.launch {
            // back into its cell only when the cell is still the photo on screen
            if (req.origin != null && pager.currentPage == req.index) open.animateTo(0f, spec) else open.animateTo(0f, fastEffects)
            onClose()
        }
    }
    fun release() {
        if (kotlin.math.abs(dragY) > 220f) { scope.launch { animate(dragY, if (dragY > 0) 1400f else -1400f, animationSpec = fastSpatial) { v, _ -> dragY = v }; onClose() } }
        else scope.launch { animate(dragY, 0f, animationSpec = spec) { v, _ -> dragY = v } }
    }

    // black behind the bars: light status and navigation icons while the viewer is open
    app.ownwing.ui.SystemBarIcons(darkIcons = false)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val w = constraints.maxWidth.toFloat(); val h = constraints.maxHeight.toFloat()
        val o = req.origin
        val p = open.value
        val fade = (1f - kotlin.math.min(1f, kotlin.math.abs(dragY) / 700f)).coerceIn(0f, 1f)
        Box(
            Modifier.fillMaxSize().graphicsLayer {
                if (o != null && p < 1f) {
                    scaleX = lerp(o.width / w, 1f, p); scaleY = lerp(o.height / h, 1f, p)
                    translationX = lerp(o.center.x - w / 2f, 0f, p); translationY = lerp(o.center.y - h / 2f, 0f, p)
                    clip = true; shape = RoundedCornerShape(((1f - p) * 24f).dp)
                } else if (o == null) alpha = p
                translationY += dragY
            }.background(Color.Black.copy(alpha = if (o != null && p < 1f) 1f else fade)),
        ) {
            HorizontalPager(pager, Modifier.fillMaxSize(), userScrollEnabled = !zoomed, key = { req.items[it].id }, beyondViewportPageCount = 1) { page ->
                val it = req.items[page]
                if (it.isVideo) VideoPage(model, it, req.sharedAlbum) { chrome = !chrome }
                else PhotoPage(model, it, req.sharedAlbum, turns[it.id] ?: 0, onTap = { chrome = !chrome }, onZoomed = { z -> if (page == pager.currentPage) zoomed = z }, onDrag = { dy -> dragY += dy }, onRelease = ::release)
            }
            AnimatedVisibility(chrome, Modifier.align(Alignment.TopStart), enter = fadeIn(), exit = fadeOut()) {
                Row(
                    Modifier.fillMaxWidth().background(Brush.verticalGradient(listOf(Color.Black.copy(alpha = 0.55f), Color.Transparent))).windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)).padding(horizontal = 4.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(onClick = ::close) { Icon(Sym.ArrowBack, t("android.photos.back", "Back"), tint = Color.White) }
                    Column(Modifier.weight(1f)) {
                        Text(if (item.isUndated) t("android.photos.undated", "Undated") else dayTitle(item.day), color = Color.White, style = MaterialTheme.typography.titleMedium, maxLines = 1)
                        Text("${pager.currentPage + 1} / ${req.items.size}", color = Color.White.copy(alpha = 0.75f), style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
            AnimatedVisibility(chrome, Modifier.align(Alignment.BottomCenter), enter = fadeIn() + slideInVertically { it / 2 }, exit = fadeOut() + slideOutVertically { it / 2 }) {
                ViewerToolbar(
                    model, req, item, isFavorite, sheets, more, { more = it },
                    onFavorite = { favorites[item.id] = !isFavorite; model.act { model.api.setFavorite(listOf(item.id), !isFavorite); model.bump() } },
                    onInfo = { info = true }, onEdit = { push(PhotosPlace.Editor(item.id)) }, onClose = ::close,
                    extra = {
                        SheetRow(Sym.PhotoAlbum, t("android.photos.add_to_album", "Add to album")) { more = false; albumPick = true }
                        if (!item.isVideo) {
                            SheetRow(Sym.RotateLeft, t("android.photos.rotate_left", "Rotate left")) { more = false; turns[item.id] = ((turns[item.id] ?: 0) + 3) % 4; model.act { model.api.rotate(item.id, -1) } }
                            SheetRow(Sym.RotateRight, t("android.photos.rotate_right", "Rotate right")) { more = false; turns[item.id] = ((turns[item.id] ?: 0) + 1) % 4; model.act { model.api.rotate(item.id, 1) } }
                            val asset by produceState<Asset?>(null, item.id) { value = runCatching { model.api.asset(item.id) }.getOrNull() }
                            val a = asset
                            if (a != null && (a.lines == true || !a.text.isNullOrBlank())) SheetRow(Sym.TextFields, t("android.photos.select_text", "Select text in this photo")) { more = false; liveText = a }
                        }
                    },
                    push = push,
                )
            }
        }
    }
    PhotoSheetHost(model, sheets)
    liveText?.let { a -> LiveTextSheet(model, item, a) { liveText = null } }
    if (info) ModalBottomSheet(onDismissRequest = { info = false }) { InfoSheet(model, item, push, onClose) }
    if (albumPick) AlbumPicker(model, { albumPick = false }) { choice -> albumPick = false; model.addTo(choice, listOf(item.id)) }
}

private fun lerp(a: Float, b: Float, t: Float) = a + (b - a) * t

/** The viewer's vibrant floating toolbar: what this photo allows, then a More menu. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ViewerToolbar(
    model: PhotosModel, req: ViewerRequest, item: TimelineItem, isFavorite: Boolean, sheets: PhotoSheets, more: Boolean, setMore: (Boolean) -> Unit,
    onFavorite: () -> Unit, onInfo: () -> Unit, onEdit: () -> Unit, onClose: () -> Unit,
    extra: @Composable ColumnScope.() -> Unit, push: (PhotosPlace) -> Unit,
) {
    HorizontalFloatingToolbar(
        expanded = true,
        colors = FloatingToolbarDefaults.vibrantFloatingToolbarColors(),
        modifier = Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal)).padding(16.dp),
    ) {
        if (item.isTrashed) {
            IconButton(onClick = { model.act { val r = model.api.restore(listOf(item.id)); model.bump(); model.say(t("android.photos.restored", "Restored"), r.batch); onClose() } }) { Icon(Sym.SettingsBackupRestore, t("android.photos.restore", "Restore")) }
            IconButton(onClick = onInfo) { Icon(Sym.Info, t("android.photos.info", "Info")) }
            return@HorizontalFloatingToolbar
        }
        if (req.sharedAlbum == null) {
            IconButton(onClick = onFavorite) { Icon(if (isFavorite) Sym.FavoriteFill else Sym.Favorite, t("android.photos.favorite", "Favorite")) }
            IconButton(onClick = { sheets.open(PhotoSheet.Share(listOf(item.id))) }) { Icon(Sym.Share, t("android.photos.share_link", "Share link")) }
            if (!item.isVideo) IconButton(onClick = onEdit) { Icon(Sym.Tune, t("android.photos.edit", "Edit")) }
        }
        IconButton(onClick = onInfo) { Icon(Sym.Info, t("android.photos.info", "Info")) }
        if (req.sharedAlbum == null) {
            IconButton(onClick = {
                model.act { val r = model.api.trash(listOf(item.id)); model.bump(); model.say(t("android.photos.trashed", "{n, plural, one {# moved to Trash} other {# moved to Trash}}", mapOf("n" to 1)), r.batch); onClose() }
            }) { Icon(Sym.Delete, t("android.photos.trash", "Move to Trash")) }
            Box {
                IconButton(onClick = { setMore(true) }) { Icon(Sym.MoreVert, t("android.photos.more", "More")) }
                PhotoMoreMenu(model, listOf(item), sheets, more, { setMore(false) }, done = { }, extra = {
                    extra()
                    ViewerMoreItems(model, item, sheets, push, onClose) { setMore(false) }
                })
            }
        }
    }
}

/** A picture: the preview straight away, full resolution once zoomed in; pinch, pan, double-tap. */
@Composable
private fun PhotoPage(model: PhotosModel, item: TimelineItem, shared: Long?, turns: Int, onTap: () -> Unit, onZoomed: (Boolean) -> Unit, onDrag: (Float) -> Unit, onRelease: () -> Unit) {
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    val previewPath = if (shared != null) model.api.sharedThumbPath(shared, item.keyHex, app.ownwing.photos.PhotosAPI.Size.PREVIEW) else model.api.thumbPath(item.keyHex, app.ownwing.photos.PhotosAPI.Size.PREVIEW)
    val fullPath = if (shared != null) model.api.sharedFullPath(shared, item.id) else model.api.fullPath(item.id)
    LaunchedEffect(scale) { onZoomed(scale > 1.01f) }
    Box(
        Modifier.fillMaxSize()
            .pointerInput(Unit) { detectTapGestures(onTap = { onTap() }, onDoubleTap = { if (scale > 1.01f) { scale = 1f; offset = Offset.Zero } else scale = 2.5f }) }
            .pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false)
                    do {
                        val event = awaitPointerEvent()
                        val zoom = event.calculateZoom()
                        val pan = event.calculatePan()
                        if (event.changes.size >= 2 || scale > 1.01f) {
                            scale = (scale * zoom).coerceIn(1f, 8f)
                            offset = if (scale <= 1.01f) Offset.Zero else offset + pan
                            event.changes.forEach { it.consume() }
                        }
                    } while (event.changes.any { it.pressed })
                }
            }
            .pointerInput(Unit) {
                detectVerticalDragGestures(onDragEnd = { if (scale <= 1.01f) onRelease() }, onDragCancel = { if (scale <= 1.01f) onRelease() }) { _, dy -> if (scale <= 1.01f) onDrag(dy) }
            },
        contentAlignment = Alignment.Center,
    ) {
        val tf = Modifier.fillMaxSize().graphicsLayer {
            scaleX = scale; scaleY = scale; translationX = offset.x; translationY = offset.y; rotationZ = turns * 90f
        }
        RemoteImage(model.client, previewPath, tf, placeholder = Color.Transparent, scale = ContentScale.Fit, maxPixel = 2048)
        if (scale > 1.4f) RemoteImage(model.client, fullPath, tf, placeholder = Color.Transparent, scale = ContentScale.Fit, maxPixel = 4096)
    }
}

/** A video: Photos prepares a playable copy when needed (202), then it plays in place. */
@Composable
private fun VideoPage(model: PhotosModel, item: TimelineItem, shared: Long?, onTap: () -> Unit) {
    var ready by remember(item.id) { mutableStateOf(false) }
    LaunchedEffect(item.id) {
        while (!ready) {
            val ok = runCatching { if (shared != null) true else model.api.prepareVideo(item.id) }.getOrDefault(false)
            if (ok) ready = true else delay(3000)
        }
    }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        if (!ready) {
            RemoteImage(model.client, model.api.thumbPath(item.keyHex, app.ownwing.photos.PhotosAPI.Size.PREVIEW), Modifier.fillMaxSize(), colorOf(item.color), ContentScale.Fit, maxPixel = 2048)
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                LoadingIndicator(color = Color.White)
                Text(t("android.photos.preparing", "Preparing…"), color = Color.White, modifier = Modifier.padding(top = 8.dp))
            }
        } else {
            val url = if (shared != null) model.api.url(model.api.sharedVideoPath(shared, item.id)) else model.api.url(model.api.videoPath(item.id), mapOf("hevc" to "0"))
            val headers = model.client.authHeaders()
            AndroidView(
                factory = { ctx ->
                    VideoView(ctx).apply {
                        val mc = MediaController(ctx)
                        mc.setAnchorView(this)
                        setMediaController(mc)
                        setVideoURI(Uri.parse(url), headers)
                        setOnPreparedListener { start() }
                    }
                },
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

/** Everything Photos knows about one photo: date, caption, place, camera, file, faces, albums, backup. */
@Composable
private fun InfoSheet(model: PhotosModel, item: TimelineItem, push: (PhotosPlace) -> Unit, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var asset by remember(item.id) { mutableStateOf<Asset?>(null) }
    var caption by remember(item.id) { mutableStateOf("") }
    LaunchedEffect(item.id) {
        runCatching { model.api.asset(item.id) }.onSuccess { asset = it; caption = it.description ?: "" }.onFailure { model.fail(it) }
    }
    val a = asset
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 28.dp)) {
        if (a == null) { LoadingState(); return@Column }
        InfoContent(a, caption, { caption = it }, onSaveCaption = { model.act { model.api.setCaption(listOf(a.id), caption); model.bump(); model.say(t("android.photos.saved", "Saved")) } })
    }
}

@Composable
fun InfoContent(a: Asset, caption: String, setCaption: (String) -> Unit, onSaveCaption: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Text(t("android.photos.info", "Info"), color = p.onSurfaceVariant, style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(start = 4.dp))
    Text(a.fileName ?: "", color = p.onSurface, style = MaterialTheme.typography.headlineSmall, modifier = Modifier.padding(start = 4.dp, bottom = 12.dp))
    OutlinedTextField(caption, setCaption, label = { Text(t("android.photos.info.caption", "Caption")) }, modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp), trailingIcon = {
        if (caption != (a.description ?: "")) TextButton(onClick = onSaveCaption) { Text(t("android.photos.save", "Save")) }
    })
    OwnWingGroup {
        a.taken_at?.let { InfoRow(Sym.Event, t("android.photos.info.date", "Date"), java.time.format.DateTimeFormatter.ofLocalizedDateTime(java.time.format.FormatStyle.MEDIUM).withZone(java.time.ZoneOffset.UTC).format(java.time.Instant.ofEpochSecond(it))) }
        a.place?.label?.let { InfoRow(Sym.LocationOn, t("android.photos.info.place", "Place"), it) }
        a.camera?.let { InfoRow(Sym.PhotoCamera, t("android.photos.info.camera", "Camera"), it) }
        a.exif?.let { InfoRow(Sym.Camera, t("android.photos.info.exposure", "Exposure"), it) }
        if (a.width != null && a.height != null) InfoRow(Sym.Image, t("android.photos.info.size", "Size"), "${a.width} × ${a.height}" + (a.mainFile?.size?.let { " · " + app.ownwing.photos.BackupText.bytes(it) } ?: ""))
        a.folder?.let { InfoRow(Sym.Folder, t("android.photos.info.folder", "Folder"), it) }
        if (a.faces.isNotEmpty()) InfoRow(Sym.Group, t("android.photos.info.people", "People"), a.faces.joinToString(", ") { it.name ?: t("android.photos.unnamed", "Unnamed") })
        if (a.albums.isNotEmpty()) InfoRow(Sym.PhotoAlbum, t("android.photos.info.albums", "Albums"), a.albums.joinToString(", ") { it.name })
        a.backup?.let { InfoRow(Sym.Backup, t("android.photos.info.backup", "Backed up from"), it.device) }
        a.caption?.takeIf { it.isNotBlank() }?.let { InfoRow(Sym.AutoAwesome, t("android.photos.info.sees", "What Photos sees"), it) }
        a.text?.takeIf { it.isNotBlank() }?.let { InfoRow(Sym.TextFields, t("android.photos.info.text", "Text"), it.take(400)) }
    }
}

@Composable
private fun InfoRow(icon: androidx.compose.ui.graphics.vector.ImageVector, label: String, value: String) {
    OwnWingRow(value, supporting = label, icon = { PlainIcon(icon) }, container = androidx.compose.ui.graphics.Color.Transparent)
}

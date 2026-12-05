package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import app.ownwing.core.ModuleID
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.SystemBarIcons
import android.graphics.Bitmap
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.photos.PhotoEdit
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.edit
import app.ownwing.photos.previewEdit
import app.ownwing.photos.revertEdit
import app.ownwing.photos.saveEdit
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlin.math.abs
import kotlin.math.hypot

private enum class EditMode { ADJUST, FILTERS, CROP }

private fun toolLabel(tool: EditTool) = when (tool) {
    EditTool.AUTO -> t("android.photos.tool.auto", "Auto")
    EditTool.EXPOSURE -> t("android.photos.tool.exposure", "Exposure")
    EditTool.BRILLIANCE -> t("android.photos.tool.brilliance", "Brilliance")
    EditTool.HIGHLIGHTS -> t("android.photos.tool.highlights", "Highlights")
    EditTool.SHADOWS -> t("android.photos.tool.shadows", "Shadows")
    EditTool.CONTRAST -> t("android.photos.tool.contrast", "Contrast")
    EditTool.BRIGHTNESS -> t("android.photos.tool.brightness", "Brightness")
    EditTool.BLACKS -> t("android.photos.tool.black_point", "Black point")
    EditTool.SATURATION -> t("android.photos.tool.saturation", "Saturation")
    EditTool.VIBRANCE -> t("android.photos.tool.vibrance", "Vibrance")
    EditTool.WARMTH -> t("android.photos.tool.warmth", "Warmth")
    EditTool.TINT -> t("android.photos.tool.tint", "Tint")
    EditTool.VIGNETTE -> t("android.photos.tool.vignette", "Vignette")
}

private fun filterLabel(id: String?) = when (id) {
    null -> t("android.photos.original", "Original")
    "vivid" -> t("android.photos.filter.vivid", "Vivid")
    "vivid-warm" -> t("android.photos.filter.vivid_warm", "Vivid warm")
    "vivid-cool" -> t("android.photos.filter.vivid_cool", "Vivid cool")
    "dramatic" -> t("android.photos.filter.dramatic", "Dramatic")
    "dramatic-warm" -> t("android.photos.filter.dramatic_warm", "Dramatic warm")
    "dramatic-cool" -> t("android.photos.filter.dramatic_cool", "Dramatic cool")
    "mono" -> t("android.photos.filter.mono", "Mono")
    "silvertone" -> t("android.photos.filter.silvertone", "Silvertone")
    else -> t("android.photos.filter.noir", "Noir")
}

private val ASPECTS: List<Pair<String, Double?>> = listOf(
    "" to null, "" to -1.0, "" to 1.0, "4:5" to 4.0 / 5, "3:4" to 3.0 / 4, "2:3" to 2.0 / 3, "9:16" to 9.0 / 16,
)

private fun aspectLabel(i: Int) = when (i) {
    0 -> t("android.photos.crop.free", "Free")
    1 -> t("android.photos.original", "Original")
    2 -> t("android.photos.crop.square", "Square")
    else -> ASPECTS[i].first
}

/**
 * The editor (the iPhone's `EditorScreen`): Adjust, Filters and Crop. The server sends the upright,
 * unedited base once; everything after is drawn on the phone (`EditRender`, the server's math), so
 * nothing goes over the network while editing; hold the photo to see it without adjustments. Save
 * sends the edit once and the server writes it into the file, keeping the original; Cancel sends
 * nothing; Revert puts the original back.
 */
@Composable
fun EditorScreen(model: PhotosModel, id: Long, close: () -> Unit, previewBase: Bitmap? = null, previewEdit: PhotoEdit = PhotoEdit(), previewMode: Int = 0) {
    // the editor is dark in light and dark alike (the picture is judged on black), in Photos' colours
    OwnWingTheme("dark", module = ModuleID.PHOTOS) { EditorBody(model, id, close, previewBase, previewEdit, previewMode) }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun EditorBody(model: PhotosModel, id: Long, close: () -> Unit, previewBase: Bitmap?, previewEdit: PhotoEdit, previewMode: Int) {
    val p = MaterialTheme.colorScheme
    var edit by remember { mutableStateOf(previewEdit) }
    val history = remember { mutableStateListOf(PhotoEdit()) }
    var at by remember { mutableStateOf(0) }
    val muted = remember { mutableStateListOf<EditTool>() }
    var mode by remember { mutableStateOf(EditMode.entries[previewMode]) }
    var tool by remember { mutableStateOf(EditTool.EXPOSURE) }
    var base by remember { mutableStateOf(previewBase) }
    var failed by remember { mutableStateOf<String?>(null) }
    var holding by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var edited by remember { mutableStateOf(false) }
    var aspect by remember { mutableStateOf<Int?>(null) }
    var inverse by remember { mutableStateOf(false) }
    var confirmCancel by remember { mutableStateOf(false) }
    var confirmRevert by remember { mutableStateOf(false) }

    fun effective() = edit.withMuted(muted.toSet())
    fun commit() {
        if (history[at] == edit) return
        while (history.size > at + 1) history.removeAt(history.lastIndex)
        history.add(edit)
        if (history.size > 80) history.removeAt(0)
        at = history.lastIndex
    }
    fun change(commitNow: Boolean = true, f: (PhotoEdit) -> PhotoEdit) { edit = f(edit); if (commitNow) commit() }
    val dirty = at > 0

    LaunchedEffect(id) {
        if (previewBase != null) return@LaunchedEffect
        val saved = runCatching { model.api.edit(id) }.getOrNull()
        if (saved != null) { edit = saved; history.clear(); history.add(saved); at = 0 }
        edited = runCatching { model.api.asset(id).edited == true }.getOrDefault(saved != null)
        try {
            val bytes = model.api.previewEdit(id, PhotoEdit())
            base = withContext(Dispatchers.Default) { PhotoCache.decode(bytes, 1280)?.let { EditRender.scaled(it, 1100) } }
            if (base == null) failed = t("android.photos.edit.cant_open", "This photo can't be edited here.")
        } catch (e: kotlinx.coroutines.CancellationException) { throw e }
        catch (e: Exception) { if (e is app.ownwing.core.ApiError.Unauthorized) model.fail(e); failed = e.message ?: t("android.photos.edit.cant_open", "This photo can't be edited here.") }
    }

    // The picture: geometry (cached on its own keys), then the adjustments.
    val eff = effective()
    val showCrop = mode == EditMode.CROP
    var straight by remember { mutableStateOf<Bitmap?>(null) }
    LaunchedEffect(base, eff.turns, eff.flip, eff.straighten, showCrop, if (showCrop) null else eff.crop) {
        val b = base ?: return@LaunchedEffect
        straight = withContext(Dispatchers.Default) { EditRender.geometry(b, eff, applyCrop = !showCrop) }
    }
    var shown by remember { mutableStateOf<Bitmap?>(previewBase) }
    LaunchedEffect(straight, eff, holding) {
        val s = straight ?: return@LaunchedEffect
        shown = withContext(Dispatchers.Default) {
            if (holding) s else EditRender.shade(s, eff) { ensureActive() }
        }
    }
    var thumbs by remember { mutableStateOf<Map<String?, Bitmap>>(emptyMap()) }
    LaunchedEffect(base, eff.turns, eff.flip) {
        val b = base ?: return@LaunchedEffect
        thumbs = withContext(Dispatchers.Default) {
            val small = EditRender.scaled(EditRender.geometry(b, PhotoEdit(turns = eff.turns, flip = eff.flip), false), 200)
            (listOf<String?>(null) + PhotoEdit.FILTERS).associateWith { f -> EditRender.shade(small, PhotoEdit(filter = f)) }
        }
    }

    BackHandler { if (dirty) confirmCancel = true else close() }
    SystemBarIcons(darkIcons = false)

    Column(Modifier.fillMaxSize().background(p.surfaceContainerLowest).safeDrawingPadding()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = { if (dirty) confirmCancel = true else close() }) { Icon(Sym.Close, t("android.photos.cancel", "Cancel")) }
            IconButton(onClick = { at -= 1; edit = history[at] }, enabled = at > 0) { Icon(Sym.Undo, t("android.photos.edit.undo", "Undo")) }
            IconButton(onClick = { at += 1; edit = history[at] }, enabled = at < history.lastIndex) { Icon(Sym.Redo, t("android.photos.edit.redo", "Redo")) }
            IconButton(onClick = { edit = PhotoEdit(); muted.clear(); aspect = null; commit() }, enabled = !edit.isIdentity) { Icon(Sym.Refresh, t("android.photos.edit.reset_all", "Reset all")) }
            Box(Modifier.weight(1f))
            if (edited) TextButton(onClick = { confirmRevert = true }, enabled = !busy) { Text(t("android.photos.revert", "Revert")) }
            Button(
                enabled = !busy && !(eff.isIdentity && !edited),
                onClick = {
                    busy = true
                    val toSave = eff.copy(crop = eff.crop?.let { c -> cropOrNull(c.toDoubleArray()) })
                    model.act {
                        try { model.api.saveEdit(id, toSave); model.bump(); model.say(t("android.photos.saved", "Saved")); close() } finally { busy = false }
                    }
                },
            ) { if (busy) LoadingIndicator(Modifier.size(24.dp)) else Text(t("android.photos.save", "Save")) }
        }

        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val bmp = shown
            val err = failed
            when {
                bmp != null -> {
                    Image(
                        bmp.asImageBitmap(), null, Modifier.fillMaxSize().pointerInput(showCrop) {
                            if (!showCrop) awaitEachGesture { awaitFirstDown(requireUnconsumed = false); holding = true; do { val e = awaitPointerEvent() } while (e.changes.any { it.pressed }); holding = false }
                        },
                        contentScale = ContentScale.Fit,
                    )
                    if (showCrop) CropOverlay(bmp.width, bmp.height, constraints.maxWidth.toFloat(), constraints.maxHeight.toFloat(), edit.cropRect(), aspect?.let { i -> ASPECTS[i].second?.let { r -> val r2 = if (r < 0) bmp.width.toDouble() / bmp.height else r; if (inverse && r >= 0) 1 / r2 else r2 } }) { r -> change { it.copy(crop = r.toList()) } }
                }
                err != null -> Text(err, color = p.onSurface, modifier = Modifier.align(Alignment.Center).padding(24.dp))
                else -> LoadingIndicator(Modifier.align(Alignment.Center))
            }
        }

        Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            when (mode) {
                EditMode.ADJUST -> {
                    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (tl in EditTool.entries) Chip(toolLabel(tl), selected = tool == tl, dot = tl.value(edit) != 0.0) { tool = tl }
                    }
                    if (tool == EditTool.AUTO) {
                        Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(t("android.photos.edit.auto_note", "Evens out light and colour for you."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                            OwnWingSwitch(edit.auto, { change { it.copy(auto = !it.auto) } })
                        }
                    } else {
                        Row(Modifier.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                            Slider(
                                tool.value(edit).toFloat(), { v -> change(commitNow = false) { tool.with(it, if (abs(v) < 0.02f) 0.0 else v.toDouble()) } },
                                Modifier.weight(1f), valueRange = -1f..1f, onValueChangeFinished = { commit() },
                            )
                            Text(Math.round(tool.value(edit) * 100).toString(), color = p.onSurface, style = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum"), modifier = Modifier.width(40.dp))
                            IconButton(onClick = { if (tool in muted) muted.remove(tool) else muted.add(tool) }) {
                                Icon(if (tool in muted) Sym.VisibilityOff else Sym.Visibility, t("android.photos.edit.mute", "Show without this"))
                            }
                        }
                    }
                }
                EditMode.FILTERS -> {
                    LazyRow(contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        items(listOf<String?>(null) + PhotoEdit.FILTERS) { f ->
                            Column(Modifier.clickable { change { it.copy(filter = f, filter_amount = 1.0) } }, horizontalAlignment = Alignment.CenterHorizontally) {
                                Box(Modifier.size(72.dp).clip(MaterialTheme.shapes.large).background(p.surfaceContainerHigh).then(if (edit.filter == f) Modifier.border(3.dp, p.primary, MaterialTheme.shapes.large) else Modifier)) {
                                    thumbs[f]?.let { Image(it.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
                                }
                                Text(filterLabel(f), color = p.onSurface, style = MaterialTheme.typography.labelMedium, modifier = Modifier.padding(top = 4.dp))
                            }
                        }
                    }
                    if (edit.filter != null) Slider(
                        edit.filter_amount.toFloat(), { v -> change(commitNow = false) { it.copy(filter_amount = v.toDouble()) } },
                        Modifier.padding(horizontal = 16.dp), valueRange = 0f..1f, onValueChangeFinished = { commit() },
                    )
                }
                EditMode.CROP -> {
                    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        IconButton(onClick = { change { it.copy(turns = (it.turns + 3) % 4, crop = null) }; aspect = null }) { Icon(Sym.RotateLeft, t("android.photos.rotate_left", "Rotate left")) }
                        IconButton(onClick = { change { it.copy(flip = !it.flip, crop = null) } }) { Icon(Sym.Flip, t("android.photos.edit.flip", "Flip")) }
                        for (i in ASPECTS.indices) Chip(aspectLabel(i), selected = aspect == i) {
                            val b = shown ?: return@Chip
                            if (aspect == i && i > 0) inverse = !inverse else inverse = false
                            aspect = i
                            val r = ASPECTS[i].second
                            if (r != null) {
                                val r2 = if (r < 0) b.width.toDouble() / b.height else r
                                change { it.copy(crop = centredCrop(b.width.toDouble(), b.height.toDouble(), if (inverse && r >= 0) 1 / r2 else r2).toList()) }
                            }
                        }
                    }
                    Row(Modifier.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(t("android.photos.edit.straighten", "Straighten"), color = p.onSurface, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(start = 8.dp))
                        Slider(
                            edit.straighten.toFloat(), { v -> change(commitNow = false) { it.copy(straighten = if (abs(v) < 0.4f) 0.0 else v.toDouble(), crop = null) } },
                            Modifier.weight(1f).padding(horizontal = 8.dp), valueRange = -45f..45f, onValueChangeFinished = { commit() },
                        )
                        Text("${Math.round(edit.straighten)}°", color = p.onSurface, style = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum"), modifier = Modifier.width(48.dp))
                    }
                }
            }
            Box(Modifier.fillMaxWidth().padding(bottom = 12.dp), contentAlignment = Alignment.Center) {
                HorizontalFloatingToolbar(expanded = true) {
                    for (m in EditMode.entries) {
                        val label = when (m) { EditMode.ADJUST -> t("android.photos.adjust", "Adjust"); EditMode.FILTERS -> t("android.photos.filters", "Filters"); EditMode.CROP -> t("android.photos.crop", "Crop") }
                        val icon = when (m) { EditMode.ADJUST -> Sym.Tune; EditMode.FILTERS -> Sym.AutoAwesome; EditMode.CROP -> Sym.Crop }
                        ToggleButton(checked = mode == m, onCheckedChange = { mode = m }) {
                            Icon(icon, null, Modifier.size(ToggleButtonDefaults.IconSize))
                            Spacer(Modifier.size(ToggleButtonDefaults.IconSpacing))
                            Text(label, maxLines = 1)
                        }
                    }
                }
            }
        }
    }

    if (confirmCancel) AlertDialog(
        onDismissRequest = { confirmCancel = false },
        icon = { Icon(Sym.Close, null) },
        title = { Text(t("android.photos.discard_your_changes", "Discard your changes?")) },
        confirmButton = { TextButton(onClick = { confirmCancel = false; close() }) { Text(t("android.photos.discard", "Discard"), color = MaterialTheme.colorScheme.error) } },
        dismissButton = { TextButton(onClick = { confirmCancel = false }) { Text(t("android.photos.keep_editing", "Keep editing")) } },
    )
    if (confirmRevert) AlertDialog(
        onDismissRequest = { confirmRevert = false },
        icon = { Icon(Sym.Refresh, null) },
        title = { Text(t("android.photos.revert_to_the_original", "Revert to the original?")) },
        text = { Text(t("android.photos.every_edit_saved_into_this", "Every edit saved into this photo is removed and the untouched original Photos kept goes back in its place, under the same name and folder.")) },
        confirmButton = {
            TextButton(onClick = {
                confirmRevert = false; busy = true
                model.act { try { model.api.revertEdit(id); model.bump(); model.say(t("android.photos.edit.reverted", "Back to the original")); close() } finally { busy = false } }
            }) { Text(t("android.photos.revert", "Revert")) }
        },
        dismissButton = { TextButton(onClick = { confirmRevert = false }) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}

@Composable
private fun Chip(label: String, selected: Boolean, dot: Boolean = false, onClick: () -> Unit) {
    val p = MaterialTheme.colorScheme
    FilterChip(
        selected, onClick, label = { Text(label) },
        leadingIcon = if (selected) ({ Icon(Sym.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }) else null,
        trailingIcon = if (dot && !selected) ({ Box(Modifier.size(6.dp).clip(CircleShape).background(p.primary)) }) else null,
    )
}

/** The crop frame over the picture: drag a corner to size it (the opposite one stays; [ratio] is kept when set), drag inside to move it. */
@Composable
private fun CropOverlay(imgW: Int, imgH: Int, boxW: Float, boxH: Float, crop: DoubleArray, ratio: Double?, onChange: (DoubleArray) -> Unit) {
    val scale = minOf(boxW / imgW, boxH / imgH)
    val w = imgW * scale; val h = imgH * scale
    val ox = (boxW - w) / 2; val oy = (boxH - h) / 2
    val rect = rememberUpdatedState(crop)
    val ratioNow = rememberUpdatedState(ratio)
    val density = LocalDensity.current
    val grab = with(density) { 44.dp.toPx() }
    var handle by remember { mutableStateOf(-1) } // 0 TL, 1 TR, 2 BL, 3 BR, 4 move
    var corner by remember { mutableStateOf(Offset.Zero) }
    Box(
        Modifier.fillMaxSize().pointerInput(imgW, imgH, boxW, boxH) {
            detectDragGestures(
                onDragStart = { at ->
                    val r = rect.value
                    val pts = listOf(Offset(ox + r[0].toFloat() * w, oy + r[1].toFloat() * h), Offset(ox + (r[0] + r[2]).toFloat() * w, oy + r[1].toFloat() * h), Offset(ox + r[0].toFloat() * w, oy + (r[1] + r[3]).toFloat() * h), Offset(ox + (r[0] + r[2]).toFloat() * w, oy + (r[1] + r[3]).toFloat() * h))
                    val best = pts.indices.minByOrNull { hypot(pts[it].x - at.x, pts[it].y - at.y) }!!
                    if (hypot(pts[best].x - at.x, pts[best].y - at.y) < grab) { handle = best; corner = pts[best] } else handle = 4
                },
                onDragEnd = { handle = -1 }, onDragCancel = { handle = -1 },
            ) { change, drag ->
                change.consume()
                val r = rect.value
                if (handle == 4) {
                    onChange(doubleArrayOf((r[0] + drag.x / w).coerceIn(0.0, 1.0 - r[2]), (r[1] + drag.y / h).coerceIn(0.0, 1.0 - r[3]), r[2], r[3]))
                } else if (handle >= 0) {
                    corner += drag
                    val mx = ((corner.x - ox) / w).toDouble().coerceIn(0.0, 1.0); val my = ((corner.y - oy) / h).toDouble().coerceIn(0.0, 1.0)
                    val fx = if (handle == 0 || handle == 2) r[0] + r[2] else r[0]
                    val fy = if (handle == 0 || handle == 1) r[1] + r[3] else r[1]
                    onChange(dragCorner(fx, fy, mx, my, ratioNow.value?.let { imgW.toDouble() / imgH / it }))
                }
            }
        },
    ) {
        androidx.compose.foundation.Canvas(Modifier.fillMaxSize()) {
            val l = ox + crop[0].toFloat() * w; val t = oy + crop[1].toFloat() * h
            val rw = crop[2].toFloat() * w; val rh = crop[3].toFloat() * h
            val dim = Color.Black.copy(alpha = 0.55f)
            drawRect(dim, Offset(ox, oy), Size(w, t - oy))
            drawRect(dim, Offset(ox, t + rh), Size(w, oy + h - t - rh))
            drawRect(dim, Offset(ox, t), Size(l - ox, rh))
            drawRect(dim, Offset(l + rw, t), Size(ox + w - l - rw, rh))
            drawRect(Color.White, Offset(l, t), Size(rw, rh), style = androidx.compose.ui.graphics.drawscope.Stroke(2f))
            for (i in 1..2) {
                drawLine(Color.White.copy(alpha = 0.4f), Offset(l + rw * i / 3, t), Offset(l + rw * i / 3, t + rh), 1f)
                drawLine(Color.White.copy(alpha = 0.4f), Offset(l, t + rh * i / 3), Offset(l + rw, t + rh * i / 3), 1f)
            }
            for ((cx, cy) in listOf(l to t, l + rw to t, l to t + rh, l + rw to t + rh)) drawCircle(Color.White, 9f, Offset(cx, cy))
        }
    }
}

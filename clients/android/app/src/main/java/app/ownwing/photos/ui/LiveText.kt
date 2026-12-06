package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.photos.Asset
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.TextLine
import app.ownwing.photos.TimelineItem
import app.ownwing.photos.textLines
import app.ownwing.ui.symbols.Sym

/**
 * Live Text (the iPhone's "Select text in this photo"): the text the server read on the photo,
 * where each line sits (`GET /api/asset/{id}/lines`), drawn over the picture; tap a line to pick it,
 * select words below or copy. Shows only when Photos found text.
 */
@Composable
fun LiveTextButton(model: PhotosModel, item: TimelineItem, tint: Color = Color.White) {
    var asset by remember(item.id) { mutableStateOf<Asset?>(null) }
    var open by remember(item.id) { mutableStateOf(false) }
    LaunchedEffect(item.id) { asset = runCatching { model.api.asset(item.id) }.getOrNull() }
    val a = asset ?: return
    if (a.lines != true && a.text.isNullOrBlank()) return
    IconButton(onClick = { open = true }) { Icon(Sym.TextFields, t("android.photos.select_text", "Select text in this photo"), tint = tint) }
    if (open) LiveTextSheet(model, item, a) { open = false }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LiveTextSheet(model: PhotosModel, item: TimelineItem, asset: Asset, onDismiss: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    var lines by remember(item.id) { mutableStateOf<List<TextLine>?>(if (asset.lines == true) null else emptyList()) }
    val picked = remember(item.id) { mutableStateListOf<Int>() }
    LaunchedEffect(item.id) { if (asset.lines == true) lines = runCatching { model.api.textLines(item.id) }.getOrDefault(emptyList()) }
    val ls = lines
    ModalBottomSheet(onDismissRequest = onDismiss, containerColor = p.surfaceContainer) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(bottom = 28.dp).verticalScroll(rememberScrollState()), verticalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(12.dp)) {
            Text(t("android.photos.text_in_this_photo", "Text in this photo"), color = p.onSurface, style = MaterialTheme.typography.titleLarge)
            if (ls == null) { app.ownwing.ui.LoadingState(); return@Column }
            if (ls.isNotEmpty()) {
                val ratio = if ((asset.width ?: 0) > 0 && (asset.height ?: 0) > 0) asset.width!!.toFloat() / asset.height!! else 1f
                Box(Modifier.fillMaxWidth().aspectRatio(ratio).background(Color.Black)) {
                    RemoteImage(model.client, model.api.thumbPath(item.keyHex, PhotosAPI.Size.PREVIEW), Modifier.fillMaxWidth().aspectRatio(ratio), placeholder = colorOf(item.color), scale = ContentScale.Fit, maxPixel = 1280)
                    Canvas(
                        Modifier.fillMaxWidth().aspectRatio(ratio).pointerInput(ls) {
                            detectTapGestures { at ->
                                val x = at.x / size.width; val y = at.y / size.height
                                val hit = ls.indexOfFirst { l -> l.corners?.let { inQuad(x.toDouble(), y.toDouble(), it) } == true }
                                if (hit >= 0) { if (hit in picked) picked.remove(hit) else picked.add(hit) }
                            }
                        },
                    ) {
                        ls.forEachIndexed { i, l ->
                            val c = l.corners ?: return@forEachIndexed
                            val path = Path().apply {
                                moveTo(c[0].first.toFloat() * size.width, c[0].second.toFloat() * size.height)
                                for (k in 1..3) lineTo(c[k].first.toFloat() * size.width, c[k].second.toFloat() * size.height)
                                close()
                            }
                            drawPath(path, if (i in picked) p.primary.copy(alpha = 0.55f) else Color.White.copy(alpha = 0.22f))
                        }
                    }
                }
                Text(t("android.photos.tap_a_line", "Tap a line on the photo to pick it."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            }
            val chosen = if (picked.isEmpty()) ls.map { it.t } else picked.sorted().map { ls[it].t }
            val text = if (ls.isEmpty()) asset.text.orEmpty() else chosen.joinToString("\n")
            SelectionContainer { Text(text, color = p.onSurface, style = MaterialTheme.typography.bodyLarge) }
            TextButton(onClick = { copyText(ctx, text) }) { Text(t("android.photos.copy_text", "Copy text")) }
        }
    }
}

/** Is the point inside the quad (corners in order; a ray cast on the polygon)? */
fun inQuad(x: Double, y: Double, c: List<Pair<Double, Double>>): Boolean {
    var inside = false
    var j = c.lastIndex
    for (i in c.indices) {
        val (xi, yi) = c[i]; val (xj, yj) = c[j]
        if ((yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi) inside = !inside
        j = i
    }
    return inside
}

private fun copyText(ctx: Context, text: String) {
    (ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("", text))
}

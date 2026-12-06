package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.FilledTonalButton
import app.ownwing.ui.EmptyState
import app.ownwing.ui.LoadingState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.sentence
import app.ownwing.core.t
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.SimilarGroup
import app.ownwing.photos.SimilarGroups
import app.ownwing.photos.SimilarRules
import app.ownwing.photos.similarGroups
import app.ownwing.ui.symbols.Sym

/**
 * Similar photos (the iPhone's `SimilarScreen`, the web's Similar page): moments shot more than
 * once, the best of each ringed; tap another to keep it instead; trash the rest per group or all
 * at once (with Undo).
 */
@Composable
fun SimilarScreen(model: PhotosModel, open: OpenViewer, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    var data by remember { mutableStateOf<SimilarGroups?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var pick by remember { mutableStateOf(mapOf<Long, Long>()) }
    var keptWhole by remember {
        mutableStateOf(runCatching { ctx.getSharedPreferences("photos-ui", 0).getString("similar-kept", "").orEmpty().split(',').mapNotNull { it.toLongOrNull() }.toSet() }.getOrDefault(emptySet()))
    }
    LaunchedEffect(model.version) {
        try { data = model.api.similarGroups(); error = null } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence; model.fail(e) }
    }
    val groups = SimilarRules.visible(data, keptWhole)
    fun trash(ids: List<Long>) = model.act {
        val r = model.api.trash(ids); model.bump()
        model.say(t("android.photos.trashed", "{n, plural, one {# moved to Trash} other {# moved to Trash}}", mapOf("n" to ids.size)), r.batch)
    }

    PhotosScreen(t("android.photos.similar_photos", "Similar photos"), back) {
        if (data != null && groups.isEmpty()) {
            EmptyState(Sym.ContentCopy, t("android.photos.similar_photos", "Similar photos"), t("android.photos.no_near_duplicates", "No near-duplicates left. Bursts and retakes show up here as you take them."), Modifier.fillMaxSize())
            return@PhotosScreen
        }
        LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(14.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(top = 4.dp, bottom = 24.dp)) {
            item {
                Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    if (data != null) Text(
                        t("android.photos.moments_shot_twice", "{n, plural, one {# moment shot more than once.} other {# moments shot more than once.}} The best of each is ringed: a favourite first, then the sharpest. Tap another photo to keep it instead.", mapOf("n" to groups.size)),
                        color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
                    )
                    if (groups.isNotEmpty()) Button(onClick = { trash(groups.flatMap { SimilarRules.extra(it, pick) }) }) {
                        Text(t("android.photos.keep_best_trash", "Keep the best, trash {n}", mapOf("n" to SimilarRules.totalExtra(groups))))
                    }
                    if (data == null) { if (error != null) Text(error!!, color = p.error) else LoadingState() }
                }
            }
            items(groups, key = { it.id }) { g ->
                GroupCard(model, g, pick[g.id] ?: g.id, { pick = pick + (g.id to it) },
                    keepAll = {
                        keptWhole = keptWhole + g.id
                        runCatching { ctx.getSharedPreferences("photos-ui", 0).edit().putString("similar-kept", keptWhole.joinToString(",")).apply() }
                    },
                    trash = { trash(SimilarRules.extra(g, pick)) },
                    larger = { open(g.photos.map { sp -> app.ownwing.photos.TimelineItem(sp.id, sp.key.toLongOrNull(16) ?: 0, g.taken, sp.w ?: 0, sp.h ?: 0, 0, if (sp.favorite == true) 4 else 0, 0, 0xFF8E8E93) }, 0, null) })
            }
        }
    }
}

@Composable
private fun GroupCard(model: PhotosModel, g: SimilarGroup, keep: Long, choose: (Long) -> Unit, keepAll: () -> Unit, trash: () -> Unit, larger: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val time = java.time.LocalDateTime.ofEpochSecond(g.taken, 0, java.time.ZoneOffset.UTC)
    Column(Modifier.padding(horizontal = 16.dp).fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(p.surfaceContainer).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(dayTitle(Math.floorDiv(g.taken, 86400L)), color = p.onSurface, style = MaterialTheme.typography.titleMedium)
                Text(t("android.photos.clock_and_count", "{time} · {photos}", mapOf("time" to java.time.format.DateTimeFormatter.ofLocalizedTime(java.time.format.FormatStyle.SHORT).format(time), "photos" to t("android.photos.count.photos", "{n, plural, one {# photo} other {# photos}}", mapOf("n" to g.photos.size)))), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            }
            TextButton(onClick = keepAll) { Text(t("android.photos.keep_all", "Keep all")) }
            TextButton(onClick = trash) { Text(t("android.photos.trash_n", "Trash {n}", mapOf("n" to g.photos.size - 1)), color = p.error) }
        }
        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(g.photos, key = { it.id }) { sp ->
                val kept = keep == sp.id
                Box(
                    Modifier.height(150.dp).width((150 * sp.aspect).dp).clip(MaterialTheme.shapes.large)
                        .then(if (kept) Modifier.border(3.dp, p.primary, MaterialTheme.shapes.large) else Modifier).clickable { choose(sp.id) },
                ) {
                    RemoteImage(model.client, model.api.thumbPath(sp.key, PhotosAPI.Size.MEDIUM), Modifier.fillMaxSize().then(if (kept) Modifier else Modifier.background(Color.Black.copy(alpha = 0.0f))), maxPixel = 500)
                    if (!kept) Box(Modifier.fillMaxSize().background(Color.White.copy(alpha = 0.22f)))
                    if (kept) Icon(Sym.Check, t("android.photos.kept", "Kept"), tint = Color.White, modifier = Modifier.align(Alignment.TopEnd).padding(6.dp).size(24.dp).background(p.primary, CircleShape).padding(4.dp))
                    if (sp.favorite == true) Icon(Sym.FavoriteFill, null, tint = Color.White, modifier = Modifier.align(Alignment.BottomStart).padding(7.dp).size(16.dp))
                }
            }
        }
        FilledTonalButton(onClick = larger) { Text(t("android.photos.see_them_larger", "See them larger")) }
    }
}

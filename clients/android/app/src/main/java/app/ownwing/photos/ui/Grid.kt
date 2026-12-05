package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.TimelineDay
import app.ownwing.photos.TimelineItem
import app.ownwing.photos.TimelineQuery
import app.ownwing.photos.isFamilyId
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** The photos picked in a grid (by id). */
class Selection {
    val ids: SnapshotStateList<Long> = mutableStateListOf()
    val active get() = ids.isNotEmpty()
    fun toggle(id: Long) { if (id in ids) ids.remove(id) else ids.add(id) }
    fun clear() = ids.clear()
    /** The photos the grid under this selection shows (set by [PhotoGrid]): for "Select all" and the More menu. */
    var shown: List<TimelineItem> = emptyList()
    val picked: List<TimelineItem> get() = shown.filter { it.id in ids }
}

/** A timeline from Photos for [query] (again when the library changes). null while loading. */
@Composable
fun rememberTimeline(model: PhotosModel, query: TimelineQuery, vararg extra: Any?): List<TimelineItem>? {
    var items by remember(query, *extra) { mutableStateOf<List<TimelineItem>?>(null) }
    LaunchedEffect(query, model.version, *extra) {
        try { items = model.api.timeline(query)?.first ?: items } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { model.fail(e) }
    }
    return items
}

/** Which query shows the library in the person's chosen space. */
fun libraryQuery(model: PhotosModel): TimelineQuery = TimelineQuery.Space(model.space)

fun dayTitle(day: Long): String =
    DateTimeFormatter.ofLocalizedDate(FormatStyle.FULL).withZone(ZoneOffset.UTC).format(Instant.ofEpochSecond(day * 86400))

/** A square cell of a plain grid: [PhotoCell] at 1:1. */
@Composable
fun Thumb(model: PhotosModel, item: TimelineItem, size: PhotosAPI.Size, selection: Selection?, onOpen: () -> Unit, sharedAlbum: Long? = null) {
    PhotoCell(model, item, size, selection, Modifier.aspectRatio(1f), sharedAlbum = sharedAlbum, onOpen = onOpen)
}

fun clock(seconds: Int): String = if (seconds >= 3600) String.format("%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60) else String.format("%d:%02d", seconds / 60, seconds % 60)

/**
 * The photos of a list as a grid, newest first; with [byDay] each day has a dateline (with its
 * place when [dayLabels] knows it). A pinch changes the zoom (Small, Medium, Large, one per row).
 */
@Composable
fun PhotoGrid(
    model: PhotosModel, items: List<TimelineItem>, selection: Selection?, byDay: Boolean,
    onOpen: (Int) -> Unit, modifier: Modifier = Modifier, sharedAlbum: Long? = null,
    dayLabels: Map<Long, String> = emptyMap(), header: (LazyGridScope.() -> Unit)? = null,
) {
    val cols = PhotosModel.COLUMNS[model.zoom.coerceIn(0, PhotosModel.COLUMNS.lastIndex)]
    val size = if (cols >= 5) PhotosAPI.Size.SMALL else if (cols >= 3) PhotosAPI.Size.MEDIUM else PhotosAPI.Size.LARGE
    val p = MaterialTheme.colorScheme
    selection?.shown = items
    val index = remember(items) { items.withIndex().associate { it.value.id to it.index } }
    val days = remember(items, byDay) { if (byDay) TimelineDay.group(items) else emptyList() }
    LazyVerticalGrid(
        GridCells.Fixed(cols), modifier.fillMaxSize().pinchToZoom(model), contentPadding = PaddingValues(bottom = 96.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp), verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        header?.invoke(this)
        if (byDay) {
            for (d in days) {
                item(span = { GridItemSpan(maxLineSpan) }) {
                    Column2(
                        title = if (d.isUndated) t("android.photos.undated", "Undated") else dayTitle(d.day),
                        note = dayLabels[d.day],
                    )
                }
                items(d.items, key = { it.id }) { it -> Thumb(model, it, size, selection, { onOpen(index[it.id] ?: 0) }, sharedAlbum) }
            }
        } else {
            items(items, key = { it.id }) { it -> Thumb(model, it, size, selection, { onOpen(index[it.id] ?: 0) }, sharedAlbum) }
        }
    }
}

@Composable
private fun Column2(title: String, note: String?) {
    val p = MaterialTheme.colorScheme
    androidx.compose.foundation.layout.Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 20.dp, bottom = 8.dp)) {
        Text(title, color = p.onSurface, style = MaterialTheme.typography.titleMedium)
        if (note != null) Text(note, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
    }
}

/** Two fingers closing or opening change the zoom one step; the grid's own scroll is untouched. */
private fun Modifier.pinchToZoom(model: PhotosModel): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        var total = 1f
        do {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            if (event.changes.size >= 2) total *= event.calculateZoom()
        } while (event.changes.any { it.pressed })
        if (total > 1.25f && model.zoom < PhotosModel.COLUMNS.lastIndex) model.zoom++
        else if (total < 0.8f && model.zoom > 0) model.zoom--
    }
}

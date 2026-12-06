package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.photos.GridHeads
import app.ownwing.photos.GridLayout
import app.ownwing.photos.GridView
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.TimelineItem
import app.ownwing.ui.symbols.Sym

/** This phone's choice of how photo lists show their photos (the iPhone's `photos.density`). */
object LibraryView {
    private const val FILE = "photos-ui"
    private const val KEY = "view"

    fun load(ctx: android.content.Context): GridView = GridView.of(runCatching { ctx.getSharedPreferences(FILE, 0).getString(KEY, null) }.getOrNull())
    fun save(ctx: android.content.Context, v: GridView) { runCatching { ctx.getSharedPreferences(FILE, 0).edit().putString(KEY, v.wire).apply() } }
}

/**
 * The library's four views: Stories (a day led by its best photo, inset and rounded so it breathes), Grid
 * (rows at each photo's own shape, S/M/L), Squares and List, with datelines and places. The view chips stay
 * under the bar; a pinch changes the size. The layout is `GridLayout` (the iPhone's and the web's, ported);
 * only what is on screen is drawn. [header] scrolls away above the first dateline.
 */
@Composable
fun LibraryGrid(
    model: PhotosModel, items: List<TimelineItem>, selection: Selection?, dayLabels: Map<Long, String>,
    onOpen: (Int) -> Unit, modifier: Modifier = Modifier, header: (@Composable () -> Unit)? = null,
) {
    val ctx = LocalContext.current
    var view by remember { mutableStateOf(LibraryView.load(ctx)) }
    fun set(v: GridView) { view = v; LibraryView.save(ctx, v) }
    Column(modifier.fillMaxSize()) {
        ViewSwitch(view) { f -> if (view.family != f) set(GridView.defaultOf(f)) }
        LayoutGridBody(model, items, view, selection, dayLabels, onOpen, onPinch = { bigger -> set(if (bigger) view.bigger else view.smaller) }, header = header)
    }
}

/** The four views as filter chips (the selected one with a check). */
@Composable
fun ViewSwitch(view: GridView, pick: (GridView.Family) -> Unit) {
    val labels = listOf(
        GridView.Family.STORIES to t("android.photos.view.stories", "Stories"),
        GridView.Family.GRID to t("android.photos.view.grid", "Grid"),
        GridView.Family.SQUARES to t("android.photos.view.squares", "Squares"),
        GridView.Family.LIST to t("android.photos.view.list", "List"),
    )
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        labels.forEach { (f, label) ->
            val on = view.family == f
            FilterChip(on, { pick(f) }, label = { Text(label) }, leadingIcon = if (on) ({ Icon(Sym.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }) else null)
        }
    }
}

@Composable
fun LayoutGridBody(
    model: PhotosModel, items: List<TimelineItem>, view: GridView, selection: Selection?, dayLabels: Map<Long, String>,
    onOpen: (Int) -> Unit, onPinch: ((Boolean) -> Unit)? = null, header: (@Composable () -> Unit)? = null,
) {
    val p = MaterialTheme.colorScheme
    val density = LocalDensity.current
    val scroll = rememberScrollState()
    var headerPx by remember { mutableIntStateOf(0) }
    selection?.shown = items
    // Stories breathe (inset and rounded); the grids run edge to edge; the list has a page margin
    val inset = when (view.family) { GridView.Family.STORIES -> 12f; GridView.Family.LIST -> 16f; else -> 0f }
    val corner = if (view.family == GridView.Family.STORIES) 12.dp else 0.dp
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wDp = maxWidth.value - 2 * inset
        val layout = remember(items, view, wDp) { GridLayout.make(items, wDp, view) }
        val viewport = maxHeight.value
        val top = with(density) { (scroll.value - headerPx).toDp().value } - 400f
        val bottom = top + viewport + 800f
        val pinch = Modifier.pointerInput(onPinch) {
            if (onPinch == null) return@pointerInput
            awaitEachGesture {
                awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                var total = 1f
                do {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    if (event.changes.size >= 2) total *= event.calculateZoom()
                } while (event.changes.any { it.pressed })
                if (total > 1.25f) onPinch(true) else if (total < 0.8f) onPinch(false)
            }
        }
        Column(Modifier.fillMaxSize().then(pinch).verticalScroll(scroll)) {
            if (header != null) Box(Modifier.onSizeChanged { headerPx = it.height }) { header() }
            Box(Modifier.fillMaxWidth().height((layout.height + 96f).dp).padding(horizontal = inset.dp)) {
                for (s in layout.sections) {
                    if (s.y + layout.header < top || s.y > bottom) continue
                    val title = GridHeads.title(view, s.key) ?: t("android.photos.no_date", "No date")
                    val note = if (s.key != -1L && view != GridView.GRID_S && view != GridView.SQUARES_S) dayLabels[s.key] else null
                    Column(Modifier.offset(x = s.x.dp, y = s.y.dp).width(s.w.dp).height(layout.header.dp).padding(start = if (inset == 0f) 16.dp else 4.dp), verticalArrangement = Arrangement.Center) {
                        Text(title, color = p.onSurface, style = if (layout.header < 40) MaterialTheme.typography.labelLarge else MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        // the dateline's room is fixed (GridLayout): at a large font the place gives way to the date
                        if (note != null && layout.header >= 44 && density.fontScale <= 1.3f) Text(note, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                for (i in layout.visible(top, bottom)) {
                    val b = layout.boxes[i]
                    val it = items[i]
                    if (view == GridView.LIST) ListRow(model, it, selection, dayLabels[it.day], Modifier.offset(x = b.x.dp, y = b.y.dp).width(b.w.dp).height(b.h.dp)) { onOpen(i) }
                    else Tile(model, it, b.w, selection, corner, Modifier.offset(x = b.x.dp, y = b.y.dp).width(b.w.dp).height(b.h.dp)) { onOpen(i) }
                }
            }
        }
    }
}

@Composable
private fun Tile(model: PhotosModel, item: TimelineItem, width: Float, selection: Selection?, corner: androidx.compose.ui.unit.Dp, modifier: Modifier, onOpen: () -> Unit) {
    val size = if (width < 90) PhotosAPI.Size.SMALL else if (width < 220) PhotosAPI.Size.MEDIUM else PhotosAPI.Size.LARGE
    PhotoCell(model, item, size, selection, modifier, corner, onOpen = onOpen)
}

/** The List view: a small picture, the time, what it is and where. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ListRow(model: PhotosModel, item: TimelineItem, selection: Selection?, place: String?, modifier: Modifier, onOpen: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val picked = selection?.ids?.contains(item.id) == true
    Row(
        modifier.clip(MaterialTheme.shapes.large).background(if (picked) p.secondaryContainer else Color.Transparent)
            .combinedClickable(onLongClick = { selection?.toggle(item.id) }) { if (selection?.active == true) selection.toggle(item.id) else onOpen() }.padding(vertical = 6.dp, horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(Modifier.size(56.dp).clip(MaterialTheme.shapes.medium)) {
            RemoteImage(model.client, model.api.thumbPath(item.keyHex, PhotosAPI.Size.SMALL), Modifier.fillMaxSize(), placeholder = colorOf(item.color))
            CellBadges(item, showFavorite = false)
        }
        Column(Modifier.weight(1f)) {
            Text(listTitle(item), color = p.onSurface, style = MaterialTheme.typography.bodyLarge, maxLines = 1)
            Text(listNote(item, place), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, maxLines = 1)
        }
        if (selection?.active == true) SelectMark(picked)
    }
}

private fun listTitle(i: TimelineItem): String =
    if (i.isUndated) t("android.photos.no_date", "No date")
    else java.time.format.DateTimeFormatter.ofLocalizedDateTime(java.time.format.FormatStyle.MEDIUM).format(java.time.LocalDateTime.ofEpochSecond(i.taken, 0, java.time.ZoneOffset.UTC))

private fun listNote(i: TimelineItem, place: String?): String = listOfNotNull(
    if (i.isVideo) t("android.photos.kind.video", "Video") + if (i.duration > 0) " " + clock(i.duration) else "" else if (i.isLive) t("android.photos.kind.live", "Live Photo") else t("android.photos.kind.photo", "Photo"),
    if (i.width > 0 && i.height > 0) "${i.width} × ${i.height}" else null,
    place,
).joinToString(" · ")

/**
 * Photos › each parent › the open folder (the web's folder title, the iPhone's `FolderBreadcrumb`):
 * every parent one tap away, the open folder not a link; a long path scrolls sideways and opens at its end.
 */
@Composable
fun FolderCrumbs(path: String, push: Push) {
    val p = MaterialTheme.colorScheme
    val scroll = rememberScrollState()
    val segments = app.ownwing.photos.FolderPath(path).segments
    androidx.compose.runtime.LaunchedEffect(path) { scroll.scrollTo(scroll.maxValue) }
    Row(Modifier.fillMaxWidth().horizontalScroll(scroll).padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        segments.forEachIndexed { i, s ->
            if (i > 0) Text("›", color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 6.dp))
            val label = if (i == 0) t("android.photos.folder_root", "Photos") else s.name
            if (s.isCurrent) Text(label, color = p.onSurface, style = MaterialTheme.typography.titleSmall, maxLines = 1)
            else Text(label, color = p.primary, style = MaterialTheme.typography.bodyMedium, maxLines = 1, modifier = Modifier.clip(MaterialTheme.shapes.small).clickable { push(PhotosPlace.FolderJump(s.path)) }.padding(vertical = 6.dp))
        }
    }
}

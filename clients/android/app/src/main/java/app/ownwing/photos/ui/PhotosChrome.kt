package app.ownwing.photos.ui

import app.ownwing.app.NotificationsBell
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.carousel.CarouselItemScope
import androidx.compose.material3.carousel.HorizontalMultiBrowseCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.photos.MemoryCover
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.TimelineItem
import app.ownwing.ui.RootTopBar
import app.ownwing.ui.PushedTopBar
import app.ownwing.ui.rememberRootScrollBehavior
import app.ownwing.ui.symbols.Sym

// --- screens ---

/**
 * A root tab (Home, Library, Memories, People, More): `RootTopBar` that collapses on scroll, with
 * [actions] and the account avatar last. [content] gets the room under the bar.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PhotosRootScreen(
    title: String, subtitle: String? = null, actions: @Composable RowScope.() -> Unit = {},
    selection: Selection? = null, toolbar: @Composable BoxScope.() -> Unit = {},
    content: @Composable () -> Unit,
) {
    val scroll = rememberRootScrollBehavior()
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        containerColor = MaterialTheme.colorScheme.surface,
        contentWindowInsets = androidx.compose.foundation.layout.WindowInsets(0),
        topBar = {
            if (selection?.active == true) SelectionTopBar(selection)
            else RootTopBar(title, subtitle, scroll, actions = { actions(); NotificationsBell(app.ownwing.core.ModuleID.PHOTOS.id); AccountMenu() })
        },
    ) { pad ->
        Box(Modifier.padding(pad).fillMaxSize()) {
            content()
            if (selection?.active == true) toolbar()
        }
    }
}

/**
 * A pushed screen: `TopAppBar` with back and [actions]; while [selection] holds photos the bar is the
 * selection's (a close, the count, Select all) and [toolbar] floats at the bottom. [content] fills the rest.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PhotosScreen(
    title: String, onBack: (() -> Unit)?, actions: @Composable RowScope.() -> Unit = {},
    selection: Selection? = null, toolbar: @Composable BoxScope.() -> Unit = {},
    floatingActionButton: @Composable BoxScope.() -> Unit = {},
    content: @Composable () -> Unit,
) {
    val scroll = TopAppBarDefaults.pinnedScrollBehavior()
    Column(Modifier.fillMaxSize().nestedScroll(scroll.nestedScrollConnection)) {
        if (selection?.active == true) SelectionTopBar(selection)
        else PushedTopBar(title, onBack, scroll, actions)
        Box(Modifier.weight(1f).fillMaxWidth()) {
            content()
            if (selection?.active == true) toolbar() else floatingActionButton()
        }
    }
}

/** What is picked: a close, "3 selected" and Select all. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SelectionTopBar(selection: Selection) {
    val n = selection.ids.size
    TopAppBar(
        title = { Text(t("android.photos.selected", "{n, plural, one {# selected} other {# selected}}", mapOf("n" to n)), maxLines = 1, overflow = TextOverflow.Ellipsis) },
        navigationIcon = { IconButton({ selection.clear() }) { Icon(Sym.Close, t("android.photos.done", "Done")) } },
        actions = {
            if (selection.shown.isNotEmpty() && n < selection.shown.size) TextButton({ selection.shown.forEach { if (it.id !in selection.ids) selection.ids.add(it.id) } }) { Text(t("android.photos.select_all", "Select all")) }
        },
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
    )
}

/** A floating toolbar at the bottom, centred above the content: standard colours (vibrant in the viewer, see `Viewer.kt`). */
@Composable
fun BoxScope.PhotosToolbar(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) {
    HorizontalFloatingToolbar(
        expanded = true,
        modifier = modifier.align(Alignment.BottomCenter).padding(16.dp),
        content = content,
    )
}

/** An extended-FAB-like "add" at the bottom end of a screen (new album). */
@Composable
fun BoxScope.PhotosFab(text: String, onClick: () -> Unit) {
    androidx.compose.material3.ExtendedFloatingActionButton(
        text = { Text(text) }, icon = { Icon(Sym.Add, null) }, onClick = onClick,
        modifier = Modifier.align(Alignment.BottomEnd).padding(16.dp),
    )
}

// --- pictures ---

/** What a thumbnail shows in a grid cell: the picture, a duration pill on videos, a heart on favourites. */
@Composable
fun CellBadges(item: TimelineItem, showFavorite: Boolean) {
    Box(Modifier.fillMaxSize()) {
        if (item.isVideo) Row(
            Modifier.align(Alignment.BottomStart).padding(6.dp).clip(CircleShape).background(Color.Black.copy(alpha = 0.55f)).padding(horizontal = 6.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Sym.PlayArrow, null, tint = Color.White, modifier = Modifier.size(14.dp))
            if (item.duration > 0) Text(clock(item.duration), color = Color.White, style = MaterialTheme.typography.labelSmall)
        }
        if (item.isFavorite && showFavorite) Icon(Sym.FavoriteFill, null, tint = Color.White, modifier = Modifier.align(Alignment.BottomEnd).padding(6.dp).size(14.dp))
    }
}

/**
 * A photo in a grid: its thumbnail, tap to open (from this cell: it remembers where it is, so the viewer
 * opens out of it), long press to select; a picked cell shrinks into a rounded card with a check, and while
 * anything is picked every cell shows its empty ring.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun PhotoCell(
    model: PhotosModel, item: TimelineItem, size: PhotosAPI.Size, selection: Selection?, modifier: Modifier = Modifier,
    corner: Dp = 0.dp, sharedAlbum: Long? = null, onOpen: () -> Unit,
) {
    val picked = selection?.ids?.contains(item.id) == true
    val selecting = selection?.active == true
    val origin = LocalOpenOrigin.current
    val bounds = remember { arrayOfNulls<androidx.compose.ui.geometry.Rect>(1) }
    val scale by animateFloatAsState(if (picked) 0.84f else 1f, MaterialTheme.motionScheme.defaultSpatialSpec(), label = "pick")
    val round by animateDpAsState(if (picked) 16.dp else corner, MaterialTheme.motionScheme.defaultSpatialSpec(), label = "round")
    Box(
        modifier.onGloballyPositioned { bounds[0] = it.boundsInRoot() }
            .combinedClickable(onLongClick = { selection?.toggle(item.id) }) {
                if (selecting) selection?.toggle(item.id) else { origin.rect = bounds[0]; onOpen() }
            },
    ) {
        Box(Modifier.fillMaxSize().graphicsLayer { scaleX = scale; scaleY = scale }.clip(RoundedCornerShape(round))) {
            val path = if (sharedAlbum != null) model.api.sharedThumbPath(sharedAlbum, item.keyHex, size) else model.api.thumbPath(item.keyHex, size)
            RemoteImage(model.client, path, Modifier.fillMaxSize(), placeholder = colorOf(item.color))
            CellBadges(item, showFavorite = !selecting)
        }
        if (selecting) SelectMark(picked, Modifier.align(Alignment.TopStart).padding(8.dp))
    }
}

/** The round mark of a cell while selecting: a ring, or `primary` with a check once picked. */
@Composable
fun SelectMark(picked: Boolean, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    Box(
        modifier.size(22.dp).clip(CircleShape).background(if (picked) c.primary else Color.Black.copy(alpha = 0.25f))
            .then(if (picked) Modifier else Modifier.border(2.dp, Color.White, CircleShape)),
        contentAlignment = Alignment.Center,
    ) {
        if (picked) Icon(Sym.Check, null, tint = c.onPrimary, modifier = Modifier.size(16.dp))
    }
}

/** A cover and its name: the cover in the `large` shape (an album, a place, a shelf's memory), the title under it. */
@Composable
fun CoverTile(model: PhotosModel, cover: MemoryCover?, title: String, note: String?, modifier: Modifier = Modifier, shape: Shape = MaterialTheme.shapes.large, onClick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(modifier.clip(shape).clickable(onClick = onClick)) {
        Box(Modifier.fillMaxWidth().aspectRatio(1f).clip(shape)) {
            if (cover != null && cover.key.isNotEmpty()) RemoteImage(model.client, model.api.thumbPath(cover.key, PhotosAPI.Size.MEDIUM), Modifier.fillMaxSize(), placeholder = colorOf(cover.color))
            else Box(Modifier.fillMaxSize().background(c.surfaceContainerHigh))
        }
        Text(title, color = c.onSurface, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 8.dp, start = 4.dp, end = 4.dp))
        if (note != null) Text(note, color = c.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(horizontal = 4.dp))
    }
}

/** A memory card: a cover filling a rounded mask with its title over a scrim at the bottom ([caption] is its opacity). */
@Composable
fun CoverCard(model: PhotosModel, cover: MemoryCover?, title: String, note: String?, modifier: Modifier = Modifier, caption: () -> Float = { 1f }, onClick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Box(modifier.clickable(onClick = onClick)) {
        if (cover != null && cover.key.isNotEmpty()) RemoteImage(model.client, model.api.thumbPath(cover.key, PhotosAPI.Size.LARGE), Modifier.fillMaxSize(), placeholder = colorOf(cover.color))
        else Box(Modifier.fillMaxSize().background(c.surfaceContainerHigh))
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.62f)), startY = 120f)))
        Column(Modifier.align(Alignment.BottomStart).padding(16.dp).graphicsLayer { alpha = caption() }) {
            Text(title, color = Color.White, style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (note != null) Text(note, color = Color.White.copy(alpha = 0.85f), style = MaterialTheme.typography.bodyMedium, maxLines = 1)
        }
    }
}

/** One item of a carousel: a [CoverCard] in the carousel's mask; its caption fades as the item narrows to a peek. */
@Composable
fun CarouselItemScope.CarouselCover(model: PhotosModel, cover: MemoryCover?, title: String, note: String?, onClick: () -> Unit) {
    val info = carouselItemDrawInfo
    CoverCard(model, cover, title, note, Modifier.fillMaxSize().maskClip(MaterialTheme.shapes.extraLarge), caption = { ((info.size / info.maxSize - 0.75f) / 0.25f).coerceIn(0f, 1f) }, onClick = onClick)
}

/** A row of memories as a multi-browse carousel: one large card, the next ones peeking (a single memory is one full-width card). */
@Composable
fun MemoryCarousel(model: PhotosModel, cards: List<CarouselCardData>, modifier: Modifier = Modifier, height: Dp = 208.dp) {
    if (cards.isEmpty()) return
    if (cards.size == 1) {
        val d = cards[0]
        CoverCard(model, d.cover, d.title, d.note, modifier.padding(horizontal = 16.dp, vertical = 8.dp).fillMaxWidth().height(height).clip(MaterialTheme.shapes.extraLarge), onClick = d.onClick)
        return
    }
    val state = rememberCarouselState { cards.size }
    HorizontalMultiBrowseCarousel(
        state = state, preferredItemWidth = 260.dp, modifier = modifier.fillMaxWidth().padding(vertical = 8.dp).height(height),
        itemSpacing = 8.dp, contentPadding = PaddingValues(horizontal = 16.dp),
    ) { i ->
        val d = cards[i]
        CarouselCover(model, d.cover, d.title, d.note, d.onClick)
    }
}

class CarouselCardData(val cover: MemoryCover?, val title: String, val note: String?, val onClick: () -> Unit)

/** The search bar of Home and Library: a tap opens Search. */
@Composable
fun PhotosSearchField(onClick: () -> Unit, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    Row(
        modifier.fillMaxWidth().padding(horizontal = 16.dp).heightIn(min = 56.dp).clip(CircleShape).background(c.surfaceContainerHigh).clickable(onClick = onClick).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Icon(Sym.Search, null, tint = c.onSurfaceVariant)
        Text(t("android.photos.search_hint", "Search photos, people, places"), color = c.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** A filter chip that shows a check when it is the chosen one. */
@Composable
fun CheckChip(selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, label: @Composable () -> Unit) {
    androidx.compose.material3.FilterChip(
        selected, onClick, label, modifier,
        leadingIcon = if (selected) ({ Icon(Sym.Check, null, Modifier.size(androidx.compose.material3.FilterChipDefaults.IconSize)) }) else null,
    )
}

/** A section title above a shelf: `titleMedium` emphasized, 16 dp from the edges. */
@Composable
fun ShelfTitle(text: String, modifier: Modifier = Modifier) {
    Text(text, color = MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.titleMedium, modifier = modifier.padding(start = 16.dp, end = 16.dp, top = 20.dp, bottom = 8.dp))
}

fun countText(n: Int) = t("android.photos.count.photos", "{n, plural, one {# photo} other {# photos}}", mapOf("n" to n))
